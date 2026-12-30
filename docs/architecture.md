# Architecture

Ramure follows a hexagonal architecture: its rules (when an undo is refused, which host names are
taken, what a transfer replaces) can be read and tested without Tauri, a network, a keyring or a
disk, and a technology can be replaced without touching them.

This document is the reference for where the code goes and what it may use, in Rust
(`src-tauri/src`) as in TypeScript (`src`). `npm run check` enforces it. When the code and this
document disagree, this document is right; a rule changes here first, then in
`scripts/check-architecture.mjs`.

## Three folders, one rule

| Folder | What it holds | May use |
|---|---|---|
| `primary/` | the primary adapters: what drives Ramure. The Tauri commands; the window and its components | `domain` |
| `domain/` | the model, the use cases, and all the ports, primary and secondary | nothing but itself |
| `secondary/` | the secondary adapters: what Ramure drives. git, SQLite, the keyring, SSH, the disk | `domain` |

`primary` and `secondary` never see each other. One file per side knows all three and connects
them: `compose.rs` in Rust, `compose.ts` in TypeScript. The files that start the application
(`lib.rs`, `main.rs`, `main.ts`, `App.svelte`) use `primary` and `compose`, never `secondary`.

```
   primary/                      domain/                          secondary/
   adapters           ports/primary    use cases    ports/secondary          adapters
   tauri/hosts.rs  →  ManageHosts   ←  implemented
                                       by hosts  →  HostBook     ←  implemented by sqlite/
                                                    SecretStore  ←  implemented by keyring/
```

- **A primary port** says what can be asked of Ramure: a trait in Rust, an interface in TypeScript.
  Only `compose` names a use case; an adapter knows its port.
- **A secondary port** says what the domain needs, in the words of the domain:
  `refs.switch(branch)`, not `run(["switch", …])`. That is why it lives in `domain`: in
  `secondary`, the domain would depend on that folder.
- **An adapter does not know the others.** `compose` gives it what it needs from them.

## The contexts

The domain is split into contexts, each with its `model/`, its `ports/` and its `use_cases/`. A
context may use the model and the ports of another, never its use cases, and only in this
direction:

| Context | What it is about | May use |
|---|---|---|
| `git` | the repositories | |
| `hosts` | the host book, the keys, the secrets, the certificates | |
| `sessions` | the terminals, their logs, the tunnels | `hosts` |
| `files` | the file explorer, the transfers | `sessions`, `hosts` |
| `compare` | the comparison of two texts | `git`, for the line diff they share |
| `forge` | the server that repositories are pushed to, such as GitLab: its instances, and who is signed in there | `git`; `hosts`, for the keyring and the certificates |
| `desktop` | the icon, the updates, the other programs | |
| `settings` | what the user chose | `git`, `files`, `desktop`, for the words of what is chosen: a way to pull, a program for a file, an IDE |
| `shared` | the user of this machine, the clock, the identifiers, the file manager | |

Every context may use `shared`. None uses `settings`: a rule that depends on a choice receives it as a
value.

## One context, from end to end

`hosts` is the first context to have its three parts in Rust: the others follow it. Deleting a host
goes through these files:

| File | What it does |
|---|---|
| `primary/tauri/hosts.rs` | the command `host_delete` calls the port `ManageHosts`. No rule here: only the thread the work is done on |
| `domain/hosts/ports/primary.rs` | `ManageHosts` says what can be asked, and what the answer means |
| `domain/hosts/use_cases/manage_hosts.rs` | deletes the host, then forgets its password if no other host uses it: the rule |
| `domain/hosts/model/` | what a host is, the name its password is kept under: what is true without asking anything outside |
| `domain/hosts/ports/secondary.rs` | `HostBook` and `SecretStore` say what the use case needs |
| `secondary/sqlite.rs`, `secondary/keyring.rs` | do it |
| `compose.rs` | builds the adapters, gives them to the use case, and gives the use case to Tauri as `Arc<dyn ManageHosts>` |

