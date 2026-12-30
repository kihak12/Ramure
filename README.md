<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo/ramure-logo-dark.svg">
    <img src="docs/logo/ramure-logo.svg" alt="Ramure" height="72">
  </picture>
</p>

# Ramure

A graphical Git client and an SSH/SFTP client in one window, for Windows and Ubuntu.
Free software (MIT), local, no account.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/repository-dark.png">
    <img src="docs/screenshots/repository-light.png" alt="Ramure on a repository: the branch list, the commit graph and the detail of a commit" width="900">
  </picture>
</p>

**Status: milestones J1 to J4 are done.** The J0 prototype validated the graph and the SSH
terminal on Windows and Ubuntu. Everyday Git (J1), advanced Git (J2), SSH (J3), and SFTP, tunnels,
installers and updates (J4) are complete.

The interface is in English. Where it helps to find something on screen, this page gives its
label in quotes.

## What Ramure does today

### Repositories

- **Tabs**: one repository per tab, reopened at startup. Ctrl + T opens a tab, Ctrl + W closes
  it, Ctrl + Tab moves to the next one; a middle click closes a tab too.
- **Start page** of a new tab: open a folder, clone, initialize, and the list of recent
  repositories.
- **Clone** (`git clone --progress`): live progress, can be canceled. A clone that fails leaves
  no folder behind.
- **Resizable cards**: the branch list on the left and the detail panel on the right are resized
  by dragging the handle between them and the graph, or from the keyboard. Widths are kept from
  one launch to the next; a double-click restores the default width.
- **Cards to show**: the "View" button at the right end of the toolbar opens a menu with
  one item per card: the branch list, the graph, the terminal and the detail panel. The side
  cards are also hidden and shown with Ctrl + Shift + B (branch list) and Ctrl + Shift + E
  (detail panel), or from the command palette, to read the graph on the whole width. A hidden
  detail panel only comes back when asked for: Enter or a double-click on a commit, a click on
  the "WIP" row, or "Show working changes".

### Graph

- **Graph**: `git log`, lanes computed in Rust, drawn on a canvas. Only the visible rows exist in
  the page; 50,000 commits scroll smoothly.
- **Two styles**, chosen in the settings. "Ribbon" (the default): a dot with the author's
  initials on each commit, soft curves, the message in a capsule of the branch color, an
  animated halo on the current commit. "Classic": points and curves, more compact.
- **A "Branch / tag" column** on the left of the graph, linked to its commit by a line. A
  computer icon marks the last local commit of a branch, a cloud the last remote one; on the same
  commit they share one label. Extra labels unfold on hover.
- **Sidebar**: local branches with their ahead and behind counts, remote branches, tags, stashes,
  and a filter.
- **Commit detail**: full message, changed files, the diff of each file.
- **Diff**, unified or side by side; side by side, the changed part of a line is highlighted.
- **Command palette** (Ctrl + K, or the magnifier at the bottom left): one search across actions,
  branches, tags, tabs and recent repositories.

### Work in progress

- **Index**: the "WIP" row opens the changes panel. Stage and unstage by file or all at once,
  discard after confirmation.
- **Staging by hunk or by line**: in the diff of a changed file, click the lines to stage
  (Shift + click for a range), or stage a whole hunk.
- **Commit**: message, Ctrl + Enter, and "Amend last commit".
- **Reword a commit**: "Reword" in the detail panel, F2 in the graph, or "Reword message" in the
  menu of a commit, edits its message in place. The last commit is amended with its message only,
  what is staged stays staged; an older commit of the current branch is reworded by replaying the
  commits after it. What cannot be reworded says why before the click: a commit of another
  branch, a merge on the way, an operation in progress, uncommitted changes for an older commit.
- **Stashes**: stash with untracked files, pop, apply, drop, view the content.

The hooks of a repository run as they would from a terminal. On Linux, git starts them, as its
filters and its credential helpers, with the `PATH` of the user's login shell, read when Ramure
starts: a pre-commit hook finds the Node of nvm, fnm, volta or asdf even when Ramure was started
from the desktop.

### Branches, tags and history

Everything goes through a right-click on a commit or on a label, and through the toolbar.

- **Branches**: switch with a double-click, create from a commit, rename, delete locally and on
  the remote, track a remote branch.
- **Double-click on a remote branch**: switches to the local branch and brings it up to date. If
  it is behind, it is fast-forwarded; if the two have diverged, Ramure asks before rebasing.
