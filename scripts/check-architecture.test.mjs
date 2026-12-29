// Tests of what the check of the architecture sees and lets through (scripts/check-architecture.mjs).
// Run by `npm test`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { check, coreUses, interfaceUses } from './check-architecture.mjs';

const CRATES = new Set(['serde', 'tauri', 'log', 'rusqlite', 'tokio']);
const run = (files, rest = {}) => check({ files: new Map(Object.entries(files)), crates: CRATES, ...rest });
const core = (path, text, others = []) =>
  coreUses(path, text, new Set([path, 'src-tauri/src/lib.rs', ...others]), CRATES).map((u) => u.file ?? u.outside);

const RUST = 'src-tauri/src/';

test('primary and secondary use the domain, and never each other', () => {
  const files = {
    'src/primary/git/repo.svelte.ts': "import type { Refs } from '../../domain/git/model/refs.ts';",
    'src/secondary/tauri/git.ts': "import { invoke } from '@tauri-apps/api/core';\nimport type { GitCore } from '../../domain/git/ports/secondary';",
    'src/domain/git/model/refs.ts': 'export interface Refs {}',
    'src/domain/git/ports/secondary.ts': "import type { Refs } from '../model/refs';",
  };
  assert.deepEqual(run(files), []);
  files['src/primary/git/repo.svelte.ts'] += "\nimport { git } from '../../secondary/tauri/git';";
  files['src/domain/git/model/refs.ts'] += "\nimport { repo } from '../../../primary/git/repo.svelte';";
  assert.deepEqual(run(files), [
    'src/primary/git/repo.svelte.ts:2 uses src/secondary/tauri/git.ts: primary may not use secondary',
    'src/domain/git/model/refs.ts:2 uses src/primary/git/repo.svelte.ts: domain may not use primary',
  ]);
});

test('only compose connects the three folders, and names the use cases', () => {
  const uses = "import { ManageHosts } from './domain/hosts/use_cases/manage';\nimport { hosts } from './secondary/tauri/hosts';";
  const files = {
    'src/compose.ts': uses,
    'src/domain/hosts/use_cases/manage.ts': 'export class ManageHosts {}',
    'src/secondary/tauri/hosts.ts': 'export const hosts = {};',
  };
  assert.deepEqual(run(files), []);
  assert.deepEqual(run({ ...files, 'src/main.ts': uses }), [
    'src/main.ts:1 uses src/domain/hosts/use_cases/manage.ts: only compose may use a use case',
    'src/main.ts:2 uses src/secondary/tauri/hosts.ts: only compose may use secondary',
  ]);
});

test('a context uses the model and the ports of another, in one direction, never its use cases', () => {
  const files = {
    'src/domain/hosts/model/host.ts': '',
    'src/domain/hosts/use_cases/manage.ts': '',
    'src/domain/files/use_cases/connect.ts': "import '../../hosts/model/host';\nimport '../../hosts/use_cases/manage';",
    'src/domain/hosts/model/key.ts': "import '../../files/use_cases/connect';",
  };
  assert.deepEqual(run(files), [
    'src/domain/files/use_cases/connect.ts:2 uses src/domain/hosts/use_cases/manage.ts: a use case of another context: use its model or its ports',
    'src/domain/hosts/model/key.ts:1 uses src/domain/files/use_cases/connect.ts: domain/hosts may not use domain/files',
  ]);
});

test('the shared components know no context, and the domain no package', () => {
  assert.deepEqual(
    run({
      'src/primary/ui/dates.ts': "import { prefs } from '../settings/prefs.svelte';",
      'src/primary/settings/prefs.svelte.ts': '',
      'src/domain/git/model/clock.ts': "import { tick } from 'svelte';",
      'src/domain/git/model/state.svelte.ts': '',
      'src/domain/mail/model.ts': '',
      'src/stray.ts': '',
    }),
    [
      'src/primary/ui/dates.ts:1 uses src/primary/settings/prefs.svelte.ts: primary/ui may not use primary/settings',
      'src/domain/git/model/clock.ts:1 uses svelte: the domain uses no package',
      'src/domain/git/model/state.svelte.ts: the domain is plain TypeScript, without Svelte',
      'src/domain/mail/model.ts: domain/mail is not a folder of docs/architecture.md',
      'src/stray.ts is in none of the three folders',
    ],
  );
});

test('Tauri and the storage of the browser are each in one folder, in a script as in a markup', () => {
  const component = [
    '<!-- localStorage is only named here -->',
    '<script lang="ts">',
    '  // localStorage, and here',
    "  const words = 'localStorage';",
    "  const { open } = await import('@tauri-apps/plugin-dialog');",
    '</script>',
    "<button onclick={() => localStorage.setItem('a', words)}>Save</button>",
  ].join('\n');
  assert.deepEqual(run({ 'src/primary/git/Save.svelte': component }), [
    'src/primary/git/Save.svelte:5 uses @tauri-apps/plugin-dialog: only secondary/tauri may use it',
    'src/primary/git/Save.svelte:7 uses localStorage: only secondary/storage may use it',
  ]);
  assert.deepEqual(run({ 'src/secondary/storage/settings.ts': "localStorage.getItem('a');" }), []);
});