What was settled there holds for the next contexts:

- **A use case is a struct that holds its ports,** as `Arc<dyn …>`. What several use cases of a
  context share is in the `mod.rs` of `use_cases/`.
- **A port is async only when it waits:** the keyring may ask to be unlocked, a server may take its
  time. SQLite and small files do not. An adapter that blocks for long moves off the executor itself.
- **What does not change while Ramure runs is a value, not a port:** `User`, its name and its home
  folder, is read once, as it starts.
- **An error is a sentence for the user,** until a rule or the interface has to tell one from
  another: it is then an enum, such as `Unread`, and the use case writes the sentence.
- **A type that crosses to the interface is in `model/`,** with its `serde` derives.
- **Adapters that differ say how, not who they are.** This machine, SFTP and FTP implement the same
  port, `FileSystem`. A transfer never asks whether a place is local: it asks what changes its rule,
  `replaces_in_one_step()` or `trusts_names()`. The rules of `forge` never ask whether the server is
  GitLab either: the name of a scope, the address of the page that makes a token and the words of a
  refusal are those of its adapter.
- **A decision taken in the middle of what an adapter does is a function the domain gives it.** The
  key of a server is judged during the handshake: `SshDialer` receives a `TrustServer`, calls it, and
  obeys. So do FTPS and GitLab with a `TrustCertificate`.
- **What two adapters share is a third one, which `compose` gives them.** `secondary/tls.rs` checks the
  certificate of a server, for FTPS and for GitLab: each receives the function that makes its TLS
  configuration.
- **What only the adapters look into crosses the domain as a type parameter.** `SignIn<C>` opens and
  authenticates a connection `C`. It knows the port `SshConnection`, and not that russh is behind it;
  `compose` says what `C` is.
- **A use case starts nothing in the background.** What goes on after its answer is another method,
  that waits: `until_lost` returns when a connection drops, `until_closed` when a session ends. The
  command runs it beside, and sends the event.
- **What an adapter says at any time goes to a function that `compose` gives it.** The state of a
  tunnel changes with its connections, whatever the domain asks: `Tunnels` receives the function that
  sends `tunnel-state`, which is in `primary` with the other events.
- **What several use cases share is built once, by `compose`.** `Logs` holds the open logs: both
  kinds of terminal write in them, and the user starts and stops them. It is a value, not a static.
- **A repository is opened for one operation, and keeps what it ran.** `Git::open` gives a
  `Repository`; the use case asks it questions about Git (`merged_into(main)`), never a command line,
  and takes the command log from it at the end. What is read side by side opens the repository again,
  once per thread, and joins the logs in order.
- **A value the interface sends is read by the use case.** `"ff-only"` or `"hard"` arrive as
  text, since the contract with the interface is that text. The use case makes a `PullMode` or a
  `ResetMode` of it, or refuses it with a sentence: an adapter only receives what exists.
- **A refusal is an answer, not an error.** `UndoActions::undo` answers with why it did nothing; an
  error is a failure of git. Every check comes before the first change, and the tests in memory look
  at both: the reason, and that nothing was asked for that changes the repository.
- **The windows are in `primary`.** The use case says which icon is in use, as pixels, and the
  command gives it to the windows. The size and the place of a window are kept there too, before an
  update ends Ramure.

**The tests.** A use case is tested on the ports in memory of `secondary/memory/`, without a
database, a keyring, a disk or a server: `MemoryFs` even cuts its connection in the middle of a
file. They are adapters like the others, but the use cases are in the other crate, which cannot
depend on `ramure`: `domain/lib.rs` therefore builds this folder too, for its tests only. An
adapter keeps its own tests, on a real file or a real server; one that starts a script of its own
writes it with `secondary/script.rs`, or Linux may refuse to start it while other tests run. In the
interface, `npm test` gives the use cases the ports of `src/secondary/memory/`:
`scripts/repository.test.mjs`, `scripts/files.test.mjs` and `scripts/sessions.test.mjs`. Its clock
only moves when the test says so.