- **Tags**: lightweight or annotated, push, delete locally and on the remote.
- **Merge, rebase, cherry-pick, revert, reset** (soft, mixed, hard).
- **Conflicts**: when an operation stops, a banner offers to continue, skip or abort. Clicking a
  conflicted file opens the **conflict editor**: your side on the left, the result in the
  middle, the other side on the right, aligned line by line and scrolling together. The changes
  git merged on its own are marked, on their side and in the result, and counted. Keep a side of
  a conflict with the arrow of its header, set it aside with its cross, or decide it on its band
  in the result (keep a side, both, or neither, and start over): the result takes the sides kept
  in the order of their arrows, each line marked with the side it comes from. A conflict not
  decided yet is a band, not git's markers. Ctrl + Z undoes the last choice, F8 goes to the next
  conflict, F7 to the next change git merged, Ctrl + S saves. The result stays
  editable, and the common ancestor is shown on demand. A file deleted on one
  side, or a binary file, is resolved by keeping one side.
- **Dragging a branch onto another** (in the graph or the sidebar) offers to merge or rebase it.
- **Interactive rebase**: reorder with the mouse, reword, squash, drop commits. git launches
  Ramure itself as the "sequence editor": no external tool is needed.
- **Safety nets**: before a reset, a rebase or an interactive rebase, the position of the branch
  is kept in `refs/ramure/backup/<branch>-<date>` (`git reset --hard <that ref>` goes back to
  it). Rewriting commits that were already pushed shows a warning.

### Synchronization

- **Fetch** (`git fetch --all --prune`), **Pull** (fast-forward by default; rebase or merge as a
  setting), **Push** (a branch without an upstream is published automatically), and **force push**
  (`--force-with-lease`) after confirmation.
- **Automatic fetch** every 5 minutes, adjustable from 1 to 60 or turned off.
- **GitLab**, self-hosted or not: the settings connect an instance once for all its repositories,
  with a personal access token that has the scope `read_api`, which reads and changes nothing. The
  instance is checked before it is kept, the token goes to the system keyring and to that address
  only, and a certificate that this machine cannot verify is shown with its fingerprint before
  anything is sent. What Ramure reads from it comes next.

Authentication to remotes goes through what git already uses: a credential helper (Git Credential
Manager) or the SSH agent. Ramure does not ask for a password or a passphrase itself.

### Terminal in a repository

- **"Terminal"** in the toolbar, or Ctrl + Shift + J, shows a terminal under the graph, opened in
  the folder of the repository, as wide as the graph. Ctrl + Shift + J also moves the keyboard
  into it, and back to the graph.
- Several terminals per repository, in tabs; each repository keeps its own. Hiding the terminal
  or switching tabs does not stop its shells; closing the tab of the repository does.
- Closing a tab, a repository or the window while a program runs in a terminal (a dev server, a
  long build) asks first. On Windows, where Ramure cannot tell, closing a repository or the window
  asks as soon as a shell is open.
- The height is set with the handle above the terminal and restored at the next launch.
- Unchecking the graph in the "View" menu gives the terminal the whole height. The graph
  comes back when the terminal is hidden, or when a diff is opened.
- After a command, the graph, the counters and the changes are read again on their own.

### SSH

- **Host book**: name, address, port, user, authentication (agent and default keys, key file, or
  password), group, tags, color, startup command, default folder in Files. It is stored in a
  SQLite file (`%APPDATA%\Ramure` or `~/.config/ramure`), with no secret in it.
- **FTP hosts**, for an account that has no SSH, such as most web hosting: "Protocol: FTP" in the
  form of a host, then the encryption, TLS (FTPS, explicit, on port 21) by default, TLS from the
  start (implicit, port 990), or none, which the form and the pane say plainly. A password or an
  anonymous sign-in. Ramure never falls back to clear on its own. An FTP host opens in the Files
  module: it has no terminal, and is left out of the export to `~/.ssh/config`.
- **Import of `~/.ssh/config`**: Host, HostName, User, Port, IdentityFile. A host that goes
  through a bastion (ProxyJump) is imported, but cannot be connected to yet.
- **Tabbed terminals**: a double-click on a host opens a terminal; "Reconnect" restarts a
  session that has ended, startup command included.
- **Local terminal**: Ctrl + Shift + N, or the "+" after the tabs, opens the shell of this
  machine (PowerShell on Windows, your `SHELL` on Ubuntu) in your home folder.
