// Checks that the code follows docs/architecture.md: three folders, `primary`, `domain` and
// `secondary`, in Rust as in TypeScript, and which one may use which.
//
// What does not follow it yet is listed in scripts/architecture-exceptions.json: the files that are
// not in the three folders, with the folder they go to and whose rule they follow already, and the
// forbidden imports that are left. The list only gets shorter: a new exception fails, and so does
// one that is no longer needed.
// Run by `npm run check`. Exits with code 1 and the list of what it finds, if any.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, posix, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';

const RUST = 'src-tauri/src/';
const DOMAIN_CRATE = `${RUST}domain/`;
const INTERFACE = 'src/';
const LIST = 'scripts/architecture-exceptions.json';

/** The contexts of the domain, and the other contexts each may use, in both languages. */
const DOMAIN = {
  shared: [],
  git: ['shared'],
  desktop: ['shared'],
  settings: ['shared'],
  hosts: ['shared'],
  sessions: ['hosts', 'shared'],
  files: ['sessions', 'hosts', 'shared'],
  compare: ['git', 'shared'],
};

/** The folders of the interface, and the other ones each may use. */
const SCREENS = {
  ui: [],
  app: ['ui'],
  settings: ['app', 'ui'],
  hosts: ['settings', 'app', 'ui'],
  sessions: ['hosts', 'settings', 'app', 'ui'],
  files: ['sessions', 'hosts', 'settings', 'app', 'ui'],
  git: ['sessions', 'settings', 'app', 'ui'],
  compare: ['settings', 'app', 'ui'],
};

/** What the domain may use in Rust, beside itself: crates that only compute. Of `tokio`, only what
 *  touches no system. */
const CRATES = ['serde', 'serde_json', 'base64', 'roxmltree', 'async_trait'];
const TOKIO = ['sync', 'time', 'io', 'select', 'join', 'try_join', 'pin'];
const SYSTEM = ['fs', 'process', 'env', 'net'];

// ---- Where a file is

/** The side of a file, its layer (`primary`, `domain`, `secondary`, `compose` or `root`) and the
 *  folder it is in there. `null` when it is in none. */
function place(path, homes) {
  const rust = path.startsWith(RUST);
  const home = homes.get(path) ?? path.slice(rust ? RUST.length : INTERFACE.length);
  const [first, second = ''] = home.split('/');
  if (/^compose\.(rs|ts)$/.test(home)) return { rust, layer: 'compose', group: '' };
  if (['lib.rs', 'main.rs', 'main.ts', 'App.svelte'].includes(home)) return { rust, layer: 'root', group: '' };
  if (!['primary', 'domain', 'secondary'].includes(first)) return null;
  const group = second.replace(/\..*$/, '');
  return {
    rust,
    layer: first,
    group: ['lib', 'mod'].includes(group) ? '' : group,
    useCase: /^domain\/\w+\/use_cases\b/.test(home),
  };
}

const named = ({ layer, group }) => (group ? `${layer}/${group}` : layer);

/** Why a file may not use another one, or `null` when it may. */
function whyNot(from, to) {
  if (from.layer === 'compose') return null;
  if (to.layer === 'compose' || to.layer === 'root') return from.layer === 'root' ? null : 'nothing uses the files that connect the three folders';
  if (from.layer === 'root') {
    if (to.layer === 'secondary' || to.useCase) return `only compose may use ${to.useCase ? 'a use case' : 'secondary'}`;
    return null;
  }
  if (from.layer === to.layer) {
    if (from.group === to.group || from.group === '') return null;
    if (from.layer === 'secondary') return 'an adapter does not know the others';
    if (from.layer === 'primary') return from.rust || SCREENS[from.group].includes(to.group) ? null : `${named(from)} may not use ${named(to)}`;
    if (to.group !== '' && !DOMAIN[from.group].includes(to.group)) return `${named(from)} may not use ${named(to)}`;
    return to.useCase ? 'a use case of another context: use its model or its ports' : null;
  }
  if (to.layer !== 'domain') return `${from.layer} may not use ${to.layer}`;
  if (to.useCase) return 'only compose may use a use case: use its port';
  return from.layer === 'primary' && !from.rust && from.group === 'ui' ? 'primary/ui knows no context' : null;
}

// ---- What a file of the interface uses