## What the domain may use

- **In Rust:** the standard library except `std::fs`, `std::process`, `std::env` and `std::net`;
  `serde`, for its derives; `serde_json`, `base64` and `roxmltree`, which only compute, to read and
  write the files of hosts, and the images of the icon; `async-trait`; and of `tokio`, only `sync`,
  `time`, `io` and the macros, which touch no system. `src-tauri/src/domain/` is a crate of its
  own, `ramure-domain`: any other crate does not even compile there. Adding one is a decision, and
  it is named here.
- **In TypeScript:** no package, not even Svelte. A file of the domain is plain TypeScript that
  Node can read, so that `npm test` tests it: it names the extension of the files whose values it
  imports, and uses neither `enum` nor a parameter property, which Node cannot erase.

## The interface

In `src/primary/`, each folder shows one context, and may use only the folders on its right:

| Folder | What it shows | May use |
|---|---|---|
| `ui` | the shared components: they know no context, so they use no `domain` either | |
| `app` | what the screens share about the application: the palette, the shortcuts, the modules and the settings page that takes their place, the updates, what quitting would stop, why a certificate is not verified | `ui` |
| `settings` | the settings | `app`, `ui` |
| `hosts` | the host book | `settings`, `app`, `ui` |
| `sessions` | the terminals | `hosts`, `settings`, `app`, `ui` |
| `files` | the file explorer | `sessions`, `hosts`, `settings`, `app`, `ui` |
| `git` | the repositories | `sessions`, for the terminal under a repository; `settings`, `app`, `ui` |
| `compare` | the comparator | `settings`, `app`, `ui` |

Each of them may use any context of the domain, except `ui`.

**What a folder needs from one that it may not use, `App.svelte` gives it.** It is the one place that
knows all the modules. "Browse files", on a host, opens the Files module: `SshWorkspace` receives
`browse`. The settings page reads the repositories again when the number of commits to load changes: it
receives `repositories`, and says what it asks of them. Before Ramure ends, `src/primary/app/leaving.ts`
asks once for all the modules: `App.svelte` tells it what each has under way.

In `src/secondary/`, each technology is in one folder, and nowhere else:

| Folder | What it reaches |
|---|---|
| `tauri` | `@tauri-apps/*`: the core, with one adapter per context; the pickers of the system; the windows |
| `storage` | `localStorage`: what is kept from one launch to the next |
| `worker` | the worker that compares two texts |
| `system` | the clock and the identifiers of the browser |
| `memory` | nothing: the ports in memory, for the tests of the use cases |

**How a screen gets its ports.** `src/primary/app/ports.ts` holds them, by their types only: the
primary ports in `ramure` (`ramure.transfers`, `ramure.undoing`), the secondary ones in `ports`
(`ports.git`, `ports.picker`). `src/compose.ts` builds the adapters, gives them to the use cases,
and puts both there. It is the first import of `main.ts`, since the settings are read as their
module loads, before the first paint. The components of `primary/ui` know no port: what they need
comes with what they are given, such as the picker behind the "Browse…" button of a dialog.

**How a store and a use case share their work.** `Repo`, `Files` and `Ssh` are the stores of the three
modules. A store holds what is shown, and what is only about the screen: the words of the dialogs and
of the notifications, the keyboard, what is open.

- **The state a use case works on is an interface of the domain, which the store implements.**
  `Repo implements OpenRepository`, `Files implements Explorer`, `Ssh implements OpenSessions`. The store
  gives itself to the use case, `ramure.changes.commit(this, …)`, and its runes show what the use case
  writes in it. A test gives a plain object.
- **What a use case adds to a list, it reads again from the list before changing it.** The runes
  follow the objects that a list holds, not the one that was given to it.