- **Automatic reconnection** of a lost connection, five tries, and **search** in a terminal
  (Ctrl + Shift + F).
- **Terminal colors** that follow the theme: the sixteen colors a program asks for (`ls`,
  `git`, a colored prompt) are those of the color theme, in light and in dark. Any text that
  would read poorly on its background is adjusted until it reads.
- **Fingerprints**: on the first connection, the server's fingerprint is shown; accepting it
  writes it to `known_hosts`. A fingerprint that has changed blocks the connection.
- **Keys**: the list of keys in `~/.ssh`, generation of an ed25519 key with an optional
  passphrase, copy of the public key. Keys stay in `~/.ssh`.
- **Importing a key**: "Import key…" in "Manage keys…" copies an existing private key into
  `~/.ssh`, with its public key: OpenSSH and PEM keys, and PuTTY keys (`.ppk`) without a
  passphrase, which are converted to the OpenSSH format. Nothing is ever overwritten.
- **A list of hosts to hand to someone**: "Export hosts", then "To a Ramure file…", writes the
  hosts you check into a JSON file, never a password nor a passphrase; "Import hosts", then
  "From a Ramure file…", shows what such a file would add, rename or leave out before adding
  anything. A host of the book is never changed by an import.
- **Moving over from FileZilla**: "Import hosts", then "From FileZilla…", reads a FileZilla
  export or its `sitemanager.xml`: the SFTP and FTP sites become hosts, with their encryption, a
  site of another kind (S3, WebDAV) is left out and listed, a PuTTY key without a passphrase is converted into `~/.ssh`, and the passwords FileZilla
  kept in clear go to the system keyring only if you check it.
- **Moving over from PuTTY**: "Import hosts", then "From PuTTY…", reads a `.reg` export of the
  sessions of PuTTY on Windows, or the folder `~/.putty/sessions` on Linux: the SSH sessions
  become hosts, the others are listed, and their keys go as those of FileZilla.
- **Export to `~/.ssh/config`**: "Export hosts", then "To ~/.ssh/config…", shows, host by host, what will be
  added or changed, then writes HostName, User, Port and IdentityFile, so that `ssh <name>`
  works in any terminal. The rest of the file is left as it is, the old file is kept in
  `~/.ssh/config.ramure.bak`, and the notification offers to undo.
- **Session log**: "Record log", in the header of a session, writes what the terminal shows to a
  text file, and goes on after a reconnection; a host can record every session. Only what is
  shown is written, never what is typed on its own, so a password typed without echo is not in
  it. The files go to `Documents/Ramure/Logs`, or to the folder chosen in the settings.
- **Tunnels**: local forwards (-L), remote forwards (-R) and SOCKS proxies (-D). The tunnels of
  a host are defined in its form and start with each of its sessions; "Tunnels", in the header of
  a session, shows them, each with its address, its state and its open connections, and adds one
  for the time of the session, or edits it. On this machine a tunnel listens on `localhost` only,
  unless its form says otherwise. A tunnel that cannot start says why and offers "Retry" and
  "Edit" in view. While a lost connection is retried,
  the ports stay taken and refuse connections at once; the tunnels start again when the session
  comes back.
- **Testing a host**: "Test connection", in its form, connects with the values typed so far,
  authenticates and disconnects, without saving anything or opening a terminal. The result shows
  in the form; an unknown server, a passphrase or a password is asked for as when connecting.
- **A host's key**: in its form, the key file is typed or picked with "Browse…", which opens
  the system file dialog in `~/.ssh`.
- **Passwords and passphrases** are asked for when you connect. Check "Remember in the
  system keyring" and Ramure keeps the secret in the keyring of the system, the Credential
  Manager on Windows or the Secret Service (GNOME Keyring, KWallet) on Ubuntu, and nowhere else.
  The next connection does not ask. A kept secret that the server refuses is forgotten and asked
  for again. The form of a host and "Manage keys…" show what is kept, and forget it; deleting
  a host forgets its password. Without a keyring, nothing is offered, and Ramure says so.

### Files

- **A module of its own**, the folder in the rail (Ctrl + Shift + L): panes side by side, up to
  four, each showing a folder of this machine or of a host of the book, reached over SFTP, or over
  FTP and FTPS for a host that has no SSH. A host's pane uses the same connection, fingerprint
  check and kept secrets as a terminal. "Browse files", in the menu of a host or its folder button
  in the book, opens it there; "Add host…", in an empty pane or the menu of the locations, adds one.