/** The scripts of a component, and its markup, each at its place in the file. */
function parts(path, text) {
  if (!path.endsWith('.svelte')) return { scripts: [{ text, at: 0 }], markup: '' };
  const blank = (s) => s.replace(/[^\n]/g, ' ');
  const scripts = [...text.matchAll(/(<script\b[^>]*>)([\s\S]*?)<\/script>/g)].map((m) => ({ text: m[2], at: m.index + m[1].length }));
  const markup = text.replace(/<script\b[\s\S]*?<\/script>|<style\b[\s\S]*?<\/style>|<!--[\s\S]*?-->/g, blank);
  return { scripts, markup };
}

export function interfaceUses(path, text, files) {
  const found = [];
  const { scripts, markup } = parts(path, text);
  for (const script of scripts) {
    for (const { fileName, pos } of ts.preProcessFile(script.text, true, true).importedFiles) {
      const index = script.at + pos;
      if (fileName.startsWith('.')) {
        const target = posix.join(posix.dirname(path), fileName.replace(/\?.*$/, ''));
        const file = [target, `${target}.ts`, `${target}/index.ts`].find((f) => files.has(f));
        if (file) found.push({ file, index });
      } else {
        found.push({ outside: fileName.split('/').slice(0, fileName.startsWith('@') ? 2 : 1).join('/'), index });
      }
    }
    const visit = (node) => {
      if (ts.isIdentifier(node) && /^(local|session)Storage$/.test(node.text)) found.push({ outside: node.text, index: script.at + node.getStart() });
      ts.forEachChild(node, visit);
    };
    visit(ts.createSourceFile('script.ts', script.text, ts.ScriptTarget.Latest, true));
  }
  for (const m of markup.matchAll(/\b(?:local|session)Storage\b/g)) found.push({ outside: m[0], index: m.index });
  return found;
}

/** Why a file of the interface may not use this package, or this part of the browser. */
function whyNotOutside(from, name) {
  if (name.startsWith('@tauri-apps/')) return named(from) === 'secondary/tauri' ? null : 'only secondary/tauri may use it';
  if (/Storage$/.test(name)) return named(from) === 'secondary/storage' ? null : 'only secondary/storage may use it';
  return from.layer === 'domain' ? 'the domain uses no package' : null;
}

// ---- What a file of the core uses

const spaces = (text, from, to) => text.slice(0, from) + text.slice(from, to).replace(/[^\n]/g, ' ') + text.slice(to);