- **What the user is asked or told in the middle of an action is the `talk` of that state.** A copy
  finds names already there: it calls `talk.replace` with the facts, and obeys the answer. The store
  writes the question.
- **A refusal or a result that the screen has to act on is an answer; the rest is an `Error`** whose
  message is for the user. A push that the remote rejects is an answer: a force push may be offered.
- **What carries no rule is asked of the secondary port:** a diff, a list for a picker, a new folder. A
  use case that only passes a call along would add nothing.
- **What is true without asking anything outside is a function of the model,** which a component may
  call itself: `visible(pane)`, `rewordCheck(commit, …)`.

**How a store is split.** By what it shows: each part of the screen that has a state of its own has a
store of its own, in a file of its own. `Repo` keeps the history and the changes; `repo.diff`,
`repo.detail`, `repo.rewording`, `repo.editor` and `repo.terminals` are the rest of the tab. `Files`
keeps the panes; `files.card`, `files.drops` and `files.opened` are what is around them.

- **A part receives the store that holds it,** and imports its type only: the store imports the part.
- **What a use case reads stays where its interface says.** `Explorer` has the list of the transfers:
  `files.transfers` gives the one of the card.
- **What only asks a question first is a function beside the store,** in `actions.ts`: a name, a
  confirmation.

**How a shared component follows a setting.** It does not know the settings either.
`src/primary/ui/look.ts` says what the shared components need to know, such as the format of the dates,
and the store of the settings gives it theirs as it loads. A component that needs one more choice asks
for it there.

- **A port says what is asked, not how the core is called.** `ports.git.at(path).stage(paths)`: the
  name of the command, its arguments and the envelope of an event stay in the adapter.
- **Listening is a promise.** It resolves once the core or the other window can be heard, with the
  function that stops it.
- **What is kept is read as an older version wrote it.** The names and the form of the values of
  `SettingsStorage` do not change; who reads one checks it.

## Between Rust and the interface

The two sides meet on the names of the commands and of the events, their arguments, and their JSON.
All are frozen in `src-tauri/frozen/`, which `cargo test` compares with the code: either side can
then move without the other noticing. A change that is wanted writes the files again (README,
"Check"). `npm test` compares the adapters of `src/secondary/tauri/` with the same list: a command
that does not exist, an argument with another name or an event that is never sent fails there, and
so does a command that no adapter calls.

## Where to put new code

- **Something the user can ask for:** a method of a primary port, its use case, and an adapter in
  `primary` that calls the port: a command in Rust, a store in the interface.
- **Something Ramure needs from outside** (a program, a file, a server): a method of a secondary
  port, and an adapter in `secondary`.
- **A decision:** in `domain`, with a test. If a component or a command holds an `if` that is about
  Git, a host or a transfer rather than about the screen, it belongs there.
- **A type that crosses from Rust** is mirrored in the `model/types.ts` of the same context: a
  session in `domain/sessions`, a host and its tunnels in `domain/hosts`.
- **A command the interface calls:** a method of the port of its context in `src/domain`, its line in
  `src/secondary/tauri/`, and its call in `scripts/adapters.test.mjs`.
- **A new file** goes to one of the three folders: the check refuses any other place.

## The check

`npm run check` runs `scripts/check-architecture.mjs`. It reads every import of `src` and
`src-tauri/src` and fails on one that this document forbids, on a file that is in none of the three
folders, and on a context that is not listed above. Tests are free: it skips what `#[cfg(test)]`
covers.

It reads imports, not intentions. It does not see:

- a path asked for its state (`path.exists()`), which reaches the disk without `std::fs`;
- the current time (`SystemTime::now()`, `Date.now()`) and the timers, which the domain takes from its
  clock;
- the rest of the browser (`window`, `document`) in a file of `src/domain`;
- a type exported again by a module that may use it.

These are for the review.

**There is no list of exceptions.** An import that has to go against this document is a rule to change
here first, and in the check with it.