- **FTPS certificates**: a certificate this machine verifies connects without a question. One it
  cannot verify, self-signed, issued for another name, expired, shows why, its issuer and its
  SHA-256 fingerprint before anything is sent; "Trust and remember" keeps it with the host book.
  A remembered certificate replaced by another that cannot be verified is said before anything
  else. A connection the server closed after a few idle minutes is opened again on the next action,
  without a word.
- **Browsing**: the path as segments to click, or typed (`~` is the home folder); "Up", "Refresh",
  hidden files on demand, columns sorted by name, date or size. A host opens on its default
  folder, set in its form or brought from FileZilla. The panes and their folders come back at the
  next launch; a host is connected when you ask.
- **Open terminal here**, in the menu of a folder: a terminal in that folder; in the menu of a
  file, of the empty part of a pane or in the palette: in the folder the pane shows. A local one
  for this machine, a session that starts with `cd` to it for a host.
- **Drag and drop**: drag files and folders from one pane to another to copy them, between this
  machine and a host or between two hosts; onto a folder row to put them inside it. On the same
  place, a drop moves them, unless Ctrl is held. "Copy to …" and "Move to …", in the menu of a
  row, do the same from the keyboard. Before replacing what is already there, Ramure asks.
- **Upload from the system**: drop files and folders from Explorer, the Files of Ubuntu or any
  other program onto the pane of a host to copy them there.
- **Transfers** run in the background, in a card under the panes: progress in bytes and files,
  "Cancel transfer", "Retry". A file is written under a temporary name and takes its own once
  whole: a canceled transfer leaves no half file. What could not be copied is listed with why.
- **Opening a file** in another program, from the menu of a file: "Open" uses the program set
  for its extension in the settings, else the text editor for a text file, else the program of
  the system; "Open with…" asks. A file of a server opens from a copy of this machine that
  Ramure watches: after each save, it asks before sending the changes back.
- **Tidying**: "New folder…", "Rename…" (F2), "Delete…" (always confirmed), "Copy path".

### Compare texts

- **A module of its own**, two sheets in the rail (Ctrl + Shift + X): paste or type two texts,
  side by side, and see what differs at once, the lines removed in red, the lines added in green,
  the words that changed marked inside them, the rows of the two texts kept level. Both texts can
  be edited: the comparison follows the typing.
- **From difference to difference** with F8 and Shift + F8, the counter of the toolbar, or the
  strip at the right, which shows every difference of the whole texts.
- **Format** a JSON, SQL or XML text, one side or both (Alt + Shift + F): only the spaces and the
  line breaks change. A JSON text keeps its values and the order of its keys as written; a SQL
  query puts each clause on its line, its items two spaces in, and keeps its words, its strings
  and its comments as written; an XML text puts each element on its line, its children two spaces
  in, and keeps its texts, its attribute values and its comments as written. Two texts laid out
  alike then show only what differs. A text that
  cannot be read says where.
- **Copy a difference** to the other side with the buttons between the texts, or Alt + → and
  Alt + ← for the current one; "Copy all differences" in the palette copies them all at once.
  Ctrl + Z undoes a copy, and a line alike under the ignore options is never touched.
- **Paste**, **Copy**, **Clear** each text, and **Swap sides**. The texts stay in memory while
  Ramure runs, and are never written to disk.
- **Large texts**, up to 20 MB in all, are compared apart from the interface: the window never
  waits, and a long log with thousands of changes keeps its differences apart.
- **Several comparisons**, up to eight, as tabs (Ctrl + T, Ctrl + W, Ctrl + Tab): each keeps its
  texts and their history, the scroll, the current difference and its options. A tab shows the
  number of differences, can be renamed (F2 or a double-click), and a comparison closed by
  mistake comes back with "Undo", or "Reopen closed comparison" in the palette.

### Settings, shortcuts and command log

- **Settings page**: the button at the foot of the rail, or Ctrl + , . It opens on "General",
  whatever the module you are in. Every setting is kept at once; there is nothing to save.
- **The window** opens again at the size, the place and the maximized state it was left in.
- **Module at startup**: in "General", the module Ramure shows the next time it opens. By
  default, the last one used; or always "Repositories", "SSH terminal", "Files" or "Compare
  texts".