/** The same text without its comments and its strings: spaces take their place. */
function withoutText(text) {
  const token = /\/\/[^\n]*|\/\*|\b[bc]?r(#*)"|"(?:\\[\s\S]|[^"\\])*"|'(?:\\(?:u\{[^}]*\}|x..|.)|[^\\'\n])'/gu;
  for (let m; (m = token.exec(text)); ) {
    let end = token.lastIndex;
    if (m[0] === '/*') {
      const mark = /\/\*|\*\//g;
      mark.lastIndex = end;
      for (let depth = 1, next; depth > 0 && (next = mark.exec(text)); end = mark.lastIndex) depth += next[0] === '/*' ? 1 : -1;
    } else if (m[1] !== undefined) {
      end = text.indexOf(`"${m[1]}`, end) + 1 + m[1].length;
    }
    text = spaces(text, m.index, end);
    token.lastIndex = end;
  }
  return text;
}

/** Where the item that starts here ends: after its block, or at its semicolon. */
function endOfItem(code, start) {
  for (let i = start, depth = 0; i < code.length; i++) {
    if ('([{'.includes(code[i])) depth++;
    else if (')]}'.includes(code[i])) depth--;
    if (depth === 0 && (code[i] === '}' || code[i] === ';')) return i + 1;
  }
  return code.length;
}

/** The code without what only the tests build, and the modules of other files that only they use. */
function withoutTests(code) {
  const modules = [];
  const attribute = /#\[cfg\((?:all\(\s*)?test\b[^\]]*\]/g;
  for (let m; (m = attribute.exec(code)); ) {
    const start = m.index + m[0].length;
    const end = endOfItem(code, start);
    const other = code.slice(start, end).match(/^[^{]*\bmod\s+(\w+)\s*;$/);
    if (other) modules.push(other[1]);
    code = spaces(code, m.index, end);
  }
  return { code, modules };
}

/** `a::{b, c::{self, d as e}}`, one path at a time, with the name each gives. */
function paths(tree, before = []) {
  const open = tree.indexOf('{');
  const segments = (open < 0 ? tree.replace(/\s+as\s+\w+\s*$/, '') : tree.slice(0, open)).split('::').map((s) => s.trim()).filter(Boolean);
  const path = [...before, ...segments];
  if (open < 0) {
    if (path.length === 0) return [];
    if (path.length > 1 && ['self', '*'].includes(path.at(-1))) path.pop();
    return [{ path, name: tree.match(/\s+as\s+(\w+)\s*$/)?.[1] ?? path.at(-1) }];
  }
  const branches = [''];
  let depth = 0;
  for (const c of tree.slice(open + 1, tree.lastIndexOf('}'))) {
    if (c === '{') depth++;
    if (c === '}') depth--;
    if (c === ',' && depth === 0) branches.push('');
    else branches[branches.length - 1] += c;
  }
  return branches.flatMap((branch) => paths(branch, path));
}

/** The module that a file holds, as a path from the root of its crate. */
function moduleOf(path) {
  const inside = path.slice((path.startsWith(DOMAIN_CRATE) ? DOMAIN_CRATE : RUST).length).replace(/\.rs$/, '');
  return inside.split('/').filter((s, i, all) => !(i === all.length - 1 && ['mod', 'lib', 'main'].includes(s)));
}

export function coreUses(path, text, files, crates) {
  const { code } = withoutTests(withoutText(text));
  const own = path.startsWith(DOMAIN_CRATE) ? DOMAIN_CRATE : RUST;
  const inner = [...code.matchAll(/\bmod\s+(\w+)\s*\{/g)].map((m) => ({ name: m[1], start: m.index, end: endOfItem(code, m.index) }));
  const children = new Set([...code.matchAll(/\bmod\s+(\w+)\s*[;{]/g)].map((m) => m[1]));
  const found = [];

  /** The file of a module, or of the closest module above it. */
  const fileOf = (crate, module) => {
    for (let n = module.length; n >= 0; n--) {
      const at = crate + module.slice(0, n).join('/');
      const file = (n === 0 ? [`${crate}lib.rs`] : [`${at}.rs`, `${at}/mod.rs`]).find((f) => files.has(f));
      if (file) return file;
    }
    return null;
  };
  const use = (segments, index, absolute) => {
    const [first, ...rest] = segments;
    const here = [...moduleOf(path), ...inner.filter((m) => m.start < index && index < m.end).map((m) => m.name)];
    let file = null;
    if (first === 'crate') file = fileOf(own, rest);
    else if (first === 'self') file = fileOf(own, [...here, ...rest]);
    else if (first === 'super') {
      const up = segments.findIndex((s) => s !== 'super');
      const levels = up < 0 ? segments.length : up;
      file = fileOf(own, [...here.slice(0, Math.max(0, here.length - levels)), ...segments.slice(levels)]);
    } else if (!absolute && children.has(first)) file = fileOf(own, [...here, ...segments]);
    else if (first === 'ramure_domain') file = fileOf(DOMAIN_CRATE, rest);
    else if (first === 'std' || first === 'tokio') return void found.push({ outside: `${first}::${rest[0]}`, index });
    else if (crates.has(first)) return void found.push({ outside: first, index });
    if (file && file !== path) found.push({ file, index });
  };

  const names = new Set();
  let body = code;
  for (const m of code.matchAll(/\buse\s+(::)?([^;]+);/g)) {
    for (const { path: segments, name } of paths(m[2])) {
      names.add(name);
      use(segments, m.index, !!m[1]);
    }
    body = spaces(body, m.index, m.index + m[0].length);
  }
  for (const m of body.matchAll(/(?<![\w:$])(::\s*)?([A-Za-z_]\w*(?:\s*::\s*[A-Za-z_]\w*)+)/g)) {
    const segments = m[2].split('::').map((s) => s.trim());
    // A name brought by a `use` was counted there.
    if (m[1] || !names.has(segments[0])) use(segments, m.index, !!m[1]);
  }
  return found;
}

/** Why the domain may not use this crate, or this part of the standard library. */
function whyNotCrate(from, name) {
  if (from.layer !== 'domain') return null;
  const [crate, part] = name.split('::');
  if (crate === 'std') return SYSTEM.includes(part) ? 'the domain does not touch the system' : null;
  if (crate === 'tokio') return TOKIO.includes(part) ? null : 'the domain does not touch the system';
  return CRATES.includes(crate) ? null : 'the domain does not use this crate';
}

// ---- The check

/** The modules of the core that only the tests build: they follow no rule. */
function testModules(files) {
  const found = new Set();
  for (const [path, text] of files) {
    if (!path.startsWith(RUST)) continue;
    const folder = /\/(mod|lib|main)\.rs$/.test(path) ? posix.dirname(path) : path.replace(/\.rs$/, '');
    for (const name of withoutTests(withoutText(text)).modules) found.add(`${folder}/${name}.rs`).add(`${folder}/${name}/mod.rs`);
  }
  return found;
}

/**
 * What does not follow the rule, one sentence each.
 *
 * - `files`: the text of each source file, by its path.
 * - `crates`: the crates that the core depends on.
 * - `toMove`: by folder of the target, the files that go there and are not there yet.
 * - `imports`: by file, the forbidden imports that are left.
 */
export function check({ files, crates = new Set(), toMove = {}, imports = {} }) {
  const problems = [];
  const homes = new Map();
  for (const [folder, list] of Object.entries(toMove)) {
    for (const path of list) {
      if (!files.has(path)) problems.push(`${path} has moved: remove it from “toMove”`);
      else if (/^(primary|domain|secondary)\//.test(path.replace(RUST, '').replace(INTERFACE, ''))) problems.push(`${path} is in its folder: remove it from “toMove”`);
      else homes.set(path, folder);
    }
  }
  const left = new Map(Object.entries(imports).map(([path, list]) => [path, new Set(list)]));
  const tests = testModules(files);

  for (const [path, text] of files) {
    if (tests.has(path)) continue;
    const from = place(path, homes);
    if (!from) {
      problems.push(`${path} is in none of the three folders`);
      continue;
    }
    const known = from.layer === 'domain' ? DOMAIN : from.layer === 'primary' && !from.rust ? SCREENS : null;
    if (known && from.group !== '' && !(from.group in known)) {
      problems.push(`${path}: ${named(from)} is not a folder of docs/architecture.md`);
      continue;
    }
    if (from.layer === 'domain' && /\.svelte(\.ts)?$/.test(path)) problems.push(`${path}: the domain is plain TypeScript, without Svelte`);

    const allowed = left.get(path) ?? new Set();
    const needed = new Set();
    for (const { file, outside, index } of from.rust ? coreUses(path, text, files, crates) : interfaceUses(path, text, files)) {
      const to = file && !tests.has(file) ? place(file, homes) : null;
      const why = outside ? (from.rust ? whyNotCrate : whyNotOutside)(from, outside) : to && whyNot(from, to);
      const name = file ?? outside;
      if (!why || needed.has(name)) continue;
      needed.add(name);
      if (!allowed.has(name)) problems.push(`${path}:${text.slice(0, index).split('\n').length} uses ${name}: ${why}`);
    }
    for (const name of allowed) {
      if (!needed.has(name)) problems.push(`${path} no longer uses ${name}: remove it from “imports”`);
    }
  }
  for (const path of left.keys()) {
    if (!files.has(path)) problems.push(`${path} is gone: remove it from “imports”`);
  }
  return problems;
}

function* walk(dir) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) yield* walk(path);
    else yield path;
  }
}

/** The sources of the repository, and the crates its Cargo files name. */
export function repository(root) {
  const files = new Map();
  for (const [folder, code] of [[INTERFACE, /(?<!\.d)\.ts$|\.svelte$/], [RUST, /\.rs$/]]) {
    for (const file of walk(join(root, folder))) {
      const path = relative(root, file).replaceAll('\\', '/');
      if (code.test(path)) files.set(path, readFileSync(file, 'utf8').replaceAll('\r\n', '\n'));
    }
  }
  const crates = new Set();
  for (const manifest of ['src-tauri/Cargo.toml', `${DOMAIN_CRATE}Cargo.toml`].map((f) => join(root, f)).filter(existsSync)) {
    let dependencies = false;
    for (const line of readFileSync(manifest, 'utf8').split(/\r?\n/)) {
      if (line.startsWith('[')) dependencies = /^\[(target\..*\.)?dependencies\]/.test(line);
      else if (dependencies && /^[\w-]+\s*=/.test(line)) crates.add(line.match(/^[\w-]+/)[0].replaceAll('-', '_'));
    }
  }
  return { files, crates };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL('..', import.meta.url));
  const { files, crates } = repository(root);
  const { toMove, imports } = JSON.parse(readFileSync(join(root, LIST), 'utf8'));
  const problems = check({ files, crates, toMove, imports });
  if (problems.length > 0) {
    console.error(`Architecture: ${problems.length} problem(s).\n`);
    for (const problem of problems) console.error(`  ${problem}`);
    console.error(`\nThe rule is in docs/architecture.md. ${LIST} lists what is left from before it: it only gets shorter.`);
    process.exit(1);
  }
  const count = (lists) => Object.values(lists).flat().length;
  console.log(`Architecture: ${files.size} files, ${count(toMove)} still to move, ${count(imports)} forbidden imports left.`);
}