test('an import is followed to its file, a worker included', () => {
  const files = new Set(['src/a/b.svelte.ts', 'src/a/w.ts']);
  const text = "import { b } from './b.svelte';\nimport W from './w.ts?worker';\nexport * from './w';\nimport logo from '../logo.svg?raw';";
  assert.deepEqual(interfaceUses('src/a/a.ts', text, files).map((u) => u.file), ['src/a/b.svelte.ts', 'src/a/w.ts', 'src/a/w.ts']);
});

test('the domain does not touch the system, however it is written', () => {
  const at = `${RUST}domain/hosts/model/host.rs`;
  assert.deepEqual(core(at, 'use std::{collections::HashMap, fs::{self, File}, io};'), ['std::collections', 'std::fs', 'std::fs', 'std::io']);
  const text = [
    'use serde::Serialize;',
    'use tokio::{sync::Mutex, net};',
    'fn read() { std::fs::read("a").unwrap(); let _ = ::std::env::var("A"); }',
    '#[tauri::command]',
    'fn save(db: rusqlite::Connection) {}',
  ].join('\n');
  assert.deepEqual(run({ [`${RUST}domain/lib.rs`]: 'pub mod hosts;', [at]: text }), [
    `${at}:2 uses tokio::net: the domain does not touch the system`,
    `${at}:3 uses std::fs: the domain does not touch the system`,
    `${at}:3 uses std::env: the domain does not touch the system`,
    `${at}:4 uses tauri: the domain does not use this crate`,
    `${at}:5 uses rusqlite: the domain does not use this crate`,
  ]);
});

test('comments, strings and tests of Rust use nothing', () => {
  const text = [
    '// use std::fs;',
    '/* tauri::a /* nested */ tauri::b */',
    'const A: &str = "tauri::c \\" tauri::d"; const B: &str = r#"tauri::e " tauri::f"#;',
    "fn f<'a>(q: &'a str) -> char { '\"' } // the quote opens no string",
    '#[cfg(test)]',
    'fn only(a: [u8; 2]) -> u8 { rusqlite::x(); 1 }',
    '#[cfg(test)]',
    'pub(super) mod tests { use std::fs; mod inner { use tauri::App; } }',
    'fn g() { log::warn!("{}", 1) }',
  ].join('\n');
  assert.deepEqual(core(`${RUST}domain/git/a.rs`, text), ['log']);
});

test('a module is found from the crate, from its parent and from a module written in the file', () => {
  const others = ['git/mod.rs', 'git/log.rs', 'git/work.rs', 'shell.rs'].map((f) => RUST + f);
  const uses = (file, text) => core(RUST + file, text, others).map((f) => f.replace(RUST, ''));
  assert.deepEqual(uses('git/log.rs', 'use super::work::{self as w, Status}; fn f() { crate::shell::path(); super::run(); w::x() }'), [
    'git/work.rs',
    'git/work.rs',
    'shell.rs',
    'git/mod.rs',
  ]);
  // `log` is the module here, and the crate only when the path starts from outside.
  assert.deepEqual(uses('git/mod.rs', 'pub mod log; fn f() { log::parse(); ::log::warn!(); crate::WINDOW; }'), ['git/log.rs', 'log', 'lib.rs']);
  assert.deepEqual(uses('git/log.rs', 'mod inner { use super::A; use super::super::B; }'), ['git/mod.rs']);
});

test('a file that only the tests build follows no rule', () => {
  const files = { [`${RUST}lib.rs`]: '#[cfg(test)]\nmod frozen;\nmod stray;', [`${RUST}frozen.rs`]: 'use std::fs;', [`${RUST}stray.rs`]: '' };
  assert.deepEqual(run(files), [`${RUST}stray.rs is in none of the three folders`]);
});

test('an exception lets one import through, and is refused once it is no longer needed', () => {
  const old = 'src/lib/ui/dates.ts';
  const files = { [old]: "import { invoke } from '@tauri-apps/api/core';" };
  const toMove = { 'primary/ui': [old] };
  assert.deepEqual(run(files, { toMove, imports: { [old]: ['@tauri-apps/api'] } }), []);
  assert.deepEqual(run(files, { toMove }), [`${old}:1 uses @tauri-apps/api: only secondary/tauri may use it`]);
  assert.deepEqual(run({ [old]: '' }, { toMove, imports: { [old]: ['@tauri-apps/api'], 'src/gone.ts': ['a'] } }), [
    `${old} no longer uses @tauri-apps/api: remove it from “imports”`,
    'src/gone.ts is gone: remove it from “imports”',
  ]);
  assert.deepEqual(run({ 'src/primary/ui/dates.ts': '' }, { toMove: { 'primary/ui': [old, 'src/primary/ui/dates.ts'] } }), [
    `${old} has moved: remove it from “toMove”`,
    'src/primary/ui/dates.ts is in its folder: remove it from “toMove”',
  ]);
});