- **Light or dark**: "System" follows the system, "Light" and "Dark" hold one.
- **Color themes**: Slate (the default), Ink, Undergrowth and Ember, each in light and dark.
  A theme changes the colors only. `npm run check` verifies that every theme meets the contrasts
  and the color distances of the design guidelines.
- **App icon**: in "General", an image of your own (PNG, JPEG, SVG, WebP…) in place of the
  Ramure icon, fitted in a square without being distorted. Every window and the taskbar show it,
  and on Ubuntu the dock and the app grid too, through copies in `~/.local/share/icons`. On
  Windows, the Start menu keeps the Ramure icon. "Use Ramure’s" brings it back and removes the
  copies.
- **File icons**: each file shows the icon of its type (PDF, JS, PNG, ZIP and other archives…, or
  code, document, image, video, audio, spreadsheet), in a color of the theme that names its
  family, in the Files module, the changed files of a repository and the names of a dialog. "File
  icons", in "General", chooses "Outline" or "Solid".
- **Configurable keyboard shortcuts**: in the settings, under "Keyboard shortcuts", with a
  filter. In a terminal, only shortcuts with Shift, Alt or a function key are active.
- **Command log**: every git command that was run, with its duration, from the status bar.
- **Updates**: "General" shows the version that runs and checks for a newer one. The download
  is verified against the signature of the release before anything is installed. Before the
  restart, Ramure lists what it would close: SSH sessions and their tunnels, terminals where
  programs run, transfers under way, a commit message being typed.

### Not there yet

- Tunnels are not read from `~/.ssh/config` (LocalForward, RemoteForward, DynamicForward), nor
  written to it, yet (#163).
- The interface exists in English only: no other language is planned.

## Install

Each version is published on the [releases page](https://github.com/kihak12/Ramure/releases).
Ramure needs Git 2.23 or later.

- **Windows 10 and 11**: download `Ramure_…_x64-setup.exe` and run it. It installs for the
  current user, without administrator rights. The installer is not signed yet: on the first run,
  Windows shows "Windows protected your PC". Choose "More info", then "Run anyway".
- **Ubuntu 22.04 and 24.04**: download `Ramure_…_amd64.deb`, then
  `sudo apt install ./Ramure_…_amd64.deb`. Or download the `.AppImage`, make it executable
  (`chmod +x`), and run it.

An installed copy says when a newer version exists, with a dot on the "Settings" button, and
installs it from "Settings", "General", "Updates": "Download update", then "Restart and
install…". It asks GitHub at startup, then once a day, and never downloads or installs anything
on its own; "Automatic update check" turns the check off. A copy built from the sources does not
update itself.

## Build from the sources

### Requirements

- Git 2.23 or later
- Node.js 20 or later
- Stable Rust (https://rustup.rs)

Windows: the "Build Tools for Visual Studio" (C++ workload) and WebView2, already present on an
up-to-date Windows 10 or 11.

Ubuntu 22.04 and 24.04:

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

### Run

```bash
npm install
```

```bash
npm run tauri dev
```

Optimized build, without an installer (binary in `src-tauri/target/release/`):

```bash
npm run tauri build -- --no-bundle
```

With the installers of the system it runs on (in `src-tauri/target/release/bundle/`):

```bash
npm run tauri build
```

## Check

```bash
npm run check
```

This command checks the types, then rejects any color, text size, weight, radius or duration
hard-coded in a component: those values come from the tokens in `src/app.css`. It then computes the
contrasts and the color distances of every color theme, in light and in dark, against those of the
design guidelines. It rejects two files of `src/` whose names differ only by case, such as
`Toasts.svelte` and `toasts.svelte.ts`: on Windows an import of one loads the other, and the window
stays blank. It rejects an import that the [architecture](docs/architecture.md) forbids, such as a
component that calls Tauri directly. Last, it checks that the version of the application is the same
in every file that states it.

```bash
cd src-tauri && cargo test
npm test
```

`npm test` runs the tests of the interface's own logic, such as the order of the lines kept from a
conflict, or what an undo takes back, on a git and on servers that are in memory; Node reads the
TypeScript files as they are. It also compares what the interface asks of the core with the commands
and the events listed in `src-tauri/frozen/interface.txt`.

Every pull request runs these three commands on Windows and Ubuntu, in the workflow
`.github/workflows/checks.yml`.

`cargo test` runs the tests of both crates. Those of the domain alone, which need neither Tauri nor a
disk, take a few seconds: `cargo test -p ramure-domain`.

`cargo test` also compares what the interface relies on with the files of `src-tauri/frozen/`: the
commands it calls and the events it receives, the JSON of every type that goes to it or comes from
it, and the git commands that each operation writes in the command log. When such a change is
wanted, write the files again, and review their diff:

```bash
cd src-tauri && RAMURE_FREEZE=1 cargo test frozen
```

The tests of SFTP and FTP need a server; without one they pass without testing anything. On Linux,
a script runs both servers, as the current user and on 127.0.0.1 only, and names them to the tests:

```bash
servers=$(scripts/test-servers.sh start) && (cd src-tauri && env $servers cargo test)
scripts/test-servers.sh stop
```

It needs the packages `openssh-server`, `proftpd-core` and `proftpd-mod-crypto`.

To run the SFTP test against a real server, name it and the key that opens it:

```bash
cd src-tauri && RAMURE_SFTP_TEST="user@host:22:/path/to/key" cargo test files_go_both_ways
```

The FTP test, against a real server, with its encryption, `explicit`, `implicit` or `none`; a
self-signed certificate is accepted for the test:

```bash
cd src-tauri && RAMURE_FTP_TEST="user:password@host:21:explicit" cargo test files_go_to_an_ftp_server
```

The test of GitLab, against a real instance, with a token that has the scope `read_api`:

```bash
cd src-tauri && RAMURE_GITLAB_TEST="token@https://gitlab.example.com" cargo test a_real_instance_is_connected
```

To measure how long a real repository takes to load, without opening the interface:

```bash
cd src-tauri && RAMURE_TEST_REPO=/path/to/repository cargo test real_repo -- --nocapture
```

## Layout

| Folder | Content |
| --- | --- |
| `src/` | The interface, in Svelte 5: the screens in `primary/`, a folder each, on the shared components of `primary/ui/`; the rules it applies in `domain/`, in plain TypeScript that `npm test` reads; what reaches the core, the system, the settings kept and the comparison of texts in `secondary/`; the design tokens are in `app.css` |
| `docs/` | The [architecture](docs/architecture.md): where the code goes and what it may use; the [design guidelines](docs/design-guidelines.md), [how to release](docs/releasing.md), the logo in `logo/`, and screenshots of the application in `screenshots/` |
| `scripts/` | Checks run by `npm run check`, the script that sets the version, the tool that derives the application icons from the logo, the one that runs the servers of the tests, and the one that takes screenshots of the application on Linux |
| `.github/workflows/` | The checks of every pull request, and the release workflow, which builds the installers on Windows and Ubuntu |
| `src-tauri/frozen/` | What the interface relies on, compared by the tests: the commands and the events, the JSON of the types, the command log |
| `src-tauri/src/domain/` | The rules, in a crate of their own, `ramure-domain`: the host book and its imports, signing in to a server, the terminals, their logs and the tunnels, the file explorer, its connections and its transfers, reading a repository, changing it, rewriting its history, undoing the last actions and resolving its conflicts, cloning, lane computation, partial patches, the icon of the application, its updates and the programs that open a file, and the instances of GitLab it reads |
| `src-tauri/src/primary/`, `src-tauri/src/secondary/` | What drives the core, such as the commands of the host book, of the sessions, of the file explorer, of the repositories, of the instances of GitLab and of the desktop, or the files dropped on the window, and what it drives, such as SQLite, the system keyring, the files of OpenSSH, the SSH connections and their tunnels, the shell of this machine, the files of the logs, the folders of this machine and of the hosts over SFTP or FTP, git: running it, and the parsers of its output, the other programs of this machine, its clipboard, GitLab, and the releases on GitHub; `compose.rs` connects them to the domain |
| `.claude/` | For Claude Code: the `design-reviewer` subagent, which reviews interface changes against the design guidelines, the `ux-designer` subagent, which proposes improvements to a screen, and the trials that measure them |

The interface touches neither the disk nor the network: it calls the commands of the Rust core.

The DM Sans and DM Mono fonts are embedded in the application. They are published under the SIL
Open Font License 1.1.

## Known limits

- Hosts that go through a bastion (`ProxyJump`) are not supported.
- Under Wayland, the system places the window itself: only its size and its maximized state come
  back at the next launch.
- The graph column is limited to about twenty lanes.
