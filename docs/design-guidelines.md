# Ramure design guidelines

The reference for Ramure's design: colors, type, spacing, shapes, motion, every component, the
tone of the interface text and the logo.

- **Scope:** the whole interface: the Git, SSH, Files and Compare modules.
- **Ground rule:** when the code and the guidelines disagree, the guidelines are right. A rule
  changes in the guidelines first, through a pull request, and in the code second
  ([section 14](#14-changing-the-guidelines)).
- **In the code:** the tokens are in `src/app.css`, and `npm run check` rejects a component that
  writes a value of its own.

The interface is in English, and so are the labels quoted in this document.

| Dark | Light |
|---|---|
| ![Ramure on a repository, dark theme](screenshots/repository-dark.png) | ![Ramure on a repository, light theme](screenshots/repository-light.png) |

The two screenshots show the application as it is, on a demonstration repository.

## Contents

1. [Principles](#1-principles)
2. [Colors](#2-colors)
3. [Typography](#3-typography)
4. [Spacing and dimensions](#4-spacing-and-dimensions)
5. [Shapes](#5-shapes)
6. [Surfaces and shadows](#6-surfaces-and-shadows)
7. [Icons](#7-icons)
8. [Motion](#8-motion)
9. [Components](#9-components)
   - [9.1 Buttons](#91-buttons)
   - [9.2 Toolbar](#92-toolbar)
   - [9.3 Fields](#93-fields)
   - [9.4 Branch and tag labels](#94-branch-and-tag-labels)
   - [9.5 Counters](#95-counters)
   - [9.6 Rows and lists](#96-rows-and-lists)
   - [9.7 Tabs](#97-tabs)
   - [9.8 Cards](#98-cards)
   - [9.9 Context menus](#99-context-menus)
   - [9.10 Dialogs](#910-dialogs)
   - [9.11 Notifications](#911-notifications)
   - [9.12 Command palette](#912-command-palette)
   - [9.13 Status bar](#913-status-bar)
   - [9.14 Diff](#914-diff)
   - [9.15 Terminal](#915-terminal)
   - [9.16 Resize handle](#916-resize-handle)
   - [9.17 Showing and hiding cards](#917-showing-and-hiding-cards)
   - [9.18 Settings page](#918-settings-page)
   - [9.19 Choice](#919-choice)
   - [9.20 Terminal of a repository](#920-terminal-of-a-repository)
   - [9.21 Host form](#921-host-form)
   - [9.22 Uncommitted changes](#922-uncommitted-changes)
   - [9.23 Updates](#923-updates)
   - [9.24 Files](#924-files)
   - [9.25 Rewording a commit](#925-rewording-a-commit)
   - [9.26 Conflict editor](#926-conflict-editor)
   - [9.27 Commit detail](#927-commit-detail)
   - [9.28 Undo and redo](#928-undo-and-redo)
   - [9.29 Text comparator](#929-text-comparator)
   - [9.30 Cleaning up branches](#930-cleaning-up-branches)
10. [Commit graph](#10-commit-graph)
11. [Accessibility](#11-accessibility)
12. [Tone of the interface text](#12-tone-of-the-interface-text)
13. [Logo](#13-logo)
14. [Changing the guidelines](#14-changing-the-guidelines)
15. [History](#15-history)

## 1. Principles

What the interface favors:

1. **Content first.** The graph, the diff and the terminal fill the screen. Everything else
   steps back: no decoration on working screens.
2. **Color means something.** A bright color stands for a branch, a state or the main action,
   or for a marker that the user chose: the color of an SSH host. The accent also marks what
   opens in place: a folder of the Files module (2.3). The icon of an IDE is its own, in its own
   colors: it names the program (7). So is the image that the user chose as the icon of the
   application, in its preview and on the start page (13.7). A branch color also names the
   family of a file, in its icon (7). Nothing else.
3. **Surfaces rather than lines.** Areas are separated by their background and by space. Lines
   are only used inside a card or a dialog.
4. **One shape, one role.** A slightly rounded rectangle can be clicked. A pill or a circle
   informs. Two exceptions: a color swatch, a round dot of color that is chosen (9.21); and the
   switch of a setting, a pill whose round thumb slides from off to on (9.3), the shape everyone
   knows for it.
5. **Dense and readable.** A lot of information on screen, but no text under 10.5 px and no
   target under 24 px.
6. **Calm.** A movement is brief and explains a change. Nothing moves without an action from the
   user.

What it forbids:

- a color hard-coded in a component;
- a border or a shadow around a card;
- a colored bar on the edge of a card or of a row, to mark a selection or a state; the color
  that the user gives an SSH host is the one exception (9.21): it names the host, never a state;
- a pill for an element that can be clicked, the switch of a setting apart (9.3);
- an element that changes size when it is clicked, other than a button;
- a decorative gradient: the hatch of a side of a diff with no line (9.14) is a pattern that
  says something, not a decoration;
- text in all capitals;
- a looping animation, apart from the two cases of [section 8](#8-motion).

## 2. Colors

Every color goes through a token, defined in `src/app.css`. The values below are those of the
default theme, **Slate**.

This holds for every token in these guidelines: colors, text sizes and weights, radii and
durations. `src/app.css` is the only file that writes those values, and `npm run check` rejects a
component that hard-codes one.

### 2.1 Tokens

| Token | Role | Light | Dark |
|---|---|---|---|
| `--side` | Window background: rail, tabs, toolbar, status bar, space between the cards. | `#e2e6ed` | `#0a0b0f` |
| `--panel` | Background of the cards and of the active tab. | `#ffffff` | `#181b21` |
| `--bg` | Recessed background, inside a card: input fields, the header of a hunk (9.14). | `#f2f4f7` | `#101216` |
| `--raised` | Background of buttons and of what floats: menus, dialogs, notifications. | `#ffffff` | `#20242c` |
| `--line` | Border of buttons, fields and floating elements; separator inside a dialog, and between the zones of the detail panel of a commit (6, 9.27). | `#ccd1da` | `#343a46` |
| `--line-soft` | Discreet separator inside a card. | `#dfe3ea` | `#262b34` |
| `--ink` | Body text. | `#141820` | `#eceff4` |
| `--muted` | Secondary text: captions, metadata, labels. | `#4d5463` | `#a4abb8` |
| `--faint` | Hint in an empty field, disabled element, decorative marker. | `#7b8290` | `#707886` |
| `--hover` | Background of a hovered element, on a card or on what floats; the ghost lines of the files of a commit being listed (9.27). | `#e0ebfd` | `#1f2d42` |
| `--hover-side` | Background of a hovered element on the window background: rail, toolbar, tabs, status bar. | `#ccdaf0` | `#13213a` |
| `--sel` | Background of a selected element. | `#b9d7ff` | `#14396a` |
| `--sel-graph` | Background of the selected row of the graph, whose rows carry the colors of the branches (9.6): neutral in light, where `--sel` would be taken for the band of the lane of its hue. | `--ink` at 20% over `--panel` | `--sel` |
| `--accent` | Main action, focus, active element, link. | `#126bed` | `#64a5ff` |
| `--accent-soft` | Accent-tinted background: hovered menu item, active module in the rail, pressed "Terminal" action of the toolbar, row of a shortcut being recorded, the strip of uncommitted changes (9.22), the box of an update (9.23), a folder row that receives a drop and the foot that says where it goes (9.24). | `#d8e7fe` | `#12325e` |
| `--on-accent` | Text placed on the accent or on a branch color, and the picture of a "Solid" icon of a file, on a branch color or on `--muted` (7). | `#ffffff` | `#08131f` |
| `--ok` / `--ok-soft` | Success, added line. | `#037c40` / `#cdf0d9` | `#42c887` / `#043d22` |
| `--warn` / `--warn-soft` | Warning, pending operation. | `#905601` / `#fde5b5` | `#f9a52c` / `#442e06` |
| `--bad` / `--bad-soft` | Error, destructive action, removed line. | `#bc0400` / `#ffd6cf` | `#fe6c62` / `#4e1513` |
| `--term-bg` / `--term-ink` | Background and text of the terminal. | `#fbfbfc` / `#1c1f27` | `#0b0c10` / `#d5dae3` |
| `--scrim` | Veil behind a dialog. | `rgb(18 22 30 / 0.32)` | `rgb(0 0 0 / 0.55)` |

### 2.2 Branch colors

Eight colors, for the graph first. A branch takes the color of its column: column 0 for
`--l0`, column 1 for `--l1`, and so on, starting again at `--l0` after `--l7`.

| Token | Light | Dark |
|---|---|---|
| `--l0` | `#126bed` | `#64a5ff` |
| `--l1` | `#c43e01` | `#fe7b35` |
| `--l2` | `#018051` | `#35ca84` |
| `--l3` | `#8939d6` | `#bd84f7` |
| `--l4` | `#8a6501` | `#eebc06` |
| `--l5` | `#ce216e` | `#f96ea2` |
| `--l6` | `#03808b` | `#07c6d0` |
| `--l7` | `#5d6c02` | `#afc340` |

- `--l0` is the accent color: the first column and the accent echo each other.
- Outside the graph, these colors are only used for a marker chosen by the user, such as the
  color of an SSH host, for the preview of the graph in the settings (9.19), for the two sides
  of the conflict editor, `--l0` and `--l1` (9.26), and for the icon of a file, whose color names
  its family (7): `--l1` to `--l6`, not `--l0`, the accent's, which marks a folder there (2.3),
  nor `--l7`, too near `--l1` or `--l4` in two themes at 16 px.

### 2.3 Rules of use

- No color is hard-coded in a component. An intermediate shade is made with `color-mix()`
  between two tokens.
- **The accent** stands for one thing at a time: the main button of a surface (9.1,
  "Hierarchy"), the focus, the active element, the changes not yet committed, which the
  "WIP" row and the strip of the detail panel show (9.22), a newer version that waits, which
  a dot and the box of the settings show (9.23), and in the Files module the icon of a folder,
  which opens in place, the outline of a folder that receives a drop and the border of the
  rectangle that selects (9.24). Never two main buttons in one surface.
- **State colors** (`--ok`, `--warn`, `--bad`) only say the state. They do not decorate.
- **`--faint`** never carries information that is needed: its contrast is too low for text that
  has to be read.
- A state-tinted background uses the `-soft` token, or a strength of tint of section 2.7: never a
  percentage written in a component.
- **Hover and selection are tints of the accent**, of growing strength: `--hover` on a card,
  `--hover-side` on the window background, darker in light and lighter in dark than the surface,
  and `--sel`, more saturated, so that the selection stays apart from the hover. Every theme
  makes them so, in the hue of its accent; their lightness is kept where `--ink` and `--muted`
  stay readable, the hover far enough from its background to be seen, and the selection far
  enough from its background and from the hover (2.4). Two exceptions, both neutral: the
  selection of a pane of the Files module that is not the active one, `--muted` over the card,
  since a lighter `--sel` would be the hover (2.7, 9.24); and in light, the selection of the
  graph, `--sel-graph`, whose rows carry the colors of the branches (9.6).

### 2.4 Minimum contrasts and color distances

Every theme must meet them, in light and in dark.

| Pair | Minimum |
|---|---|
| `--ink` on `--panel`, `--bg`, `--sel`, `--sel-graph`, `--hover`, `--hover-side` | 7:1 |
| `--ink` in a message capsule or a branch label, at rest and on hover, the capsules of the lane under the pointer included | 7:1 |
| `--ink` on a line of a diff, added or removed, at rest, hovered to be picked and picked (9.14) | 7:1 |
| `--ink` on the tints of the conflict editor (9.26): a line of a side, at rest and kept, the bar of a side, a chip in a bar, in the gutter and in a "Keep" button, a "Keep" button at rest and hovered, a line of the current conflict in the common ancestor; and on the line of the caret and on text selected, over `--bg` and over a line of a side | 7:1 |
| `--muted` on a line of a side set aside (9.26) | 4.5:1 |
| The letter of a file state on its tint, on a row at rest, hovered or selected (9.6) | 4.5:1 |
| The icon of a notification on its tint (9.11), and the initials of an author in "Classic" on theirs (10.3) | 3:1 |
| The line of a lane on its own sleeve, under the pointer, on a row at rest, hovered or selected (10.2): of the same color, the line stays apart from it; the sleeve carries no information | 2:1 |
| `--muted` on `--bg` (the header of a hunk, 9.14) | 4.5:1 |
| `--muted` on `--accent-soft` (a folder that receives a drop, 9.24) | 4.5:1 |
| `--ink`, then `--muted` and the `--accent` of a folder icon, on the selection of a pane that is not the active one (9.24) | 7:1, 4.5:1, 3:1 |
| `--ink` on the header of the pane of a host, tinted with its color (9.24) | 7:1 |
| The dot of a host, and the `--muted` icons (chevron, "Add pane", "Close pane"), on the header of its pane, tinted with its color (9.24) | 3:1 |
| `--warn` on `--warn-soft` (the icon of an incomplete transfer, 9.24) | 3:1 |
| `--muted` on `--bad-soft` (the way of a failed transfer, 9.24) | 4.5:1 |
| `--ink` on `--accent-soft`, `--ok-soft`, `--warn-soft`, `--bad-soft` | 7:1 |
| `--muted` on `--panel`, `--side`, `--sel`, `--raised`, `--hover`, `--hover-side`, `--warn-soft` | 4.5:1 |
| `--on-accent` on `--accent`, `--bad` and each branch color, at rest and on hover; also the picture of a "Solid" icon of a file on a branch color (7) | 4.5:1 |
| `--ok`, `--warn`, `--bad` on `--panel`, `--bg` and `--raised` (the result of a test in a dialog, "stalled" in a transfer) | 4.5:1 |
| `--bad` on `--side` (a fetch that failed, in the status bar, 9.13) | 4.5:1 |
| `--ok` on `--side` and `--hover-side` (the check of a comparison whose texts are identical, on its tab at rest and hovered, 9.29) | 3:1 |
| `--bad` on `--bad-soft` and `--warn-soft` (ghost danger button, destructive menu item, the banner of an operation) | 4.5:1 |
| `--accent` and each branch color on `--panel` | 3:1 |
| The color of the icon of a file, `--l1` to `--l6` and `--muted`, on `--panel`, `--hover`, `--sel`, `--raised` and the selection of a pane that is not the active one (7) | 3:1 |
| The picture of a "Solid" icon of a file, `--on-accent`, on `--muted`: an archive, a program, a disk image (7) | 3:1 |
| `--accent` on `--accent-soft` (the icon of an active module or of a pressed action) | 3:1 |
| `--accent` on `--raised` (the icon of a folder in a dialog, 9.10) | 3:1 |
| `--accent` on `--side`, `--hover-side`, `--sel` and `--hover` (the dot that says an update waits, 9.23) | 3:1 |
| `--ok`, `--warn`, `--bad` on `--sel-graph` (the icons of the counts of the changes in progress, their row selected, 9.6) | 3:1 |
| `--term-ink` on `--term-bg`, and on a search result of the terminal | 7:1 |
| `--ink` on the tints of the two sides of the conflict editor, 10%, 24% and 30% of `--l0` and `--l1`, and on their "Keep" buttons, at rest and on hover (9.26) | 7:1 |
| `--muted`, the text of a side set aside, on its tint at rest in the conflict editor (9.26) | 4.5:1 |
| `--ink` on the lines of the current conflict in the common ancestor, 30% of `--muted` (9.26) | 7:1 |
| The marks of the overview strip of the conflict editor, on `--panel` (9.26): `--warn`, `--ok`, and `--l0` and `--l1` as the other branch colors | 3:1 |
| `--ink` on the tints of the text comparator, over `--bg` (9.29): a line removed or added, a word that changed in it, the line of the caret over such a line, a line of the difference under the mouse and the line of the caret over it; its selection, at `--tint-line-pick` of `--accent`, alone, under the tint of such a line, and under the line of the caret too | 7:1 |
| `--ink` on text selected under the tint of a word that changed in a line of the text comparator (9.29): a selection lasts a moment, over a word already marked twice; and on such a word in the difference under the mouse, which lasts a moment too | 6:1 |
| Each terminal color (2.6) on `--term-bg`, except black in dark and white in light | 4.5:1 |

A hover has to be seen, and the selection has to stand apart from its background and from the
hover. The second table gives the minimum distance between each hover and its background,
between the selection and its background (a card, or what floats, such as the command palette),
between the selection and the hover, between the states of a line of a diff, and between the
hatch of a side of a diff with no line and the card. The distance is the ΔE CIE76, in CIELAB, from sRGB with
a D65 white: below 2 it cannot be seen, around 10 it is plain.

Each minimum is the lowest value of the four themes, rounded down to a whole number: a later
change cannot make a hover or the selection more discreet than the four themes make them. A dark
screen shows the same distance less: in dark, a hover at 7 to 10 from the card was judged
discreet, and was strengthened to 10 at least. In dark, what floats is lighter than a card, so
closer to the hover: there, a hover at 7 was seen, discreet but visible.

| Pair | Light | Dark |
|---|---|---|
| `--hover` from `--panel` (a hovered row in a card) | 6 | 10 |
| `--hover` from `--raised` (a hovered element in what floats) | 8 | 6 |
| `--hover-side` from `--side` (a hovered element on the window background) | 5 | 9 |
| `--accent-soft` from `--raised` (a hovered menu item, 9.9) | 10 | 18 |
| `--sel` from `--panel` (a selected row in a card) | 18 | 24 |
| `--sel` from `--raised` (a selected row in what floats, such as the command palette) | 18 | 21 |
| `--sel` from `--hover` (the selection next to a hovered row) | 9 | 15 |
| `--sel` from `--side` (the counter of a comparison, on its tab at rest, 9.29) | 13 | 30 |
| `--sel` from `--hover-side` (the same, its tab hovered) | 5 | 18 |
| `--sel-graph` from `--panel` (the selected row of the graph) | 15 | 24 |
| `--sel-graph` from `--hover` | 11 | 15 |
| `--sel-graph` from the band of each branch, at `--tint-veil` over `--panel` (10.2): the selection is not taken for a commit of that branch | 9 | 10 |
| The selection of a pane that is not the active one (9.24) from `--panel` | 8 | 12 |
| The same from `--hover` | 5 | 8 |
| The same from `--sel`, the selection of the active pane | 10 | 10 |
| A line of a diff, added or removed, from `--panel` (9.14) | 14 | 18 |
| A line of a diff from the same line hovered to be picked | 7 | 6 |
| A line of the text comparator from the same line in the difference under the mouse (9.29) | 7 | 6 |
| A hovered line of a diff from the same line picked | 5 | 5 |
| The hatch of a side of a diff with no line, from `--panel` (9.14): seen, and far quieter than a line | 4 | 5 |
| The hatch of a blank of the text comparator, from `--bg` (9.29) | 4 | 5 |
| Text selected in the text comparator, from `--bg` (9.29) | 13 | 12 |
| Text selected under a removed or added line of the text comparator, from that line (9.29) | 10 | 9 |
| Text selected under a word that changed in such a line, from that word (9.29) | 8 | 7 |
| Text selected on the line of the caret of the text comparator, from the rest of that line (9.29) | 12 | 11 |
| Two colors of the icons of the files, `--l1` to `--l6` and `--muted`, from each other (7): two families are told apart at 16 px | 26 | 34 |

`npm run check` checks the contrasts and the distances of every theme, in light and in dark
(`scripts/check-contrasts.mjs`).

### 2.5 Color themes

- Light or dark is a setting: "System" (the default) follows the system, "Light" and "Dark"
  hold one whatever the system says. The choice applies at once, to the whole window.
- The tokens follow the `data-theme` and `data-palette` attributes: on the root for the whole
  window; on an element for a preview of a theme (9.19), and for the area of a terminal "Always
  dark" (9.15), whose panels take the attributes of the window back.
- A color theme redefines the tokens of sections 2.1, 2.2 and 2.6, in light and in dark, and
  nothing else: no shape, no font, no size, no shadow. It does not change the colors of the logo
  either (section 13).
- Four themes: Slate (the default), Ink, Undergrowth and Ember. They are chosen under
  "Colors" in the settings, and the choice applies at once. Their values are in `src/app.css`,
  selected by the `data-palette` attribute: on the root for the whole window, on an element for
  a preview.
- A theme enters the application only if it meets the contrasts and the color distances of
  section 2.4, in light and in dark. `npm run check` computes them for every theme, branch
  labels and capsules included.
- In the settings, "Theme" is the choice of light or dark, and "Colors" the choice of the
  color theme. The interface keeps these two words.
- Worth knowing: in Undergrowth the accent is also the color of success, and in Ember it is
  close to the warning color. It is an exception to section 2.3, accepted for these two optional
  themes and said in the help text of their tile. Slate, the default, has neither flaw.

### 2.6 Terminal colors

Sixteen colors draw what a program asks for in a terminal: the eight ANSI colors (codes 30 to
37) and their bright versions (90 to 97), in text and in background. They are tokens like the
others, so they follow light and dark and the color theme, and the setting "Terminal colors"
(9.15). The values below are those of
Slate.

| Token | Color | Code | Light | Dark |
|---|---|---|---|---|
| `--ansi-0` | Black | 30 | `#1c1f27` | `#272a31` |
| `--ansi-1` | Red | 31 | `#ac190f` | `#e66c62` |
| `--ansi-2` | Green | 32 | `#046434` | `#38a46f` |
| `--ansi-3` | Yellow | 33 | `#7e4b02` | `#c7831f` |
| `--ansi-4` | Blue | 34 | `#0651ba` | `#5893e4` |
| `--ansi-5` | Magenta | 35 | `#7434b4` | `#ab7ddc` |
| `--ansi-6` | Cyan | 36 | `#076068` | `#09a1a8` |
| `--ansi-7` | White | 37 | `#d6dae5` | `#d5dae3` |
| `--ansi-8` | Bright black | 90 | `#3d4049` | `#91959e` |
| `--ansi-9` | Bright red | 91 | `#d33023` | `#fe9a8f` |
| `--ansi-10` | Bright green | 92 | `#138046` | `#53ca8e` |
| `--ansi-11` | Bright yellow | 93 | `#a06105` | `#f3a53b` |
| `--ansi-12` | Bright blue | 94 | `#1c6ae2` | `#85b7ff` |
| `--ansi-13` | Bright magenta | 95 | `#904bdb` | `#cea2fe` |
| `--ansi-14` | Bright cyan | 96 | `#077b85` | `#24c8d1` |
| `--ansi-15` | Bright white | 97 | `#585b65` | `#edf0f4` |

- **Every one is read on `--term-bg`**, at 4.5:1 at least, with two exceptions, which are
  backgrounds: black in dark and white in light, a shade of the terminal background. Text in
  those two colors stays readable all the same: see the safety net below.
- **Black and white swap their roles with the background.** In dark, the order from the background
  outwards is black, bright black, white, bright white. In light it is reversed: white, bright
  white, bright black, black. Bright black is the gray that programs use for what is secondary
  (a hint, a comment), so it reads in both. Bright black in dark and bright white in light stand
  at 6.5:1, well clear of the 4.5:1 to which the safety net raises black and white text: the two
  stay apart.
- **The bright version** of the six colors stands further from the background in dark (9.5:1
  against 6.2:1), and closer in light (4.8:1 against 7:1).
- **The hues come from the theme**: red is the hue of `--bad`, green that of `--ok`, yellow that
  of `--warn`; blue, magenta and cyan those of the branch colors (2.2) that come nearest. The
  grays take the hue of `--term-ink`.
- **The safety net.** Any text that would read under 4.5:1 on the background of its cell is
  lightened or darkened by the terminal until it reaches it: a text in any other color (256
  colors, true colors), a text in black on the dark background or in white on the light one,
  and the default text on a colored background.

### 2.7 Tint strengths

How much of a color is laid over its background, when an element is tinted by a color rather than
by a `-soft` token: a branch label, the capsule of a message, the letter of a file state, a line of
a diff. They are tokens, as the colors are: the elements below never write a percentage of their
own.

They are stronger in light, where a light tint washes out on white and makes the screen look pale;
capped in dark, where a stronger tint would take the contrast of the text (2.4). A color theme does
not change them: they hold for the four, which `npm run check` checks.

| Token | Use | Light | Dark |
|---|---|---|---|
| `--tint-veil` | The capsule of a message and the band that links it to its commit (10.2); the header of the pane of a host (9.24) | 24% | 18% |
| `--tint-sel-quiet` | The selection of a pane that is not the active one (9.24): `--muted` over the card, neutral, since a lighter `--sel` would be the hover | 16% | 20% |
| `--tint-label` | A branch or tag label at rest, "Ribbon" rendering (9.4) | 34% | 24% |
| `--tint-lane` | The sleeve of the lane under the pointer (10.2) | 34% | 24% |
| `--tint-lane-veil` | The capsules and bands of the commits of the lane under the pointer (10.2): in dark, no stronger than `--tint-veil`, which keeps `--ink` at 7:1 on a hovered or selected row | 34% | 18% |
| `--tint-label-soft` | A label at rest, "Classic" rendering | 24% | 18% |
| `--tint-label-hover` | A hovered label; the current branch in "Classic"; the ring around the current branch in "Ribbon" | 40% | 28% |
| `--tint-letter` | The letter of a file state (9.6), the icon of a notification (9.11), the initials of an author in "Classic" (10.3) | 24% | 20% |
| `--tint-added` | An added line of a diff (9.14), and of the text comparator, over `--bg` (9.29) | 22% | 20% |
| `--tint-removed` | A removed line of a diff, and of the text comparator | 20% | 20% |
| `--tint-line-hover` | What a line of a diff hovered to be picked adds to its tint, and a difference of the comparator hovered to be copied (9.29) | 10% | 7% |
| `--tint-line-pick` | What a picked line, and a change marked inside a line, add to its tint; the selection of the text comparator, `--accent` (9.29) | 18% | 13% |
| `--tint-side` | In the conflict editor (9.26), a line of a conflict in a side, a line of the result kept from a side or merged by git from it, and the bar of a side | 10% | 10% |
| `--tint-side-kept` | A line of a side whose side is kept | 24% | 24% |
| `--tint-side-chip` | The chip "1" or "2" of a side | 30% | 30% |
| `--tint-keep` | A "Keep" button of a band, over `--raised` | 12% | 12% |
| `--tint-keep-hover` | A "Keep" button hovered | 24% | 24% |
| `--tint-keep-border` | The border of a "Keep" button, over `--line` | 55% | 55% |
| `--tint-current-line` | A line of the current conflict in the common ancestor, `--muted` over `--bg` | 30% | 30% |
| `--tint-caret-line` | The line of the caret in an editor of text, `--accent`, only while it has the keyboard | 6% | 6% |
| `--tint-text-sel` | Text selected, `--accent`; in the text comparator, `--tint-line-pick` instead (9.29) | 30% | 30% |
| `--tint-void` | The hatch of a side of a diff with no line (9.14), `--muted` over the card | 9% | 9% |

- The steps of a line are shorter in dark: the picked line keeps `--ink` at 7:1, and the line at
  rest can be as strong as in light. A line, hovered or picked, stays apart from the one before
  (2.4 and `npm run check`).
- The letter of a file state is halfway between its color and `--ink`: its tint lets the row show
  through, and the letter reads on it at rest, hovered and selected.
- The tints of the conflict editor are the same in light and in dark: `--ink` reads at 7:1 on each
  that carries text, in the four themes (2.4 and `npm run check`); the border of "Keep" carries
  none.

## 3. Typography

### 3.1 Fonts

| Use | Font | Token |
|---|---|---|
| Interface | DM Sans (variable) | `--f-ui` |
| Code | DM Mono | `--f-mono` |

- Both fonts are embedded in the application. No font is loaded from the network.
- **The code font** is for what gets copied or typed in a terminal: SHAs, git commands, file
  content (diff, conflict editor), the terminal, the name of the current branch in the toolbar.
  The detail of a notification is in it too, whatever it says (9.11), and the path of a program
  under its setting, at 11.5 px in `--muted` (9.18, "IDE"), cut at its start, as a folder is
  (9.6), so that the name of the program stays.
- In a list of files, the path is in the interface font: the folder in `--muted`, the file name
  in `--ink`. In a tree, the folder is a row of its own, in `--muted` too (9.6).
- DM Mono stops at weight 500. Emphasized code text is rendered at 500; the browser does not
  synthesize a fake bold.

### 3.2 Sizes

| Token | Size | Use |
|---|---|---|
| `--fs-micro` | 10.5 px | Counters, badges, shortcut keys. |
| `--fs-small` | 11.5 px | Captions, toolbar labels, status bar, graph labels, metadata. |
| `--fs-label` | 12 px | Field labels, column headers, section titles, secondary columns of a list (author, date), the facts of a commit in its detail panel (9.27). |
| `--fs-body` | 13.5 px | Text, list rows, buttons, menus. |
| `--fs-title` | 15 px | Title of a dialog, of a panel or of a section of the settings page, input of the command palette. |
| `--fs-display` | 24 px | Start page only. |
| `--fs-code` | 12 px | Diff, conflict editor, SHAs. |
| `--fs-term` | 13 px | Terminal: a whole number, so that the character grid stays sharp. |

- No other size. No text under 10.5 px.
- Line height: 1.35 for the interface.

### 3.3 Weights

Two weights, no more.

| Token | Weight | Use |
|---|---|---|
| `--fw-regular` | 400 | Body text. |
| `--fw-strong` | 650 | Titles, labels, main button, current element (active tab, current branch), label of a local branch, the sentence of the strip of uncommitted changes (9.22), the first line of the box of an update (9.23), the sentence a pane says at the foot of a drop (9.24). |

### 3.4 Rules

- A capital at the start of a sentence and for proper names only (12, "Sentence case"): no title
  in capitals, no spaced capitals. The abbreviations of git and of the system keep theirs: HEAD,
  SHA, WIP, SSH, PM.
- Numbers that line up or that change (counters, dates, columns) use tabular figures
  (`font-variant-numeric: tabular-nums`).
- Text that is too long is cut on the right with an ellipsis, and its full value appears in a
  tooltip. The title of a notification is an exception (section 9.11), and so is the message of
  a commit cut at six lines, which its button shows whole (9.27). A branch or tag label of
  the graph also shows its whole name on hover, in a copy of itself, besides its tooltip (9.4).
- **Tooltips** are those of the system, the `title` of an element: their look and their delay
  are the system's, and Ramure draws none of its own. A tooltip holds text only, never an action.
  The tooltip of the element that opened a menu keeps quiet while the menu is open (9.9).

## 4. Spacing and dimensions

### 4.1 Scale

Margins and gaps take their values from this scale: **2, 4, 6, 8, 10, 12, 16, 20, 24 px**.

| Gap | Value |
|---|---|
| Between two cards, and between the cards and the edge of the window | 8 px |
| Inner margin of a card | 12 px |
| Between an icon and its text | 6 px |
| Between two buttons | 8 px |
| Between the ghost buttons of a row's actions (9.6), and the pair of the channel of the text comparator (9.29) | 2 px |
| Between a label and its field | 6 px |
| Between two fields of a form | 12 px |

A 1 px margin is a derived value, not a gap of the scale: the one that centers the 12 px ring
(8) in the 14 px box of an icon it stands in for, a 14 px icon on the first line of
11.5 px text, or the inset of the marks of the overview strip of the conflict editor, in its
12 px (9.26).

### 4.2 Screen structure

From left to right and from top to bottom:

| Area | Dimension | Background |
|---|---|---|
| Module rail (Git, SSH, Files, Compare); at its foot, the search and the settings | 48 px wide | `--side` |
| Tab bar | tabs 30 px high | `--side` |
| Toolbar | full width | `--side` |
| The cards of a repository: the branch list, the center, the detail panel. The center holds the graph and, under it, the terminal of the repository when it is shown (9.20) | 8 px apart; the two side cards can be resized (9.16); each card can be hidden (9.17) | `--panel` |
| Status bar | 26 px high | `--side` |

- No line separates these areas: the background and the space are enough.
- The window is at least 1000 × 600 px; no area may overflow at that size.
- The window itself never scrolls: only the areas inside the cards do. A content a few pixels
  too tall must not let a script scroll the page and cut the top of the window.
- The window opens again at the size, the place and the maximized state it was left in, the first
  time at 1440 × 880. A place on a screen that is no longer there is not used: the window then
  opens where the system puts it. It shows once it has its size and its place, never before.
- When a side card is hidden, the gap of its handle goes with it: the center card sits 8 px from
  the edge of the window.
- The settings page takes the place of the module, to the right of the rail (9.18).
- The SSH module has the host book on its left and the terminals on its right (9.15); the Files
  module, a row of panes and, under them, the transfers (9.24); the Compare module, the tabs of its
  comparisons over one card, a toolbar over two texts side by side (9.29).

### 4.3 Heights

| Element | Height |
|---|---|
| Graph row | 34 px |
| Sidebar row | 28 px |
| Row of a file list | 24 px |
| Button | 30 px; 24 px for a small button |
| Field | 32 px |
| Branch label | 22 px |
| Working bar, under the toolbar of a repository, kept even when idle (8) | 2 px |
| Clickable target, at least | 24 × 24 px |

## 5. Shapes

| Token | Radius | For |
|---|---|---|
| `--radius-xs` | 4 px | Small markers: shortcut key, file status letter, highlight inside a diff line; the 15 px checkbox. |
| `--radius-s` | 6 px | What can be clicked: buttons, fields, branch and tag labels, menu items. |
| `--radius` | 8 px | Selectable rows, tabs, notifications, rail buttons; the unfolded labels of a commit (9.4), which float but hug their labels; a tinted box inside a card or a dialog (a warning, the strip of uncommitted changes, the box of an update). |
| `--radius-l` | 12 px | What floats: dialogs, menus, command palette; notifications and the unfolded labels of a commit excepted (8 px). |
| `--radius-card` | 14 px | Cards. |
| `--radius-pill` | 999 px | What informs: counters, the "+N" of the labels of a commit (9.4), the capsule of a commit message. The one pill that can be clicked: the track of a switch (9.3). |

- **Everything that can be clicked is a slightly rounded rectangle**, except a color swatch
  (below) and the switch of a setting (9.3). The pill is otherwise reserved for what informs
  without being clicked.
- The circle is reserved for the dot of a commit, the badge of a toolbar button, the dot that
  says an update waits (9.23), the icon of a notification, the waiting ring, the thumb of a
  switch (9.3), and the color
  swatches of a choice of color (the color of
  an SSH host). A swatch is a dot of color that can be clicked: it is round, and it is the one
  element that grows on hover (8).
- An element placed inside another never has a larger radius than the one that contains it.

## 6. Surfaces and shadows

The interface has four levels. Each is recognized by its background.

| Level | Element | Background | Border | Shadow |
|---|---|---|---|---|
| 0 | Window | `--side` | none | none |
| 1 | Card | `--panel` | none | none |
| 2 | Button, field (inside a card) | `--raised`, `--bg` | 1 px `--line` | `--shadow-soft` for a button |
| 3 | Menu, dialog, notification, palette, unfolded labels of a commit | `--raised` | 1 px `--line` | `--shadow-pop` |

| Token | Light | Dark |
|---|---|---|
| `--shadow-soft` | `0 1px 2px rgb(18 22 30 / 0.06)` | `0 1px 2px rgb(0 0 0 / 0.3)` |
| `--shadow-pop` | `0 18px 44px -14px rgb(18 22 30 / 0.3), 0 2px 6px rgb(18 22 30 / 0.08)` | `0 22px 50px -14px rgb(0 0 0 / 0.7), 0 2px 8px rgb(0 0 0 / 0.4)` |

- A shadow says "this floats". A card never has one.
- A terminal is the one area of a card with a border of its own: a well, as a field, its 1 px
  `--line` border around `--term-bg`, which can be close to the card and to the window (9.15).
- No card inside a card. A tinted box inside a card or a dialog (a warning, the strip of
  uncommitted changes, 9.22, the box of an update, 9.23) is not one: it has no border and no shadow, only a `-soft`
  background. Inside a card, things are separated by space or by a `--line-soft` line; inside a dialog, by space or by a `--line` line, since `--line-soft` does not show on
  `--raised` in dark (9.6). One exception inside a card: the zones of the detail panel of a
  commit are separated by a `--line` line the whole width of the card (9.27). The panel is read
  in a glance, again at each commit, and a `--line-soft` line barely shows there.
- Shadows are neutral: they do not take the tint of the theme.
- A dialog sits on the `--scrim` veil, with a 2 px blur.

## 7. Icons

- One set only, the application's own (`src/primary/ui/Icon.svelte`), but for the icons of the
  files (below). No emoji, no icon from another library.
- **The icon of an IDE** found on the computer (9.7) is the one exception: no other program takes
  its own icon, neither those of "Open with…" (9.24) nor the text editor (9.18). It is read
  from the system as it is, never shipped with Ramure: on Linux the icon its application names
  (its `.desktop` file, in the theme of icons), else a picture beside the program, as the IDEs of
  JetBrains and VS Code have. It shows at 18 px, 16 px in a menu, in its own colors, and names
  the program, never a state, as the color of an SSH host does (9.21). It is shown as it is, in
  both themes, with no tile behind it: its contrast is that of the program, as in the other
  programs of the computer. An IDE whose icon is not found takes the angle brackets, in `--muted`
  at rest and `--ink` on hover, as "View" (9.2). The palette keeps the icons of the application:
  its IDE commands take the angle brackets (9.12).
- **The icon of the application** is not an icon of the set either: the preview of "App icon"
  (9.18) and the start page show the one in use as it is, the Ramure icon (13) or the image that
  the user chose in its place (13.7).
- **The icons of the files** are the one other set: in a list of files (the panes of the Files
  module, 9.24; the changed files of the Git module, 9.6; the items of a dialog, 9.10), a file shows
  the icon of its type, from `src/primary/ui/file-icons/`, in one of its two styles, chosen in the
  settings (9.18, "File icons"): "Outline", the default, a sheet drawn in `--muted` with the
  stroke of the application's set (1.4 px at 16 px), and a picture in the color of its family, in
  a 1 px line; or "Solid", a sheet filled with that color, the picture in `--on-accent`. An
  extension that has an icon of its own takes it, and so do the other spellings of it (`.htm`,
  `.tif`, `.mjs`) and, for ZIP, every other archive (`.tar.gz`, `.7z`); another takes the icon of
  its family: code, a document, an image, a video, a sound, a spreadsheet; a file of no type known
  takes the empty sheet. The labels of the set are not shown: their letters would be text far
  under 10.5 px (1). An icon of its own shows the picture of what the file holds instead (below).
  A folder is told from a file by its shape, whatever the colors. The type is told by the last
  extension, in any case, else by the whole name of those that have none (`Makefile`, `README`,
  `.bashrc`). The icon shows at 16 px, in both themes, with no tile behind it. The name beside it
  says what the file is: the icon is hidden from screen readers. A folder keeps the folder of the
  application. A list shows the type of a file; an action on a file ("Open", "New file…") keeps
  the sheet with a folded corner of the application's set.
- The color of an icon is a branch color (2.2), one per family, `--l1` to `--l6`: never `--l0`,
  the accent's, which marks a folder (2.3), nor `--l7`, too near `--l1` or `--l4` in two themes at
  16 px. An archive, a program, a disk image and a file of no type known are in `--muted`.
  Each reads at 3:1 at least on a row at rest, hovered or selected, in a dialog and on the
  selection of a pane that is not the active one, and the colors stand apart from each other
  (2.4). A theme gives its own hues: the color of a family changes with it. A color may be near
  that of a state: beside the letter of a state (9.6), the letter carries the state, the icon the
  type. The extensions and the colors are `src/primary/ui/fileKind.ts`.

  | Color | Family | Icons |
  |---|---|---|
  | `--l1` | To print or to show | PDF, PPT, PPTX |
  | `--l2` | Spreadsheets | XLS, XLSX, CSV, the spreadsheet |
  | `--l3` | Images and drawings | PNG, JPG, JPEG, GIF, WEBP, SVG, TIFF, EPS, AI, PSD, FIG, INDD, AEP, the image |
  | `--l4` | Code | JS, CSS, HTML, JAVA, JSON, SQL, XML, RSS, the code |
  | `--l5` | Sounds and videos | MP3, WAV, MP4, MKV, AVI, MPEG, the sound, the video |
  | `--l6` | Documents | DOC, DOCX, TXT, the document |
  | `--muted` | Archives, programs, disk images, no type known | ZIP, RAR, EXE, DMG, IMG, the empty sheet |
- The picture of an icon tells what the file holds, in both styles: the picture of its family from
  the set, or one drawn for Ramure the same way, a 1 px line with rounded ends and corners in the
  middle of the sheet. The color tells the family, the picture the kind of content, the name
  beside it the rest. The empty sheet has none: no type is known. In "Outline", the picture is in
  the color of the family, on the row (3:1, as above); in "Solid", in `--on-accent` on the filled
  sheet, at 4.5:1 on a branch color and 3:1 on `--muted` (2.4). At 16 px a picture is about 6 px
  tall: it tells the kind at a glance, the name beside it says the rest.

  | Picture | Icons |
  |---|---|
  | Angle brackets | JS, CSS, HTML, JAVA, XML, the code |
  | Braces | JSON |
  | A database | SQL |
  | A feed | RSS |
  | A landscape | PNG, JPG, JPEG, GIF, WEBP, TIFF, PSD, the image |
  | A pen nib | SVG, EPS, AI, FIG, INDD, AEP |
  | A grid | XLS, XLSX, CSV, the spreadsheet |
  | A note | MP3, WAV, the sound |
  | A film | MP4, MKV, AVI, MPEG, the video |
  | Lines | DOC, DOCX, TXT, the document |
  | A printer | PDF |
  | A board on its stand | PPT, PPTX |
  | A box | ZIP, RAR |
  | A window | EXE |
  | A disc | DMG, IMG |
- Drawing, of the application's set: a 16 × 16 grid, a 1.4 stroke with no fill, rounded ends and corners, the color of
  the text (`currentColor`).

| Size | Use |
|---|---|
| 14 px | In a label, a counter or a dense row. |
| 16 px | By default: menus, buttons, lists. |
| 18 px | Toolbar and rail, and the icon of a banner. |
| 20 px | The large button of the start page (9.1). |

- One notion, one icon, everywhere: the computer for "local", the cloud for "remote", the tag
  for a tag, the key for an SSH key, the arrow that enters a sheet for an import and the one that
  leaves it, the same sheet turned over, for an export, the sheet with lines for the log of a
  session, the two chevrons toward the result for keeping a side of a conflict, and toward the
  other text for copying a difference to it (9.29), and the cross for closing and for setting
  such a side aside, the tunnel for
  an SSH tunnel, the terminal for opening a terminal, local or remote, the folder for a folder and
  for the Files module, the
  sheet with a folded corner for a file, the folder with a plus for a new folder, the sheet with
  a folded corner and a plus for a new file, both pluses of the same size, the pencil for
  an edit or a change, the trash for a deletion, the square for stopping or aborting, the
  circling arrows for doing again or waiting to: reload, reconnect, a tunnel waiting for its
  connection, the arrows up and down for the previous and the next, or for moving up and down,
  the chevron for the next and the previous tab, in the palette (9.12),
  the arrow up also for a change that waits to be sent to a server (9.24), the arrows up and
  down also for the commits a branch has to push and to pull, in its chips (9.6), where "Push"
  and "Pull", whose drawing carries a bar, are the actions, the three lines for the changed files
  as a list, and the line over two lines set in from it for them as a tree (9.6),
  the frame with an arrow that leaves it toward the top right for a window of its own, two sheets
  side by side, a line in each at a different height, for the Compare module, and two arrows that
  pass one another, one to the right above, one to the left below, for swapping two sides, the
  clipboard, a board with its clip at the top, for pasting, the open box of a space for
  whitespace, and a capital and a small letter for case (9.29),
  the angle
  brackets `</>` for an IDE whose own icon is not found (7, 9.7), the arrow that turns back to the
  left for undoing an action, and for reopening what was closed (9.29), and its mirror for
  redoing it (9.28): a half circle that rises from
  one side and ends in a square arrowhead on the other, where the hook arrow of a discard and of a
  revert is a straight arrow that comes back under itself, and the circling arrows of a reload a
  near-whole circle. An icon that stands for a git
  command (pull, push, stash) is never borrowed for something else.
- A button made of an icon alone has a tooltip and an accessible name (`aria-label`). One
  repeated on each row of a list names its row in its accessible name, the tooltip saying the
  action alone: "Move up: Fix the parser", "Remove ramure from the list". An icon
  that accompanies text is hidden from screen readers (`aria-hidden`).
- An icon alone sits at the exact center of its button, which the hover background shows. The
  padding that the browser gives a button (1 px by 6 px) would push a 16 px icon out of a 24 px
  button, to the right: `src/app.css` resets it to 0, and a button sets its own padding, or none.
- An icon never carries a state on its own: it is backed by text or by a tooltip.

## 8. Motion

| Token | Value | Use |
|---|---|---|
| `--ease` | `cubic-bezier(0.2, 0.8, 0.2, 1)` | The only curve in the application. Only a continuous rotation or a continuous sweep is linear. |
| `--t-fast` | 110 ms | Hover, press, focus, color change, disappearance; the rest of the pointer before the lane under it stands out (10.2); the glide of a notch of the wheel in the conflict editor (9.26). |
| `--t-med` | 200 ms | Appearance of a menu or a dialog, folding of a section. |
| `--t-slow` | 340 ms | Long move: the rail marker, reordering of a list. |
| `--t-step` | 14 ms | Delay between two elements of a staggered entrance. |
| `--t-spin` | 800 ms | One turn of the loading indicator. |
| `--t-wait` | 1.1 s | One cycle of a waiting bar or dot. |
| `--t-halo` | 2.4 s | One cycle of the halo of the current commit. |

Transitions written in script read the same tokens, through `src/primary/ui/motion.ts`.

**What is animated.** Opacity, position (`transform`) and colors. An appearance comes from
close by: an offset of 6 to 10 px at most. One width: the fill of a progress bar, which follows
what it measures, in `--t-med`. One scale besides the press effect: a color swatch
grows to 112% on hover, in `--t-fast` (9.21). One scroll: a notch of the mouse wheel in the
conflict editor glides in `--t-fast`, its three columns together (9.26), as the system's own
scroll would.

**The press effect.** A button shrinks to 97% while it is clicked. This applies to buttons,
toolbar buttons and rail buttons, and to nothing else. A button made of an icon alone is a
button: the cross and the "+" of a tab bar, the close button of a notification or of a header.

**What is not animated.**

- Branch and tag labels, list rows, tabs and menu items never change size, neither on click nor
  on hover. The copy that shows the whole name of a cut label (9.4) leaves the label as it is, and
  appears at once.
- The lane under the pointer (10.2): it stands out with no fade, once the pointer has rested
  `--t-fast` on it, so that sweeping the rows does not make it blink; it goes back at once.
- The scrolling of the graph, of the diff, of the text comparator and of the terminal: what the
  system does with the wheel is left to it. The conflict editor alone takes the wheel over, to
  move its three columns together, and glides it as above (9.26).
- A jump to a place, a mark of an overview strip, the previous or next change or conflict: it is
  immediate.
- The width of "Graph" when the scroll stops (10.1): it changes at once.
- The move of the selection from the keyboard: it is immediate.
- The width of a card that is hidden or shown: the graph would be laid out again at every frame.
- The text of a diff or of a terminal.
- The height of a commit message shown whole or cut again (9.27): it changes at once.

**The only two loops.** The waiting indicator, in its five forms below, for as long as the
operation or the wait lasts.
The halo of the current commit in the graph: a ring that widens and fades, in 2.4 s. It stops
while a diff or the conflict editor covers the graph: a loop that cannot be seen still repaints
what lies over it at every frame, the whole table of a long diff. It starts again when the graph
is uncovered, at once, as what covered it leaves.

The waiting indicator takes one of five forms, each in its own place:

- **A spinning icon**: an icon turns in place in a button while the operation of that button
  runs, as in the toolbar (9.2), beside or in place of the words that say the state. The button
  draws its turn, one turn in `--t-spin`, on a linear curve. It is not the waiting ring, below.
- **The waiting ring**, below: where the user asked for the operation, and beside a button at
  work when the wait can last (9.1).
- **A progress bar**, next to a wait that can last (9.1). When what is left is not known, a
  segment of it, 35% of its length, sweeps from left to right, one pass in `--t-wait`, on a
  linear curve.
- **The working bar** of a repository: a line of 2 px under its toolbar, across the view, in which
  a plain `--accent` segment, 35% of the width, sweeps as above, while git works on an operation
  of that repository and while its history loads. It shows that the whole view waits, the actions
  of the toolbar being unavailable (9.2). What the user did not ask for does not show it: an
  automatic fetch (9.13), and the history read again on its own, after that fetch or when the
  repository changed outside Ramure. It appears in `--t-med` and goes in `--t-fast`, still where
  it was, and is hidden from screen readers: the words of the status bar say the state.
- **A blinking dot**: the dot of a host that waits and tries to reconnect (9.15).

The waiting ring is 12 px, in `--accent` or in the color of the text around it, and it appears
where the user asked for the operation: on the tab of the repository, on the label or the row of
the branch being switched to, in the status bar, on the row and the tab of a host being connected
to, on the row of a tunnel that starts (9.15), on the row of a file of a server downloaded to be
opened (9.24), before the heading of the files of a commit while git lists them (9.27), before
"Comparing…" in the toolbar of the text comparator (9.29). It is the shared class `.spinner` of
`src/app.css`, whose `--spinner` property gives it another color. Words always say the state
beside it, so the ring itself is hidden from screen readers. Two exceptions, where the ring
stands alone and carries the name of the state: on the tab of a host being connected to, in the
place of the dot (9.15), and on the tab of a repository at work, in the place of its icon,
"Working" (9.7). `.spinner` is the ring alone: a spinning icon is not written with it, and is not a
ring written again.

**When a repository is opened** or after a full reload, the rows of the graph come in one after
the other, once. Never on scroll.

**Reduced motion.** When the system asks for less animation (`prefers-reduced-motion`),
durations drop to 1 ms and loops stop. No information may depend on an animation.

## 9. Components

States are the same everywhere:

| State | Rendering |
|---|---|
| Hover | `--hover` background, in `--t-fast`; `--hover-side` on the window background (rail, toolbar, tabs, status bar). |
| Keyboard focus | A 2 px outline in `--accent`, offset by 1 px. See the exceptions for fields, lists, menus and the resize handle (9.16). |
| Selection | `--sel` background; in the graph, `--sel-graph`, neutral in light (9.6); in a pane of the Files module that is not the active one, a neutral tint (9.24). |
| Disabled | 45% opacity, "not allowed" cursor, no reaction on hover. |

### 9.1 Buttons

| Variant | Rendering | Use |
|---|---|---|
| Standard | `--raised` background, `--line` border, `--shadow-soft` shadow. | Ordinary action. |
| Primary | `--accent` background, `--on-accent` text, weight 650. | The expected action. Only one per surface (see "Hierarchy" below). |
| Danger | `--bad` background, `--on-accent` text, weight 650. | Confirming a destructive action, in a dialog. |
| Ghost | No background and no border at rest. | What comes second to something else (see "Hierarchy" below). |
| Ghost danger | A ghost button whose text is in `--bad`; on hover, a `--bad-soft` background, or `--hover` on a card that already has it. | Opens a destructive action that a dialog then confirms, never the action itself: "Delete host…". Its label ends with "…". |
| Small | 24 px high, 12 px text. | In a card header or a row. |
| Large | A standard button, 12 px inner margins: a 20 px icon in `--muted`, with no square behind it, then its label, weight 650, over a line in `--muted` at 11.5 px that says from what or where. | The actions of the start page, the only thing to do there. Never mixed with buttons of another size. |

- 6 px corners, the large button included. Inner margins: 5 px at the top and bottom, 12 px on
  the sides; 12 px all around for the large button.
- A button that opens a menu (9.9) says so with a 14 px chevron turned down after its label, in
  `--muted`, and its label takes no "…", since it opens a menu and not a dialog: "Import hosts".
- A toggle is a small ghost button that keeps a state (`aria-pressed`). Pressed: an
  `--accent-soft` background and an `--accent` border, the text staying in `--ink`.
- Hover: `--hover` background and a stronger border. A primary or danger button moves 10%
  toward `--ink`, darker in light and lighter in dark, like the label of the current branch
  (9.4): its text gains contrast in both themes, where a lighter background lost it.
- Every button is at least 24 px high, the small one included, and a button made of an icon
  alone is at least 24 × 24 px, its icon at the exact center (7).
- Press: shrinks to 97%.
- The label is a verb in the imperative, with its object when the context does not give it:
  "Create branch", not "OK". A toggle that shows or hides something is named by what it shows
  ("Tunnels · 2"), and a toggle of a search by what it changes ("Aa", ".*").
- A disabled button whose reason is not plain to see says why: a sentence in `--muted` at
  11.5 px next to it, repeated in its tooltip. If the user tries the action all the same, the
  sentence turns to `--warn` and takes the warning icon. The buttons of a row (9.6), which show
  only on hover and on keyboard focus, say it in their tooltip alone (9.26, "One editor"); so do
  "Format" in the bar of a text of the comparator, the "JSON", "SQL" or "XML" counter beside it saying
  already whether it applies, and "Format both", when neither text has one (9.29), and the "+"
  of the comparisons with eight open, its tab bar leaving no room for a sentence: Ctrl + T,
  tried all the same, says it in a warning notification (9.29); and the button of the notification
  of an undo or a redo, which only waits for git or for the conflict editor (9.28). A button
  whose sentence would stand under almost every item it acts on, or come and go with each automatic
  fetch, says it in its tooltip alone too, until the user tries the action: then the sentence shows,
  in `--warn` with the warning icon. "Reword" in the detail of a commit is the first (9.25), "Commit"
  when all it waits for is git the second (9.14).
- A button that shows the hidden part of a text is a disclosure, not a toggle: its label says
  what a click does ("Show whole message", then "Show less"), and it tells a screen reader
  whether the text is whole (`aria-expanded`), which is said when it changes.

#### Hierarchy

The weight of a button says how much it matters. From the heaviest to the lightest: primary,
standard, ghost; danger and ghost danger are the destructive pair. A button takes the lightest
level that still does its job. Elsewhere in these guidelines, "main button" means the primary,
and "secondary button" a standard one.

A **surface** is a dialog, a panel laid over a terminal, a card, a banner or a strip: what holds
its own buttons.

- **Primary.** The action the user came to the surface to do. One per surface at most; two
  surfaces in view may each have theirs. It is never destructive, and never a mere way out. A
  surface where no action is expected more than the others has no primary: "Manage keys…" at
  rest, where one may copy a key, import one, create one or leave, and its "Close" is standard.
- **Standard.** Every other action that moves forward, a second way to do the main thing
  included ("Trust this time" beside "Trust and remember", "Switch without updating" beside
  "Switch and rebase"), and the way out of a dialog ("Cancel", "Close"). In the header, a row
  or the foot of a card, the actions of the card are small standard buttons ("Stage all", "Add
  host…").
- **Ghost.** What comes second to something else: a toggle; a button that sits beside the
  sentence or the element it acts on ("Forget password", the cross of a tab); the
  actions that a row shows on hover; and the way out of a panel laid over a terminal or of a
  strip ("Cancel", "Close tab", "Stop"), which have no veil to leave by. The only action of a
  tinted strip is standard instead, so that it stands out from the tint (9.22).
- **Danger** confirms a destructive action, in a dialog only. It takes the place of the
  primary, last on the line, and repeats the verb of the title: "Delete" under "Delete
  web-prod?". **Ghost danger** is the entry that opens that dialog:
  "Delete host…", or "Abort…" in the banner of a rebase, a merge, a cherry-pick or a revert that
  has stopped, whose dialog says what is lost and that git keeps it nowhere: "The conflicts
  already resolved will be lost for good."
- **The last line of a dialog**, from left to right: the way out, then a secondary action, or
  two, if there are, then the primary or the danger button, last, all at the right. A destructive
  entry stands alone at the far left. Four buttons at most: what does not fit goes into the
  body, on its own line above the last one ("Test connection"). When the buttons do not fit
  on one line, the first ones go up a line, 8 px apart, each line aligned to the right: the
  primary stays last, at the bottom right. A dialog that parts from this order says why in its
  section.
- **The line of a panel, a strip or a banner** reads the other way: the main button first, at
  the left, then the others, the way out last (9.15, 9.20). In the banner of an operation that
  has stopped: "Continue", "Skip", then "Abort…"; "Show files" is a small ghost button after
  the sentence it acts on, "resolve them in the changes panel".
- **Labels.** A verb in the imperative with its object (12). A button that does two things says
  both: "Save and connect". "…" ends the label of a button that opens a dialog or the file picker of
  the system, as in a menu (9.9): "Delete host…", "Add host…", "Browse…". A form that opens in
  place, inside the same dialog, is not a dialog: "Generate key". The labels of the toolbar are
  short words under an icon (9.2), with neither verb nor "…".
- **Work in progress.** A button that starts an operation says so in its own label while it runs,
  with a verb in "-ing" and the ellipsis once ("Testing…", "Creating…", "Cloning…"), and cannot be
  clicked again. The output of git goes beside it, as it is, never into the label. When the wait
  can last, the waiting ring (8) or a progress bar next to it shows it.
- **Keyboard.** In a dialog, Enter triggers the primary, unless the focus is on another button,
  which Enter then presses: for a destructive action the focus starts on the way out, so Enter
  leaves, the delete of the Files module apart (9.10). Escape and a click on the veil leave (9.10). The tab order follows the visual order. A
  shortcut, when there is one, is in the tooltip: "Ctrl + Enter".
- **The button just pressed does not move.** What it produces, a result, an error, a question, a
  progress, appears below it, or on the left of the last line of a dialog, the buttons staying at
  the top of that line (9.15, "Keys"), or in a place kept for it beforehand and as high as its
  usual size, and pushes down only what is under it; nothing above the button moves. On a line
  aligned to the right, the primary keeps its right edge: a label that changes while it works
  ("Cloning…") may shift what stands to its left. On a line aligned to the left, as in a strip,
  the button keeps the width of its longer label, so that what follows it does not move. A dialog is anchored at the top of the
  window for that reason (9.10). A form that opens in a dialog, as a new step, may push the last
  line down as it opens. One exception: a button of the channel of the text comparator leaves
  with the difference it copied (9.29).
- **Toolbar.** No primary: every action has the same weight, icon above label (9.2), and the
  pressed state is its only emphasis.

### 9.2 Toolbar

- Each action is an 18 px icon above an 11.5 px label, at least 58 px wide.
- At rest, no background and no border: the button sits on the window background. On hover, a
  `--hover-side` background and 6 px corners.
- A counter (commits to pull, to push) is a round badge in `--accent`, at the top right of the
  icon.
- During an operation, the icon spins and the button is disabled. The working bar (8) runs
  under the toolbar, across the view, while git works on an operation the user asked for and
  while the history loads, not for what the user did not ask for (8): an automatic fetch (9.13),
  a history read again on its own.
- **Undo and Redo**, a group of their own after "Branches and stashes", take back the last git
  action of the repository and bring it again (9.28).
- The branch, beside the repository, is shown, not clicked: it has no action, and is not a stop
  of the tab order; its full name is in its tooltip and read as text.
- **A push rejected as "non-fast-forward"**, the remote branch having commits that the local
  one does not have, as after a rebase, an amend, a reword or a reset, is not an error
  notification: the confirmation of a force push opens in its place (9.10). Its body says that
  the push was rejected and why, what a force push does (`git push --force-with-lease`), and the
  other way out: "To keep those commits instead, cancel, then pull." Its warning says how many
  commits of the remote branch are lost when they are known (the commits already fetched), and
  that this cannot be undone from Ramure. "Force push…", in the menu of the current branch and
  in the palette, opens the same confirmation without the first sentence. "Push" keeps its label
  without "…": the dialog only comes when the push is rejected. The push is the same from the
  toolbar, the palette, the menu of the branch and its shortcut.
- A push rejected because the remote has commits that were not fetched is an error
  notification that says what to do: "Push rejected", then "The remote branch has commits that
  you have not fetched. Pull, then push again." Any other failure shows git's output (9.11).
- The repository and the current branch are on the left, at the edge of the toolbar, above the
  left edge of the cards; the branch in the code font. Each has a fixed width, 140 px and
  200 px, so that the actions keep their place whatever the names. The two widths only yield to
  a narrow window, down to 70 px. The full name is always in a tooltip.
- In the group on the right, before "Reload", the "Terminal" action shows and hides the
  terminal of the repository (9.20). It is an action like the others, icon and label, and it is
  pressed while the terminal is shown, with the tint of the active module in the rail: an
  `--accent-soft` background, the icon in `--accent`, `aria-pressed`. On hover the tint gets a
  little stronger (12% of `--accent` over `--accent-soft`). While the terminal is hidden with
  shells still running, the badge of the action counts them.
- At the end of that group, after "Reload", "Open", with the folder icon, shows the folder of the
  repository in the file manager of the system: File Explorer on Windows, the default file
  manager on Ubuntu. Its tooltip says so, "Open in the file manager", and the palette has the
  same action, "Open repository folder". Another repository
  opens from the name of the repository at the left of the toolbar, from "Open repository…" in
  the palette and from the start page of a new tab. A failure is an error notification that says
  what to do (9.11): "Could not open the folder", then the folder to open by hand, or that it no
  longer exists.
- One view button sits at the right end of the toolbar, above the right edge of the cards:
  "View". It is an 18 px icon alone, in a 30 × 30 px button, and it opens the menu of the cards
  to show (9.17).
  - At rest, the icon is in `--muted`. On hover, and for as long as its menu is open: a
    `--hover-side` background and the icon in `--ink`. It has no pressed state: the menu says what
    is shown.
  - Its accessible name is "View" and its tooltip "Choose the panels to show", which
    keeps quiet while the menu is open (9.9).
    `aria-haspopup` says that it opens a menu, `aria-expanded` whether the menu is open.
  - Disabled, at 45%, when no repository is open, and while the editor of a conflict covers the
    cards.

### 9.3 Fields

- `--bg` background, `--line` border, 6 px corners, inner margins of 6 px and 9 px. The field
  24 px high that renames a tab in place has inner margins of 2 px and 8 px (9.7).
- Hover: a stronger border.
- Focus: an `--accent` border and a 3 px halo in `--accent` at 25%. No outline on top of it.
- Error: a `--bad` border, and an 11.5 px message in `--bad` under the field.
- The label is above the field, in 12 px, weight 650, color `--muted`. A hint inside the empty
  field never replaces the label. The hint is in `--faint`: it never reads as typed text, and it
  never carries what has to be read, which is the role of the label or of the accessible name.
- A checkbox is drawn by the application, never by the system, so that it reads the same in
  both themes. Its text follows it, 6 px away, and can be clicked too: the box and its text
  together are the target, 24 px high at least, and hovering the text is hovering the box.
  - Unchecked: a 15 px square with 4 px corners, a `--bg` background and a 1 px border in
    `--muted`.
  - Checked: the `--accent` background and border, and a check mark in `--on-accent`: the path
    of the "check" icon, drawn at 13 px with a 2 px stroke so that it reads at that size.
  - Partly checked, for a box that checks a whole list when only some of its rows are ("Check
    all"): the same as checked, with a dash in place of the check mark, the path of the
    "minus" icon drawn the same way.
  - Hover: the border in `--ink`, or the accent 10% toward `--ink` when checked or partly
    checked.
  - Focus: the focus ring of the application (the states of section 9). Disabled: 45%, and its
    text too.
- A switch is a setting that is on or off and applies at once: it lives on the settings page
  (9.18), where nothing is confirmed; a checkbox belongs to a form that is confirmed. It is a
  button with the role `switch`, in the column of the control of its setting, and the name of
  the setting is its label, which toggles it too.
  - The track: a pill of 34 × 20 px, the one pill that can be clicked (1, 5). Off, a `--bg`
    background and a 1 px border in `--muted`; on, the `--accent` background and border.
  - The thumb: a circle of 14 px, 2 px inside the border, in `--muted` off and in `--on-accent`
    on. It slides from one end to the other in `--t-fast` (8).
  - Beside it, 8 px away, the word "On" or "Off" in 12 px, `--muted`, in a room that keeps the
    width of the longer: the state is never the color alone, and the switch never moves. The
    track and its word are the target, 32 px high, as a field.
  - Hover: the border in `--ink`, or the accent 10% toward `--ink` when on, as the checkbox.
    Focus: the focus ring of the application, around the track. Disabled: 45%.
- A list is drawn by the application when it is closed, like the checkbox: the system's is
  taller than a field on Linux, and cannot be brought to 32 px without cutting its text. It is a
  field, 32 px high with its states, its value on the left, and on the right the "chevron" icon
  turned down, 14 px, in `--muted`, 9 px from the edge. The value never runs under the chevron:
  it is cut with an ellipsis. Open, its menu is the system's. A list is for options that are
  many, or that are plain values; a few options that need a word of explanation are a choice
  (9.19). In a dense row, where a choice would not fit (the action of each commit of an
  interactive rebase), a list keeps them, and the explanation of the chosen option is its
  tooltip.
- A filter field carries a 14 px magnifier on its left, in `--muted`; its hint names what it
  filters, and so does its accessible name.
- **What a filter finds.** A row is kept when one of its texts, a name, an address as it is
  shown (`deploy@web1.example.com:2222`, 9.21), a group, holds what is typed, read the same way
  on both sides: case and accents ignored, and the separators of a name, a space, `-`, `_`, `/`,
  `.`, `:` and `+`, all alike, a run of them counting as one. A space typed stands for any of
  them, and so does any of them typed: "add a" and "add_a" find `add-a-modal` and
  `feature/add_a_modal`, not `add-network`; "main add" finds the stash "On main: Add a modal";
  "ctrl f" finds "Ctrl + F"; "equipe" finds "Équipe". Any other character, an `@` or a `#`, is
  searched as it is. The separators at both ends of what is typed are left out, so that the rows
  do not jump while the next word is begun ("origin/" looks for "origin"), and a search of
  separators alone keeps every row; the sentence that says nothing matches quotes what was typed
  without the spaces at its ends. Every filter field reads it so, one helper for all
  (`src/primary/ui/match.ts`). The search of a terminal (9.15), which looks for the text as it is,
  and the palette (9.12), which ranks the commands by each word typed, follow their own rules;
  the palette ignores case and accents, and cuts what is typed into words at the same
  separators, with the same helper; in what it searches, it starts a word after any mark that is
  not a letter or a digit.
- A unit follows the field it belongs to, 6 px away, in 12 px, `--muted`: "min".

### 9.4 Branch and tag labels

The labels of the "Branch / tag" column of the graph. They are buttons, and have the shape of
buttons.

| Type | Rendering |
|---|---|
| Local branch | Background: `--tint-label` of the branch color over `--panel`, `--tint-label-soft` in "Classic" (2.7). Border: the same color at 55%. `--ink` text, weight 650. "Computer" icon. |
| Current branch | "Ribbon": solid background in the branch color, surrounded by a 3 px ring of the same color at `--tint-label-hover`, `--on-accent` text. "Classic": the background of a hovered label, `--tint-label-hover` of the branch color, `--ink` text. Weight 650, preceded by a check mark. |
| Remote branch | The same background as a local branch. Dashed border in the branch color, weight 400. "Cloud" icon. |
| Tag | The same background as a local branch. Solid border in the branch color, weight 400. "Tag" icon. |

- A rectangle with 6 px corners, 22 px high, 11.5 px text. **Never a pill.**
- Local branches, remote branches and tags share one background. The icon, the border and the
  weight tell them apart, never the tint.
- **A label never changes size**: not on click, not on hover, not when a branch is dragged onto
  it.
- **Its whole name, on hover.** A label cut by its column shows its whole name while the pointer
  is on it: a copy of the label, as wide as its name, at the same place and with the background of
  a hovered label, floats over the graph and the rows on its right, above the lanes. The label
  under it keeps its size and its actions; the copy catches no pointer and goes as soon as the
  pointer leaves the label, or the history scrolls or is read again. A label that is not cut has
  no copy. The copy is the label, not a floating surface (6): no shadow, no other border, and it
  may hide the point of its commit and the start of the message while the pointer is on it.
- **Its tooltip is its name**, with nothing else: the names it stands for, as git writes them,
  "origin/fix/encoding" for a remote branch, "main, origin/main" for a local branch and its remote
  on the same commit (3.4). What a double-click, a right-click and a drag do is said by the
  menu of the label and by these guidelines, not by the tooltip.
- Hover: the tint of the background gets stronger, `--tint-label-hover` (2.7): in dark, beyond
  28%, `--ink` falls under 7:1 in some themes. The solid background of the current branch moves 10% toward
  `--ink`, darker in light and lighter in dark, so that its text gains contrast in both themes.
- The icons of a label are 14 px.
- Drop target: a 2 px outline in `--accent`, offset by 2 px.
- A local branch and its remote branch on the same commit share one label, with both icons.
- When a commit carries several labels, the first is shown and the others are counted in a "+N"
  pill: `--side` background, `--line` border, 10.5 px text in tabular figures, in `--muted`.
  Unlike a counter (9.5), it keeps a border, so that it stays visible on a hovered or selected
  row, whose background is `--hover` or `--sel` (9.6): in light, its border sets it apart from
  the row; in dark, its background does. Hovering the column unfolds them all in a
  floating list, over the rows below: `--raised`
  background, `--line` border, `--shadow-pop` shadow, as what floats (6), but 8 px corners
  (`--radius`) and not 12: it hugs its labels, whose corners are 6 px. It stays within the
  "Branch / tag" column, 6 px from each edge, so that the graph never covers it: a long name is
  cut with an ellipsis, and is whole on hover and in the tooltip of its label, as anywhere in the
  column. It stays open as long as
  the pointer is on it, and its labels behave like the others: hover, double-click, right-click,
  drop target.
- Double-click: switch to the branch. Right-click: the branch menu.
- From the keyboard, a label is reached through its row in the branch list (9.17), which holds every
  local branch, remote branch and tag of the graph, with the same menu: Tab to the list, the arrows
  to the row (9.6), then the Menu key or Shift + F10 (9.9). Past 200 rows in a section, its filter
  finds the rest; a hidden list comes back with Ctrl + Shift + B; a detached HEAD, which has no row
  there, is the commit itself, whose menu is that of its row in the graph. The labels of the graph
  are not stops of the tab order.
- During the switch, the waiting ring takes the place of the icon of the label, centered in the
  same 14 px box.

### 9.5 Counters

- A pill on a `--sel` background, 10.5 px text in tabular figures. On a row that can be
  selected, where `--sel` would vanish, it is on `--panel` with a `--line` border: the chips of a
  branch (9.6).
- A counter informs: it cannot be clicked.

### 9.6 Rows and lists

Sidebar, file lists, graph, palette results, lists inside a dialog.

- Hover: a rounded `--hover` background under the row, 8 px corners.
- Selection: the same background, in `--sel`, which alone says it: an exception to "Never color
  alone" (11), held by the distances of 2.4 from the card and from the hover. In the graph, it is
  inset 6 px from the edges of the area that scrolls, its scrollbar apart. In a pane of the Files
  module that is not the active one, a neutral tint, which says which pane acts (9.24).
- **In the graph,** whose rows carry the colors of the branches, the selection is `--sel-graph`.
  In light, it is neutral, `--ink` at 20% over the card: `--sel`, a pale tint of the accent, would
  be taken for the band of the lane of that hue, the first one, and a commit would look selected
  among the others of its branch. In dark, it is `--sel`, deep, far from the faint bands (2.4).
  The band and the capsule of the selected commit lie on the card, not on the selection: they
  keep the color of their branch, which the selection would shift (10.2). Its author, its date
  and its SHA are in `--ink`, as its message, and so are the words and the counts of the changes
  in progress, whose icons keep the color of their state: on the neutral, `--muted` and the state
  colors would fall under 4.5:1 in some themes.
- In a list that holds several rows selected at once (9.24), rows selected one after another form
  one block: its corners round at the top of its first row and at the bottom of its last one
  only, so that the run reads as one selection and not as a stack of rows. A row selected alone
  keeps its four corners, and so does a folder that receives a drop (9.24), its outline standing
  out of the block. The ring of the keyboard follows the corners of its row.
- **No colored bar on the edge** to mark the selection.
- Keyboard focus: a 1.5 px inner ring in `--accent` on the current row, the one the arrows
  move: the selected row, or in a list of files a row that is not selected (the parent row, the
  row last reached once the selection is taken away, or a row reached with Ctrl, 9.24). **Never an outline around the
  whole list.** Focus stays on the list, which handles the arrow keys; if no row is selected when
  it receives focus, the first one becomes selected, except after a press on the empty part of a
  list of files, which takes the selection away (9.24).
- **A list in sections**, such as the branch list, is a tree: the title of a section is a row too,
  which folds and unfolds it, inset 6 px from the edges of the card like the rows. ↑ and ↓ go from
  row to row, titles included, Home and End to the ends, Page Down and Page Up by a page of rows,
  from the first row when none is current yet, as in the graph, the current row staying in view
  with its ring; → unfolds a title, or goes down to its first row; ← goes back up to the title, or
  folds it (during a search, every section stays unfolded, and its title folds nothing); Enter and
  Space act as a click: a title folds or unfolds, a row shows its commit; the Menu key opens the
  menu of the row, and a title, which has none, opens nothing, nor does a right click on it (9.9).
  The text of an empty section starts at 28 px, where the name of a row starts: a derived value,
  not a gap of 4.1. The current row shows the ring, and `--sel` still marks the current branch;
  for a screen reader, the current row is the selected one (`aria-selected`), and `aria-current`
  names the current branch. When the current row goes away (deleted, renamed, filtered out), the
  next row of its section takes its place, or else the one before it, or else its title, and the
  focus stays on the list. From the filter above it, ↓ goes to the list, and during a search to
  the first row found. A branch that tracks a remote says, after its name, what it has to push and
  to pull: a counter each (9.5), on `--panel` with a `--line` border, an arrow at 14 px, the size
  of a counter (7), then the count; "gone" when its remote branch no longer exists. The name gives
  way, cut with an ellipsis; the chips stay whole.
- The actions of a row (stage, discard) appear on hover and on keyboard focus, on the right;
  those of a tunnel follow its text (9.15).
- An area that scrolls (a list, a card, a dialog) has the thin scrollbar of `src/app.css`, its
  thumb in `--muted` at 45%. On Linux it is always visible and takes its room from the area: the
  overlay scrollbar of Linux is turned off, unless the user asked for it
  (`GTK_OVERLAY_SCROLLING`), since WebKitGTK paints it over everything, an open menu included
  (9.9). A tab bar hides its scrollbar (9.7); the terminal keeps the one its emulator draws, which
  shows while it scrolls.
- A click leaves no hover behind: a row that keeps the focus of a click shows neither the hover
  background nor its actions once the pointer has left. Only the keyboard focus shows them. This
  holds for the rows that hold a button of their own: the host book, the file lists, the recent
  repositories of the start page.
- The state of a file is a letter on a tinted background, never a color alone: M modified, A
  added, D deleted, R renamed, C copied, T type changed, U untracked, "!" in conflict. The tint
  is `--tint-letter` of the color of the state, over the row; the letter is halfway between that
  color and `--ink`, so that it reads on the tint whether the row is at rest, hovered or selected
  (2.7).
- After its letter, a file shows the icon of its type (7), 16 px, 6 px from the letter and from
  the name.
- A file that is only partly staged carries the word "partly" after its name, in `--muted`
  at 11.5 px, in both lists.
- A file of a commit ends with its counts of lines, at the right of the row: "+12 −3", in
  `--muted` at 11.5 px, tabular figures, "binary" for a binary file (9.27). The name keeps
  priority: the folder is cut first, the counts never.
- **The keyboard in a list of files** (the changes, the files of a commit): each list is one stop
  of the tab order, so the lists of the changes (in conflict, unstaged, staged) are one stop each;
  ↑ and ↓ move the current row, Home and End to the first and the last, Enter opens its diff.
  Space stages a file, or unstages it in the staged list; Delete discards its changes, after the
  confirmation (9.10). While the changes are being written, these two keys do nothing. Where no
  action has the key (the files in conflict, the files of a commit), Space opens the row, as Enter
  does.
- The keyboard stays in the list when the file leaves it, on the row that takes its place. When
  the list is left empty, it goes to the next list of the changes, otherwise the previous one.
  With nothing left changed, the panel goes, its commit message with it: the keyboard goes to the
  graph, or to the terminal while the graph is hidden (9.17, 11). The diff of a stash that lies
  over the graph closes then, and gives the keyboard to the row of its stash (9.14). This holds
  for the keys and for the buttons of a row, in conflict too, with the mouse as from the keyboard,
  the ring coming only after a key. "Stage all" and "Unstage all" empty their list too, and their
  button is then disabled: the keyboard of the button, or of a row that left, goes the same way,
  first to the list that received the files, whether "Stage all" came from its button, its
  shortcut or the palette.
- The current row carries the inner ring on the whole row, its buttons included, never cut by the
  list that scrolls. A button whose action has a key is for the mouse, out of the tab order, its
  tooltip saying the key ("Stage (Space)"). The others, those of the files in conflict, follow the
  current row in the tab order, so that every action has a way from the keyboard (11): that list
  is one stop for its rows, then one per button of its current row. The list scrolls and would
  cut the ring of such a button: it is drawn inside it.
- **A long list.** A commit can change 50,000 files, and the changes hold as many. A list of
  files draws only the rows in view, with some above and below, and the current row and the row
  whose diff is open wherever they are: the keyboard and a diff that closes find them. Each row
  keeps its place, 24 px under the one before, and the list keeps the height of all of them: its
  scrollbar says how long it is, and a scroll shows the rows at once. The keyboard goes through
  all the rows, Home and End to the ends of the whole list. A screen reader hears the place of a
  row among all of them, "1,204 of 50,000", not among those drawn.
- **List or tree.** The files of the changes, unstaged and staged, and those of a commit (9.27)
  show as a list, by default, or as a tree. One choice for all of them, kept for every
  repository: "List" and "Tree", a compact choice in segments (9.19), each with its icon, named
  "Changed files" for a screen reader, in the header of "Unstaged" and in the heading line of
  the files of a commit; the setting "Changed files" of the Git page, "List" or "Tree"; and the
  palette, "Show changed files as a tree" or "… as a list". The files in conflict stay a list:
  each asks for a decision, and the buttons of its row are stops.
- **A tree** groups the files under their folders. A folder row: a 14 px chevron, turned down
  when it is open, the folder icon at 14 px and its name, both in `--muted` (3.1), then the
  count of its files at the right, in `--muted` at 11.5 px, tabular figures, before the buttons
  of the row, which keep their place: the counts line up within a list. Its tooltip says its path
  whole, the count of its files, and in a commit the lines they change: "src · 8 files · +12 −3". A file row is that of the list, its name alone, its path in its tooltip. Each is
  24 px high; a level is indented by 20 px, the chevron and its gap (a derived value, not a gap
  of 4.1). A folder that holds one folder and no file is one row with it, "src/lib/git", its
  name cut at its start as a folder is. Folders first, then files, each from A to Z, case and
  accents ignored ("é" sorts with "e"), two names that differ only by them in the order of their
  characters.
- **The folds.** A folder folds and unfolds with a click on its row, Enter or the arrows. A
  folded folder stays folded across a refresh, a stage, a commit, and a turn through the list,
  as long as it stays in its list; one that leaves its list, and one that comes into it, open unfolded: what will be
  committed is never hidden by a fold made elsewhere. The lists of the changes keep their folds
  for the tab; the files of a commit open unfolded, and their folds go with the commit, however
  many they are. Opening a diff unfolds the folders of its file, and so does giving the keyboard
  back to a row from elsewhere, from the conflict editor in either window (9.26); folded again, the
  folder takes the selection of the file whose diff is open, which is never lost behind a fold.
- **The keyboard in a tree** is that of a list of files, with that of the branch list: ↑ and ↓
  go from row to row, folders included, Home and End to the ends, Page Up and Page Down by a
  page of rows, the current row staying in view (in a list too); → unfolds a folder, or goes to
  its first row; ← folds it, or goes up to its folder, from a file too; Enter opens a file,
  folds or unfolds a folder. Space and Delete act on a folder as on a file, on all its files:
  stage, unstage, discard after the confirmation (9.10); where no action has the key (a
  commit), Space folds or unfolds it. A folder row shows the buttons of its files, on hover and
  on keyboard focus, their tooltips saying what they take: "Stage 5 files in src/lib/git
  (Space)". A folder that leaves with its last file gives the keyboard to the row that takes
  its place, as a file does; a fold that hides the current row gives the ring to the folder. A
  folder says whether it is open (`aria-expanded`).
- **A list inside a dialog** (the keys of "Manage keys…", the commits of an interactive
  rebase) is made of plain rows: no border and no background of their own, since a framed row
  inside a dialog would be a card in a card (6). The rows are separated by a `--line` line: on
  `--raised`, `--line-soft` does not show in dark. A form that opens under the list ("Generate
  key") is separated from it the same way. A row that cannot be selected takes no hover
  background. A row being dragged keeps its place in the list at half opacity, while the system
  draws it under the pointer. In the interactive rebase, a commit melded into the one above it
  (squash, fixup) is indented by 24 px, the width of the grip and its gap, and a dropped commit
  keeps its subject, struck through, in `--muted`. Its "Move up" and "Move down" move the row
  with the keyboard; at an end of the list, the button pressed is disabled, and the other one
  of the row takes the keyboard.

### 9.7 Tabs

- The active tab is a small card: `--panel` background, 8 px corners, no frame and no line.
- An inactive tab is `--muted` text on the window background; on hover, a `--hover-side`
  background.
- 30 px high, at least 90 px wide. The name is cut with an ellipsis.
- A terminal that records its log carries the "log" icon, 14 px in `--muted`, between its
  name and its cross, with "Recording log" as tooltip and accessible name
  (9.15). A session whose tunnels listen carries the "tunnel" icon the same way, with
  "2 tunnels listening" (9.15).
- The close cross is visible on the active tab, and on hover on the others. On hover it takes
  a veil of `--ink` at 12%, not a hover token: it sits on a tab that is hovered (`--hover-side`)
  or active (`--panel`), and the veil shows on both, in light and in dark.
- The same goes for the cross of a row that appears on hover, such as a recent repository on the
  start page: `--line` on hover, since it sits on a hovered row. A recent repository removed with
  it gives the keyboard to the row that takes its place, the previous one, else to "Open
  repository…".
- The "+" button follows the last tab: an icon alone, 28 × 28 px, no background at rest and
  `--hover-side` on hover. It stays in view when the tabs overflow. Its tooltip and its accessible
  name say what it opens, with the shortcut: "New local terminal (Ctrl + Shift + N)".
- A tab bar keeps 4 px around its tabs, so that the focus ring is never cut by its scrolling. It
  shows no scrollbar: it scrolls to the tab that matters (below).
  The ring of a tab follows its 8 px corners.
- **The tabs of the comparator** (9.29) carry, after their name, the number of differences as a
  counter (9.5), or the check icon in `--ok`; a name renamed in place takes a field of 24 px in
  its tab (9.3). With eight comparisons, the "+" is disabled, its tooltip saying why (9.1); its
  accessible name still says what it opens, the reason being its description.
- The tabs of the terminals and of the comparator are tab lists: the active tab and its cross
  alone are stops of the tab order, ← and → go to the previous and the next tab, Home and End to
  the first and the last, each opening as it takes the keyboard, which stays on the tabs so that
  the arrows go on (9.15); Enter gives it to the terminal, or to the left text. A click gives
  it to the terminal too, and leaves it on the tab of a comparison (9.29).
- **The IDE.** At the right end of the tab row of the Git module, apart from the tabs, an icon
  alone opens the repository of the active tab in an IDE found on the computer (9.18, "IDE"): the
  icon of the IDE that a click opens, the one used last, else the first one shown, at 18 px in a
  button of 30 × 30 px, no background at rest, `--hover-side` on hover, the press of a button.
  Its tooltip names the IDE in full and the shortcut, "Open this repository in WebStorm (Ctrl +
  Shift + O)"; its accessible name, "Open in WebStorm", the full name too ("Open in Visual Studio
  Code"), as the menu says it.
  - From two IDEs shown, a part of 24 px is joined to its right: a 14 px chevron turned down, as
    on any button that opens a menu (9.1), in `--muted`, named "Choose the IDE" for a screen
    reader, its tooltip "Open this repository in another IDE", which keeps quiet while its menu
    is open (9.9). It opens the menu of the IDEs shown, "Open in Visual Studio Code", "Open in
    WebStorm", each with its icon at 16 px, in the order of the settings, which never changes
    with use; the one a click opens shows its shortcut. The two parts take the hover, the press
    and the ring of the keyboard each on its own; the chevron keeps its hover while its menu is
    open.
  - It is there while the active tab holds a repository, while git works too and while a
    conflict is open: an IDE changes nothing in git, and a conflict may be resolved there. With
    no IDE shown, or on a new tab, it is not there: the palette still has them.
  - The palette has one command per IDE found or added, shown or not, "Open in WebStorm", and
    "Open in the IDE" (Ctrl + Shift + O), which opens the one a click opens, or, with none shown,
    the one used last, else the first; with no IDE at all, "Open in an IDE" is disabled, "no IDE
    found".
  - Opening says nothing more: the window of the IDE is the answer. A failure is an error
    notification (9.11): "Could not open WebStorm", then the reason and what to do, which depends
    on it: a program that cannot be started, "Look again for the IDEs in the “Git” section of the
    settings."; a folder moved, "Open the repository again from where it is now."
- When the tabs overflow, the bar scrolls to the active tab, and to a tab that takes the focus,
  so that it stays whole to the left of the "+", its ring too: the bar keeps 40 px of scroll room
  on its right, the width of the "+" and its margins, and 4 px on its left, the room of the ring
  (derived values, not gaps of 4.1). The "+" covers the
  room on its right with the window background, a flat shadow in `--side` that no one sees as a
  shadow: no tab shows past it.

### 9.8 Cards

- `--panel` background, 14 px corners, no border and no shadow.
- A card scrolls inside itself; its content never goes past its corners.
- The title of a card or of a section is in 12 px, weight 650.
- A column header is separated from the content by a `--line-soft` line.

### 9.9 Context menus

- Floating: `--raised` background, `--line` border, 12 px corners, `--shadow-pop` shadow.
  Between 220 and 380 px wide.
- An item: a 16 px icon in `--muted` in an 18 px column, then the text. 6 px corners. The item of
  an IDE shows its own icon there, in its own colors (7).
- Hover and focus: `--accent-soft` background, and no outline: the background is the marker.
  Only one item shows it at a time. The pointer moved over an item that can be chosen gives it the
  focus; once an arrow key is pressed, the item that has the focus shows it alone, until the
  pointer moves again. A pointer at rest where the menu opens, which has not moved, gives the
  focus to nothing, and the item under it shows no hover: none looks current that is not.
- Opened with the mouse, a menu has no current item: Space and Enter do nothing until an item
  is hovered or reached, and ↓ goes to the first one, ↑ to the last. Opened from the keyboard,
  its first item has the focus, even under a pointer at rest on another.
- A context menu opens from the keyboard too, with the Menu key or Shift + F10 on the element that
  has the focus, or on the current row of a list that keeps the focus (the graph, the branch
  list), when that row is in view: 4 px under that element, on its left edge, its first enabled
  item focused. Escape, or an item chosen from the keyboard, gives the focus back to the element
  that had it, with its ring (11); the mouse (a click outside, the wheel, an item chosen with a
  click) gives it back without the ring, as for the button of a menu. Opened with a right click,
  it gives the focus back the same way to the list that had it, the one holding the row clicked.
  Closed by the window, its focus lost or its size changed, it gives it back as after the last
  gesture. Asked for from the keyboard, the row keeps its ring while the menu is open. A text
  field keeps the editing menu of the engine, to cut, copy and paste, from the mouse and from the
  keyboard, and so does a terminal, from the mouse and the Menu key (Shift + F10, a function key,
  goes to its program, 11); a text selected with the mouse keeps it too, to copy it. Its
  items are those of the engine, in its words. Elsewhere, a right-click that opens no menu of the
  application opens nothing: never the navigation menu of the engine, whose "Back" and "Reload"
  have no place in an application, and would lose the state of the window.
- A destructive action is in `--bad`, last, after a separator. Its hover is in `--bad-soft`.
- A label ends with "…" when the action opens a dialog.
- Keyboard: arrows to move, Home and End to the first and the last item that can be chosen,
  Enter to choose, Escape to close. A disabled item, its content at 45% opacity, is reached by
  the arrows too and shows it is current, but is not chosen: Enter and Space leave the menu
  open. It says why to a screen reader as it is reached, and again when chosen; the mouse reads
  why in its tooltip. From the keyboard, while it is current, its reason shows at the foot of the
  menu, under a `--line` rule as a separator: 12 px in `--muted`, aligned on the labels (32 px
  from the inner edge of the menu, a derived value: the 6 px of an item, its 18 px glyph and the
  8 px gap, not a gap of 4.1), wrapping within the width of the menu, which it never widens. The
  menu grows by that line; near the bottom of the window it moves up to stay inside, and stays
  there until it closes, rather than jump back. The line goes with the item, and as soon as the
  pointer moves. Tab closes it too, as Escape does, the focus going back to
  whoever had it, with its ring: a menu is not a stop of the tab order.
- Appears in `--t-fast`, from the point of the click.
- No scrollbar is drawn over an open menu (9.6).
- A menu may also open under a button, such as "View" in the toolbar (9.2): 4 px below it,
  its right edge on the right edge of the button, and it appears from that corner. Where there is
  no room for it below, as in the foot of the host book (9.15), it opens above, 4 px from it; where
  it would leave the window on the left, its left edge goes on the left edge of the button. It
  always appears from the corner nearest the button. While it is open, the button keeps its hover
  and says so (`aria-expanded`), as "View" does (9.2); a button drawn outside the components, the
  "More" of a conflict (9.26), says it too, closed from the start. Escape, Tab, or a click outside, closes it
  and gives the focus back to the button; after Escape or Tab, the button shows its focus ring.
- While a menu is open, the tooltip of the element that opened it, a row or a button, keeps
  quiet, where it would cover the first items. This holds even when the click came while the
  pointer was still moving, before the tooltip was due.
- An item may recall the shortcut of its action, on its right, drawn as keys (9.12).
- A checkable item (`menuitemcheckbox`) shows or hides something. Its check mark is on the
  right, after the shortcut, 16 px, in `--accent`; its place is kept when the item is unchecked,
  as in a choice (9.19). Choosing it applies at once and leaves the menu open, to change several
  in a row; Space and Enter check it. An item that cannot be unchecked is disabled, and its
  tooltip says why.

### 9.10 Dialogs

- To confirm a destructive action, to enter a few values, to offer a way through when an
  action would be refused ("Stash and switch") or has just been (a force push after a rejected
  push, 9.2), or to confirm a restart of the application, even when nothing is lost (9.23).
  Never for plain information: that is the role of a notification. Never for a setting:
  settings have their page (9.18).
- Floating: `--raised` background, `--line` border, 12 px corners, `--shadow-pop` shadow. 460 px
  wide at most for a confirmation or a few values; a dialog that holds a list or a longer form
  takes the width it needs, up to 760 px: the clone 560 px, the form of a host 600 px (9.21),
  "Manage keys…", the export to `~/.ssh/config`, the preview of an import of hosts and the export
  to a Ramure file 640 px, the interactive rebase 760 px.
- **Place.** Centered across the window, and anchored 11% from its top, as the command palette
  (9.12): when a dialog grows, a result or a question appearing in it, only what is below the
  change moves (9.1, "Hierarchy"). Its height stops 24 px above the bottom of the window: past
  it, its content scrolls, and its last line of buttons stays in view.
- A 15 px title, weight 650: the name of the action ("New branch"). A file is named by its
  name, never its path: "Discard changes to InfraConfig.java?", its folder on a line of the
  text, "In src/main/java/com/araxxe/infra.", which wraps anywhere, a path having no space. A
  word longer than the line wraps anywhere: a title never makes the dialog wider. Several files
  are named by their count, "Discard changes to 7 files?": they are the items of the dialog
  (below), each by its path from the folder they share, which the text names, "In src/lib/git.";
  the warning says what goes, a line each, then how it comes back: "The unstaged changes to 5
  files are removed from your files.", "2 new files will be deleted.", "Undo brings them back,
  until you close the repository, pull, merge or rebase." (9.28). All new, they are deleted:
  "Delete 7 files?", and "Delete".
- The dialog names itself by its title and describes itself by what it says, its facts, its
  text, its warning (`aria-labelledby`, `aria-describedby`): a screen reader that lands on
  "Cancel" hears what is asked (11).
  Explanatory text in `--muted`. When it says several things, each is a line of its own, 4 px
  from the next, as in a warning.
- A warning is a box on a `--warn-soft` background, with an icon. When it warns of several
  things, each is a line of its own, 4 px from the next, so that a line that wraps is not read
  as two.
- **The items** a dialog asks about, such as the names a copy would replace, are a list under the
  title, before the text: one row of 24 px each, the icon of a folder or of the type of a file
  (7), a folder in `--accent` as in a pane, 6 px from the name in `--ink`, in the interface font as in a pane, cut
  with an ellipsis and whole in its tooltip. No box and no hover: the rows are not clicked. Past
  six rows and a half, the list scrolls, the half row saying there is more; it is then a stop of
  the tab order, with its ring, so that the keyboard scrolls it too: what a destructive dialog
  names is never out of its reach.
- **Two versions** of one item are compared in a small table under the title, at the size of the
  text, one row each: where it is, in `--muted`, cut with an ellipsis past 120 px, so that a long
  date still fits, its full path and its host in its tooltip; its size, aligned right; its date,
  in the format of the settings; with tabular figures (3.4). A
  folder has no size, and a date missing is "—". The second row may end with a word in
  `--muted` that compares it with the first.
- A secondary button whose label cannot say all it does may carry a tooltip that does.
- The buttons are on the last line, in the order of 9.1 ("Hierarchy"): "Cancel", then
  the action, at the right.
- Enter triggers the main button; for a destructive action the focus is on "Cancel", and Enter
  cancels. One exception, the delete of the Files module (9.24): the user chose what goes, from a
  selection, and confirms with Enter; the focus is on "Delete", with its ring. Escape cancels. A click on the veil cancels too, when it is pressed and released on
  the veil, not at the end of a drag that started in the dialog; except while an operation runs
  in the dialog, a clone for instance: a stray click must not stop it, Escape and the button do.
  A clone that fails says why under its fields, and the keyboard, dropped by the fields and the
  buttons disabled while it ran, goes to "Clone", as after a refusal with no field (below).
  What was typed in the dialog is lost, without a question.
- A field that takes a file or a program of this machine has "Browse…" beside it, on the same
  line: a small standard button with the folder icon, which opens the picker of the system and
  fills the field; a failure of the picker is said under the field, with what to do ("Open
  with…", 9.24).
- On opening, focus goes to the first field. For a destructive action, it goes to "Cancel", the
  delete of the Files module apart (above), a dialog with no field. An Enter held from what
  opened the dialog repeats: its repeats are ignored, so that it never answers the dialog.
- Tab and Shift + Tab go round the controls of the dialog, from the last to the first and back,
  each with its ring: the focus never leaves it, nor stops on what cannot be seen. This holds for
  every modal dialog, the command palette included, where Tab stays in its field.
- Closed, the dialog gives the keyboard back to what had it before: with its ring after Escape or
  a key, without it after the mouse, a click on "Cancel" or on the veil, even when "Cancel" had
  the keyboard (11). This holds for every modal dialog, the command palette included.
- **An action done in the dialog.** A rename, a new folder or a deletion runs when its button is
  pressed, before the dialog closes, so that what went wrong is said where the user looks
  (9.11). The button says it in "-ing" ("Renaming…", "Deleting…") and cannot be pressed again; it
  lasts an instant and cannot stop halfway, so neither the veil, Escape nor "Cancel" closes the
  dialog meanwhile. A refusal stays in the dialog, with what was typed: under the field it is
  about, in 11.5 px and `--bad`, the field in its error state (9.3), which takes the focus back;
  or, with no field, on the left of the last line, the warning icon before it, the buttons
  staying where they are, and the focus on the main button. Done, the dialog closes. A rename
  opens with the name selected up to its extension.
- A destructive action says what will be lost, and whether it can be recovered.

### 9.11 Notifications

- At the bottom, in the center of the window, 40 px from the edge. Five at most, stacked.
  480 px wide at most.
- **Never for an action done in a dialog.** A modal dialog lays its veil over the notifications
  and makes them unreachable: a click on one falls on the veil and closes the dialog. The dialog
  says the result itself, in its body or on the left of its last line (9.15, "Keys"; 9.21). One
  exception: a dialog that closes once its action is done, which the notification then says, and
  offers to undo when it can (the export to `~/.ssh/config`; the import and the export of hosts,
  9.15); the actions of git apart, which the Undo of the toolbar takes back (9.28): the clean-up
  of branches (9.30).
- Floating: `--raised` background, `--line` border, 8 px corners, `--shadow-pop` shadow.
- The state is carried by an icon in a tinted circle (success, warning, error), not by a
  colored bar on the edge. The circle takes `--tint-letter` of the color of the state (2.7).
- A short title, then the detail, in the code font at 11.5 px whatever it says: the output of
  git as it is, a path, or the reason of a failure with what to do.
- In the title, a word of more than 36 characters, such as the name of a branch or a path, is
  cut inside: its first 24 characters and its last 10 stay, around an ellipsis. The full title
  is in a tooltip, and it is what a screen reader reads. This is the one place where a text is
  not cut on the right. A title that is still too long runs over a second line.
- A notification may carry one action, a small button before its close button: it undoes what
  was just done ("Undo"), or, after an undo, brings it again ("Redo"), or, when an undo is
  refused, is the way out the refusal names ("Revert", 9.28). A click runs the action and closes
  the notification.
- **Its button always does what it says.** The notification of an undo or a redo closes as soon as
  what it offers no longer applies (9.28). When its action only has to wait, its button is
  disabled, and its tooltip says why.
- **A question** is the one other action: a warning that asks about something that waits on the
  user, with the button that answers it, a verb and its object ("Send the changes to staging?",
  "Send changes", 9.24). It stays until it is answered or closed; closing it means "not now", and
  what it asks about stays where it belongs, a row of the card of the transfers. There is one
  question per subject at a time, however often its cause comes back. It takes no focus away.
  When more than five notifications come, the oldest go first, a question last.
- A notification stays for as long as the pointer or the focus is on it; its delay starts again
  when they leave. When what the action undoes was run from the keyboard, the focus goes to the
  button of the action: it is one key away. Not after Ctrl + Z or Ctrl + Shift + Z (9.28): the
  same keys go on through the history, and the focus stays where it was.
- A notification that goes with the keyboard on it, closed, answered, or because what it offers no
  longer applies, gives the keyboard back to where it was before it came to the notification. When
  that is gone or disabled, it goes as to a part just shown, where it was last in it, else to its
  main control; never to nowhere (11). A place disabled only by the action of the button is
  waited for, and every place is looked at again once that action is over: the commit message may be
  gone by then.
- The close button is 24 × 24 px.

| Type | Duration |
|---|---|
| Success | 4.5 s; 9 s when it carries an action |
| Warning | 9 s; a question stays until it is answered or closed |
| Error | Stays until it is closed. |

### 9.12 Command palette

- Floating, centered, 11% from the top of the window, 640 px wide at most.
- A 15 px input. Results as rows (9.6), with the shortcut of each command on the right.
- A row takes an icon of the application, even for an IDE, whose commands take the angle
  brackets (7).
- A shortcut key is drawn like a key: 10.5 px, 4 px corners, a thicker bottom edge.
- Its field has the keyboard as long as the palette is open, and says so by a 2 px line in
  `--accent` under it, in place of its outline (11).
- **The keyboard.** The palette is one stop: Tab does not leave its field. ↑ and ↓ move from one
  command that can be run to the next; Home and End go to the first and the last while the field
  is empty, and move in the text once something is typed, the list scrolled to its very end.
  Enter closes the palette, the keyboard back to what had it, then runs the command, which can
  give it to a field or a text ("Rename comparison", "New comparison", 9.29); Escape closes the
  palette and gives the keyboard back to what had it.
- **The search.** What is typed is cut into words at spaces and at the separators of 9.3:
  "feature/graph" looks for "feature" and "graph", and a separator alone is nothing typed. Each
  word is looked for in the title of a command, then in its other words and in its hint, case
  and accents aside (9.3); a command is listed when every word is found. In a title, its other
  words and its hint, a word starts after any mark that is not a letter or a digit, a separator,
  "(" or a quotation mark, and ends before one ("Force push…"). From the best match to the weakest: the title starts with
  the word; a word of the title starts with it; its letters start words of the title, or follow
  one another there, in order ("nt" finds "New tab", "swm" finds "Switch to main"); it is inside
  a word of the title; one of the other words, or a word of the hint, starts with it. The word
  whole, from the start of a word to its end, counts more than its start. Letters scattered
  inside a word do not match: "main" does not find "New terminal in this repository". A title
  that reads otherwise than what is looked for, "Publish branch" for "Push", has that word among
  its other words.
- **The order.** While nothing is typed, the groups and their rows keep their order. Once
  something is typed, the group whose best row that can be run matches best comes first, then
  the others in the same way, the groups with no row that can be run last; in a group, the rows
  that match best first. For an equal match, the shortest title, the most precise, then the group
  order. So the first row that can be run, the one Enter runs, is the best match among those
  that can be run, whatever its group: "main" puts "Switch to main" first, "pull" puts "Pull"
  above "Pull with rebase". A row that cannot be run stays in its group with its reason, even
  when it matches better.
- When nothing matches, the palette says "No results for “…”", what was typed quoted without
  the spaces at its ends (9.3).
- What a row says on its right, a path, a count or a git command, in the code font (3.1), is cut
  with an ellipsis and whole in its tooltip.
- A command that cannot be run now is shown grayed, at 45%, with the reason on its row, a
  lower-case fragment in `--muted` that is not grayed, so that it reads ("no remote branch",
  "git is working", "nothing to stash"), its longer form, if any, in its tooltip ("cannot be
  reworded here"), as a disabled button says why (9.1); the arrows pass it, and Enter on it, when
  the filter leaves only it, does nothing.

### 9.13 Status bar

- 26 px high, 11.5 px text in `--muted`, on the window background.
- On the left, the branch and the last git command, in the code font. On the right, the
  operation under way, the last fetch and the count of commits, 12 px apart. No timing: they are
  in the command log (below), where who looks for them finds them, and the bar of a tool that
  works does not read as that of a build being measured.
- **When room runs short.** The branch keeps its place, 200 px at most, as in the toolbar (9.2),
  cut beyond with an ellipsis, whole in its tooltip and for a screen reader; the words of an
  operation ("Fetching…", "Switching to main…") keep theirs, 300 px at most. The others give way
  in this order:
  - the last command first, cut with an ellipsis down to 120 px, whole in its tooltip; a shorter
    one stays whole, at the left of its place;
  - then the parts of the right side, from its right end, each hidden whole rather than cut into a
    fragment that says nothing: the count of commits, the fetch text. While the history loads,
    "Loading…" takes the place of the count.
- **The last command** is the last one the user started that changes something, in the
  repository, its index or its working files: a commit, a stage, a fetch, a switch, a revert.
  The reads are not named, nor the automatic fetch: a second after the command that did
  something, they would hide it. That is:
  - the reads an operation runs around its command, and the history, the status and the
    branches read again after it or after a change made elsewhere;
  - the files of the commit just selected, and a diff shown in the diff card (9.14), failed or
    not, which the detail panel and the diff card say;
  - the reads that prepare a dialog or a field: what stands in the way of a switch, the message
    of the last commit when Amend is ticked, the plan of a rebase, the two sides of a conflict,
    the copy kept before a discard;
  - the automatic fetch, which the user did not start, and which the last fetch dates, on the
    right.

  The command log lists them all. Until the user starts one, the button reads "Command log", in
  the interface font, since it is not a command; then its accessible name says what it opens
  before the command: "Command log: $ git fetch --all --prune". A SHA in the command is cut to its
  first 7 characters, the short SHA of the rest of the interface: `git revert --no-edit 1de100d`;
  the tooltip gives the command whole.
- During an operation, the right side starts with the waiting ring and a few words:
  "Switching to main…", "Fetching…", "Undoing…", "Redoing…", or "Working…" when the operation
  has no name of its own.
- **The last fetch** follows, for a repository that has a remote: "Last fetch just now" under a
  minute, then "Last fetch 3 min ago", "… 2 h ago", "… 4 d ago", the time of a fetch made
  elsewhere included (9.18, "Automatic fetch"); "Last fetch failed, 3 min ago" in `--bad`;
  "Automatic fetch every 5 min" while no fetch is known; "Automatic fetch off" when the setting
  is 0. When room runs short, it is the last part of the right side to go, whole, never cut
  (above); its tooltip gives it too.
- **An automatic fetch** shows as a fetch asked for, though the user did not ask for it: the
  waiting ring on the tab and in the status bar, with "Fetching…", and the actions that change
  the repository unavailable until it ends, as during any operation of git (8, 9.2). Showing it
  says why they are. The working bar of the view (8) does not run, nor while the history is read
  again after it: nothing moves across the view without a gesture of the user (1). The actions
  stay unavailable rather than waiting their turn: a fetch may end with the maintenance of git,
  which packs the references, and an action at the same moment would find them locked. It is not
  announced (11). Its failure is said in the status bar only, with no notification: the next
  fetch may succeed, and the user may be offline on purpose. Its tooltip says what to do: "Last
  fetch failed, 3 min ago. Fetch to see why." A fetch asked for shows git's output (9.11).
- **The command log** opens with the timings, "Timings" over them, in the interface font, a
  total in `--ink` at `--fw-strong`, each line with a tooltip that says what it measures:
  - "Graph: git 66 ms · lanes 0 ms · shown in 453 ms", the time of git log, of the layout of the
    lanes, then the whole wait until the graph is shown;
  - "Files: git 54 ms · shown in 180 ms", once the files of the selected commit are shown: the
    time of git, then the whole wait from the request to git until the rows are drawn. The short
    pause before the request, which lets the arrows pass over commits without running git for
    each, is not counted. The line goes when another commit is selected, until its files are
    shown, and when the working changes are;
  - "Scrolling: 8.2 ms a frame, worst 21 ms", after a scroll: the average time between two
    frames, and the 99th percentile.
  Then "Command log · most recent first" and the commands, each with its time. While the
  history loads, the timings wait for it, and the log starts with the commands.
- The command log, which the last command opens over the graph, is a stop of the tab order
  right after its button while it is open, though drawn above it, as a menu follows what opened
  it; its ring is drawn inside its edge, and the keyboard scrolls it. Escape closes it, after a
  menu or a dialog open over it, which use it first, and gives the keyboard back to its button
  when it was in it.

### 9.14 Diff

- Code font, 12 px. Line numbers in `--muted`.
- Of the header git writes above the first hunk, the `diff --git`, `---` and `+++` lines, which
  name the file again, and the `index` line, which gives the SHAs of the two versions, are not
  shown: the header of the card names the file, with its full path in a tooltip. A header line
  that says more stays, in `--muted`: a new or deleted file, a change of mode, a rename, a binary
  file.
- Added line: a background at `--tint-added` of `--ok`, a "+" sign in `--ok`. Removed line: a
  background at `--tint-removed` of `--bad`, a "−" sign in `--bad` (2.7).
- The sign is always there: color alone never says whether a line is added or removed.
- **Its layout**, "Unified" or "Side by side", is a choice in compact segments (9.19) in the header
  of the card, 28 px high, its segments of 24 px as its small buttons, each as wide as its name,
  named "Diff layout" for a screen reader: one stop, on the layout shown, the arrows change
  it. It never shrinks: the hint, then the counts, give way first, and the name of the file keeps
  80 px; when even that does not fit, the header wraps, rather than cut "Close".
- **The keyboard.** A diff opens in the center, to the left of the list of files that opened it:
  in the order of the screen, Shift + Tab reaches it from that list. However it closes, by
  Escape, by "Close", or by itself when its file leaves its list, the keyboard it took away goes
  back to the row that opened it. That row gone, it goes to the row that takes its place in its
  list, otherwise to the current row of that list; the list left empty, to the next list of the
  changes, as for a key in the list (9.6); otherwise to the list of the graph that takes the place
  of the diff, or to the terminal while the graph is hidden (9.17). The ring comes with it
  after a key, not after the mouse (9.9, 11). Escape closes the diff from the diff, from the list
  that opened it, or from anywhere in the repository, a click on a part that takes no focus
  included, but a field that holds text, a menu, a dialog or the command log, which use it
  first: one press does one thing. An empty field lets it through. While the diff lies over the graph, the graph
  is out of the reach of the keyboard (`inert`): Tab never lands on what cannot be seen.
- The header of a hunk, `@@ -1,3 +1,6 @@`, sits on `--bg`, the recessed background, in
  `--muted`: it separates the hunks, and takes neither the color of the selection nor that of
  the accent, which would make it look selected in dark. It is neither hovered nor picked: a
  click on it does nothing.
- The header is a band 28 px high, its text and its button centered in it, with its button or
  without. Side by side, a long header wraps as the lines do; in one column, it scrolls sideways
  with them, its button after it.
- Side by side, a side with no line facing a line of the other is hatched: lines at 45°, 6 px of
  `--muted` at `--tint-void` (2.7) every 12 px, over the card. It says "nothing here", far quieter
  than a line, which keeps the eye (2.4). Its strength is a token; its angle and its pitch are the
  pattern itself, written in the component as here.
- In the diff of a modified file, in the working tree or in the index, the header carries, 12 px
  after its text, "Stage hunk" or "Unstage hunk": a small standard button (9.1) in the interface
  font and `--ink`, always shown, since a hunk is staged whole without picking its lines. It is disabled
  while git works. Its accessible name numbers the hunk: "Stage hunk 2". The lines scroll and
  would cut its ring: it is drawn inside it (9.6). A diff of a commit or of a stash, the diff of a file added, deleted, renamed or
  not tracked, and a diff too long to be shown whole, have none: their lines cannot be picked
  either.
- A line picked to be staged on its own has a stronger tint, `--tint-line-pick` more, and its
  sign in bold; a line hovered to be picked takes `--tint-line-hover` more (2.7). No colored
  bar on its edge.
- A screen reader hears the area of the lines by its name, "Lines of report.pdf", its keys in its
  description, and each line the keyboard cursor reaches: "Added line 12, picked: …" (11).
- From the keyboard, the lines behave like a list (9.6): ↑ and ↓ move from one changed line to
  the next, Home and End go to the first and to the last, with the inner ring on the line; Space
  picks the line, or lets go of it; Shift with any of these keys extends the choice; Enter
  stages what is picked, or the whole hunk when nothing is. A line of the diff is a band across
  the card: its ring has square corners.
- **The lines picked stay picked**, and the keyboard cursor stays on its line, while their diff
  stays open and reads the same: staging, unstaging or discarding another file does not touch them.
  A diff that changed, by the lines just staged for instance, starts again with no line picked, as
  does one opened again.
- When only one half of a modified line is picked, the removed line or the added one, a warning
  says so under the lines: a box on a `--warn-soft` background, with the warning icon and a
  button that picks the other half. It sits under the lines so that they do not move while they
  are being picked. Two lines count as one modified line when they look alike; it holds for both
  layouts, and when lines are taken out of the index.
- **Lines picked and not staged yet** are said in the commit box, under the message, where the
  eye goes before "Commit", with the button that stages them beside the sentence, or under it
  when the panel is too narrow for both: "Stage 1 line", a small ghost button, which does what
  "Stage 1 line" above the diff does. While nothing
  is staged, the sentence takes the place of "Nothing is staged…", in `--muted`, since staging
  them is the step to do: "1 line picked, not staged yet.". When something is staged, or the last
  commit is amended, "Commit" would leave them out: the sentence says so in `--warn`, with the
  warning icon, above what else is missing: "2 lines picked are not staged: they will not be in
  the commit.". The button shows beside these sentences only. Once it has staged them, it goes
  with its sentence, its step done, outside "The button just pressed does not move" (9.1), and
  the keyboard goes to the message. Lines picked to be taken out of the index say nothing there:
  they are in the commit already.
- **What is said under the message** of the commit box, the lines picked and what is missing to
  commit, describes the message and "Commit" for a screen reader (`aria-describedby`), as the
  notes of a reworded commit do (9.25): "Commit" is disabled while something is missing, so Tab
  does not reach it, and the message is where the keyboard is.
- **The force push of an amend**, when the last commit is already on the remote (9.25), is said
  under "Amend last commit" as soon as it is ticked. It is announced as it comes (11), not again
  when the panel is only drawn again. It also describes the message and "Commit", before what is
  said under the message.
- **The message takes what is typed while git works**, an automatic fetch included (9.13). It is
  locked only from its own commit to the history read again after it, as a reworded message is while
  it is saved (9.25), and nothing is said under it then: the lists are still those of before. During
  the rest of what git does, what is said under it stays, so that nothing moves under the hands, and
  when the branch moves, by a pull or a commit made in a terminal, the panel stays, with the keyboard
  in it. "Commit" waits for git, as every action does. When nothing else is missing, its tooltip says
  so, "Git is working: wait for it to finish.", and Ctrl + Enter brings the sentence under the message
  (9.1). It goes once git has finished: it answered a key, and would be wrong from then on.

### 9.15 Terminal

- `--term-bg` background, `--term-ink` text, code font at 13 px.
- The colors a program asks for are those of section 2.6: they change with light and dark and
  with the color theme, at once, in the open terminals too.
- **The area of the terminal is a well** in its card, as a field is (6): 8 px from the edges of
  the card and from what is above it, a 1 px `--line` border, corners of `--radius`, on
  `--term-bg`. Its edge stands apart from the card and from the window even where `--term-bg` is
  close to their backgrounds, as in dark. The panels of a session ("Unknown server", "Connection
  lost") sit in it, in the colors of the app, with the corners of the well, 8 px, which contains
  them (5).
- **Terminal colors**, a setting (9.18): "Like the app", the default, or "Always dark". Always
  dark, the area of every terminal, of the SSH module and of a repository (9.20), takes the dark
  tokens of the color theme, `--term-bg`, `--term-ink`, the sixteen colors of 2.6, the cursor and
  the selection, whether the app is light or dark; its border stays that of the app. The header,
  the tabs, the search and the panels of a terminal stay in the colors of the app. The choice
  applies at once, to the open terminals too.
- Terminal tabs follow the rule for tabs (9.7).

**A local terminal.** The shell of the user on their own machine (PowerShell on Windows, the
`SHELL` of the user on Ubuntu), in their home folder, or in a folder of the Files module opened
by "Open terminal here" (9.24). It is a tab of the SSH module, with the same
terminal, colors, search and resizing as a session. A repository has local terminals of its
own, under its graph (9.20).

- Opened by Ctrl + Shift + N or "New local terminal" in the palette, from either module (the
  SSH module is then shown); by the "+" after the last tab (9.7); from the empty screen of the
  module, by "Open local terminal", next to "Add host…"; and from a pane of "This machine" in the
  Files module, by "Open terminal here" (9.24).
- Its tab carries the "computer" icon instead of the dot of a host (7: the computer means
  "local"), and its tooltip and accessible name say "Local terminal". Its title is "Terminal",
  then "Terminal 2", "Terminal 3", the smallest free number.
- Its header has the same height as that of a session: the computer icon, "Local terminal" in
  weight 650, the name of the shell in the code font and `--muted`, and "opened in" with its
  starting folder. No "Disconnect": the cross of the tab closes it.
- A shell that is left closes its tab: `exit` or Ctrl + D, whatever the exit code, which is only
  that of the last command. The tab stays when the shell cannot start, is stopped by a signal, or
  stops on an error before anything was typed in it: its text stays under the veil, and the
  panel says "Shell stopped", the exit code, the signal or the reason, what to do, and offers
  "Restart" (main button) and "Close tab". A signal is named as the system names it
  ("Killed"), like the output of git. A local terminal is never "reconnected": it is
  started again.
- Closing the tab of a local terminal stops its shell, and the program that runs in it. When a
  program runs there, other than the shell, a dialog asks first (9.10): "Close this terminal?", "A
  program is running in this terminal. It will be stopped and its output lost.", with "Cancel",
  which has the focus, and "Close terminal", a danger button. A shell waiting at its prompt closes
  without a question.
- Closing the window asks the same way when a program runs in a local terminal, here or under a
  repository (9.20), or when anything listed below would stop or stay: "Quit Ramure?", and
  "Quit". The text agrees with the number of terminals:
  "Programs are running in 2 terminals. They will be stopped and their output lost." It also says
  what else would stop or stay, each on a line of its own (9.10): the connections open through
  the tunnels of SSH sessions (below, "Tunnels"), a transfer of the Files module, the choices not
  saved in a conflict editor (9.26), a change not sent of a file opened elsewhere, whose copy
  stays (9.24).
- On Windows, the application cannot tell whether a program runs. The tab of one terminal, which
  the user is looking at, closes without a question; closing the window, or the tab of a
  repository, asks as soon as a shell is open: "A terminal is open…".
- A stopped local terminal shows its icon in `--faint` on its tab, as a closed session shows a
  gray dot; its tooltip and accessible name then say "Local terminal stopped".
- Whenever a panel appears over a terminal, connection lost or ended, shell stopped, unknown server
  or changed fingerprint, the focus goes to its main button, or to its first one: the terminal
  under it is out of the reach of the keyboard as of the mouse. A panel that asks for a secret
  gives it to its field. A panel is not a dialog: Tab leaves it for the tabs, the rail and the
  book, which stay at hand while a connection is down. Under a repository, where the state of
  the shell is a strip and the terminal stays usable, the rule is that of 9.20.

**Leaving a terminal from the keyboard.** A terminal keeps most keys for the shell, Tab,
Ctrl + K and Ctrl + , included; it lets through the shortcuts with Shift or Alt and the
function keys (11), and two more, Ctrl + Page Down and Ctrl + Page Up. Four shortcuts of the
SSH module serve to leave it: Ctrl + Page Down and Ctrl + Page Up go to the next and the
previous tab, as in the terminals of the system, Ctrl + Shift + W closes the tab, as its cross
does (a program that runs in a local terminal asks first, and so does a session whose tunnels
carry open connections; any other session is closed at once), and
Ctrl + Shift + H gives the keyboard to the filter of the host book, with its ring. They are the commands "Next terminal tab", "Previous terminal tab",
"Close terminal tab" and "Go to the host book" of the palette, which Ctrl + Shift + P opens from
a terminal.

**Search.** Ctrl + Shift + F, or "Search the terminal" in the palette, opens a search bar
in the terminal of the current tab.

- The bar is a strip under the header of the session, on `--panel`, with a `--line-soft`
  separator: it pushes the terminal down and never hides its text.
- From left to right: a filter field (9.3), 240 px wide, whose hint is "Search the terminal";
  the count of results, in 11.5 px, `--muted`, tabular figures ("3 of 12", "No results"); two
  buttons made of an icon alone, "Previous result" and "Next result";
  two toggles, "Aa" for the case and ".*" for a regular expression, small ghost buttons that
  take an `--accent-soft` background and an `--accent` border when pressed, their text staying in
  `--ink`; and a close button.
- The search runs as the user types. Enter goes to the next result, Shift + Enter to the
  previous one. Escape, from anywhere in the bar, closes it and gives the keyboard back to the
  terminal. Ctrl + Shift + F while the bar is open brings the focus back to its field.
- Every result has a background of the accent at 30% over `--term-bg`; the current one has an
  `--accent` border too. Both are marked in a thin margin on the right of the terminal.
- A regular expression that is not valid turns the field to its error state, border and halo in
  `--bad`, and the count says "Invalid expression", announced at once (`role="alert"`). In
  this bar the message stands beside the field rather than under it: the bar is one line high.

**Connecting.** The wait shows at once, where the user has just acted and where the terminal
will be. It lasts until the session is open, has failed, or asks for something (a fingerprint, a
password).

- On the row of the host in the book, the address gives way to the waiting ring (8) and
  "Connecting…", in `--muted`. The row keeps its height. It follows the session, not the
  terminal: it shows on the click, before the tab has appeared.
- On the tab and in the header of the session, the ring takes the place of the dot, in the same
  place: the title does not move. The header says "connecting…" beside it. On the tab, where no
  word stands beside it, the ring carries the name of the state, "Connecting", as the
  dot does.
- Over the terminal, the panel says "Connecting to deploy@server…", with the ring. The address of
  the host, there and in the header, follows the rule of 9.21.
- When a lost connection is being opened again, the row says "Reconnecting…" the same
  way; the tab and the header keep their dot, which blinks in `--warn` (below), and the header
  says "reconnecting…" during a try.
- A connection that fails says why in plain words when the reason is known, as below.

**An unknown server.** A server that is not in `known_hosts` stops the connection: a panel over
the terminal, "Unknown server", shows its fingerprint in the code font, with "Trust and
remember", "Trust this time" and "Cancel". Remembering it adds one line at the end of
`known_hosts`, as OpenSSH does, and only if the key is not there yet. If the file cannot be
written, the session opens all the same: its header says "fingerprint accepted for this session",
and a warning notification says "The fingerprint could not be remembered", then why and what to
do: in plain words when the cause is known (access denied, a read-only or full disk, a folder or a
file in the way), "Access denied. Check that the file is not read-only…", otherwise the text of
the system as it is; the test of the host form says it in its result line instead (9.21).
"Trust this time" holds for the tab: its reconnections, on their own or with "Reconnect", do not ask
again while the server presents the same fingerprint. Another fingerprint asks again, and so does
a new tab on the same host.
A fingerprint that has changed blocks the connection, and names the line of `known_hosts` to look
at.

**Secrets.** A password or the passphrase of a key is asked for by a panel over the terminal: its
title says what is asked ("Password for deploy", "Key passphrase"), a line in
`--muted` says for what, and the field is a password field, which takes the keyboard when the
panel shows.

- **Keeping it.** Under the field, a checkbox (9.3): "Remember in the system keyring". It
  is unchecked when the panel first shows, and keeps the choice of the user when the secret is
  refused and asked again. The keyring is that of the system: the Credential Manager on Windows,
  the Secret Service (GNOME Keyring, KWallet) on Ubuntu. The secret is kept only once it has
  worked.
- **Without a keyring**, nothing is offered, and a line in `--muted` says so in place of the
  checkbox: "The system keyring does not respond: this password will be asked for every time you
  connect.", or "… this passphrase will be asked for every time you connect."
- **A secret that is refused** puts the field in its error state (9.3): a `--bad` border, and
  the reason under it, in 11.5 px, announced at once.
- **A secret that is kept is used without a question.** The header of the session says where it
  came from: "password from the keyring", "key id_ed25519, passphrase from the keyring".
- **The password of an FTP host** (9.21) is kept apart from that of SSH, and that of plain FTP
  apart from that of FTPS: a password kept for TLS is never sent in clear. Changing the encryption
  of a host to "None" asks for its password again.
- **A kept secret that is refused is forgotten**, so that it is not offered to the server a
  second time, and the panel asks again, with the reason under the field: "The server refused
  the remembered password. It has been forgotten."
- **What a secret belongs to.** A password belongs to an account on a server (user, address,
  port): two hosts of the book on the same account share it. Changing the user, the address or
  the port of a host never carries its password to the new account: the password of the old one
  is forgotten, unless another host uses it. A passphrase belongs to its key file, and is good
  for every host that uses that key.
- **Seeing and forgetting.** The form of a host shows what is kept for it (9.21). "Manage
  keys…" says, under a protected key, "Its passphrase is kept in the system keyring.", with
  "Forget passphrase" under the sentence, a small ghost button whose
  accessible name names the key. Deleting a host forgets the password of its account, unless
  another host uses it, and the confirmation says so: "… neither can be recovered."
- **A secret is never shown or written**: not in the host book, not in a notification, not in
  the header. If the keyring refuses to keep one, a warning notification says "The secret could
  not be kept" and why; the session stays open.

**Keys.** "Manage keys…" lists the keys of `~/.ssh` that have their `.pub`. They stay there:
Ramure keeps no copy of them. Its last line, at rest: "Close", "Import key…", "Generate key",
all standard, since no action is expected more than the others (9.1).

- **Generating** opens a form in the dialog, under the list (9.6). Its "Cancel", or the key
  created, closes the form, and the keyboard goes to "Generate key". A key that cannot be
  created says why under the form, and the keyboard goes back to "Create key".
- **Importing** opens the file picker of the system, "Choose a private key". The key is copied
  into `~/.ssh` under the same name, readable by its owner only, with its public key: the `.pub`
  beside it, or the one the private key carries. A PuTTY key (`.ppk`) without a passphrase is
  converted to the OpenSSH format, which `ssh` reads; one with a passphrase is refused, with the
  way to export it from PuTTYgen. Nothing is ever overwritten.
- **The result** sits on the left of the last line, before the buttons, in 11.5 px, never in a
  notification (9.11). Success: the check icon and the sentence in `--ok`, "Key imported:
  ~/.ssh/id_portable", "Key created: ~/.ssh/id_ed25519_2", "Public key of id_portable copied,
  ready to paste on the server or your Git host.", announced as a status.
  Failure: the warning icon and why and what to do in `--bad`, announced at once: "This is a
  public key: choose the file without “.pub”.", "A file named “id_ed25519” already exists in
  ~/.ssh: rename the key before importing it." The line stays until the next action. It wraps
  under itself while the buttons stay at the top of the line: they do not move (9.1). A key
  imported or generated takes its row in the list, in the order of the names: the list grows by
  one row and pushes the last line down with it, since what the action produced is that row.

**Importing and exporting hosts.** So that a list of servers can be handed to someone, or brought
from another tool. Two small standard buttons in the foot of the book, "Import hosts" and "Export
hosts", each open a menu (9.9), above them since the foot is at the bottom of the window; "Manage
keys…" follows them. A button that opens a menu ends with a 14 px chevron turned down, in
`--muted`, not with "…" (9.1).

- **"Import hosts"**: "From ~/.ssh/config", which adds at once the hosts of that file whose name
  the book does not have, in the group "Imported from ~/.ssh/config", a notification counting
  them; "From a Ramure file…", "From FileZilla…" and "From PuTTY…", which open the picker of the
  system, "Choose a file of hosts", "Choose a FileZilla export" (its File, Export, or its
  `sitemanager.xml`), and for PuTTY "Choose an export of the sessions of PuTTY" on Windows (a
  `.reg` export of `HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions`), "Choose the folder
  of the sessions of PuTTY" on Linux (`~/.putty/sessions`, a file per session); then the preview. **"Export hosts"**: "To ~/.ssh/config…" and "To a Ramure file…". The
  menu of a host has "Export to a Ramure file…" too, for that host. An empty book offers "Import
  hosts" beside "Add host…", with the same menu: "No hosts. Add one, or import them from
  ~/.ssh/config, a Ramure file, FileZilla or PuTTY."
- **A file of Ramure** holds what the book keeps of each host: its name, address, port, user, the
  way it signs in and its key, group, tags, color, startup command, default folder, bastion, log
  and tunnels.
  Never a secret: no password, no passphrase. A key under `~/.ssh` is written `~/.ssh/name`, which
  means the same on another machine. It is a JSON file.
- **The preview of an import**, a dialog of 640 px: its list and its last line show once the file
  is read, so that its buttons never change under the pointer. Its title names the source, "Import from a Ramure file";
  its sentence says what Ramure does: "Ramure adds the hosts you check to the book. A host of the
  book is never changed or deleted." Then a list inside a dialog (9.6), as in the export below,
  "Check all" heading it when more than one row can be checked: a row per host, a checkbox, the
  name it takes, its state in words, and under them a line in 11.5 px. "Added", checked, with what
  it is in the code font, `deploy@10.0.0.9 · port 2222 · key ~/.ssh/id_ed25519`, the key said "not
  found on this machine" when it is not there, "SSH agent and default keys" without a key,
  "password asked when you connect" for a password. "Added as web (2)", checked: its name is taken by
  another server, in the book or earlier in the file, and its line says by which, `web is
  deploy@10.0.0.9 in the book · this one is root@10.0.0.1`, or `web comes twice in the file · this
  one is root@10.0.0.1`; both are kept, since replacing a host
  would lose its color, its tunnels and its startup command. "Same server", unchecked: the book
  reaches the same user, address and port under another name, "Already in the book as
  “staging”.". "Not imported", the warning icon in `--warn` in place of the checkbox, with why in
  `--muted`. The hosts already in the book under the same name and at the same address are not
  listed: a line in `--muted` under the list counts them, "3 hosts are already in the book." The
  encryption of an FTP host does not count: it is a setting of the host, not another server, and
  an import never changes a host of the book.
- **From FileZilla**, an SFTP or FTP site becomes a host, in the group "Imported from FileZilla",
  its "Default remote directory" as its default folder (9.21) when it is a Unix path: one of
  another kind of server, DOS or VMS, does not come. An FTP site keeps its encryption,
  explicit, implicit or none; one where FileZilla uses TLS "if available" comes with explicit TLS,
  never in clear without a word: a server that has none says so when connecting, and what to
  change (9.21). Its line reads as in the book, "ftps://u123@ftp.mysite.com · password asked when
  you connect", "anonymous" in place of the password for a site without an account, with "not
  encrypted" last for plain FTP. A site of another kind, S3 or WebDAV, is "Not
  imported", "This protocol is not supported: Ramure opens SSH, SFTP and FTP.". A key file
  of PuTTY (`.ppk`) without a passphrase is converted into `~/.ssh` as its host is added, as
  "Import key…" does (Keys, below), its line saying so, "key id_prod.ppk, converted to
  ~/.ssh/id_prod", and a line under the list counting those of the rows checked, "2 keys are
  converted into ~/.ssh, as their hosts are added."; nothing is overwritten. A key with a
  passphrase, a key not on this machine, or whose name `~/.ssh` already has, does not come: its
  host is added without it, on the SSH agent and the default keys, its line saying why and what to
  do, a label quoted as in a sentence (12): "without its key: id_prod.ppk has a passphrase; export
  it from PuTTYgen, then import it in “Manage keys…”", "without its key: C:\keys\id.ppk is not on
  this machine; SSH agent and default keys", "without its key: ~/.ssh/id_prod already exists;
  import id_prod.ppk in “Manage keys…” under another name". A site whose password is read says
  "password found in the file". Once added, the notification says the keys converted in its
  detail, "1 key converted into ~/.ssh."; a key the conversion refused, a warning notification,
  "1 key not converted", the host and the reason in its detail. A password that
  FileZilla kept in clear is kept only if asked: "Remember the passwords found in the file in the
  system keyring", a checkbox under the list, unchecked at first, is the only way a password found
  in a file is kept, and only in the keyring (Secrets, above); unchecked, it is asked when
  connecting. A password the keyring refuses gives the warning of Secrets, "The secret could not be
  kept", with "The system keyring refused 1 password: Ramure will ask for it when connecting.". A
  password kept under the master password of FileZilla cannot be read: it is asked when
  connecting. A file that is not a FileZilla export says, in place of the list, "This is not a
  FileZilla export: in FileZilla, use File, then Export, and choose the file it writes."
- **From PuTTY**, an SSH session becomes a host, in the group "Imported from PuTTY", its name as
  PuTTY shows it ("Web prod" for `Web%20prod`); its "Default Settings" are not a server. A Telnet,
  serial, raw or rlogin session is "Not imported", "A telnet session: Ramure opens SSH only.", as is
  one reached through a proxy, "Reached through a proxy: Ramure cannot connect through one yet.".
  Its key goes as a key of FileZilla does. PuTTY keeps no password. On Linux, the folder picker
  opens in `~/.putty/sessions` when it exists. A file that is not an export of PuTTY says, in place
  of the list, "This is not an export of the sessions of PuTTY: in regedit, export
  HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions, then choose that file."; a folder with
  none, "No sessions of PuTTY in this folder: choose ~/.putty/sessions."
- **Its last line**: "Cancel", then the main button, which counts what it adds, "Import 12
  hosts", disabled with nothing checked, the left of the line saying why, "Check at least one
  host.", as in the export. A file that is not one of Ramure says so in place of the list, "This is
  not a file of hosts exported by Ramure.", and one whose hosts are all in the book, "All these
  hosts are already in the book.", a file with none, "No hosts found in this file.", with "Close";
  rows that cannot be imported only, "None of these hosts can be imported." on the left of the
  last line. Once added, the dialog closes and a notification counts them, "12 hosts imported".
- **Exporting to a Ramure file**, a dialog of 640 px, "Export to a Ramure file": "Ramure writes the
  hosts you check into a file you can hand to someone. Passwords and passphrases are never
  written.", then "The file holds names, addresses, users, key paths, groups, tags, colors, startup
  commands, default folders and tunnels." The rows, in the order of the book, under the headers of their groups: a
  checkbox, the name in weight 650 and the address under it in the code font (9.21); the header of
  a group has a checkbox that checks its hosts, partly checked when some are (9.3), and "Check all"
  heads the list; both act on the hosts the filter shows, the button counting all those checked.
  The header of a group is as in the book: its name in `--muted`, 12 px, weight 650. All are checked at first; opened from the menu of a host, that host only. A
  filter field (9.3) heads the list from 9 hosts on. The last line: "Cancel", then "Export 12
  hosts…", which opens the "Save" picker of the system with a name proposed after what is
  exported, `ramure-hosts_2026-11-24.json`, or `web-prod_2026-11-24.json` for one host. Once
  written, a notification says "12 hosts exported", with the path of the file in its detail.

**Exporting to `~/.ssh/config`.** So that a host of the book opens with `ssh <name>` too, in a
terminal or in any tool that reads that file. "To ~/.ssh/config…", in the menu "Export hosts" of
the foot of the book, opens a dialog for every host; "Export to ~/.ssh/config…" in the menu of a
host opens it for that host alone. It is an export done when asked,
never a synchronization: nothing is written before the dialog has shown what will change.

- **The dialog**, "Export to ~/.ssh/config", says what Ramure does: "Ramure adds or updates these
  hosts. The rest of the file is left untouched, and the old file is copied to
  ~/.ssh/config.ramure.bak." Then a list inside a dialog (9.6), one row per host to add, to change
  or that cannot be exported: a checkbox, the name, its state in words, and under them a line in
  11.5 px. "Added", with what will be written, in the code font: `deploy@10.0.0.9 · port 2222 · key
  ~/.ssh/id_ed25519`. "Changed", with only what changes, in the code font: `Port 22 → 2222`. "Not
  exported", in `--warn` with the warning icon in place of the checkbox, with why and what to do, in
  `--muted`. The "Added" and "Changed" lines detail what will be written in the file, field by
  field, hence their own notation: the address of 9.21 is for reading a host, these lines for
  checking an entry before it is written. The hosts already up to date are not listed: a line in
  `--muted` under the list counts them, "3 hosts are already up to date in the file." A detail line
  wraps rather than being cut: what changes and why are read whole. The list and the last line show
  once the file has been read, at once: their buttons never change under the pointer.
- **Checked at first**: the hosts to add. The hosts to change are not, since the file may have
  been edited by hand, and a sentence under the text says so: "A changed entry keeps the version
  of the file until you check it." Opened from the menu of a host, its row is checked. "Check
  all" heads the list when it has more than one row to check. Enter on a
  checkbox exports, as Enter in a field does.
- **What is written**: only HostName, User, Port and IdentityFile, in the block `Host <name>` of
  the host, each line keeping its indentation and the spelling of its keyword; a missing line is
  added at the end of the block, and a new block before `Host *`, since for ssh the first value
  found wins. Nothing is ever deleted. A host whose name has a space or a pattern character, that
  goes through a bastion, or whose name shares its `Host` line with others, is not exported. A
  host with a password is exported without a key: the password is never written.
- **The last line**: "Cancel", then the main button, which counts what it writes, "Export 2
  hosts". With nothing checked it is disabled, and the left of the line says why, as its tooltip
  does: "Check at least one host."; Enter all the same turns the sentence to `--warn` with the
  warning icon, announced. When every row is "Not exported", the left of the line says "None of
  these hosts can be exported." and the line has only "Close". An empty book says "No hosts:
  nothing to export." With nothing to export, the list gives way to one sentence, "All hosts
  are already up to date in ~/.ssh/config.", and the line has only "Close".
- **The result.** A failure is said on the left of the last line, with what to do, the dialog
  staying open (9.11); while it writes, the main button says "Exporting…", and neither a click on
  the veil, Escape nor "Cancel" closes the dialog: a write cannot be stopped halfway, and lasts
  an instant (9.10). Once written, the dialog closes and a notification says "2 hosts exported
  to ~/.ssh/config", with the copy of the old file in its detail and "Undo", which puts the old
  file back, unless it has changed since. One host gives "vps exported to ~/.ssh/config"; a file
  that did not exist gives "~/.ssh/config was created." in the detail. Undoing says
  "~/.ssh/config is back as it was before the export", or "~/.ssh/config was removed" for a file
  the export had created; when it cannot, an error notification says why. When the export was
  started from the keyboard, the focus goes to "Undo" (9.11).

**The log of a session.** What a terminal showed, kept in a text file beyond its 5,000 lines
and after its tab is closed. Only what is shown is written, never what is typed on its own: a
password typed without echo is not in it.

- **On demand**: "Record log", a small ghost toggle (9.1), in the header of the session before
  "Disconnect", at the right of the header of a local terminal; and in the palette, "Record
  terminal log", which becomes "Stop terminal log" while it records. Its tooltip says "Record
  what is shown, and what follows, in a text file.", and while it records "Stop recording: the
  file stays.": a log started during a session begins with what the terminal shows already. A
  shortcut can be given to it in "Keyboard shortcuts" (9.18); it has none by default.
- **For every session of a host**: the checkbox of its form, "Record a log of every session"
  (9.21). The session opens recording. The toggle stops that session only: the next one
  records again.
- **While it records**, the toggle is pressed; the header says "recording log", in `--muted`
  like its other words, its tooltip giving the path of the file; the tab carries the "log"
  icon (9.7). No color of its own and no animation: `--bad` is for errors (2.3), and nothing
  loops (8). While a lost connection is being retried, the log keeps recording: it goes on in
  the same file as soon as the session is back.
- **Stopping**, with the toggle or the palette, closes the file, and a notification says "Log
  saved", the path in its detail. Closing the tab, or the end of the session, closes it too,
  without a question: nothing is lost. Then the header says "log saved", in `--muted`, its
  tooltip giving the path, until a log starts again or the tab opens a new session. After a lost
  connection comes back, by itself or with "Reconnect" (9.15, "A lost connection"), the same file
  goes on, after the line "— connection lost, resumed at 11:07 PM —". A session that ended by
  itself or by "Disconnect" is over: reopened in the same tab, it is a new session, with a new
  file when its host records every session. A log that cannot be opened does not stop the
  session: a warning notification says why and what to do ("Access denied. Choose a folder your
  account can write to in the settings."), or gives the text of the system when the cause
  is not known.
- **The file**: one per session, named after the host, the date and the time,
  `test-server_2026-11-11_23-05-12.log` (`local-terminal_…` for a local terminal; a character that a
  file name cannot hold becomes "_"), in the folder chosen in the settings (9.18),
  `Documents/Ramure/Logs` by default, or `Ramure/Logs` in the home folder when the system has no
  Documents folder. Its first line: "Log of test-server, started Nov 11, 2026 at 11:05 PM". The
  control sequences are removed, a progress bar keeps its last state, and the display of a
  full-screen program (vim, htop, less) gives way to one line, "[full-screen display omitted]". On
  Linux, only its owner can read it.
- **The header gives way.** Its words are cut with an ellipsis before its buttons, which stay in
  view down to a window 1000 px wide, and their tooltip gives them whole (3.4). The header speaks
  in `--muted`; its buttons keep the text of a button, in `--ink`.
- The terminals of a repository (9.20) have no header: they do not record a log yet.

**Tunnels.** A tunnel carries connections through the SSH connection of a session, to reach a
service that only one side can see. Three kinds, named with the words and the flag of `ssh`:

| Kind | What it does | Its summary |
|---|---|---|
| "Local forward (-L)" | A port of this machine reaches a host and a port as the server sees them. | `localhost:5433 → localhost:5432` |
| "Remote forward (-R)" | A port of the server reaches a host and a port as this machine sees them. | `server:8080 → localhost:3000` |
| "SOCKS proxy (-D)" | A port of this machine is a SOCKS5 proxy that goes out through the server. | `localhost:1080 (SOCKS)` |

- **Where they come from.** The tunnels of a host are defined in its form (9.21) and start with
  each of its sessions, unless "Start with the session" is unchecked. A tunnel added during a
  session lives for the time of the session, unless "Keep on this host" is checked.
- **On this machine**, a tunnel listens on `localhost` only, in IPv4 and in IPv6, unless "Let
  other machines connect" is checked in its form.
- **The toggle.** In the header of the session, before "Record log": "Tunnels · 2", a small ghost
  toggle (9.1) that shows and hides the strip of the tunnels, the count in tabular figures. It is
  there in every SSH session from its first connection on, so that a first tunnel can be added
  with the mouse: with no tunnel, it says "Tunnels". It stays while the connection is retried:
  "Add tunnel", "Start" and "Retry" still work then, and the tunnel waits for the connection.
  When a tunnel has failed, the toggle takes the warning icon, and its tooltip says why.
- **The strip** sits under the header, on `--panel`, with a `--line-soft` separator: it pushes
  the terminal down and never covers its text, as the search bar does. One 28 px row per tunnel,
  then a small standard button "Add tunnel", whose form opens in place, as in the host form
  (9.21); past five rows, the strip scrolls.
- **A row**, from left to right: the state, an icon and words, never a color alone: "Listening"
  (check), "Starting…" (the 12 px ring), "Waiting for the connection" (refresh), "Stopped" (stop),
  "Failed" (warning). Only the icon takes the state color, `--ok`, `--warn` or `--bad`: the row may
  be hovered, and the words stay in `--ink`. The state stands in a column of its own, with its
  icon, and keeps its capital, as a tooltip does (12). Then the name of the tunnel in the
  interface font, followed by its summary in the code font in `--muted`, "rk-game-api
  `localhost:13333 → localhost:13333`", so that the address to give a program is read without
  a hover; a tunnel with no name shows its summary alone, in `--ink`. When the row lacks room,
  the name and the summary are both cut with an ellipsis, the name twice as fast: the start of
  the summary, the address to give a program, stays the longest. Then the number of open connections in `--muted`,
  tabular figures ("3 connections"); then ghost buttons 2 px apart, after the text and not at
  the right edge of the strip, which spans the width of the terminal, in a column that lines up
  from row to row, after the longest text: "Stop", "Start"
  or "Retry", as the state asks; "Edit" for a tunnel of the session, "Edit host…" for a tunnel
  of the host; "Copy address" (the address to give a program: `localhost:5433`); and "Remove"
  for a tunnel of the session. They show on hover and keyboard focus (9.6), except on a row
  that waits for the user: "Start" on a stopped tunnel, and "Retry" with "Edit" or "Edit host…"
  on a failed one, stay in view, in their place, so that nothing moves when the row is
  hovered. A listening row stays quiet. The tooltip of its state and of its name gives the
  name, if there is one, then the tunnel in words (9.21): "Database: Connections to
  localhost:5433 on this machine reach localhost:5432 as the server sees it."
- **"Edit"** opens the form of the tunnel in the strip, in the place of "Add tunnel", filled
  in, "Apply" then "Cancel" in the order of a strip (9.1), its "Edit" marked as expanded. Its
  fields say which tunnel it edits, and its name says it to a screen reader: "Edit tunnel
  localhost:18080 → localhost:80". A change of its kind, its ports, its host or "Let other
  machines connect" starts the tunnel again if it was listening, waiting or had failed; a
  stopped tunnel stays stopped. "Keep on this host" moves it to the host. When the form closes,
  the keyboard goes back to "Edit", or to "Edit host…" for a tunnel now kept on the host, with
  the ring after a key only (11).
- **"Stop" and "Remove" act at once**, with no confirmation: nothing is lost that cannot be
  started or added again in a click, and a program that was using the tunnel sees a refusal. The
  row says how many connections the tunnel carries, next to these buttons; a tab or the window
  does not, so closing them asks (below).
- **The tab** of a session whose tunnels listen carries the "tunnel" icon, 14 px in `--muted`,
  between its name and its cross, with "2 tunnels listening" as tooltip and accessible name, as
  the log does (9.7).
- **The palette** has "Show or hide tunnels"; a shortcut can be given to it in "Keyboard
  shortcuts" (9.18), none by default.
- **Saving a host** applies its tunnels to its open sessions: a tunnel removed stops, a tunnel
  changed starts again, a new one that starts with the session starts.
- **A tunnel that cannot start** does not stop the session. Its row says "Failed" and, under it,
  in `--bad` at 11.5 px, why and what to do: "Port 5433 is already in use on this machine. Change
  the local port, or stop the program that uses it.", "…by the tunnel of web-staging." when it is
  one of Ramure's ("…by the tunnel of another session." when that session's host has no name to
  give), "Ports under 1024 need administrator rights on this machine.", "The server refused to
  listen on port 8080. It may be in use, or its SSH settings may not allow it." Any other reason
  the system gives follows "Port 5433 could not be opened: ", as it is. The row offers "Retry". An error notification (9.11) says it too, "Tunnel localhost:5433 could not
  start", since the user may be looking at the terminal; it goes away once the tunnel starts or
  stops.
- **A connection that the server cannot carry through** leaves the tunnel listening: the next one
  may work. Under the row, in `--warn` at 11.5 px, the last such failure only, with its time in
  `--muted`, to the second, on the clock of the settings (9.18): "Last connection refused: nothing answers at localhost:5432 on the server.", or, for
  a remote forward, "…at localhost:3000 on this machine." No notification: a program that retries would raise one every second.
- **Closing a session whose tunnels carry connections asks first**: a program may be using them
  out of sight, a database client in the middle of a query, a browser through the proxy. The cross
  of its tab, a middle click on it, Ctrl + Shift + W and "Close terminal tab" ask
  "Close web-staging?", "3 connections are open through the tunnels of this session. They will be
  cut.", with "Cancel", which has the focus, and "Close tab", a danger button; "Disconnect" asks
  "Disconnect from web-staging?", with "Disconnect". One connection: "A connection is open
  through the tunnels of this session. It will be cut." With no open connection, nothing is asked,
  as a tunnel that only listens loses nothing.
  Closing the window asks once for all the sessions, in "Quit Ramure?", on a line of its own:
  "3 connections are open through the tunnels of web-staging. They will be cut.", or, for one,
  "A connection is open through the tunnels of web-staging. It will be cut.", or, for several
  sessions, "…through the tunnels of 2 SSH sessions…".
- **A session that ends** stops its tunnels and frees their ports. **A lost connection** does not:
  while it is retried, the ports stay taken, so that no other program takes them; a new
  connection to them is refused at once, the open ones are cut, and the rows say "Waiting for the
  connection". When the session comes back, the tunnels start again, except a tunnel the user
  stopped, which stays stopped.

**A lost connection.** A session can end three ways: closed by the user ("Disconnect", closing
the tab), ended by the server (`exit`, end of the shell), or lost (network cut, sleep, the server
no longer answering). Only a lost connection comes back on its own, and only if "Automatic
reconnection" is on in the settings.

- The card that takes the place of the terminal says which way it ended. Under "Session ended":
  "You disconnected." after "Disconnect"; "The server closed the session." after `exit` or the end
  of the shell; the code when the shell ended on one ("Session ended (exit code 2)."); "Connection
  interrupted: " and the reason the server gave. Under "Connection lost", when it is not tried
  again: the reason in plain words, or "The connection to the server was cut."; "Automatic
  reconnection stopped." after "Stop"; and after the last try, below. Each offers "Reconnect"
  (main button) and "Close tab". Its sentence is announced, the focus going to "Reconnect". A
  session closed by the user never comes back on its own, even if the connection was cut at the
  same time.
- Five tries, 2, 5, 10, 20 and 30 s apart. While it waits, the terminal keeps its text under
  the veil, and a panel over the veil, like the one that shows the connection, says "Connection
  lost", when the next try comes and which one it is ("Next attempt in 4 s, 2 of 5."), why the last
  one failed, and offers "Reconnect now" (main button) and "Stop".
  The line of the reason keeps its place, so that the buttons do not move from one try to the
  next.
- When the panel appears, the focus goes to "Reconnect now": the terminal under it is out of
  the reach of the keyboard. At each next try, the panel, shown again, gives it back to "Reconnect
  now" if the keyboard was on the panel or in the terminal when the try started; never from
  elsewhere, another field or another tab.
- The countdown changes every second and is not read; a screen reader hears one sentence per
  try ("Connection lost. Attempt 2 of 5 in 5 seconds.").
- The dot of the tab and of the header blinks in `--warn` while it waits and tries; its tooltip
  and its accessible name say "Reconnecting". The dot always says the state in words
  this way, whatever the state, and so does the ring that stands for it during a first
  connection.
- The reasons the system gives are said in plain words when they are known (the server refuses,
  does not answer, cannot be reached, cut the connection); others are shown as they are, like the
  output of git.
- A try that needs the user stops the series: a password or a passphrase that is not kept, a
  server fingerprint. The card asks for it once and waits. A kept secret needs no one: the
  series goes on.
- When the session has tunnels, the panel says so on a line of its own, under the reason line,
  from the first try on, so that the buttons do not move from one try to the next: "2 tunnels
  are paused. Connections in progress are cut."
- After five failed tries, the card says so, with "Reconnect" and "Close tab", and the tunnels
  stop.
- When the session comes back, the terminal keeps the text it had, and the startup command of
  the host runs again, after the `cd` to its folder for a tab opened from the Files module (9.24).

### 9.16 Resize handle

Between two cards whose size can be set: in the view of a repository, on either side of the
center card, and between the center card and the terminal under it (9.20). The latter is a
horizontal handle: what is said here of the width holds for its height, with the up and down
arrows, a horizontal marker and the vertical resize cursor.

- The handle takes up the 8 px gap between the cards. At rest it cannot be seen: the window
  background already separates the cards.
- Hover: a 2 px vertical marker in `--faint`, and the resize cursor.
- During the drag and on focus: the same marker, in `--accent`. No frame around the handle.
- Keyboard: left and right arrows in steps of 16 px, Home and End for the minimum and maximum
  width, Enter for the default width.
- Double-click: the default width.
- Each card has a minimum and a maximum width, and the center card always keeps 360 px. The
  chosen widths are restored at the next launch.
- The handle is only 8 px wide: it is one of the exceptions to the 24 px target, with the
  overview strips of the conflict editor (9.26) and of the text comparator (9.29), and the
  keyboard makes up for it.
- A screen reader announces its name, its value in pixels ("280 pixels wide", "high" for the
  horizontal handle) and its bounds.
- A hidden card has no handle (9.17).

### 9.17 Showing and hiding cards

The view of a repository has four cards: the branch list, the graph, the terminal of the
repository (9.20) and the detail panel. Hiding the side cards gives the graph the whole width;
hiding the graph gives the terminal the whole height.

- **The "View" menu** of the toolbar (9.2) holds one checkable item (9.9) per card, in the order of
  the screen: "Branch list", "Commit graph", "Terminal" and "Detail panel". Each has its icon and
  recalls its shortcut.
- Three ways, always: the menu, a command of the palette, and a shortcut, Ctrl + Shift + B for
  the branch list, Ctrl + Shift + E for the detail panel, Ctrl + Shift + J for the terminal.
  The graph has no shortcut at first: one can be given in the settings. A command of the palette
  hides or shows both side cards at once. The terminal also keeps its action in the toolbar.
- **The center is never empty**: it holds the graph, the terminal, or both. In the menu, the item
  of the one that is alone there is disabled, and its tooltip says why: "The graph stays shown
  while the terminal is hidden.", or "The terminal stays shown while the graph is hidden." The
  command of the palette that hides the graph is disabled the same way, and says "the terminal
  must be shown". Hiding the terminal another way, by its action, by its
  shortcut or by the end of its last shell, brings the graph back.
- **Hiding the graph belongs to the repository**, like its terminal: it holds for that tab, and
  nothing of it is kept at the next launch. Opening a diff, which shows on the card of the
  graph, brings the graph back.
- Hiding is immediate, and so is showing (8). A side card comes back at the width it had.
- **Hiding is the user's choice: only a request to see the detail undoes it.** The detail panel
  comes back on "Show working changes", on "Show files" in the banner of a
  stopped operation, on a click on the "WIP" row, and on Enter or a double-click on a commit. It
  does not come back when the selection moves, by a click or from the keyboard, nor when an
  operation stops on its own. Nothing brings the branch list back but its own commands.
- The choice of the side cards is shared by all the tabs and restored at the next launch, like
  the widths.
- What a hidden card holds is out of the tab order and out of the reach of screen readers. If
  the focus was in the card, it moves to the graph, or to the terminal when the graph is the
  card that goes.

### 9.18 Settings page

Every setting of the application is on one page. It takes the place of the module, to the right
of the rail; the modules stay alive behind it, and an SSH session is not cut.

**Getting there and back.** The "Settings" button at the foot of the rail, which behaves like a
module button (pressed while the page is shown); Ctrl + , ; and the palette. No other button
opens the page: one setting, one place to reach it. The page opens on "General", whatever the
module it is opened from; the other sections are one click away in its navigation. One
exception: the palette command "Keyboard shortcuts" opens the page on the section of that name,
the one it names. The same button, the same shortcut, a module button or
Escape bring back the module and the tab that were shown; after Escape, the focus is on the
"Settings" button of the rail.

**Structure.** On `--side`, two cards 8 px apart and 8 px from the edges.

- On the left, the navigation: 220 px, not resizable. Its entries are rows (9.6), 28 px high;
  the current one is in `--sel`, weight 650. Up and down arrows move from one section to the
  next, and the section shows at once.
- On the right, the content, which scrolls on its own. Its column is 640 px wide at most and
  has an inner margin of 24 px.
- A section appears in the navigation when it holds its first setting: "General", "Git",
  "Terminal and SSH", "Files", "Keyboard shortcuts". No tabs at the top of the page: tabs are repositories.
  "General" holds the groups "Appearance", "Date and time", "Startup" (below) and "Updates"
  (9.23), and its entry carries a dot while an update waits.

**A section.** Its title in 15 px, weight 650, the one title of a section that is not in 12 px
(9.8): it heads the whole card. A note may follow it, in 11.5 px, `--muted`. On the right,
"Reset all", a small ghost button, disabled while nothing differs from the defaults;
its tooltip then says so. Under the title, groups, each with a 12 px title, weight 650, in
`--muted`, 24 px apart, so that a group reads as one: its title 24 px under what comes before,
its first setting 12 px under its title.

**A setting** is a row: its name in 13.5 px, `--ink`, a help text under it in 11.5 px,
`--muted`, and its control on the right, 240 px wide. Two settings of a group are parted by a
`--line-soft` line, 12 px from each, so that the eye knows where one ends; no line above the
first one, nor between groups (6); a box or a message that comes between two settings, as the
box of an update (9.23), stands in the place of the line. The name is a noun, not a verb. The controls are those of
section 9.3, the switch for what is on or off among them, and the choice (9.19), which follows
from the options (its first paragraph): rows and tiles sit under the name of their setting, on
the whole width of the column; segments, a list and a switch, on the right.

**A row that states a fact** is not a setting: its name says something ("Version 0.3.0") and
labels no field, and its control, when it has one, is a small standard button that names itself
("Check for updates"), or a small ghost danger one when it opens a destructive action
("Disconnect…"). It takes the place and the look of a setting (9.23).

**A setting applies at once.** A list or a switch, as soon as it changes; a number, when the
field is left or on Enter. The help of a switch is one text, true whether it is on or off, which
says what "Off" does: "A lost connection is retried five times, 2 to 30 s apart. Off, the tab
waits for a click on “Reconnect”." A setting that acts only when Ramure opens, "Module at
startup", is kept at once all the same, and its help says when it acts: "the next time Ramure
opens".

- No "Save" and no "Cancel" button on the page, no main button, and no notification to
  say that a setting was saved: the control shows the state.
- "Reset all" changes several settings at once, some of them not in view. It applies
  at once too, and a notification follows, the only one of the page: it names the section and
  offers "Undo" for 9 s, which brings every setting of the section back.
- A value that is not valid is not applied: the field takes the error state of section 9.3,
  with its message under it.
- When applying takes time, the waiting ring (8) appears under the control, with words that say
  what is happening.

**Terminal colors**, in "Terminal and SSH", a group "Appearance" before "Connection": "Terminal
colors", segments (9.19), "Like the app", the default, and "Always dark"; its help, "Always dark
keeps the terminals dark when the app is light, in the colors of its theme." (9.15).

**A folder** is a setting like the others: its control is the path, in a read-only field in the
code font, cut with an ellipsis and whole in its tooltip; under it, "Browse…", a small
standard button that opens the folder picker of the system, and "Open folder", a small
ghost button that shows it in the file manager. Empty, the setting shows the folder used by
default. A folder chosen applies at once. A failure of "Browse…" or "Open folder" is
said under the control, with what to do, and announced; the field keeps its look, its value not
being at fault. In "Terminal and SSH", group "Session logs": "Log folder", "Where
Ramure writes one file per recorded session." (9.15).

**App icon**, the last setting of the group "Appearance" of "General", after "Colors", replaces
the icon of the application with an image of the user's (13.7). Its help says where the icon
shows: "The icon of the windows, the taskbar and the dock. A square image fits best." on Linux;
"The icon of the windows and the taskbar; the Start menu keeps Ramure’s. A square image fits
best." on Windows.

- Its control, on the right, is the icon in use: a 32 px preview and its name beside it, in
  13.5 px, cut with an ellipsis and whole in its tooltip, "Ramure" for the icon of the application.
  Under it, "Choose image…", a small standard button that opens the file picker of the system on
  the images, and "Use Ramure’s", a small ghost button, disabled while the Ramure icon is in use,
  its tooltip then saying so.
- An image chosen applies at once, with nothing to confirm: the preview, the windows and the
  launcher take it. While it is read, the waiting ring (8) appears under the control with
  "Applying the icon…", and the two buttons are disabled.
- An image refused leaves the icon as it was, and says why under the control, with what to do,
  and is announced: a file that cannot be read as an image ("This file could not be read as an
  image. Choose a PNG, JPEG, SVG or WebP file."), a file over 20 MB ("This image is larger than
  20 MB. Choose a smaller one."), a picker that does not open. When the windows take the image
  but the launcher cannot, it is an error all the same, in the same place and color, announced:
  the message says that the dock keeps the Ramure icon, why, and what to do.
- Any other failure, a folder that cannot be written, an "Undo" that cannot bring the image back,
  says what happened, then what to do (12), with the reason of the system after it, in
  parentheses.
- "Reset all" of "General" brings back the Ramure icon, and its "Undo" the image.

**File icons**, after "App icon", sets the style of the icons of the files (7): "Outline", the
default, or "Solid", segments (9.19). Its help says where they show: "The icon of each file, by
its type, in the Files module, in the changed files of a repository and in the lists of a
dialog."
Under the segments, a few files in the style chosen, 16 px, 8 px apart (a PDF, a script, an
image, a video, a spreadsheet, an archive, a document), hidden from screen readers: the choice is
seen before it is read. It applies at once, everywhere.

**Date and time**, a group of "General", says how every date of the application is written
(12). Its two settings are plain values, with their control on the right, so that what they are
set to reads at a glance.

- "Date format", "Every date of the application: the files, the commits, the graph.": a list
  (9.3), each option read by its example first, the same day for all: "11-25-2026 · MM-DD-YYYY",
  the default; "25-11-2026 · DD-MM-YYYY"; "2026-11-25 · YYYY-MM-DD"; "Nov 25, 2026 · Written out".
- "Clock": segments (9.19), "24-hour", the default, and "12-hour"; its help shows the same
  afternoon both ways, "The time that goes with a date, to the second: 14:30:05 or 2:30:05 PM."
- A choice applies at once, everywhere: the Modified column of the Files module (9.24), the
  commit detail (9.22), the date column of the graph (10.1), the date of an update (9.23), the
  time of a tunnel's last failure (9.15). Relative dates stay relative: short where room is
  short, "3 min ago", "2 h ago", "4 d ago" (9.13, 9.23), written out on the start page, "3 days
  ago", "yesterday". The session logs, which are files, keep the format of section 12.

**Startup**, a group of "General" before "Updates", says which module Ramure shows when it
opens. Its setting, "Module at startup", is a list (9.3), its help "Shown the next time Ramure
opens. “Last used” is the module that was shown when it closed.": "Last used", the default, then
"Repositories", "SSH terminal", "Files" and "Compare texts", the names of the buttons of the rail.

- "Last used" is the module shown last, whatever showed it: a button of the rail, a shortcut, the
  palette, or an action that shows its module ("New local terminal"). The settings page is not a
  module: Ramure closed on it opens on the module it covered.
- A choice is kept at once and acts at the next launch, as its help says: the module shown now
  stays. "Reset all" and its "Undo" do the same.
- At launch, the module opens as it would from the rail: nothing takes the keyboard (11).

**Automatic fetch** is a setting of the "Git" section, group "Sync": a number of minutes, from
0 to 60, 5 by default; its help: "How often, in minutes. A repository fetched longer ago is
fetched as soon as it opens. 0 turns it off."

- It fetches, never pulls. A fetch only updates the remote branches: it changes nothing of the
  working tree, the branches or the index, and may run unasked. A pull merges or rebases into the
  current branch, may stop on a conflict and changes files the user may be editing: it stays an
  action of the user, which the counts "2 to pull" invite.
- An open repository, shown in its tab or not, is fetched when its last fetch is older than the
  setting. The last fetch is read from git: the time of `.git/FETCH_HEAD`, which every fetch
  writes, in Ramure or in a terminal, that of the tab (9.20) included; empty, it was left by a
  fetch that failed. A restart does not forget it, and a fetch made elsewhere a moment ago is not
  made again.
- This is checked at once each time the history of a repository is loaded, when it opens from
  the start page, "Open", a clone or the tabs restored at launch, and when the window comes back
  after it was hidden; then every 20 s. Each time the last fetch known seems old, git is read
  again before fetching. A repository never fetched, with no `FETCH_HEAD`, is fetched at the
  first check: at once when it opens, within 20 s when the setting goes from 0 to a number.
- It waits while git works in the repository and while the window is hidden; a repository with
  no remote has nothing to fetch.
- 0 turns it off: nothing is fetched, on opening either. The status bar says how it goes (9.13).

**GitLab** is a group of the "Git" section, before "IDE": the GitLab instances that Ramure reads. A
note under its title, in 11.5 px and `--muted`: "An instance is connected once, for all its
repositories. Ramure only reads from it."

- One row per instance connected, a row that states a fact (above): its address; as its help, who is
  signed in and the version it runs, "Jane Doe (@jane) · GitLab 18.5.0"; its control,
  "Disconnect…", a small ghost danger button (9.1), the action being destructive. In a sentence, an
  instance is named by its address without `https://`; `http://` stays, which tells it from the same
  server in `https://`. An address too long for its column breaks, in the row and in a refusal,
  rather than being cut (3.4): its end, the path, tells an instance from another. When the keyring does not give the token of the instance, a line under the
  help says so, the warning icon before it: "Its token was not found in the system keyring. Unlock
  the keyring, or connect this instance again."
- Under the rows, "Connect an instance", a small standard button, or "Connect another instance" once
  there is one. It gives way to a form in place, as the one of a tunnel (9.21), which a `--line-soft`
  line parts from the instances above. A connection is not a setting: it is tried, then kept. So the
  form has the two buttons that the rest of the page does without, and no line parts its fields.
  - "Address", a field, "https://gitlab.example.com" its hint; its help: "The web address of your
    GitLab, with its path if it has one." Without `http://` or `https://`, it is `https://`.
  - An address in `http://` shows a warning box (9.10) under its row, as plain FTP does (9.21), and
    announces it: "Your token travels unencrypted: anyone on the way can read it. Use https:// if
    your GitLab offers it."
  - "Access token", a password field; its help: "A personal access token with the scope read_api. It is
    kept in the system keyring." Under the field, and under its refusal when there is one, "Open token
    page", a small standard button: the browser opens the page of the instance that makes a token, with
    its name and its scope filled in. A browser that does not open is said under the button, with the
    address of the page, for as long as the address of the instance stays the same.
  - On the left, "Connect", a small standard button, which says "Connecting…" while it tries, the
    waiting ring before it, and keeps the width of its longer label (9.1), then "Cancel", a small
    ghost button, which stops a try too. Enter in a field connects. "Connecting…" is announced.
- A refusal says what to do, and is announced: under the field it is about, which takes the error
  state (9.3) and the keyboard, when it is the address (nothing answers there, or something that is
  not GitLab) or the token (refused, expired, revoked, without the scope); else under the buttons, the
  warning icon before it. The group is low in the page: the form is scrolled into view, with its
  buttons, when it opens, then with a refusal or a question. A field that changes takes away what was said of it; the address
  takes away what was said of the token too. A refusal under a field pushes "Connect" down, which 9.1
  does not otherwise allow: it belongs to its field. It stays while the next try lasts, so that the
  button does not move back under the pointer.
- A certificate that this machine cannot verify is asked about under the buttons, in the box of the
  test of a host (9.21) with the words of 9.24: why, "Issued by", "Valid until", its fingerprint, and
  "Your token has not been sent.". One button, "Trust and connect", which says "Connecting…" in its
  turn: the instance is read again and again, so its certificate is remembered with it; "Trust this
  time" would mean nothing. A certificate that replaced the one trusted for this server is said as in
  9.24: "Server certificate changed.", in `--bad`, "The certificate of gitlab.example.com is not the
  one you trusted, and this machine cannot verify the new one.", the fingerprint trusted and the new
  one, and "Trust the new certificate…", a small ghost danger button that a dialog confirms. The way
  out is "Cancel", above. What the box says first is announced, whole. The box goes away with the
  answer to the next try, and when an instance is disconnected.
- Connected, the form gives way to the row, "Connected to gitlab.example.com as Jane Doe." is announced,
  and the keyboard goes to "Connect another instance". Connecting an instance that is already there
  replaces its token.
- "Disconnect…" asks first (9.10): "Disconnect gitlab.example.com?", "Its token is removed from the system
  keyring: connecting again takes a new one.", then "The token itself still works. If you no longer
  need it, revoke it on GitLab.". The certificate trusted for its server is forgotten too, with the
  last instance of that server. The keyboard then goes to the row that takes its place, or to the one
  before, or to "Connect an instance".
- "Reset all" never disconnects an instance.

**IDE** is the last group of the "Git" section: the IDEs that the tab row offers (9.7). A note
under its title, in 11.5 px and `--muted`: "The IDEs that are on are offered at the right of
the tabs. Every IDE found stays in the command palette."

- Ramure looks, at launch and on demand, for the IDEs of a known list, on Linux in the
  applications of the system (their `.desktop`, snap and flatpak included), in the scripts of
  JetBrains Toolbox and in the `PATH`, on Windows in their usual folders and in the `PATH`: VS
  Code and its Insiders, VSCodium, Cursor, Windsurf, Zed, Sublime Text, the IDEs of JetBrains
  (IntelliJ IDEA, WebStorm, PyCharm, PhpStorm, GoLand, Rider, CLion, RubyMine, RustRover,
  DataGrip) and Android Studio.
- One row per IDE found, a setting (above): its name, the full one ("WebStorm"), the path it was
  found at as its help, in the code font, cut at its start so that the name of the program stays
  (3.1), whole in its tooltip; its control, a switch, on by default, which shows it at the right
  of the tabs (9.7). A program added by hand has the same row and, after its switch, "Remove", a small
  ghost button: it was not found, and would not come back.
- Under the rows, "Look again", a small standard button, which says "Looking…" while it looks,
  then under it, announced: "1 new IDE found." or "No new IDE found."; and "Add another…", a
  small standard button, which opens the file picker of the system and adds the program chosen
  as a row, on, named by its file: "nvim-qt added.", announced. A program that cannot be run is
  refused under the buttons, with what to do; so is a file picker that cannot open: "The file
  picker could not open. Try again, or put the program of your IDE in the PATH, then “Look
  again”.", then the reason as the system gave it. "Look again" keeps the width of its longer
  label, so that "Add another…" does not move (9.1). After "Remove", "nvim-qt removed." is said
  there too, and the keyboard goes to the switch of the row that takes its place, or of the one
  before, or to "Add another…". While Ramure first looks: "Looking for the IDEs…", with the
  waiting ring.
- With no IDE found: "No IDE was found. Ramure looks for VS Code, the IDEs of JetBrains, Cursor,
  Zed and Sublime Text. If yours is elsewhere, add it with “Add another…”."
- "Reset all" turns every IDE on again, and never removes a program added by hand.

**Files** is a section, group "Opening files", for "Open" of the Files module (9.24):

- "Text editor", "Opens a text file that has no exception below. Empty: the program of the
  system.": a field in the code font, which takes a program typed or chosen with "Browse…", and
  applies it once it is found, with "Use the system’s", a small ghost button that empties it,
  then is disabled and gives the keyboard to the field. A
  program that cannot be found turns the field to its error state: "No program named code was
  found."
- "Programs by extension", "A file with one of these extensions or names opens in its program,
  instead of the text editor or the program of the system. The first that matches is used.": a
  list under the name, one row per exception: the extension or the name in the code font
  (`.conf`, `Dockerfile`), the "chevron" icon in `--muted`, the program in the code font,
  "Browse…" with the folder icon, and "Remove", a ghost icon button (trash). Above the rows, the
  labels of their two fields, "Extension or name" and "Program", as those of a field (9.3).
  After "Remove", the keyboard goes to the row that takes its place, or to the one before, or to
  "Add exception". A failure of "Browse…" is said under its field, with what to do. "conf" and ".conf" are the same; case
  does not matter. Empty: "No exceptions. Every file opens in the text editor or the program of
  the system."; under the list, "Add exception", a small standard button, adds a row in place,
  its first field taking the keyboard. A row applies once its two fields are valid; an error
  shows under its field: "Already listed.", "No program named code was found."

**Keyboard shortcuts** are a section. A row is the name of the action, its combination drawn as
keys (9.12), and a button that restores the default, then is disabled and gives the keyboard to
the combination of its row.

- A click on the combination starts recording: the row takes an `--accent-soft` background and
  says "Press the shortcut…", in `--ink`, weight 650; the accessible name of the button says
  that a combination is awaited. Backspace removes the shortcut, Escape cancels, and so does
  the keyboard going elsewhere, Tab, which is never a shortcut and goes on to the next control,
  or a click elsewhere: the keys typed next go where they are typed.
- A combination that cannot be a shortcut is refused under the row, the recording going on: a
  combination that edits text, but for Undo (Ctrl + Z) and Redo (Ctrl + Shift + Z, Ctrl + Y),
  whose own keys they are (9.28), a key with neither Ctrl nor Alt that is not a function key, and
  a key that acts inside the module of the action, which would stop working there: F2, which
  renames in the lists; F5 and Alt + ↑ in a pane of the Files module; F7, F8, Shift + F7,
  Shift + F8 and Ctrl + S in the conflict editor; F8 and Shift + F8 in the text comparator;
  Ctrl + Enter in the commit message. The
  sentence says what the key does, then what to do: "F2 renames in the lists. Press another
  combination." It goes when the recording ends.
- When the new combination belonged to another action, a warning box says so under the row.
- A filter field above the list searches the names, the groups and the combinations.
- A group whose shortcuts act in one module only says so after its name, in weight 400:
  "Sync · Git module", "Terminal · SSH module" (11).

### 9.19 Choice

A few options, all in view, for a setting whose options need a word of explanation or are
better seen than named: the theme, the way to pull, the style of the graph, the layout of the
diff in the settings; or two or three short ones, in segments: the clock; in compact segments, the layout of an
open diff (9.14). Nothing has to be opened to compare
them.

The control of a setting follows from its options: on or off, a switch (9.3); two or three short
options with nothing to explain, segments; options that need a sentence each, rows; options
better seen, tiles; many options, or plain values, a list (9.3).

- It is a group of radio buttons: one option is always chosen. Tab enters and leaves the group;
  the arrows move the choice, which applies at once.
- **Rows**: one option per row, its name in 13.5 px, and under it what it entails, in 11.5 px,
  `--muted`. A row has a `--line` border, as a tile: it is a control, which reads as one even
  when it is not chosen. Rows are 6 px apart.
- **Tiles**: the options side by side, each with a preview 64 px high above its name. For what
  is seen rather than read. A tile has a `--line` border: it is a control, at the level of a
  button or a field (6), not a card, and neither is its preview.
- **Segments**: two or three short options with nothing to explain, side by side in one control
  as high as a field, 32 px, in the column of the control of a setting: a `--line` border around
  the group, 6 px corners, 2 px inside it, and options of 4 px corners, their names centered. The
  chosen one has the `--sel` background and the weight 650, and no check mark: its weight and its
  tint say it in its place. The name of the setting names the group (`aria-labelledby`); where no
  text on screen names it, its accessible name does ("Diff layout", 9.14). Plain
  values go to segments when they are two or three, to a list (9.3) from four.
- **Compact segments**, for the header of a list ("List" / "Tree" of the changed files, 9.6) or
  of a card, among small buttons (the layout of a diff, 9.14):
  28 px high, 1 px inside the border and between the segments (derived values, not gaps of 4.1),
  segments of 24 px, the target of a small button (11), their names at 12 px as that of a small
  button; an icon at 14 px may come before the name, 6 px from it, in its color. Each segment
  keeps the width of its name in bold: the control never changes size when the choice changes.
  The headers of the lists that hold one are 28 px high, all of them, so that they line up. In a header that does not
  wrap, when the names do not fit on its line, they give way and the icons stay, and they come
  back once the line is as wide again: each name is still the accessible name of its segment,
  and its tooltip. In a line that wraps, as that of the files of a commit (9.27), the names stay,
  and what follows goes to the next line.
- An option has 8 px corners and is at least 28 px high; a segment has 4 px corners and is
  26 px high, the 32 px of the control less its border and the 2 px inside it, a derived value.
  Hover: a `--hover` background.
- The chosen option: a `--sel` background, its name in weight 650, and a check mark in
  `--accent` on its right, except in segments (above). Never the color alone, never a colored
  bar on an edge. The place of the check mark is kept on the other options: an option never
  changes size.
- Keyboard focus: a 1.5 px inner ring in `--accent` on the chosen option, as on a row (9.6).
- A preview is drawn with the tokens, never with colors of its own. A preview of a theme
  carries `data-theme` and `data-palette`, which give it the tokens of that theme whatever the
  theme of the window.
- A tile may carry a help text under its name, in 11.5 px, `--muted`, when its options differ by
  more than their look: the color themes say what sets each apart.
- A preview is a sketch, not the component it shows: a few bars and dots, with no text. It is
  hidden from screen readers, and the name of the option says what it is. The preview of the
  graph is the one place outside the graph where the branch colors are used (2.2).

### 9.20 Terminal of a repository

A local terminal under the graph, opened in the folder of the repository, to run a command
(a build, the tests, a git command Ramure does not have) without leaving the repository.

- **Place.** A card of its own under the center card, as wide as it, 8 px below it: the window
  background separates them, the handle of 9.16 sits in that gap. The side cards keep their full
  height. Hiding a side card gives its width to the graph and to the terminal alike. When the
  graph is hidden (9.17), the terminal takes the whole height of the center, with no handle.
- **Getting there and back.** The "Terminal" action of the toolbar (9.2); the "Terminal" item
  of the "View" menu (9.17); Ctrl + Shift + J; and "Show terminal" or "Hide terminal" in the
  palette. The shortcut works from the terminal too, and it does three things:
  when the terminal is hidden, it shows it and gives it the keyboard; when it is shown and the
  focus is elsewhere, it gives it the keyboard; when the focus is in it, it hides it and the
  focus goes to the graph. The button, the menu and the palette only show and hide.
  "New terminal in this repository", in the palette, opens one more.
- **The first time.** Showing the terminal of a repository that has none opens one. Nothing is
  started at launch: the terminal of a repository comes back hidden, and its shells are new.
- **Header.** One line, 35 px high, on `--panel`, with a `--line-soft` separator above the
  terminal, which is a well under it (9.15). On the left, the tabs and the "+"; on the right, "Hide terminal", an icon alone
  in a 28 × 28 px button, whose tooltip carries the shortcut. No other header: the shell and the
  starting folder are in the tooltip of the tab ("Local terminal · bash · opened in
  ~/projects/demo"), and the prompt of the shell shows them.
- **Tabs.** As in 9.7, at the size of the header: 26 px high, at least 90 px wide, the
  "computer" icon and the title, "Terminal", then "Terminal 2", the smallest free number in this
  repository. The active tab, which sits on a card already, has a `--sel` background and its
  title in weight 650; the others are in `--muted`, `--hover` on hover. The cross is visible on
  the active tab and on hover on the others; a middle click closes a tab too. The "+" is 24 ×
  24 px, "New terminal in this repository".
- **The keyboard in the tabs**, as in the SSH module (9.7): the list is one stop, the current
  tab, then its cross, then "+"; ← and → go to the previous and the next tab, from the last back
  to the first, Home and End to the first and the last, which show as they take the keyboard; Enter gives the keyboard to the
  terminal of the tab. A tab closed gives the keyboard to the tab shown in its place.
- **Each repository has its own terminals.** They belong to the tab of the repository: switching
  tabs or modules, or hiding the terminal, does not stop them. Closing the tab of the repository
  stops them. They are not tabs of the SSH module, and Ctrl + Shift + N still opens a terminal
  there, in the home folder.
- **Closing.** Closing the last tab, or the end of the last shell, hides the terminal: it has no
  empty state. Closing a tab where a program runs asks first, as in 9.15. So does closing the
  tab of the repository, whose terminals may be out of sight: "Close repository demo?", "A
  program is running in the terminal of this repository. It will be stopped and its output
  lost.", with "Cancel", which has the focus, and "Close repository", a danger button. With
  several, the text agrees: "Programs are running in 2 terminals of this repository…". The same
  dialog names the choices not saved in the conflict editor of the repository, on a line of its
  own, after that of the terminals or alone (9.26, "Choices not saved").
- **The state of the shell is a strip**, not a panel over a veil: under the graph the terminal
  can be five lines high, and a panel would hide the last lines of output, the ones that say why
  the shell stopped. The strip is one line under the terminal, on `--panel`, with a `--line-soft`
  separator, in 11.5 px.
  - While the shell starts: the waiting ring and "Opening local terminal…", in `--muted`.
  - When it has stopped (9.15): "Shell stopped (exit code 3).", or its signal, in `--muted`,
    then "Restart", a small main button, and "Close tab", a small ghost button. A shell
    that could not start says why, in `--bad`. The text is cut with an ellipsis, and whole in a
    tooltip.
  - "Restart" takes the focus only when the keyboard was in that terminal: a shell that stops
    while the user types elsewhere does not take the keyboard away.
- **Height.** 240 px by default, 40% of the room when the window is low; 170 px at the least,
  the header, the margins of the well (9.15) and five lines. The graph always keeps 200 px. The height is set by the handle
  (9.16), shared by all the repositories and restored at the next launch.
- **The graph follows.** After a command in the terminal, the repository is read again on its
  own: when its output has been quiet for 600 ms, at most once every 2 s, and when the terminal
  is hidden. No notification: the graph, the counters and the "WIP" row change, and that is the
  answer.
- **Keyboard.** The terminal never takes the keyboard on its own: not when the tab of the
  repository is shown again, not when it is shown by the button, even when that opens its first
  shell. It takes it on the shortcut, on "+", on "New terminal in this repository" and on
  "Restart". In it, as in every terminal, only the shortcuts with Shift, Alt or a function key
  act (11); Ctrl + Page Up / Page Down, which go from tab to tab in the SSH module, do nothing
  here. No search bar here for now: Ctrl + Shift + F stays "Fetch".
- **What it does not cover.** The editor of a conflict covers the view, the terminal with it.
  While it is open, the "Terminal" action, its shortcut and its commands are disabled, and so
  is the "View" button: nothing opens under it.

### 9.21 Host form

The dialog that adds a host to the book or changes one (9.10). It is 600 px wide: its fields
need the room.

- **The protocol.** Under "Name", "Protocol", segments (9.19): "SSH", the default, and "FTP", for
  a host that has no SSH, such as a hosting account that gives an FTP address, a user and a
  password. It stands above all it changes, so it never moves when clicked. An FTP host has no
  terminal: its form keeps Name, Protocol, Address and Port, then "Encryption", User,
  "Authentication", the kept password, "Default folder", Group, Tags and Color. The key,
  "Startup command", the log, the tunnels and the warning of a bastion go. What was typed in them
  stays while the form is open, so that coming back to SSH loses nothing; an FTP host is saved
  without it.
  - "Encryption", a list (9.3): "TLS (FTPS, explicit)", the default, "TLS from the start (FTPS,
    implicit)" and "None (plain FTP)". A provider writes "FTP": the user picks "FTP" and gets TLS
    without having to know the difference. Ramure never falls back to clear on its own: a server
    without TLS says "The server does not offer TLS. If your provider only has plain FTP, set
    “Encryption” to “None” in the form of the host."
  - "None" shows a warning box under the list (9.10), as "Let other machines connect" does: "Your
    password and your files travel unencrypted: anyone on the way can read them. Use TLS if your
    provider offers it."
  - The port follows the protocol and the encryption, 22, 21 or 990, until the user types one.
  - "Authentication", a list: "Password", the default, and "Anonymous", which hides "User". The
    user has no example taken from the account of this machine, and is required unless
    "Anonymous": "Enter a name, an address and a user."
  - A certificate of the server trusted for good (9.24) is said under "Encryption", in 11.5 px,
    `--muted`: "A certificate of this server is trusted.", with "Forget certificate", a small ghost
    button under it, as a kept password is. The line follows the fields, not the test: a
    certificate a test remembers shows there the next time the form opens, so that nothing above
    the result moves (9.1).
  - The help of "Default folder" says: "Where the Files module opens this host. Empty: the folder
    the server opens the session in."
  - "Test connection" signs in, then lists the default folder, or the folder the session opens in:
    a passive connection blocked by a firewall is the failure FTP is known for, and signing in alone
    would not show it. Success says how, "TLS, password, in 340 ms", "plain FTP, anonymous, …"; a
    listing that fails after the sign-in says "Signed in, but the files could not be listed:", then
    why. A certificate that cannot be verified is asked about in the line of the test, as a
    fingerprint is: why, its fingerprint, "Trust and remember" and "Trust this time"; before the
    password, as in the pane. One that replaced a certificate trusted for good says "It is not the
    one you trusted." and offers "Trust this time" only: replacing a trusted certificate is done in
    the pane, where a dialog confirms it (9.24). One that could not be remembered says so under the
    success, as a fingerprint does: "The certificate could not be remembered", then why.
  - "Save and connect" opens an FTP host in the Files module (9.24), which is where it is used.

- **The default folder.** Under "Startup command", "Default folder", a field in the code font,
  `/var/www` as its example, with its help under it, in 11.5 px, `--muted`: "Where the Files module
  opens this host. Empty: its home folder. The terminal does not use it." It takes a path
  of the server, `~` and `~/www` included, as the path bar does (9.24); it is kept trimmed, and
  nothing checks it when the host is saved, since the server may be off. The terminal does not
  use it: its folder is the one of the startup command, and two folders would fight.
- **The log.** Under "Default folder", the checkbox "Record a log of every session" (9.3), with its
  help under it, in 11.5 px, `--muted`: "One text file per session, in the log folder of the
  settings. It holds everything the terminal shows, sensitive data included." No folder in the form:
  a setting has one place (9.18).
- **Tunnels**, a group under the log and above the group, the tags and the color, which are
  edited less often (9.15 for what a tunnel is):
  - With none: one sentence in `--muted`, "No tunnels. Reach a port of the server from this
    machine, or the reverse.", and "Add tunnel", a small standard button.
  - The tunnels are a list inside a dialog (9.6): one plain row each, its name in weight 650, or
    its summary when it has no name, and under it the kind and the summary in the code font and
    `--muted` ("Local forward · `localhost:5433 → localhost:5432`"); on the right, two ghost
    buttons made of an icon alone, "Edit tunnel" and "Remove tunnel". Its tooltip says the tunnel
    in words.
  - Adding or editing opens a form in place, under the list, not a dialog: "Kind", a list (9.3)
    of the three kinds; then the fields of the kind, "Local port", "Server host" and "Server
    port" for a local forward, "Server port", "Local host" and "Local port" for a remote forward,
    "Local port" alone for a SOCKS proxy (1080 at first); "Name", optional; the checkboxes "Start
    with the session" (checked at first) and "Let other machines connect", which shows a warning
    box (9.10) when checked: "Anyone on your network can reach this port."
  - Under the fields, a sentence says the tunnel in words, since `localhost` is the server's in
    a local forward and this machine's in a remote one: "Connections to localhost:5433 on this
    machine reach localhost:5432 as the server sees it.", "Connections to port 8080 on the server
    reach localhost:3000 on this machine.", "Programs set to use the SOCKS5 proxy localhost:1080
    go out through this server."
  - The local port follows the server port until the user types one. A port is 1 to 65535, and
    two tunnels of a host never listen on the same port: a field that breaks it is in its error
    state (9.3). The message goes on one line under the row of fields, kept for it beforehand,
    since a port field is too narrow for one under it, and so that the buttons do not move.
  - The form in place ends with "Cancel", a small ghost button, and "Add tunnel" or "Apply", a
    small standard one. Enter in its fields applies the tunnel, not the host: the host is saved by
    its own main button, as before. Saving the host while the form in place is open applies the
    tunnel first; a tunnel that is not valid shows its errors, and the host is not saved.
- **Buttons.** "Test connection", a secondary button, alone on its line under the fields,
  with its result right under it. Below, 24 px apart, the last line follows the common order
  (9.1, "Hierarchy"): "Delete host…" alone on the left for a host already in the book
  (below); on the right "Cancel", then one main button. For a host being added, or a copy, it
  is "Save and connect": a host one has just added is nearly always connected to at once. For a
  host being edited, it is "Save". Enter triggers it. Nothing opens a session
  without saving the host: a host one connects to belongs in the book.
- **Closing.** "Cancel", Escape and a click on the veil close the form, and what was typed is
  lost, without a question (9.10). There is no cross in its corner: no dialog has one. A test of
  the connection is not an operation that the veil spares: it lasts a few seconds, and stops
  with the form.
- **Deleting.** The form of a host already in the book has "Delete host…", a ghost danger
  button (9.1), alone at the left of its last line. It opens the confirmation that the
  menu of the host opens too (9.10): what is lost, the password kept for its account included
  (9.15). Confirmed, the host is deleted, the form closes and the focus goes to the filter field
  of the book, which is always there, the row of the host being gone; canceled, the focus is
  back on the button, with its ring. A host being added, or a copy, has no such button: it is not
  in the book yet.
- **A failure** to save or to delete the host is said on the left of the last line, between
  "Delete host…" and the buttons on the right, never in a notification (9.11): the warning
  icon and "The host could not be saved", then why, in `--bad` at 11.5 px, announced at
  once. The form stays open with what was typed, and the buttons do not move. The failure goes
  away at the next try, and when the form is opened again.
- **Testing.** "Test connection" connects with the values of the form as they are, saved or
  not, authenticates, and closes the connection at once: no terminal opens, nothing is saved.
- **Until the form is valid** (a name and an address), "Test connection" and the main button
  are disabled, and a sentence in 11.5 px, `--muted`, beside the test says what is missing:
  "Enter a name and an address." It stands for both buttons, the test being the first of them,
  and is also their tooltip (9.1). Enter in a field of an incomplete form saves nothing: the
  sentence turns to `--warn`, takes the warning icon and is announced.
- **While it runs**, the button says "Testing…" with the 12 px waiting ring and cannot be
  clicked; the form stays usable. "Cancel" closes the dialog and the result of the test is
  dropped.
- **The result** sits in a line under "Test connection", never in a notification: the dialog
  is where the user looks. The fields scroll: as it shows, the result is brought into view, the
  one move of the content that "The button just pressed does not move" (9.1) allows, since it
  shows what the button produced. A success is announced from a status kept in the dialog, a
  failure as an alert; a question takes the keyboard, or waits under the button (11).
  - Success: the check icon and "Connection succeeded", in `--ok`, then how it authenticated, in
    `--muted` ("key id_ed25519", "SSH agent", "password") and how long it took.
  - Success with a fingerprint that could not be remembered ("Trust and remember", and
    `known_hosts` cannot be written): under the success, a second line, the warning icon and
    "The fingerprint could not be remembered" in `--warn`, then why and what to do, in the code font
    and `--muted`. It is announced with the success.
  - Failure: the warning icon and the reason in `--bad`, in plain words when it is known (the server
    refuses, does not answer, cannot be reached, the key or the password is refused), as in
    9.15.
  - Success is announced as a status (`role="status"`), failure as an alert (`role="alert"`).
  - The result goes away as soon as a field of the connection changes: the address, the port,
    the user, the authentication, the key, the bastion; for an FTP host, the protocol, the
    encryption and the default folder too, since its test lists that folder. The name, the
    group, the tags, the color, the startup command and, for SSH, the default folder do not touch
    it.
- **What a connection asks, the test asks too**, in the same line, in place of the result:
  - an unknown server: its fingerprint in the code font, with "Trust and remember" and "Trust
    this time", as when a session connects (9.15); a fingerprint that has
    changed blocks the test, as it blocks a connection;
  - a protected key or a password: a password field and "Test", Enter tests. A test uses a
    secret that is kept, as a connection does (9.15), and never keeps one: what is typed for a
    test is forgotten after it, whatever its result. A secret that is refused asks again, with
    the field in its error state (9.3): `--bad` border, the message under it.
  - The question sits in a box on `--bg`, 6 px corners, 10 px and 12 px of inner margins. Its
    sentence says what is asked and stands for the label of the field, whose accessible name
    repeats it.
- **Kept secrets.** Under "Authentication", the form says what the keyring of the system
  keeps for this host (9.15), in 11.5 px, `--muted`, and offers to forget it with a small ghost
  button under the sentence, its text aligned with that of the sentence:
  - with a password: "The password of this account is kept in the system keyring." and "Forget
    password"; when none is kept, "Asked for when you connect. You can have the system keyring
    remember it."; without a keyring, the sentence of 9.15;
  - with a key file whose passphrase is kept: "The passphrase of this key is kept in the system
    keyring." and "Forget passphrase". When none is kept, the line under
    the key says, as before, that the passphrase is asked for when you connect: nothing more
    is said there without a keyring, the panel that asks says it.
  - The sentence follows the fields: it is read again when the user, the address, the port or
    the key changes. Forgetting is done at once, without saving the form; the focus then goes
    to the field the secret depends on.
- **The keyboard.** The field of a secret takes the focus when it appears. When the test ends
  and the focus has nowhere to be (the button clicked is gone, or "Test connection" was
  disabled while the test ran), it goes back to "Test connection".
- **A low window.** The dialog never leaves the screen: past the height of the window, its fields
  scroll and its last line stays in view (9.10). It is anchored at the top, so a result of the
  test pushes down only what is under it.
- **A host behind a bastion** (ProxyJump) cannot be tested yet: the button is disabled, and the
  warning of the form already says why.
- **The color of the host** is a row of swatches, a group of radio buttons: "None", a dashed
  circle in `--line`, then the eight branch colors (2.2). A swatch is a 24 px circle. Hover: it
  grows to 112%, in `--t-fast`; the color itself says what it is, so no `--hover` background.
  Chosen: a 2 px ring of its own color (of `--muted` for "None"), 2 px away from it, drawn
  with a flat shadow, not an elevation. Keyboard focus: the ring of the application, 2 px of
  `--accent` offset by 1 px. Each swatch has a tooltip and an accessible name, "Color 3". The
  group is one stop of the tab order: the arrows go from swatch to swatch, Home and End to "None"
  and to the last color, each choosing as it goes, as a group of radio buttons does.
- **The keyboard in the host book.** The book is one stop of the tab order, a list (9.6): ↑ and ↓
  move the current host, Home and End to the first and the last, across the groups; Enter opens a
  terminal, F2 edits the host, Delete deletes it after its confirmation, the Menu key opens its
  menu, the row keeping its ring while the menu is open (9.9). A deletion canceled gives the row
  its ring back. The current host carries the inner ring of 9.6 on the whole row, its buttons
  included.
  The three buttons of a row, "Open terminal (Enter)", "Browse files" (the folder icon) and "Edit
  (F2)", are for the mouse and are not stops of the tab order: the keyboard has their keys, and
  "Browse files" in the menu of the row. The tooltips of "Open terminal" and "Edit" say their
  keys; "Browse files" has none, the Menu key reaching it in the menu. For a host behind a
  bastion, the tooltips say why "Open terminal" and "Browse files" are disabled ("Jump through a
  bastion: not supported yet").
- **An FTP host in the book** opens its files where an SSH host opens a terminal: Enter and the
  double-click do "Browse files", and the tooltip of the row says so ("double-click to browse its
  files, right-click for actions"). Its row has no "Open terminal" button; the two others keep
  their places, at the right, and its folder button says its key, "Browse files (Enter)". Its menu has neither "Open terminal" nor "Export to
  ~/.ssh/config…", and the export to `~/.ssh/config` leaves it out. Its address carries its
  protocol, `ftps://u123@ftp.example.com`, `ftp://…` in clear, with the port only when it is not
  the usual one, 21 or 990: the one string serves the book, the menu of the locations, the header
  of a pane and the filter, where "ftp" finds them, with no chip and no taller row.
- **In the host book**, the chosen color is a 4 px bar with round ends on the left of the row, as
  high as the row. It names the host and never says its state, which is why it is the one colored
  bar allowed on the edge of a row (1): the selection is the background of the row (9.6), and the
  state of a session is the dot of its tab. It is hidden from screen readers, since the name of
  the host says which it is. A host without a color keeps the place empty, so that the names stay
  aligned.
- **The address of a host** is `deploy@vps.example.net:2222`, in the code font, under its name in
  the book and in the header and the panels of its session; the port shows when it is not 22. A
  host without a name gives it to its tab as a title, without the port. The user is that of the
  host, or the user of the system when the host has none; without any user, the address alone,
  `vps.example.net`: never an "@" on its own. In a sentence, the address alone is in the code
  font: "Connecting to `deploy@server`…". The tooltip of a row of the book gives the name and the
  whole address, which the buttons of the row cut when they are long, and stays the same while the
  host connects: "web-prod (deploy@vps.example.net:2222) — double-click to open a terminal,
  right-click for actions"; a host without a name gives the address alone.

### 9.22 Uncommitted changes

When the working directory has changes that are not committed, the detail panel says so at its
top, whatever it shows: a commit, or nothing selected yet. The "WIP" row of the graph says it
too, but it scrolls out of sight; the detail panel is where the eye goes after a click.

- **A strip** across the width of the card, above its content: `--accent-soft` background, 8 px
  corners, 8 px of inner margin, 10 px on the sides. It is a sign, not a banner: it asks nothing
  and warns of nothing, so it has no `role="status"` and no transition of its own.
- **First line**: the pencil icon, 16 px, in `--accent`, then the sentence in `--ink`, weight
  650: "2 files with uncommitted changes", "1 file with uncommitted changes". The sentence wraps
  under itself when the card is narrow.
- **Second line**: "Show working changes", a small standard button, aligned with the sentence,
  with the words of the palette command (9.17). It shows the work panel, as the "WIP" row does.
  Two lines whatever the width: the detail panel is too narrow for one, and the button keeps its
  place.
- **No strip** while the work panel itself is shown, nor once the changes are committed or
  discarded.
- **Before the first commit**, the same: a repository without commits has its strip, its "WIP" row
  (10.2) and its work panel, where its first commit is made. The actions of the toolbar and of the
  panel that need a commit are disabled until then: "Amend last commit"; "Push", or "Publish", whose
  tooltip says "There is no commit yet: there is nothing to push"; "Branch", "There is no commit
  yet: a branch starts from one"; "Stash", in the menu of the row too, "There is no commit yet: git
  needs one to stash changes". The palette says "no commit yet" (9.12).
- **It comes and goes with the changes**, and what is under it moves with it. This is the one
  exception to "nothing moves without an action from the user" (1, "Calm"): the strip appears when the
  repository is read again, after a change made in an editor, and the strip is the news itself.
  Reserving its place would leave an empty band at the top of every commit.

### 9.23 Updates

Ramure says that a newer version exists, and the user installs it when it suits them. Nothing
interrupts: no notification, no dialog and no sound announce a version, and nothing is ever
downloaded or installed without a click. The dot and the box appear on their own, after a check:
this is an exception to "nothing moves without an action from the user" (1, "Calm"), as the strip
of uncommitted changes is (9.22), since they are the news itself.

**The check.** One request to GitHub asks whether a newer version exists. It runs at startup,
then once a day, unless "Automatic update check" is off; and on demand, with "Check for
updates". A check that fails on its own says nothing at the time: a laptop without network would
hear of it every day.

**The dot.** While a version waits, downloaded or not, an 8 px dot in `--accent` sits at the top
right of the icon of the "Settings" button of the rail, as the badge of a toolbar button does
(9.2), and after the name of "General" in the navigation of the settings. It does not blink and
does not move. An icon never carries a state alone (7): the tooltip of the button then says
"Settings (Ctrl + ,) · Update available", its accessible name "Settings, update available",
and the entry "General" has the same words for screen readers. The button opens the page on
"General" (9.18), which holds the group "Updates": the dot leads there in one click.

**The group "Updates"**, in "General", the last one, after "Startup".

- **"Version 0.3.0"**, the version that runs, a row that states a fact (9.18). Its control is
  "Check for updates", a small standard button; while it runs it says "Checking…" and cannot be
  clicked (9.1), then gets back the keyboard it had. It is disabled too while a version downloads, is ready or installs: that version
  is not looked for again, the box under it is the reason, and its tooltip says it ("Version
  0.4.0 is downloading.", "Version 0.4.0 is ready to install."). Under it, as for the test of a
  host (9.21):
  - the check icon in `--ok` and "Ramure is up to date.", then when, in `--muted`: "Checked just
    now.", "Checked 5 min ago.";
  - the warning icon in `--bad` and "Ramure could not reach GitHub. Check your connection, then
    try again.", announced, then the reason the system gave, as it is, in the code font. After a
    check that failed on its own: "The last automatic check failed 3 h ago. Check your
    connection, then try again.";
  - when GitHub answers but gives no version to read, after a click or not, with no reason under
    it: "No published version was found on GitHub. Try again later." The connection is not at
    fault, and the sentence does not send the user to it. The same goes for a release published
    before all its installers: "The new version has no installer for this system yet. Try again
    later.";
  - nothing when a version was found: the box says it.
- **"Automatic update check"**, a switch (9.3), on by default, with one help true in both
  states: "At startup, then once a day, Ramure asks GitHub whether a newer version exists;
  nothing is downloaded or installed on its own. Off, Ramure never contacts the network on its
  own: use “Check for updates”."
  "Reset all" turns it back on, as it does for every setting of the section that is shown.
- **A copy that cannot update itself**, built from the sources, says so in the help of
  "Version": "This copy was built from the sources and cannot update itself. New versions are on
  github.com/kihak12/Ramure/releases." It has no button and no "Automatic update check", and the
  dot never shows.

**The box.** When a version was found, a box follows the row "Version", above "Automatic update
check": it belongs to the version, and it stays apart from the chosen option of the choice,
whose tint is close to its own in dark: `--accent-soft` background,
8 px corners, 10 px of inner margin, no border, as the strip of uncommitted changes (9.22). Its
text is in `--ink`, the only text color that reads on the tint (2.4), and its buttons are small
standard buttons, which stand out from it (9.1); the settings page has no main button (9.18).
The install takes two steps, so that the download never interrupts and only the restart does.

| State | First line, 13.5 px, weight 650 | Second line, 11.5 px | Then |
|---|---|---|---|
| Available | "Version 0.4.0 is available" | "Published 11-12-2026. What changed is on github.com/kihak12/Ramure/releases." | "Download update" |
| Downloading | "Downloading version 0.4.0…" | A bar, and at its right "6.2 of 11.4 MB" in tabular figures; "6.2 MB" and a bar that sweeps when the size is not known. Then the waiting ring and "Verifying…". | "Stop downloading", disabled while it verifies: nothing is left to stop |
| Ready | "Version 0.4.0 is ready to install" | "Nothing changes until you restart. You can keep working." | "Restart and install…" |
| Installing | "Installing version 0.4.0…" | The waiting ring and "Ramure restarts when it is done." | Nothing: it cannot stop halfway |

- The second line is one line high in every state, the bar included: the button under it does
  not move from one state to the next (9.1). The first line says what is in progress, and the
  button of a step gives way to the next: "Download update" to "Stop downloading", a download
  that has started being stopped, not canceled (12), then to "Restart and install…". The focus
  follows, if it was in the box, or nowhere: a step that ends later, a download, never takes it
  from the setting or the field it went to meanwhile.
- The download goes on when the user leaves the page. A version that is ready stays ready until
  Ramure closes; it is downloaded again after that.
- **A failure** is said under the box, on the card, where `--bad` reads: the warning icon in
  `--bad`, then the sentence in `--ink`, announced. The button of the step stays at hand in the
  box.
  - "The download failed. Check your connection, then try again.", then the reason as it is.
  - "The download did not pass verification and was discarded. Try again." The box goes back to
    "available", whenever the verification failed: after the download, or once more before the
    install.
  - "The update was not installed. Ramure is unchanged.", then the reason as it is; from the
    `.deb`, when the system did not install the package: "The update was not installed: Ubuntu
    did not get the administrator password, or refused the package. Ramure is unchanged."
- The bar is the one of the clone: 6 px high, `--line` behind, `--accent` in front
  (`src/primary/ui/ProgressBar.svelte`). The bar of a transfer that has ended takes the color of its
  result (9.24); the accent is the bar of what runs.

**"Restart and install…"** always opens a confirmation (9.10), since the restart closes what the
next start does not bring back.

- Title: "Restart and install 0.4.0?". Body: "Ramure closes, installs the update and opens again.
  Your repository tabs come back."
- A warning box lists what would be lost, one line each, only those that apply, in plurals that
  agree:
  - "2 SSH sessions will be closed, and 1 tunnel with them.";
  - "3 connections are open through the tunnels of web-staging. They will be cut.", with the words
    of "Quit Ramure?" (9.15, "Tunnels"), only when connections are open;
  - "Programs are running in 2 terminals. They will be stopped and their output lost.", with the
    words of "Quit Ramure?" (9.15); where there is no way to know, on Windows: "3 terminals are
    open. Whatever runs in them will be stopped and its output lost.";
  - "2 transfers are running. They will be stopped; the files already copied stay." (9.24);
  - "The choices not saved in the conflict editor will be lost for good: price.txt.", with the
    words of "Quit Ramure?", wherever the editor is (9.26, "Choices not saved");
  - "Changes to nginx.conf were not sent to staging. Your copy stays at …", one line per file
    (9.24);
  - "The commit message in workshop will be lost.";
  - "Git is working in workshop. Restarting now would stop it."
- Under the box, in `--muted`, what the system will do: "Ubuntu will ask for your administrator
  password." for the `.deb`, "The installer opens, then Ramure starts again." on Windows, nothing
  for the AppImage.
- "Cancel", then "Restart and install": the main button when nothing is lost; with a warning
  box, a danger button, and the focus starts on "Cancel", as for "Quit Ramure?".
- Once confirmed, the dialog closes and the box says "Installing version 0.4.0…". Ramure does
  not ask "Quit Ramure?" again.

### 9.24 Files

The third module of the rail: the files of this machine and of the hosts of the book, side by
side, to copy from one to another by dragging them. A host is reached over SFTP, through the
same connection, fingerprint check and secrets as a terminal (9.15); a host that has no SSH, over
FTP or FTPS (9.21, and "An FTP host" below).

**The module.** "Files" in the rail, after "SSH terminal", with the folder icon. Ctrl + Shift + L,
or "Show files" in the palette, shows it from anywhere. It sits on `--side`, with 8 px around
its cards, like the other modules.

**Panes.** The module is a row of panes, each one a card (9.8) that shows one folder of one
place: "This machine", or a host of the book.

- The panes share the width equally, 300 px at the least, and four at the most, two at the
  least, since the module is made to copy from one to another: three fit in a
  window 1000 px wide, four at 1440 px. When they do not fit, the row scrolls sideways with the
  thin scrollbar (9.6), and each keeps its 300 px.
- The first time, the module opens on two panes: "This machine" in the home folder, and an empty
  pane to choose a location. It then comes back as it was left: the same panes, on the same
  folders, an empty pane completing a row of one. A host is never connected at launch: its pane says "Not connected" and offers
  "Connect", so that three panes never ask three passwords at once.
- **The folder a host opens on.** A host chosen in a pane, from its list, the menu of the
  locations or "Browse files", opens on its default folder (9.21), else on its home folder. A pane
  that comes back at launch, and one connected again after a lost connection, keep the folder they
  show: what was being done there is not lost. A default folder that cannot be opened gives way to
  the home folder, and a warning notification says why and what to do (9.11): "web-staging opened
  in its home folder", "/srv/www does not exist, or no longer does. Change the default folder in
  the form of the host."
- **The active pane** is the one that last took a click or the keyboard: Enter, Delete, F2, the
  double-click and the commands of the palette act on it. Its selected rows are on `--sel`; those
  of the other panes step back to a neutral tint, `--muted` at `--tint-sel-quiet` over the card
  (2.7), so that the strong selection says at a glance which pane acts, whether the focus came
  from the mouse or the keyboard, and stays on the last active pane while the focus is elsewhere
  in the window. A lighter `--sel` would be taken for the hover; gray beside the blue hover, the
  quiet selection reads as set aside, which it is. With nothing selected, nothing marks the active
  pane: the ring of the keyboard says it once the keyboard is there. A folder row that receives a
  drop keeps its drop tint, selected or not (below). **Ctrl + Tab** and **Ctrl + Shift + Tab** give
  the keyboard to the next and the previous pane, in turn: to its list, with the inner ring of its
  current row (9.6), or, when it has none to take it, to the main button of its panel
  ("Connect"), to the filter of an empty pane, or else to its first control. They are the commands
  "Next pane" and "Previous pane" of the palette, with the icons of a panel on the right and on the
  left, whose shortcuts can be changed (9.18).
- **An empty pane** chooses its location. Its header says "Empty pane" in `--muted`; under it, the
  title "Choose a location", 15 px in weight 650 as the title of a panel (3.2), the filter field of
  the host book (9.3) when the book has hosts, then a list (9.6): "This machine" with the computer
  icon and the home folder under it, then the hosts as the book shows them, in their groups,
  with their color bar, their name and their address (9.21). A click or Enter opens one: nothing
  else can be done with a row. With no host, a sentence says where they come from, "No hosts yet.
  Add one here, or import yours in the SSH module.", and "Show SSH terminal", a small standard
  button, goes there. Under the list, "Add host…", a small ghost button with the plus icon, opens the form of
  a new host (9.21), "FTP" chosen, since a host added from here is often a hosting account; "Save
  and connect" opens it in that pane. The menu of the locations ends with "Add host…" too.
- **The header** of a pane, 35 px, says where it is. Its location is a ghost button, which opens
  the menu of the locations under it (9.9): "This machine", then the hosts. For a host: the 8 px
  dot of its tab (9.15), in its color or `--ok`, then its name in weight 650 and its address in
  the code font and `--muted`, cut first; its tooltip says the state in words, "Connected".
  Once connected, the header of a host that has a color takes `--tint-veil` of that color over
  `--panel` (2.7), from one edge of the card to the other, its corners following the card: where
  a drop lands, the server is seen before it is read. On the tint the address moves to `--ink`,
  where `--muted` would not read; the dot stays. A host without a color, a host not connected and
  "This machine" keep the bare card: the `--ok` of the dot says a state, not a choice. For
  this machine: the computer icon and "This machine", in weight 650 too. Then a chevron turned
  down, as a list has (9.3). A state follows the name as a fragment (12): "connecting…". The
  location button is a ghost button: it shrinks when pressed. On the right, two ghost buttons
  made of an icon alone, 24 × 24 px: "Add pane", which adds an empty pane to the right of this
  one and is disabled at four, its tooltip saying why ("Four panes at most. Close one first."),
  and "Close pane". Of two panes, neither is closed: the one closed becomes empty, and offers
  the locations again, the hosts of the book among them. An empty pane of two cannot be closed,
  its tooltip saying why and what to do ("Two panes always stay. Choose a location instead.").
  The pane added takes the keyboard, as does, once a pane is closed, the pane that takes its
  place, with the ring when the key came from the keyboard (11): the focus is never lost. A close
  canceled in its dialog leaves the keyboard where it was.
- "Browse files", in the menu of a host in the book or its button on the row (9.21), shows the
  module with that host: in the empty pane if there is one, otherwise in a new pane, or in place of the last pane at four.
  A host a pane already shows is not opened again: that pane takes the focus, so that the
  double-click on an FTP host (9.21) does not pile up panes. A second pane of the same host is
  chosen from the menu of the locations.

**The path bar**, 36 px, under the header: "Up" (an icon alone, Backspace or Alt + ↑ from the
list), then the folder as a path of segments in the interface font, each a ghost button 24 px
high and 24 px wide at the least that opens its folder, "/" between them in `--faint` (none
after the root, "/" or "C:\", which ends with its own). A short path starts on the left; a path
too long for the pane gives way on the left, the bar scrolling to its last segments, with no
scrollbar. The ring of a segment is drawn inside it, so that the bar does not cut it. A click on the bar, past the segments, turns it into a
field (9.3) with the path selected: Enter opens what is typed, `~` being the home folder, and
Escape gives the segments back, and the keyboard to the pencil, whatever opened the field, with
its ring; Enter gives it to the list of the folder opened. A folder that cannot be opened turns the
field to its error state, with the reason under it. Then five ghost buttons made of an icon alone: "Type a path",
the pencil, which does the same from the keyboard, "Refresh" (F5 from the list), "Show hidden
files", a toggle (9.1) with the eye icon, pressed while the files whose name starts with a dot,
and those Windows hides, are listed, "New folder…" and "New file…", the folder and the sheet
with a plus (7).

**The list.** A header of columns, 26 px, "Name", "Modified" and "Size", separated from the rows
by a `--line-soft` line: a click sorts by the column, a second click reverses the order, and a
chevron in `--muted` says which column sorts and which way, its tooltip in words ("Sorted newest
first: click to reverse"). Folders always come first. The words of the header line up with the
text of their columns: "Name" starts 28 px in, past the icon and its gap, and the buttons of
"Modified" and "Size" give their 4 px of padding back to the edge of their column, derived values,
not gaps of 4.1. The header keeps the room of the scrollbar of the rows, whether it shows or not:
nothing moves when the folder grows long enough to scroll. The header clips, so the ring of its
buttons is drawn inside them, as in the path bar. Then rows of 24 px (4.3, 9.6):

- the folder icon in `--accent`, or the icon of the type of the file (7), 16 px: what opens in
  place is told from a file at a glance, on a row at rest, hovered or selected (2.3, 2.4); the name, cut
  with an ellipsis and whole in its tooltip; for a link, the word "link" after it, in `--muted` at
  11.5 px, as "partly" (9.6). A link to a folder opens as a folder.
- "Modified", the date and the time to the second in 12 px, `--muted` and tabular figures, in the
  format of the settings (9.18): "11-25-2026 14:30:05" by default, AM or PM kept on its line with
  the 12-hour clock, so that two versions of the same day are told apart; the full date in its
  tooltip ("Wednesday, November 25, 2026 at 14:30:05"). The column is 152 px, which holds the
  longest format, "Nov 24, 2026, 10:30:00 PM"; it gives way under 464 px of pane, as the columns of
  the graph do (10.1), measured on the pane, not the window: the date of a row is then hidden from
  the eye only and stays spoken (11), while its sort button goes, since a stop of the tab order is
  never hidden from the eye. An order by date chosen before stays, with no chevron, until a click on
  "Name" or "Size", or a wider pane. It sorts by the exact time.
- "Size", aligned on the right, in tabular figures, in kB, MB and GB of 1,000 bytes ("12.4 MB");
  empty for a folder.
- **The parent row**, "..", comes first while the folder has a parent: the "up" icon and its
  name in `--muted`, no date and no size, never the folder color. A double-click, or Enter, goes
  up, as "Up" does. It is not an item: it is never selected, so a click on it only makes it the
  current row, and Ctrl + A, Shift + click, the menu, dragging and the counts of the foot leave
  it out. The arrows and Home reach it. A drop on it goes into the parent folder, as on a folder
  row.
- **Selecting.** A click selects a row, Ctrl + click adds one or takes it out, Shift + click
  selects up to it, Ctrl + A selects them all. A click gives the list the keyboard, as a right
  click and a drag do (a drop gives it to the pane that receives the files), so that its keys act
  on the row clicked at once, Shift + Tab included, which goes to the stop before the list. After
  any gesture of the mouse, the ring of the current row waits for a key other than Shift, Ctrl,
  Alt or Meta alone (11). A drop selects no first row in the pane that receives the files. The
  arrows move the current row, with the inner ring of 9.6; Shift with an arrow extends the
  selection; from the parent row, which is never selected, the range starts at the first item,
  with Shift + click too. Ctrl with an arrow, Page Up or Down, Home or End moves the current row
  among the items, the parent row apart, and leaves the selection as it is, and Space adds the
  current row to it or takes it out: rows that are not next to each other are selected from the
  keyboard as Ctrl + click does. Ctrl + Shift with them extends the selection, as Shift does. A double-click, or Enter, opens a folder. On a file, it copies the file
  to the pane next to this one, on its right, or on its left for the last pane: into the folder
  that pane shows, as a drag does, after asking about a name already there (9.10), never a move,
  even between two folders of the same place, where the menu offers "Move to …" and Ctrl + drop
  copies. Enter copies the selection when the current row is part of it, the current file
  otherwise, once however long it is held; a double-click copies the file clicked, with Ctrl or
  Shift too. When it cannot go, a warning notification says why and what to do (9.11): "report.pdf
  was not copied", with "Choose a place in the pane next to this one first.", "The pane next to
  this one is not connected yet." or "Already in this folder." F2 renames, Delete deletes, the
  Menu key opens the menu.
- **The focus is never lost in a pane.** When what had the keyboard goes, a location chosen, a
  connection open, the picker back after "Choose another location" or "Cancel", "Go up", "Up" at
  the root, the keyboard goes to the list of the pane, else to the filter of the picker. A folder
  entered with Enter starts on its parent row, with the ring, and so does the list of an empty
  folder when it takes the keyboard; a list that takes the keyboard before its rows come gets its
  current row once they come. Space does nothing on the parent row. In the card of the transfers, a
  button that goes, with what it did or later, when its transfer changes state, gives the
  keyboard to the last button of its row, the one that took its place ("Cancel transfer" becomes
  "Remove", "Send changes" becomes "Cancel transfer"), else of the row in its place, the next
  then the previous; with no row left, to the active pane, as Ctrl + Tab does. "Clear finished",
  disabled once it has cleared, gives it to the last button of the first row left. "Retry" gives
  it to the "Cancel transfer" of the copy started again, once its checks are done, or, when the
  copy does not start, as a row that goes.
- **A click on the empty part** of the list, under the rows, takes the selection away, as
  Escape does; the focus it gives the list does not select the first row (9.6). The list keeps the height of two rows empty under its last row, so that a full
  folder has an empty part too, once scrolled to the end.
- **Dragging from the empty part** draws a rectangle that selects: a 1 px `--accent` border with
  `--radius-xs` corners and no fill, which would hide the selection under it. The rows it
  touches are selected as it grows and let go as it shrinks; with Ctrl or Shift held at the
  start, they add to the selection that was there. A press on the scrollbar scrolls, and never
  starts one. Near the top or the bottom of the list, the
  list scrolls and the rectangle follows. The rectangle stays inside the list: a pointer that
  leaves it, toward the other pane, the path or the foot, draws it to the edge of the list, which
  neither scrolls sideways nor past its end, its empty part included. Nothing of the window is
  selected as text while it is drawn, and a text selected before lets go as it starts, as a click
  does. Escape, while it is drawn, puts the selection back as it was. A row is dragged from the
  row itself: the rectangle never starts on a row.
- **The menu of a row**: "Open" for a folder; for a file, "Open" (file icon) and "Open with…",
  then a separator (below, "Opening a file"); "Copy to …" (copy icon) for each other pane on
  another place and "Move to …" (folder icon) for each other pane on the same place, naming the
  pane and its folder ("Copy to staging · /var/www"): the keyboard way to do what dragging does.
  Then "Rename…", "New folder…", "New file…", "Copy path", "Open terminal here" (terminal icon),
  and after a separator "Delete…", or "Delete 3 items…" for a selection of several. The empty part
  of a list has a menu of its own: "New folder…", "New file…", "Refresh", "Open terminal here",
  and "Show hidden files" or "Hide hidden files".
- **Open terminal here**, in both menus and in the palette, opens a folder in a terminal, in a new
  tab of the SSH module, which it shows: in the menu of a folder, a link to one included, that
  folder; in the menu of a file, in that of the empty part of a list and in the palette, the
  folder the pane shows. The row is the one the menu was opened on, whatever else is selected. On
  this machine, a local terminal that starts there (9.15); on a host, a session on that host whose
  first command, once its shell is ready, is a `cd` to the folder, before the startup command of
  the host, both typed again when a lost connection comes back (9.15). The folder is quoted, so
  that nothing in its name is expanded. The header of the tab says it, "opened in /var/www", in
  the code font, as for a local terminal.
- **Opening a file.** "Open", in the menu of a file, opens it in another program: the program of
  its exception, in the section "Files" of the settings (9.18); else, for a text file, one whose
  first 8 kB hold no NUL byte, the text editor of the settings; else the program the system
  associates with its type. The double-click and Enter keep copying the file to the pane next to
  this one. With several files selected, "Open" and "Open with…" are disabled and say "Select one
  file to open it.". A failure is an error notification that says what to do: "Could not open nginx.conf", then
  "No program named code was found. Check its name or its path in the settings, or choose another
  with “Open with…”."
  - "Open with…" has no icon of its own: its text stands in the column of the others (9.9).
  - "Open with…" is a dialog (9.10), "Open nginx.conf with…": a field "Program", in the code font,
    with "Browse…" beside it, and its hint "A program name, such as code, or its path."; a
    checkbox "Always open .conf files with it", or "Always open files named Dockerfile with it"
    for a name with no extension, which adds the exception to the settings, or replaces the one of
    that extension; then "Cancel" and "Open". A program that cannot be found is refused under the
    field: "No program named code was found."
  - A program is a name found in the folders of the system's PATH, or a path, with no arguments:
    the file is its only argument.
  - **A file of a server** is downloaded to a folder of its own on this machine, opened from that
    copy, and watched for as long as its pane shows that host. While it downloads, the waiting ring
    takes the place of its icon (8), and the word "opening…" follows its name, announced. After a save in the other program, once the copy has been quiet
    for a second, a question asks (9.11): "Send the changes to staging?", the path of the file on
    the server in the code font, and "Send changes". Nothing is sent without that answer. If
    Ramure is behind the other program, its icon in the taskbar asks for attention, and nothing
    takes the focus. A save while the question waits makes no second one.
  - The row of a watched file says so after its name, in 11.5 px as the word "link": "open" in
    `--muted`, or "not sent" in `--warn` while a change waits, in `--muted` on a selected row,
    where `--warn` does not reach 4.5:1: the word says it. Its tooltip says it in full, after its
    name: "nginx.conf · Opened in another program: its changes are sent when you answer.", or
    "nginx.conf · Changed in another program, not sent to staging yet.". Its menu adds "Stop
    watching", with the square (7).
  - A change not sent is a row of the card of the transfers, on `--warn-soft`: "To send", the
    "up" icon in `--warn`, its route "This machine → staging", "Send changes", a small standard
    button, and "Stop watching", a ghost icon button (square). "Send changes" runs it as a copy,
    which replaces the file on the server: "Counting…" while Ramure reads the file on the server
    again, then "Copying…", then "Copied", the pane listing again; a
    failure is "Failed" with its reason and "Retry"; a copy canceled is "To send" again. "Clear
    finished" leaves it, and is disabled while every row runs or waits.
  - "Stop watching" with a change not sent asks first: "Stop watching nginx.conf?", "Your
    changes were not sent to staging. Your copy stays at …", with "Cancel" and "Stop watching", a
    danger button. "Open" on a file whose copy holds a change not sent opens that copy again: it
    is never downloaded over.
  - **Never sent over a newer file.** Before a send, Ramure reads the size and the modified time
    of the file on the server again, the row saying "Counting…": it cannot be sent twice. The same
    as when it was opened or last sent: it sends. Not the same: a dialog (9.10), "Replace
    nginx.conf on staging?", "The file changed on staging after you opened it (11-25-2026
    14:30:05). Replacing it loses those changes: a replaced file cannot be recovered. “Keep both”
    sends your copy beside it, under a new name.", with "Cancel", which has the focus, "Keep both",
    and "Replace", a danger button. "Cancel" leaves the row "To send", and gives the keyboard back
    to its "Send changes", with its ring after a key (11). When the file on the server
    cannot be read, the same dialog says so: "Ramure could not check whether nginx.conf changed on
    staging after you opened it. Replacing it would lose any such changes: …". A file gone from
    the server is sent with no question. After "Keep both", the file on the server is still not
    the one opened: the next send asks again.
  - **Never dropped quietly.** Closing the pane, or showing another place in it, stops watching
    its files. While a change waits, it asks first: "Close this pane?", "nginx.conf was changed
    and not sent to staging. Closing the pane stops watching it; your copy stays at …", and "Close
    pane", a danger button; or "Leave staging?", "… Leaving stops watching it; your copy stays at
    …", and "Leave". Of several files: "3 files were changed and not sent to staging. Closing the
    pane stops watching them; your copies stay at:", then one line per copy. A transfer of the
    pane that runs is said on the line before (9.10). "Quit Ramure?" and "Restart and install…"
    say it the same way, one line per file: "Changes to nginx.conf were not sent to staging. Your
    copy stays at …" (9.15, 9.23).
  - On quitting, the copies of this session are deleted, except those that hold a change not
    sent, which stay where the dialogs said: in the temporary folder of the system, which Ubuntu
    empties when it starts.
- **The foot** of the pane, 26 px, in 11.5 px and `--muted`, counts: "12 items", "3 of 12 items
  selected · 24 MB", and "· 3 hidden" while hidden files are not shown.
- **Under the veil** of a connection that is not open, the list and the buttons of the path bar
  cannot be reached: the panel is all there is to do.
- **While it lists**, the waiting ring and "Loading…" take the place of the count, said to a
  screen reader only when the listing lasts more than half a second, and the rows
  of the folder it leaves stay at 45% until the new ones come. A folder that cannot be listed
  says why in place of the rows, the warning icon in `--bad` before the sentence ("Access denied
  to /root. Check its permissions."), with "Go up", a small standard button.
- "Rename…", "New folder…", "New file…" and "Delete…" open a dialog (9.10). The rename has one
  field, its name selected up to the extension; a name that is taken is refused under the
  field, and so is it for a new folder or a new file: a new file is empty, and never replaces
  one that is there. A new folder or file goes into the folder the pane shows, whatever row the
  menu was opened on, and becomes the selection. The
  deletion says what is lost: "Delete 3 items from staging?", "They are deleted from the server
  for good, with what the folders hold: they cannot be recovered.", or "from this machine",
  "… they do not go to the trash". What a folder holds is named only when a folder goes: "Delete
  Dockerfile from staging?", "It is deleted from the server for good: it cannot be recovered."; a
  folder alone, "…for good, with what it holds: …"; one folder among several items, "…with what
  the folder holds: …". Then "Cancel", and "Delete", a danger button,
  which has the focus: the one destructive confirmation that does (9.10).
- Nothing lists again on its own, except after an action of the pane or a transfer into it:
  "Refresh" does it.

**Dragging.** The selection is dragged from one pane to another, or onto a folder of the same
pane. A row dragged outside the selection becomes the selection. The rows dragged stay in place
at half opacity (9.6).

- **What receives it.** A folder row receives the drop into that folder: it takes the 2 px
  outline in `--accent`, inside the row, as a branch label does (9.4), over an `--accent-soft`
  fill, the tint of the foot that says where the drop goes: on a row of 24 px, the outline alone
  is missed while the pointer moves. The parent row receives it the same way. Anywhere else on a pane,
  its header and its path bar included, the drop goes into the folder the pane shows: the list
  takes the `--hover` tint, which stays apart from the selection in both themes (2.4), where
  `--accent-soft` would come too close to `--sel` in dark. Nothing else changes size or place.
- **What it does.** Between two places, a drop copies. On one place, the same pane or two panes
  on the same host, it moves: a rename, nothing is copied. Ctrl, held at the drop, copies there
  too. While the pointer is over a pane, its foot says it in `--ink` and weight 650, on an
  `--accent-soft` band, as the strip of uncommitted changes speaks (9.22): "Copy 3 items here",
  "Move 2 items into releases". A drop that cannot be made is refused, with the "not allowed" cursor and
  the reason in the foot, in `--muted` and the regular weight, with no band, as the pane takes no
  tint: "Already in this folder.", "A folder cannot go into itself.", "Not connected." A sentence
  too long for the foot is cut with an ellipsis (3.4), with no tooltip: none shows while a drag
  lasts.
- **A name already there.** A copy that would replace something first asks (9.10): "Replace 2
  items in releases?", or "Replace report.pdf in releases?", with "on web-prod" after the folder
  when it is on a server. The facts come first, under the title:
  - one name: its two versions (9.10), "In releases", what is there, then "From src", what is
    copied, with their sizes and dates; the second row ends with "newer", "older" or "same date"
    when both dates are known;
  - several names: the list of all of them (9.10), each with its icon.

  Then the text, one line each, in `--muted`: "A replaced file cannot be recovered."; when a
  folder is among them, "A folder is merged: only the files of the same name inside it are
  replaced."; when the copy brings other items, whose names are free, "The 7 other items are
  copied unless you cancel.", or "The other item…". Then "Cancel", which has the focus, "Skip
  them", "Keep both", and "Replace", a danger button: four buttons, the most a last line holds
  (9.1). With one name, "Skip it". The tooltips of the two middle buttons say what they do: "Keep
  the ones there and do not copy them."; "Copy them under free names and keep the ones there.",
  and with one name, "Copy it as report (1).pdf and keep the one there." when the pane shows that
  folder, otherwise "Copy it under a free name and keep the one there.", the core choosing it as
  it copies.
- **Keeping both** copies each item whose name is taken under the first free name: the number
  in parentheses before the extension of a file, "report (1).pdf", then "(2)", after the whole
  name of a folder or of a file whose only dot leads, "releases (1)", ".bashrc (1)". The name is
  free in the folder and among the names the same copy brings. A folder is copied whole beside
  the one there, never merged. The copied items become the selection under their new names.
- A move never replaces: what is taken stays where it is, and a warning notification says so ("2
  items were not moved", the names in its detail).
- A file is written under a name of its own, then takes its name once whole: a file already
  there is only replaced by a whole one, and a transfer that stops leaves no half file.

**A drop from the system.** Files and folders dragged from the file manager of the system, or
from another program, are sent to a server: the pane of a host receives them as it receives the
rows of a pane of this machine, a folder row with its outline, the rest of the pane with its tint.

- **Always a copy**, Ctrl held or not: a drop never takes a file away from the system. The foot
  says "Copy 3 items here", "Copy report.pdf into releases". On Linux the names are known from the
  moment the pointer enters the window; on Windows only their number, "Copy 1 item here", until
  the drop.
- **Refused**, with the "not allowed" cursor and the reason in the foot: on a pane of this machine,
  "Drop on a server pane to upload.", the file manager being the place to copy between two folders
  of this machine; on the pane of a host not connected, "Not connected.". An empty pane has no
  place to receive them: it takes no tint, and the drop is refused with no word, as anywhere else
  in the window, and as on every pane for the instant, on Linux, before the files of the drag are
  known. A dropped file never replaces the window: the page does not open it.
- **Two items of one name**, from two folders: nothing is copied, and an error notification says
  why (9.11): "Nothing was copied", "Two items are called report.pdf. Drop them separately.". The
  same title, with "Ramure could not read where the dropped files are. Drop them again, or copy
  them from a pane of this machine.", when the system gives no path.
- **After the drop**, the window comes to the front, and the pane that receives the files has the
  keyboard, as after a drag between panes. Then everything goes as for a copy between two panes:
  the question about a name already there, with "From" and the folder the files were dragged from;
  the transfer, "This machine → web-staging"; "Retry", which copies them again from where they
  were.

**Transfers.** A copy runs in the background. While there is one, or a result to read, a card
"Transfers" sits under the panes, as wide as the row, 8 px below it; it goes when it is empty.

- Its header: "Transfers · 2" in 12 px, weight 650, `--muted`, and "Clear finished", a small
  ghost button, disabled while every transfer runs.
- One row each, 28 px; past three rows the card scrolls. From left to right: the state, its icon
  and its word in a column of their own (12), only the icon taking the state color; the word is
  announced when it changes (`role="status"`), "Copied" being the answer: "Counting…"
  and "Copying…" (the 12 px ring), "Copied" (check, `--ok`), "Incomplete" (warning, `--warn`),
  "Failed" (warning, `--bad`), "Canceled" (stop); what is copied, "dist" or "3 items", then the
  way it goes in `--muted`, "This machine → staging", each host in it after the 8 px dot of its
  color when it has one, as on the header of its pane; its tooltip names the folder it goes into;
  between two hosts, the tooltip also says that the files go through this machine. Then a bar of
  120 px (9.23), in `--accent` while it runs, then in the color of the result: `--ok` "Copied",
  `--warn` "Incomplete", `--bad` "Failed", `--muted` "Canceled"; "18.4 of 60 MB · 12 of 40
  files" in 11.5 px and tabular figures; then the speed. The rows share their columns: the bars
  stand one above the other, the amounts taking the width of the longest of them, 192 px at the
  least, the room of "999.9 of 999.9 MB · 99999 of 99999 files", so that the figures of a copy
  under way do not move its bar.
- **The speed**, in a column of its own, 72 px, aligned on the right, in 11.5 px, `--muted` and
  tabular figures: "24.3 MB/s", in the units of the sizes. It is measured on the bytes of the last
  3 seconds and written again once a second: it follows a change of pace and does not flicker. It
  stays empty while Ramure counts and during the first second of the copy. After 5 seconds without
  a byte or a file, it says "stalled", in `--warn`, until bytes move again: "0 B/s" would read as a
  slow copy. Once copied, it keeps the average speed of the copy, counting left out, its tooltip
  saying it whole: "Average speed: 25.6 MB/s. Took 59 seconds."; a copy of less than a second, and
  one "Incomplete", "Failed" or "Canceled", leave it empty. It changes on its own, so its figure is
  never announced (11): a screen reader reads it with its row, with the time left that the eye
  finds in a tooltip, "24.3 megabytes per second, about 40 seconds left", and once copied "Average
  speed 25.6 megabytes per second, took 59 seconds". A copy that stalls is said once, as an
  operation that stopped (11): "big-movie.mp4 stalled"; the pace that comes back is not.
- **The time left** is in the tooltip of the bar and of the amounts, once the copy has run 5
  seconds and while it is not stalled: "A few seconds left" under 10 seconds, "About 40 seconds
  left", "About 3 minutes left", "About 1 hour 10 minutes left". Not in the row, where a second
  figure that moves would cost room and calm.
- A bar whose total was never known, the transfer having stopped while it counted, stays empty;
  a copy with nothing to copy, an empty folder, is full.
- A transfer "Incomplete" or "Failed" sits on a tinted box, `--warn-soft` or `--bad-soft`, with
  `--radius` corners and neither border nor shadow, its row and the lines under it included: a
  result to act on is seen from across the screen. A transfer that runs, is copied or canceled
  stays on the bare card, so that a long list of results stays calm. Last, a ghost button made of an icon alone: "Cancel
  transfer" (stop) while it runs, "Retry" (refresh) after a failure, "Remove" (cross) once it is
  over.
- Under a row that ended badly, in 11.5 px, what happened and what to do: in `--bad` the reason
  of a failure, "The connection to staging was lost. Connect again, then retry."; for an
  incomplete one, in `--muted`, what was not copied and why, the first one named ("2 items could
  not be copied. app.log: Access denied to /var/log/app.log."), what was left out because it was
  already there, and the links to a folder, which are not followed.
- A copy that ends lists the folder it went to again, in the pane that shows it, and its items
  become the selection there: that is the answer, with no notification.
- "Cancel transfer" stops at once: the file being written goes, the files already copied stay.
  Closing a pane that a transfer uses asks first (9.10): "Close this pane?", "A transfer to
  staging is running. It will be stopped; the files already copied stay.", with "Cancel" and
  "Close pane", a danger button. Closing the window asks the same in "Quit Ramure?" (9.15), and
  "Restart and install…" lists them among what the restart stops (9.23).

**Connecting.** The pane of a host connects when it is opened or when "Connect" is clicked. What
the connection says or asks shows in a panel over the list of the pane, under its header, on a
veil, with the words, the buttons and the focus of the panels of a terminal (9.15):
"Connecting to `deploy@server`…" with the ring; "Unknown server", its fingerprint, "Trust and
remember", "Trust this time" and "Cancel"; a password or a passphrase, with "Remember in the
system keyring"; a fingerprint that has changed. The panel is as wide as the pane allows, 360 px
at the most, and its text wraps. "Cancel" gives the pane back to the choice of a location.

- A connection that fails, or is lost, says why in plain words (9.15), "Connection failed" or
  "Connection lost", with "Connect" (main button) and "Choose another location". The rows of a
  lost connection stay under the veil, dimmed. A pane does not reconnect on its own: a click is
  enough, and a transfer that was cut says so in its row.
- Each pane opens its own connection, a secret kept in the keyring makes the second one silent.

**An FTP host** connects with its password, typed or kept, or anonymously; its pane then works as
one of SFTP: the drag, the drop from the system, "Replace" and "Keep both", the transfers. What
differs:

- **The certificate of an FTPS server.** One this machine verifies connects without a question,
  renewed or not. One it cannot verify shows the panel "Certificate not verified", before any
  password is asked, which says why in one line: "It is self-signed.", "It is issued for
  server42.hosting.example, not for ftp.mysite.com.", "It expired on 03-02-2026.", "It is valid
  only from 03-02-2026.", "It is issued by Example CA, an authority this machine does not
  trust." ("by an authority this machine does not trust." when it names none), or "It could not
  be verified:" and the reason TLS gives. A certificate that gives no date or no name says less:
  "It has expired.", "It is not valid yet.", "It is issued for another name, not for
  ftp.mysite.com.". Come next "Issued by" and "Valid until", and its SHA-256
  fingerprint in the code font, broken after a colon only; then "Your password has not been
  sent.", for a host with a password. The buttons are those of an unknown server: "Trust and
  remember", "Trust this time", "Cancel". Pinning every certificate would raise an alarm at each
  automatic renewal: only one the system refuses is remembered. A certificate that could not be
  remembered says so in a warning notification, "The certificate could not be remembered".
- **A certificate that changed.** A certificate trusted for good replaced by another that cannot
  be verified shows "Server certificate changed", the title in `--bad`, with the fingerprint
  trusted and the new one, "Choose another location", the main button, and "Trust the new
  certificate…", a ghost danger button, which a dialog confirms (9.10), "Cancel" having the
  focus. The main button is a way out, as 9.1 does not otherwise allow: here leaving is what the
  panel advises, and the action is the danger. The dialog says what is replaced and how to undo
  it: "It replaces the certificate you trusted, and your password is then sent to this server.
  “Forget certificate”, in the form of the host, removes it." (without the password for an
  anonymous host). SSH sends the user to `known_hosts`; here there is no such file, and a dead end
  would leave no way out.
- **A connection that waited.** A server closes a connection that waits a few minutes: the next
  action opens another, with the same password, kept in memory while the pane is open, and the
  pane says nothing of it. "Connection lost" is for a server that cannot be reached again. A copy
  takes connections of its own, so the pane can be browsed while it runs.
- **Plain FTP** is said where the user decides, in the form (9.21), and where files land: in the
  header of the pane, after the address, the fragment "not encrypted" (12) with the warning icon,
  both in `--ink` so that they read on a tinted header, never cut: the address gives way first,
  then the name of the host. No dialog, no notification, no question at each connection. Choosing
  "None" in the form announces its warning box (11).
- **No terminal.** "Open terminal here" is disabled in the pane of an FTP host, its tooltip saying
  why: "FTP has no terminal."; the palette says "no terminal over FTP".
- **Times.** A server that gives no exact time for its files cannot tell whether a file opened
  elsewhere changed: its send asks as when the file cannot be read ("Ramure could not check
  whether…", above).

### 9.25 Rewording a commit

Giving a commit a new message, without leaving it: the message is edited in place, in the detail
panel, the files of the commit still in view. "Reword" is the word of git and of the interactive
rebase (12).

**Where it starts.** "Reword", a small ghost button at the right of the head of the panel (9.27): ghost rather than the standard of the actions of a card (9.1), since it acts on the
message right under it and comes second to reading it, the lightest level that does the job; F2 on the selected commit of the graph, a key of the list as Enter is, which shows the
detail panel if it is hidden (9.17); "Reword message" in the menu of a commit, without "…", since
it opens no dialog (9.9), F2 recalled on its right; and "Reword message" in the palette, to which
a shortcut can be given (9.18); its hint says "select a commit" when none is
selected, or the changes are. A click on the text of the message stays free, to select and copy
it: the message is never a field at rest.

**Editing.** The label becomes "Commit message". The subject and the description give way to one
text area, the commit field of the uncommitted changes (9.22): the code font, its "N / 72"
counter of the first line, in `--warn` past 72. It is prefilled with the whole message and takes
the focus, the caret at the end of the first line. Under it, on one line, the counter on the left,
then "Cancel", a small standard button, and "Save message", a small main button, at the right, as
in the panel of the changes: the order of a dialog, the main button last, and not that of a strip
(9.1), since the form is a dialog opened in place. The form takes the whole width of the panel.
The rest of the panel, the facts of the commit and the changed files, stays under the form and still
works.

- Enter is a new line. Ctrl + Enter saves, and the tooltip of "Save message" says so. Escape
  cancels, as in a dialog (9.10), from anywhere in the form, and gives the focus back to where the
  edit started: the row of the graph after F2, the button "Reword" after a click. Each request,
  a draft taken up again included, gives the keyboard to the field.
- "Save message" is disabled while the message is unchanged or empty, and says why in its
  tooltip: "Change the message to save it.", "Write a commit message."
- The text typed is a draft of the repository, as the message of a commit is: selecting another
  commit hides the form, coming back shows it again with the draft. A draft of a commit that is
  no longer there goes.

**What it does, said before saving**, under the field, one line each, 4 px apart (9.10). These
lines describe the field and "Save message" for a screen reader (`aria-describedby`), so that
the force push is heard before saving. A name of branch or of ref in them is in the code font,
as an address is in a sentence (9.21):

- HEAD with staged files, in `--muted`: "The 2 staged files are not part of this commit." They
  stay staged: the last commit is amended with its message only.
- An older commit, in `--muted`: "The 3 commits after this one are replayed and get new SHAs.
  The position of `main` is saved in `refs/ramure/backup`." With one commit: "The commit after
  this one is replayed and gets a new SHA."
- A commit already on the remote, in a box on `--warn-soft` with the warning icon, 8 px corners
  (5): "This commit is already on the remote: after rewording it, you will have to force push."
  The amend of the panel of the changes says it the same way, "…after amending it…" (9.14).

**When it cannot be done**, "Reword" is disabled, and its tooltip says why, as its description
for a screen reader and the hint of the menu item do; the palette says "cannot be reworded here",
with the reason in its tooltip (9.12). It is known before any click:

- "This commit is not on main. Switch to a branch that contains it to reword it."
- "A merge commit lies between this commit and HEAD: rewording would flatten it. Choose a more
  recent commit.", and for a merge commit that is not HEAD: "This commit is a merge: only the
  last commit can be reworded when it is a merge."
- "A rebase is in progress. Continue or abort it before rewording.", with the name of the
  operation stopped.
- For an older commit: "Uncommitted changes are in the way: stash or commit them first.", and
  with HEAD detached: "HEAD is detached: switch to a branch to reword an older commit."
- While git works, it is disabled, and F2 shows no sentence: the status bar says what git does
  (9.13).

No sentence says it in the panel at rest (9.1): in a repository that merges often, the same
sentence would stand under almost every commit, between its message and its files. A disabled
button takes no keyboard focus, so its tooltip is out of reach of the keyboard: there, the menu
of the commit says why at its foot when its item is reached (9.9), and F2 too. F2 on a commit
that cannot be reworded changes nothing else than showing it, last in the message zone (9.27),
in `--warn` at 11.5 px with the warning icon, and announcing it (11). It goes with the commit:
the next one shows none. The palette does not show it: a disabled command does nothing (9.12).

**While it saves**, the fields are disabled and the button says "Saving…"; the status bar says
"Rewording…" with the waiting ring (9.13).

**After.** The reworded commit stays selected, under its new SHA, and the graph keeps it in view.
A notification says "Commit reworded", and in its detail, in the code font, the new SHA, the
commits replayed ("2 later commits were replayed.") and, when it was on the remote, "Force push
to update the remote." A failure is said by an error notification, and the form stays open with
the draft.

### 9.26 Conflict editor

Where a conflict of a merge, a rebase, a cherry-pick or a revert is resolved, file by file: the
two sides and the result in three columns, side 1, the result, side 2, aligned row by row and
scrolling as one, and a side of a conflict kept whole with its arrow toward the result, or set
aside with its cross, as in the merge tools of the IDEs.

**Place.** One card in place of the three of the view, under the banner of the operation (9.1),
whose "Continue", "Skip" and "Abort…" stay at hand. It opens with a click on a file of the list
"In conflict" of the changes panel, or Enter or Space on it.

**Its own window.** The editor moves to a window of its own, for more room, on a second screen for
instance, and comes back: a small ghost button of the header, with the icon of a window, before
"Close": "Open in window", its tooltip "Open the editor in its own window (Ctrl + Shift + W)"; in
the window, "Return to main window", its tooltip "Return the editor to the main window (Ctrl +
Shift + W)". The same shortcut does both, in the Git module, and the palette has "Open conflict
editor in a window", "Bring conflict editor back to main window" and "Show conflict editor
window". The editor moves with its choices, its corrections, its current conflict and its ancestor
shown or not: a move is not a close, and nothing is asked. Once it is in its window, the other
files of the same operation open there too, until the operation ends.

- **The window** holds what the work needs and nothing else. At the top, the banner of the
  operation, whose sentence becomes "2 files in conflict: pick one in the list, then continue.",
  or "1 file in conflict: resolve it, then continue.", with no "Show files". Under it, on the
  left, a card "In conflict · 2", 240 px wide, with the rows of the list (9.6), their click and
  their keys, without their buttons; on the right, the editor. No toolbar, no tabs, no rail, no
  status bar. Its title is "Conflict editor". It opens at 1440 × 880 px, 1000 × 600 at least, and
  shows as soon as its page is mounted, on the color of the window and before the repository is
  read, since a hidden view is given no frame to wait for; the size and the place that 4.2 keeps
  are those of the main window. Until the repository is read, the card says "In conflict" with no
  figure. Escape and Ctrl + S act on the editor from its list too, or from nowhere, never from a
  menu or a dialog of the window, which use Escape first, nor from a notification; F8 and F7, in
  the editor. With no file left open, every conflict resolved, Escape closes the window. Under the
  strip of a file no longer in conflict, Escape closes the window, but from a menu or a dialog.
- **Saved, it goes on**: the file leaves the list, and the editor opens the next one, the row that
  took its place, or the first. With no file left, the card of the editor says "All conflicts are
  resolved." and "Continue the merge to finish." (the rebase, the cherry-pick, the revert), and
  the keyboard goes to "Continue", with its ring. A rebase that stops again after "Continue" fills
  the list again and opens its first file. Another file opened in the window, saved or picked in
  its list, is an opening: the editor takes the keyboard.
- **One editor.** A click on a file of "In conflict", in either window, goes where the editor is:
  the same file brings the window forward; another file opens in it at once, or, with choices not
  saved, after "Leave config/settings.txt without saving?", the path as in the header, "The
  choices and corrections made in this editor will be lost for good. The file keeps its conflict
  markers.", "Cancel" focused (9.10) and "Leave without saving". While a file is open in the
  editor, wherever it is, the buttons of its row are disabled, their tooltip saying "This file is
  open in the conflict editor.": the buttons of a row show only on hover and on keyboard focus,
  disabled ones too, so the reason has no sentence beside them (9.1).
- **Its ends.** Closed with choices not saved, by "Close", Escape or the button of the system, the
  window asks "Close without saving?" as the editor does; closed, it gives the keyboard back to
  the main window, on the row of its file. The operation ended from the main window (Continue,
  Skip, Abort…) closes it, or, with choices not saved, leaves it with a strip in `--warn-soft`
  over the editor, "This file is no longer in conflict. The choices made here cannot be saved.",
  and its "Close", which asks nothing more, nor does the button of the system; the editor under
  the strip waits, out of the tab order, and the strip comes first in it and takes the keyboard.
  Under it, Escape closes the window too, and Ctrl + Shift + W does nothing: the choices can go
  nowhere. The strip goes when the file is in conflict again, and the keyboard it had goes to the editor.
  Closing the main window, or the tab of the repository, closes the editor's. When the
  window cannot open, the editor stays in the main window, and the notification says so with the
  reason. Closed, the window gives the keyboard to the row of its file, otherwise the first row of
  the changes, otherwise the graph.
- **Choices not saved.** What would lose them says so first, wherever the editor is: in its window,
  or in the main one, where it may be out of sight, under another tab, another module or the
  settings.
  - "Quit Ramure?" and "Restart and install…" name the files: "The choices not saved in the
    conflict editor will be lost for good: price.txt." (9.15, 9.23).
  - Closing the tab of the repository asks "Close repository demo?", with the same line (9.20).
  - "Abort…" adds a line to what its dialog says is lost (9.1): "The choices not saved in the
    conflict editor are lost too."
  - "Skip" asks only then, and so takes no "…": "Skip this commit?", "The rebase leaves out the
    current commit (git rebase --skip).", then, in a warning, "The conflicts already resolved for
    this commit will be lost for good." and the line of "Quit Ramure?", "Cancel", which has the
    focus, and "Skip commit", a danger button.
- **Another conflict in the same file.** The operation goes on to a commit that conflicts in the
  file open in the editor too, by "Skip" in either window or from a terminal: the editor opens it
  again where it is, with the versions of that commit and nothing of the one before. It is an
  opening: the editor takes the keyboard. When choices not saved are lost and no question said so,
  a warning does (9.11): "Another conflict in price.txt", the path as in the header, "The editor
  shows it now. The choices not saved were for the one before and are lost." The result of one
  conflict is never written into another. A save made before the editor knew writes nothing: the
  other conflict opens, and the same warning says so. A question left open meanwhile, "Replace your
  edits?", "Close without saving?", "Leave price.txt without saving?" or "Skip this commit?", was
  about the conflict before: its answer does nothing.

**The header**, one line: the merge icon in `--warn`, the path of the file in the code font, and
under it what is left, then what git did on its own: "2 conflicts to decide · 4 changes merged by
git", or "No conflict left: the file can be saved · 4 changes merged by git"; with no change
merged by git, the first part alone; a conflict typed by hand that keeps the markers of git, "1
conflict still has the markers of git". Its figures are tabular (3.4). Then "Close" and "Save and mark resolved", small buttons as the actions of a card are (9.1), in
the order of the last line of a dialog: the way out, then the main button, at the right, since
the editor is a step that ends with saving. "Save and mark resolved" is disabled while a conflict
is left; the line under the path says what is left, and its tooltip says why: "Decide every
conflict first.", or "Git is working: wait for it to finish." Saving writes the file and marks it resolved
(`git add`).

**Three columns.** Side 1 on the left, the result in the middle, side 2 on the right, in widths of
1, 1.25 and 1: the result is the widest, it is what is saved. Below 240 px a column no longer
shrinks, and the columns scroll sideways, as one; the header, the toolbar and the ancestor stay.

- **The rows line up.** A line of a side faces its line in the result, a line kept from a side
  faces its line there, and the header of a conflict faces its band. Where a column has fewer
  rows, a blank of the missing height fills it, so that the three columns keep the same height:
  a scroll of one, by the wheel, its bar or the keyboard, moves the three. The wheel moves the
  three together, in the same frame, none behind the others: a notch of the mouse wheel glides
  in `--t-fast`, on `--ease` (8), and a notch that comes during a glide adds its own to it,
  nothing starting again, so that a quick turn speeds up evenly; a touchpad, whose small steps
  already glide, moves them at once, and so does a notch when the system asks for less
  animation. A scroll from anywhere else, the bar, the keyboard, the
  overview, stops the glide where it is. A wheel turned sideways scrolls the column under the
  pointer alone. The bars of the three columns are
  as high, 33 px, a small button and the padding of a bar, so that their first rows start
  together. The blanks follow the result as
  lines are kept or typed. A line typed over still faces the line it was: where the rows changed,
  inside a conflict or outside them, the lines alike face one another, the ones sharing the most,
  and the others face in the same place, from the first. Two lines are alike when what they share
  at their start and their end, spaces around left out, makes at least half of the shorter; past
  200 rows changed on each side, the rows face in the same place only. A blank stays where it
  lines up the rows, under the band of a conflict to decide while the line below is typed. A
  blank before the first line of a conflict goes under its header in a side, and under its band
  in the result: the header and the band stay level, whatever their lines.
- **No wrapping:** a wrapped line would break the rows. A long line scrolls sideways, each column
  on its own.

**The two sides**, read only, each with its line numbers in `--muted`, as in a diff (9.14). Each
side, and the common ancestor, is cut into lines at its own line ending: git gives them in LF
while the file has CRLF when `core.autocrlf` is set, as Git for Windows sets it by default.

- **Side 1, on the left, is the user's** in every operation, whatever git calls it: in a rebase,
  "Your commit", the commit being replayed, which git calls "theirs"; in a merge, a cherry-pick or a
  revert, "Your version". Side 2, on the right, is the other: "Upstream", the commits already
  applied, or "The incoming version". The bar of each side, on the color of its side at
  `--tint-side` over `--panel`, gives its number in a chip, "1" or "2", then its name in weight 650,
  then the commit it comes from in the code font and `--muted`, cut first, then "Keep all", a small
  standard button that keeps this side in every conflict left.
- The two sides take the first two colors of the graph, `--l0` for side 1 and `--l1` for side 2,
  as the preview of the graph does (2.2): the one other place they are allowed. Their tints are
  checked against `--ink` in every theme (2.4). The result has no color of its own: its lines take
  the tint of the side they were kept from.
- **The chip** of a side, "1" or "2", is the letter of a file state (9.6): the code font, weight
  650, on the color of its side at `--tint-side-chip` (30%, 2.7), 16 px in the bars, 14 px in the
  gutter of the result, whose lines are 18 px.
- **A line of a conflict** takes its side's color at `--tint-side` (10%). When its side is kept, the
  tint goes to `--tint-side-kept` (24%), as a line picked in a diff gets stronger (9.14); set aside,
  its text goes to `--muted`.
- **A change that does not conflict**, a line that a side changed from the common ancestor outside
  the conflicts, takes the color of its side at `--tint-side`, as a line of a conflict at rest, and
  a "+" in `--muted` in a narrow gutter of its own, before the numbers of the lines, the sign of a
  line added in a diff (9.14) from the ancestor to this side, so that the color does not say it
  alone (11); its tooltip says "Changed from the common ancestor, merged by git". It has no header
  and no arrow: git has already merged it into the result, and there is nothing to keep. Without a
  common ancestor, a file added on both sides, nothing is marked outside the conflicts; nor in a
  side where a conflict is not found, whose lines would pass for changes.
- **The header of a conflict**, a row of 28 px above its first line, on each side: "Conflict 1 ·
  5 lines" in 11.5 px and `--muted`, then "· kept" or "· set aside" when it is; the header of the
  current conflict is in `--ink` and weight 650, the one mark of the current conflict in the
  sides. A conflict that has no line on one side has no header there. A header is as wide as the
  view of its column, and held in it: however long the lines, and however far the column is
  scrolled sideways, its arrow and its cross stay in view. The band of the result does the same.
- **The arrow and the cross**, at the edge of the header toward the result: two small ghost
  buttons made of an icon alone, 24 px wide and as high as the header, 28 px. The arrow, two chevrons
  toward the result, is the closest to it: at the right of side 1, at the left of side 2, turned
  over; it keeps the side whole ("Keep this side (Enter)"). The cross sets the side aside ("Set
  this side aside (Delete)"). The arrow of a side kept and the cross of a side set aside are
  disabled. Their accessible names say the side and the conflict: "Keep your commit in conflict
  2".
- **What they do.** The arrow keeps the side after a side already kept: the result takes the
  lines of the sides in the order of their arrows, so that both can be kept, in either order. The
  cross lets a kept side go, or sets an open side aside. A conflict is decided once a side is kept,
  or once both are set aside, with no line; one side set aside and the other open, it is still to
  decide. The arrow takes back a side set aside.

**The toolbar**, one line between the header and the columns, with a `--line-soft` line under it,
from left to right:

- "Conflict 1 of 3" between two small buttons made of an icon alone, `up` and `down`, "Previous
  conflict" and "Next conflict" (Shift + F8, F8). The number of the current one is in weight 650,
  the current element (3.3); the figures are tabular.
- The changes merged by git, the same way: "Change 2 of 4" between "Previous change merged by git"
  and "Next change merged by git" (Shift + F7, F7). A change is a run of lines that git merged from one side, a mark of
  the overview strip. Until one is reached, the count alone, "4 changes"; with none, "No change
  merged by git", the two buttons disabled. The next change is the one after the last reached, by
  these buttons or by the strip; it comes to the middle of the three columns, at once (8).
- At the right, "Common ancestor", a toggle (9.1) with the icon of a panel at the bottom, which
  shows the common ancestor under the columns. A file added on both sides has none, and no toggle.

The actions that decide a conflict are on its band, in the result, where the eye is. The verb is
"Keep", everywhere, in the list of the files too.

**The current conflict** is the one last reached: by the toolbar, F8, the strip, an arrow, a cross,
a button of its band or a press on it, the caret put in it in the result, or its header reached in
a side, by ↑ and ↓ or a click. A scroll alone does not change it.

**The order of the lines kept** is that of the sides kept: the order of their arrows; "Keep both"
puts side 1 first, "Keep both, reversed" side 2. A side is kept whole: a line is chosen alone by
typing in the result.

**The result**, editable, in the middle column. The caption of its bar: "Keep a side of each
conflict with its arrow or on its band; it stays editable."

- A line kept from a side carries, in a gutter, the chip of its side, "1" or "2", the letter of a
  file state (9.6) on the tint of its side: the number says where the line comes from, not the
  color alone (11). A line typed by hand has neither.
- A line that git merged from a side, outside the conflicts, carries the chip of its side on its
  tint too: the result says where every change comes from, not only those of the conflicts. A
  line changed alike on both sides has no single side, and no chip. The tooltip of the chip tells
  the two apart: "Kept from side 1" for a line kept from a conflict, "Merged by git from side 1"
  for a change that did not conflict. These marks follow the lines when the text above them is
  typed; a line typed in, split or deleted loses its mark, as a line typed by hand has none.
- **The band of a conflict**, a row of 28 px, faces its headers in the sides. A conflict not decided
  yet is not shown as the markers of git: its band stands in their place, on `--warn-soft`, with the
  letter "!" (9.6), "Conflict 2 of 3", then what decides it, small buttons: "Keep" with the chip
  "1", "Keep" with the chip "2", the chip at 14 px as in the gutter, standard, each on the color of
  its side at `--tint-keep` (12%), `--tint-keep-hover` (24%) on hover in place of `--hover`, and a
  border of that color at `--tint-keep-border` (55%) over `--line`, all of it on hover; their
  tooltips name the side ("Keep your commit", "Keep upstream"). Then "More", a small ghost button
  with a 14 px chevron, whose menu (9.9) holds "Keep both", "Keep both, reversed" and "Keep
  neither", their hints naming the order; "More" is the one label that is not a verb, as the menu
  "View" of the toolbar (9.2). After a choice in that menu, the band it opened from gives way to the
  band of the conflict decided: the keyboard goes to the result, its caret in that conflict, where
  the eye is, at the start of its first line, or just under its band when it keeps no line; the
  columns stay where they are. The caret steps over the band. The markers stay in the file
  underneath, so that saving is refused while one is left. The numbers of the lines it hides are
  skipped: the result counts the lines of the file, markers included, until the conflict is decided.
- Decided, the band stays, above its lines, as the headers of the sides are: on `--panel`, with a
  `--line-soft` line above it, "Conflict 2 of 3 · kept from your commit · 4 lines" (in the middle
  of a sentence, a side is named in lower case, 12), "kept from both", "no line kept" or "edited by
  hand", in 11.5 px and `--muted`, then "Start over", a small
  ghost button, which puts the conflict back as it was. The band of the current conflict is in
  `--ink` and weight 650, as its headers.
- The buttons of a band follow its text, at its left, the band held in the view of the result
  as the headers are in the sides. The text is cut first, whole in its tooltip (3.4); the
  buttons stay, in `--ink`. The buttons of
  the bands are not stops of the tab order: from the keyboard, a conflict is decided in the sides
  (Enter, Delete), as with the arrows, and Ctrl + Z takes a choice back.
- A conflict is decided once a side is kept, or both are set aside ("Keep neither"). The cross on
  its last side kept leaves it to decide again.
- Typing stays free. Typing in a conflict already decided marks it "edited by hand", said in its
  headers; its arrows stay, since they still work. Keeping a side there afterwards asks
  first (9.10): "Replace your edits?", "The lines typed in conflict 2 give way to the lines kept.
  Ctrl + Z brings them back.", with "Cancel" and "Replace edits", the main button, which has the
  focus: nothing is lost that Ctrl + Z does not bring back, so it is not a destructive action.
- **Ctrl + Z** goes back through the choices, an arrow, a cross, a button, and the typing, in the
  order they were made, wherever the focus is in the editor: what was typed since the last choice
  first, then that choice, then what was typed before it. It shows what it undoes, the focus
  staying where it is: the conflict whose choice it takes back becomes the current one and comes
  into view if it is not, and what it becomes is announced, "Choice undone, conflict 1, to
  decide", or, for a choice of several conflicts ("Keep all"), "Choice undone, 3 conflicts back as
  they were"; the typing it undoes comes into view.

**The overview strip**, 12 px wide, at the right of the result, beside its scrollbar, on `--panel`
with a `--line-soft` line on its left: the whole file at a glance, the three columns having the
same height. A mark stands at the height of what it shows in that file, the file laid on the
track of the vertical scrollbar of the result: level with the sideways bar of the editors, the
strip carries no mark, and a click there goes to the end of the file.

- A conflict is a mark across the strip, 1 px from its edges, 4 px high at least, its corners in
  `--radius-xs`; in `--warn` while it is to decide, in `--ok` once decided; edited by hand, a
  dashed `--ok` edge on `--ok-soft`. The current conflict is ringed in `--accent`, 1.5 px, as the
  ring of the keyboard (9.6). The strip is a map of the conflicts: their state is said in words by
  their band in the result and by the header, the color repeats it here (11).
- A change merged by git is a thin line, 2 px high at least, square, too thin to round, in the half
  of the strip of its side, the left half in `--l0` for side 1, the right one in `--l1` for side
  2: the place says it, not the color alone (11).
- A click goes to the nearest mark within 12 px, a 24 px target around the thin ones, or else to
  the place clicked: it comes to the middle of the three columns, at once, as any jump to a place
  (8); a conflict becomes the current one, a change the last one reached (F7). The tooltip of a mark says what and where: "Conflict 2 · lines
  112 to 115 · decided", "to decide" or "edited by hand" in the other states, "Change merged by
  git from Upstream · line 40".
- The strip has no hover of its own: the pointer is a hand over it, and a mark shows its tooltip.
  It has no disabled state either: a click only moves through the file, which nothing locks.
- The strip is not a stop of the tab order and is hidden from screen readers: the counters of the
  toolbar, F8 and F7 give the same from the keyboard. Only 12 px wide, it is the second exception to the
  24 px target, after the handle of a card (9.16), and the keyboard makes up for it.

**The common ancestor**, under the three columns, across their width, 180 px high and 40% of the
editor at most, read only, shows the current conflict as it was before both changes, with the 3
lines around it, numbered as in the file. Its lines take the tint of a current conflict, `--muted`
at `--tint-current-line` (30%), and the panel follows the current conflict. Its place in the
ancestor comes from the diffs of the ancestor against each side, so that it shows whatever the style
of the conflict markers (the ancestor written between them, with `merge.conflictStyle diff3`, is the
way left when neither side gives it). The caption of its bar says which conflict and which lines, so
that the tint does not say it alone (11): "Before both changes: conflict 2, line 35."; when the
ancestor had no line there, "Before both changes: conflict 3 had no line here, both sides added
theirs after line 50.", the 3 lines around the place shown; when the conflict is not found in it,
"Before both changes. Conflict 2 was not found in it.", the whole ancestor shown. It is not
announced: the sides say the conflict reached.

**Keyboard.**

- The two sides are stops of the tab order, a side with no conflict to go through excepted, and a
  click on a side, its text or a button, gives it the keyboard; the ring of its conflict shows for
  the keyboard only (9.6). The tab order follows the screen: the header, the toolbar, then side 1,
  its "Keep all" and its conflicts, the result, then side 2, then the ancestor when it is shown,
  which ↑ and ↓ scroll; the arrows and crosses are reached through their side, not one by one.
  In a side, ↑ and ↓ go from conflict to conflict, Home and End to the first and the last, with
  the inner ring of 9.6 on its header; Enter keeps the side, Delete (or Backspace) sets it aside;
  ← and → scroll a long line sideways, since it does not wrap. What the conflict becomes is
  announced: "Conflict 1, Your commit, 4 lines, kept".
- However the result takes the keyboard, with Tab or as the editor opens, it takes it where the
  eye is, and the columns stay where they are; after a choice of "More", in the conflict decided
  (above). While it does not
  have the keyboard, its caret waits there, scroll after scroll: where it was when that is in
  view, otherwise on the current conflict when that is in view (just under its band while it is to
  decide, since the band takes no caret), otherwise on the first line wholly in view. Typing then
  scrolls nothing either. The result shows that it has the keyboard by its caret and by the tint
  of the line of the caret, `--accent` at `--tint-caret-line` (6%), which shows only then.
- The two "Keep all" buttons name their side for a screen reader: "Keep all of your commit".
  "Keep all" that decides the last conflict is disabled for good: the keyboard goes to "Save and
  mark resolved", the next step.
- F8 and Shift + F8 go to the next and the previous conflict, F7 and Shift + F7 to the next and
  the previous change merged by git, Ctrl + S saves once nothing is left
  to decide, Escape closes, after "Close without saving?" when something was changed: "The
  choices and corrections made in this editor will be lost for good. The file keeps its conflict
  markers."
- **Opening and closing.** The editor takes the keyboard as it opens, from a click as from a key:
  side 1, on its first conflict to decide, otherwise the result. A file that cannot be merged line
  by line, or that could not be read, gives it to "Close": keeping a side of it is a choice to
  make, not a default. While it is open, the cards it covers, and their handles, are out of the tab
  order; the toolbar and the bar of the operation stay at hand. Closed, by Escape, "Close" or
  saving, it gives the keyboard back to the row of its file in "In conflict", otherwise to the row
  that takes its place there, the next file to resolve. With no conflict left, the keyboard goes to
  the row of the file where it now is, among the staged files, otherwise to the first row of the
  changes, otherwise to the graph, or to the terminal while the graph is hidden (9.17). A file
  resolved as it was before leaves nothing changed, and the changes panel goes. It is the same
  after a stay in its own window. The ring comes with it after a key, not after the mouse (9.9, 11).
- The captions of the bars of the result and of the ancestor are sentences: "Keep a side of each
  conflict with its arrow or on its band; it stays editable.", "Before both changes."

**A file that cannot be merged line by line**, binary, too large, or deleted on one side, says so
in place of the panes, with "Keep your commit" and "Keep upstream" (or their merge names), side 1
first.

### 9.27 Commit detail

The detail panel of a commit selected in the graph. The user goes from commit to commit with the
arrow keys and reads it in a glance, each time: what the commit is about, who made it and when,
where it is, then which files it changed. The panel says it in that order, in zones that are
seen as such.

**The head**, one line: the "Commit" label, the short SHA in the code font in `--muted`, its
full value in the tooltip, then the button that copies the whole SHA, a 24 px ghost icon; "Reword"
at the right (9.25).

**The commit**, 8 px under the head:

- The subject, `--fs-title`, `--fw-strong`, `--ink`.
- 4 px under it, one line at 12 px: the author in `--ink`, then " · " and the date in `--muted`,
  short, in the format of the settings ("11-17-2026 16:47:03", 9.18), the full date in the
  tooltip, tabular figures.
- Then, 4 px apart, each on a line at 12 px in `--muted`: where the commit is, with its icon
  (7), the cloud and "On the remote", or the computer and "Local only, not pushed yet", when the
  repository has a remote; "Refs", then the branches and tags on the commit, their names in the
  code font in `--ink`, cut on the right with the whole list in the tooltip (3.4); "Parent" or
  "Parents", then each parent as a small ghost button with its short SHA in the code font, which
  selects that commit in the graph. Since the detail is drawn again, the row of that commit in the
  graph takes the keyboard, with its ring after a key, without it after the mouse (9.9, 11); the
  graph hidden, the first parent link of the detail drawn again takes it, or its first button for
  a first commit. A parent that is not loaded changes nothing but its warning: the keyboard stays
  on its link. A first commit says "No parent: first commit".

**The message**, its own zone: the description in `--ink` at `--fs-body`. The hierarchy comes
from the size and the weight of the subject, not from a grey.

- The lines of a paragraph are joined to the width of the panel: git messages are cut at 72
  characters, and kept as they are, they alternate long and short lines in a narrow panel. A
  line that starts with "--amend" or "#182" is joined. Paragraphs are 8 px apart.
- A list keeps one item per line. An item starts with a list sign followed by a space ("- ",
  "* ", "• ", "1. ", "1) "), as written; the indented lines under it continue it, and are joined
  to it. The sign hangs: the lines of an item line up with its first word, and an item indented
  under another one lines up with the first word of that one. The lines before the first item,
  when none is indented, are joined into one line that leads the list ("Changes:").
- A paragraph is kept as written when one of its lines starts with ">", or "#" followed by a
  space, when a line starts with a space or a tab with no item above it (a block of code), or
  when a line that is not indented follows an item.
- **Eight lines at most.** A message, its description and its trailers, no taller at the width
  of the panel than eight lines of the description, counted to the nearest line (the gaps
  between paragraphs aside), is shown whole. A longer one is cut at the end of its sixth line, with an ellipsis, and "Show whole
  message", a small ghost button (9.1), follows 6 px under it: the arrows go from commit to
  commit with the files in view. The button shows the message whole and becomes "Show less";
  the choice holds for the commits that follow, until "Show less", for as long as the
  application runs. It is a disclosure (9.1), with `aria-controls` on the message. The cut
  message has no tooltip: the button shows the rest (3.4).
- The trailers of git, the last paragraph whose lines all read "Token: value", the token a word
  that starts with a letter, then letters, digits and hyphens ("Co-Authored-By: …",
  "Signed-off-by: …"), are set apart 12 px under the description, one per line, in `--muted` at
  11.5 px. They close a description: a paragraph alone stays one, since the body of a merge of
  GitHub, the title of the pull request, often reads "Area: what changes". "Closes #182." is not a
  trailer either: it stays in the description.
- The view only changes the layout: "Reword" edits the message as written.
- Why the commit cannot be reworded comes last in this zone, 12 px under the message or its
  button, once F2 has asked for it (9.25).

**The files**, the last zone: one heading line, "Changed files · 14" at 12 px, `--fw-strong`,
`--ink`, never cut, the count in the American format ("Changed files · 18,000"), then the choice "List" / "Tree" (9.6), and at the right the totals of the commit, "+320" in `--ok` and "−41" in
`--bad`, tabular figures. For a merge, "(against the first parent)" goes on a line of its own
under it, in `--muted` at 11.5 px. Then the list, its first row 6 px under the heading, each file
with its counts of lines (9.6). Beyond 2,000 files, the lines are not counted, which would take
git longer than the list itself: the rows and the heading show no counts of lines, and the
heading keeps the count of files.

- While git lists the files, the heading says "Listing changed files…" after the waiting ring
  (8), the words saying the wait beside it, and three ghost lines stand in their place: still,
  bars in `--hover` with square corners, which cannot be clicked, with no gradient and no
  shimmer. The line changes when the files come, its words and its place with it. The description comes with the files, so the message zone shows
  then. A failure says so in `--bad` in place of the files,
  and a commit that changes no file says "This commit changes no files."

**Between the zones**, a `--line` line the whole width of the card, its scrollbar apart, 16 px
under a zone and 12 px above the next (6). A commit with no description and no trailer has no
message zone, and so one line less, until F2 asks why it cannot be reworded (9.25).

- While the message is edited (9.25), the form takes the place of the subject and the message,
  and the rest of the zone of the commit goes under the form, as its own zone.
- Going to another commit shows its detail at once, with no fade (8). Its files come once git has
  listed them.

### 9.28 Undo and redo

The last git actions of a repository are taken back, then brought again, without knowing the
commands of git.

- **What is undone.** A commit, an amend, a reword, a switch, to a branch or to a commit, a branch
  created, deleted or renamed, the branches deleted by a clean-up (9.30), as one action, a reset,
  soft, mixed or hard, and a discard. A hard reset and a
  discard keep a copy of what they remove from the files, in the objects of git, so that undoing
  them brings it back. The rest is not undone: what reaches the remote, a push, a branch or a tag
  deleted there; a fetch, which changes nothing of the work; staging and unstaging, which are
  their own way back; and, for now, merge, rebase, cherry-pick, revert, pull, tags, stashes and the
  first commit of a branch without any.
- **The history** is that of the tab. Each action undone goes to the side of what can be redone; a
  new action empties that side, as in an editor. It holds the last 50 actions, and goes when the
  tab closes or Ramure quits. An action made outside Ramure is not in it. An action of Ramure
  that is not undone and moves the branch, a pull, a merge, a rebase, a cherry-pick, a revert,
  a first commit, the end of an operation that stopped, empties it: what came before no longer applies, and the
  toolbar does not offer an undo that would be refused.
- **An action is named** by its verb and its object, in lower case after "Undo", "Redo", "Undone:"
  or "Can’t undo": "commit “Fix the parser”", "amend “Fix the parser”", "reword “Fix the
  parser”", "switch to main", "create branch feature/x", "delete branch feature/x", "delete 4
  branches", "rename branch a to b", "reset main to 3f2a9c1", "discard changes to “a.txt”", "discard changes to 3
  files"; a message cut at 50 characters, a count in the American format.
- **Before going back or forth**, the core checks that the repository is as the action left it.
  Otherwise it changes nothing, and a warning notification (9.11) says so, its title naming the
  action, "Can’t undo commit “Fix the parser”", its text why, then what to do, or, when there is
  nothing to do, that nothing was changed:
  - the branch moved since, by a commit in a terminal, a pull or another program: "main has moved
    since. Nothing was changed."; the history no longer applies, and is emptied;
  - the commit to take back is on the remote: "It is already pushed to origin/main: undoing it
    would need a force push. To take it back, revert it.", with "Revert" as its action, which
    reverts the commit (a new commit that cancels it, nothing rewritten on the remote); an amend,
    a reword or a reset already pushed has no commit of its own to revert, and its text stops
    after "force push.";
  - uncommitted changes would be overwritten: "It would overwrite your uncommitted changes.
    Commit or stash them first."; a file changed since its discard: "a.txt has changed since:
    undoing would overwrite it. Nothing was changed."
- **In the toolbar**, "Undo" and "Redo" are two actions of a group of their own after "Branches
  and stashes" (9.2), each an icon above its label. Their tooltip names the action and the
  shortcut: "Undo commit “Fix the parser” (Ctrl + Z)", "Redo delete branch feature/x (Ctrl +
  Shift + Z)". Disabled, its tooltip says why: "Nothing to undo", "Nothing to redo", or, while
  the conflict editor is open, "Not while the conflict editor is open."; while git works, as
  every action, its icon turning while it is the one at work (9.2). Disabled, "Redo" keeps its
  place: nothing moves. After the last undo made from the keyboard on "Undo", which stays
  disabled, the keyboard goes to "Redo", and the other way round (11).
- **After an undo**, a success notification says what was undone and what it gave back: "Undone:
  commit “Fix the parser”", then "main is back at 3f2a9c1. Its changes are staged, and its
  message is in the commit box."; when the box held something typed, it keeps it, and the text
  says so: "Its changes are staged; the commit box keeps what you typed.". Its action, "Redo",
  for 9 s. After a redo: "Redone: commit “Fix the parser”", with "Undo". The next undo or redo
  closes it, and so does all that takes away what it offers: a new action, which "Undo" would take
  back in place of the one named, what empties the history, or the tab closed. While git works, or
  while the conflict editor is open, its button is disabled, as those of the toolbar, and its
  tooltip says why: "git is working: wait until it has finished", "Not while the conflict editor is
  open.". A refusal that offers "Revert" closes and waits in the same way: on another branch, or in
  a tab closed, it would revert the commit elsewhere than where it was refused. A redo asks
  nothing, even of a discard or a hard reset: the core refuses it when the files changed since, and
  an undo brings them back again. The actions themselves add no notification for this: the toolbar
  shows that an undo is at hand.
- **The keyboard.** Ctrl + Z undoes and Ctrl + Shift + Z redoes, in the Git module, but never in a
  text field, a terminal, the conflict editor or a dialog, where they edit what has the keyboard
  (9.26). The palette has "Undo commit “Fix the parser”" and "Redo …", disabled with "nothing to
  undo", "nothing to redo" or "git is working".
- **While it runs**, the status bar says "Undoing…" or "Redoing…" (9.13), and the working bar runs
  (8): the user asked for it.
- **The dialogs** that ask before a discard or a hard reset say what comes back, and until when:
  "The unstaged changes are removed from your files. Undo brings them back, until you close the
  repository, pull, merge or rebase."; for a new file, "This file is new: only Undo brings it
  back, until you close the repository, pull, merge or rebase." The copy is made before the
  discard: when it cannot be, nothing is discarded, and an error notification says so.

### 9.29 Text comparator

Two texts, pasted or typed, side by side, their differences drawn in place, both of them
editable: two configurations copied from two servers, two JSON payloads, two SQL queries, two
XML files, two outputs of a command, read at a glance, fixed in place and copied back.

- **The module.** "Compare texts" in the rail, after "Files", with its icon: two sheets side by
  side, a line in each at a different height (7). Ctrl + Shift + X, or "Show text comparison" in
  the palette, shows it from anywhere; shown from the keyboard, it gives the keyboard to the left
  text (11). It sits on `--side`: the tab bar of its comparisons at the top (9.7), then one card,
  8 px under the bar and from the other edges.
- **The card**, from top to bottom: the toolbar, a `--line-soft` line under it; the bars of the
  two texts, 33 px high, as those of the columns of the conflict editor (9.26); the two texts,
  half the width each, the channel of the copies between them, 58 px on `--panel` (below); at
  the right of the right text, the overview strip, 12 px wide.
- **Comparisons**, one per tab, eight at most, kept while Ramure runs, across the visits to the
  other modules. Each keeps its two texts with their histories, where they were scrolled, the
  caret, the current difference, its two options and its notes. The texts are never written to
  disk: a configuration or a log pasted there may hold a password. Ramure quits without asking
  about them.
  - **The bar** is the tab bar of 9.7, shown even with one comparison, so that the card never
    moves when a second one opens. Its "+" says "New comparison (Ctrl + T)".
  - **The name** of a comparison is "Comparison", then "Comparison 2", "Comparison 3", the
    smallest free number, as the local terminals (9.15). F2 on a tab that has the keyboard, a
    double-click on a tab, or "Rename comparison" in the palette, turn its name into a field in
    place (9.3), 24 px high in its tab, the name selected: Enter, or leaving the field, keeps
    it; Escape takes it back; an empty name gives it back its own, "Comparison 2". The keyboard
    then goes back to the tab.
  - **Its state** follows its name: the number of differences as a counter (9.5), "999+" past
    999, or the check icon in `--ok` when the texts are identical, what the toolbar says of the
    last comparison, which stays while a newer one runs; nothing when a text is empty, when the
    texts are not compared, and before a first answer. Its tooltip gives the name and the counts,
    "Comparison 2 · 412 lines on the left, 398 on the right · 7 differences", or "… · the texts
    are identical"; its accessible name, the name and the state, "Comparison 2, 7 differences",
    or "Comparison 2, the texts are identical": beside the name, the state is a lower-case
    fragment (12).
  - **A new comparison**, by the "+", Ctrl + T or "New comparison" in the palette, comes after
    the last tab, its texts empty and its options off, and puts the caret in its left text,
    where Ctrl + V works at once.
  - **From one to another**: a click on a tab; Ctrl + Tab and Ctrl + Shift + Tab, from anywhere
    in the module, the texts included; the arrows on the tabs, which are a tab list as those of
    the terminals (9.7), Enter giving the keyboard to the left text. The card stays, and so does
    the keyboard, now on the comparison shown: on the tab clicked, or where it was in the card. A screen reader hears the comparison
    shown and its state, "Comparison 2, 7 differences".
  - **A comparison left while it is compared**, or with more than 1 MB of text in all, lets its
    comparison go: it keeps its texts, its scroll, its current difference and the state of its
    tab, and is compared again when it is shown, the ring and "Comparing…" saying so past 1 MB,
    as a first comparison does (below, "Large texts").
  - **Closing**: the cross, the middle click, Ctrl + W or "Close comparison" in the palette close
    it at once, with no question. One that holds a text: the notification "Comparison 2 closed"
    offers "Undo" for 9 s (9.11), which puts it back at its place, shown, as it was, its
    histories included. It needs no detail: its title says what goes, and "Undo" that it comes
    back (12). One with both texts empty closes with no notification. The last one
    leaves a new empty "Comparison" in its place. The keyboard that was on the tab closed goes
    to the tab shown in its place (11); in the card, it stays where it is, now on the comparison
    shown. A middle click pastes only into a text: on Linux it would otherwise paste the
    selection of the screen into the text that last had the caret, wherever it lands.
  - **Reopening**: "Reopen closed comparison" in the palette, with no shortcut by default, brings
    back the comparison closed last, as "Undo" does: the three closed last are kept while Ramure
    runs, the oldest going first; with none, it is disabled, "none closed". A comparison brought
    back while the only one open is empty takes its place.
  - **Eight at most**: the window must stay quick, and a comparison may hold 20 MB. With eight
    open, the "+" is disabled, its tooltip saying why, "8 comparisons are open: close one to open
    another."; so are "New comparison" and "Reopen closed comparison" in the palette, "8 open".
    Ctrl + T, and "Undo" of a closed comparison, say it in a warning notification, "8 comparisons
    are open", "Close one to open another."
- **A text** is an editor in the code font, on `--bg`: its line numbers, a narrow column for the
  signs, and its own history, Ctrl + Z undoing in it. Its bar holds its name, "Left" or "Right",
  in weight 650, then its count of lines in `--muted` ("412 lines"), then "JSON", "SQL" or "XML"
  as a counter (9.5) when it reads as one, and at the right its actions, small ghost buttons: "Format",
  "Paste", "Copy", "Clear". Its lines never wrap: a wrapped line would break the rows. The two
  texts scroll as one, up and down and sideways, so that a difference far to the right stays
  level.
- **Empty**, a text says in its middle, in `--muted`, "Paste or type the first text.", or "…the
  second text." on the right, and its bar "0 lines". Shown from the keyboard, the module puts the
  caret in the left text, where Ctrl + V works at once; shown with the mouse, it leaves the
  keyboard on the rail (11), and a click in a text puts the caret there.
- **The comparison** runs by itself, as soon as both texts hold something, and again a moment
  after each change, with no button. While one text is empty, the other shows as it is, and the
  toolbar says "Add a text on the right to compare." (or on the left); both empty, it says
  nothing. Identical texts: the check icon in `--ok` and "The texts are identical." With no
  difference to go through, the counter and its arrows are not shown: the sentence takes their
  place.
- **Two options** change what counts as a difference, two toggles (9.1) of the toolbar, named by
  what they change: "Ignore whitespace" and "Ignore case". Ignoring whitespace, the spaces and
  the tabs at the start and the end of a line, and a run of them inside it, do not count, as
  `git diff -b`; a space where there was none still does, and so do the line breaks. Ignoring
  case, "SELECT" and "select" are the same. Both are off in a new comparison; each comparison
  keeps its own, as its texts, and not when Ramure quits. A line that
  differs only by what is ignored is shown as it is, with no tint. Pressing one compares the
  texts again at once, and says what that gives to a screen reader (11): "3 differences", or
  "The texts are identical when whitespace is ignored."; a text changed before that answer
  takes its place, and is not announced, as typing. Each can be given a shortcut in the
  settings (9.18), none by default, as "Swap sides"; their tooltips then name it (9.1).
- **When whitespace, or case, is the only difference**, which would show lines that look alike,
  the toolbar says "Only whitespace differs.", "Only case differs." or "Only whitespace and case
  differ.", the toggles being in the same line: no second button of the same name beside the
  sentence. Meanwhile, the spaces or the letters that differ take the tint of a word that
  changed, so that their place can be seen. Past 2 MB in all, this is not looked for: it would
  take as long as the comparison again. When what is ignored leaves nothing, the check
  and "The texts are identical when whitespace is ignored.", "… when case is ignored.", or "…
  when whitespace and case are ignored."
- **The differences** speak the language of the diff (9.14). A line only on the left, or changed,
  is on `--tint-removed` of `--bad`, a "−" in `--bad` in its sign column; on the right, on
  `--tint-added` of `--ok`, with a "+". A line typed over faces the line it was; a line with no
  line facing it has the hatch of 9.14 on the other side, which keeps the rows of the two texts
  level. In two lines facing one another, the words that changed take the tint of their line,
  stronger by `--tint-line-pick`; past 2,000 characters, a line is tinted whole. The line endings,
  CRLF or LF, are never a difference. The lines found once on each side are anchors, as a
  patience diff takes them: the texts are cut at them, so that a long text with thousands of
  changes keeps its differences apart. Past 2,000 changes between two anchors, what lies between
  them is one difference. The line of the caret keeps the tint of its difference, the tint of the
  caret over it. The selection is lighter than in the other editors, at `--tint-line-pick` of
  `--accent`, and drawn under the tints of the lines and of the words, so that the code still
  reads over a difference (2.4); it stays while the text does not have the keyboard.
- **The toolbar**, from the left: the previous arrow, "Difference 3 of 7", the next arrow, as in
  the conflict editor (9.26), "7 differences" before one is reached, their tooltips "Previous
  difference (Shift + F8)" and "Next difference (F8)"; then the counts of lines, "+12 −8", as in
  the header of a diff; at the right, the two options, then "Swap sides", a small ghost button
  with its icon, and "Format both", a small standard button. When room runs short, the sentence
  of the state gives way first, then the counts; the counter and its arrows never, nor the
  options.
- **The current difference**, reached with F8, Shift + F8, the arrows, the strip or a click in
  it, comes to the middle of the texts. Its line numbers are in `--ink` and weight 650, and its
  mark on the strip is ringed in `--accent`, as the current conflict (9.26). F8 announces it,
  "Difference 3 of 7, lines 12 to 14 on the left, lines 12 to 15 on the right", a side of one line
  "line 3 on the right", a side with no line "no line on the left"; a comparison done while typing
  or after a paste is not announced (11), "Comparing…" neither.
- **The overview strip** shows every difference in the whole texts, each level with its lines
  when the texts are shorter than the area: its lines on the left in the left half, in `--bad`,
  those on the right in the right half, in `--ok`. Its tooltip, "Difference 3 · lines 12 to 14 on
  the left, lines 12 to 15 on the right", in the words of the announcement. A click goes to the nearest one. It is not a stop of the tab
  order and is hidden from screen readers: F8 does the same (11). It is a target narrower than
  24 px, one of the exceptions of 11.
- **Copying a difference** from one text to the other fixes it at once, from the mouse, the
  keyboard or the palette.
  - **The channel** between the two texts, 58 px on `--panel`, with no line, scrolls with their
    rows. At the first row of the current difference, and of the one under the mouse, centered
    on that row, it holds two small ghost buttons made of an icon alone, 24 × 24 px (9.1), 2 px
    apart as the actions of a row (9.6): the two chevrons (7), toward the right on the left,
    "Copy to the right", and toward the left on the right, "Copy to the left". Where the side a
    copy comes from has no line, the copy removes the lines of the other side: its button takes
    the trash, "Remove from the right". Their accessible names say the difference, "Copy
    difference 3 to the right", "Remove difference 3 from the left" (7); on the current
    difference, their tooltips name their shortcut, "Copy to the right (Alt + →)". A difference
    taller than the area keeps them in view while its rows are. They are not stops of the tab
    order: Alt + → and Alt + ← do the same from the keyboard (11). They belong to the comparison
    of the texts as they are: while a text is typed into, the channel is empty until the next
    answer. They go with their difference: after a click, the one pressed leaves with the
    difference it copied, the one exception to a button that does not move (9.1).
  - **The difference under the mouse**, in a text or in the channel, adds `--tint-line-hover`
    to the tints of its lines on both sides, as a line of a diff hovered to be picked (9.14), so
    that what its buttons act on can be seen; the hatch of a side with no line stays as it is.
  - **A copy** puts the lines of the difference, as written on the side it comes from, in place
    of those of the other side; a line shown as equal, under "Ignore whitespace" or "Ignore
    case", is never touched. It is one step of the history of the text it changes: Ctrl + Z
    undoes it, in that text, or from anywhere in the module while it is the last change to
    either text, the texts staying where they are scrolled, and the difference it gives back
    becomes the current one, in the middle of the texts; the other text keeps its own history.
    A copy asked while the texts are being compared waits for the answer: it never acts on a
    difference of before. It needs no notification: the change shows in place.
  - **After a copy**, the difference that takes its place becomes the current one: the next one,
    or the previous one after the last. Copied from the keyboard, it comes to the middle of the
    texts and is announced as F8 announces it; with none left, the sentence of the toolbar is,
    "The texts are identical.", or "… when whitespace is ignored.". A click on a button gives
    the keyboard to the text it changed, the caret at the end of the lines copied, or where the
    lines removed were, as a click in a text would (11); Ctrl + Z there undoes it.
  - **Alt + → and Alt + ←** copy the current difference to the right and to the left, from
    anywhere in the module, a text included: the arrow says where the lines go, whichever text
    has the keyboard. In a text, they take the place of the moves of the caret by a unit of
    syntax, which a text pasted to be compared does not need; Ctrl + ← and Ctrl + → still move
    it by a word. Each can be given another shortcut in the settings (9.18), "Copy difference
    to the right" and "Copy difference to the left".
  - **Copying all**, "Copy all differences to the right" or "… to the left" in the palette,
    with no shortcut by default, copies every difference in one step of the history. Its
    notification, "Copied 7 differences to the right", offers "Undo" for 9 s (9.11), which
    undoes it while the text is still as copied; once the text has changed since, it compares
    the texts again and changes nothing, as the "Undo" of "Format both" or of "Clear": Ctrl + Z
    in the text goes back step by step.
  - **Copy, the word.** "Copy to the right" puts lines in the other text; the clipboard keeps
    "Copy" alone, in the bar of a text, and "Copy left text" in the palette. The palette and the
    accessible names say "difference", "Copy difference to the right", which keeps them apart,
    and so do their icons, the chevrons and the sheets.
  - **Nothing to copy**: with no difference, the four commands are disabled, "no difference";
    with differences but none current, the two of the current one, "no current difference".
    Texts that are not compared, too large or whose comparison failed, have no buttons.
- **Paste** replaces the whole text with the clipboard, Ctrl + Z bringing the old one back.
  **Copy** copies the whole text: "Left text copied"; refused by the clipboard, "Could not copy the
  left text", "The clipboard refused it. Select the text and copy it with Ctrl + C." **Clear**
  empties it, and is disabled on an empty text: Ctrl + Z in the text brings it back, and the
  notification "Left text cleared" offers "Undo" for 9 s (9.11), which gives the text back where
  it was scrolled, with the difference that was current. After each, the keyboard goes into the
  text. The "Undo" of a comparison that is no longer shown shows it, then undoes. The clipboard
  is read by the core of Ramure, the webview of Linux not letting a
  page read it; when it cannot be read, an error notification says why, the words of the system
  between parentheses, then what to do: "The clipboard could not be read (…). Paste with Ctrl + V
  in the text."; when it holds no text, an image or nothing, "Nothing to paste", "The clipboard holds no
  text: copy one first." The buttons of the two bars are named for a screen reader as the palette
  names them, "Paste in left text", "Format right text". **Swap sides**
  exchanges the two texts, each with its history, and each text keeps its side: its name, its
  color and its place.
- **Format**, for JSON, SQL and XML in this version, writes the text again in place: only the spaces
  and the line breaks between its tokens change, so that two texts laid out alike show only what
  differs. Its tooltip says in which language, "Format this text as SQL; Ctrl + Z undoes it".
  The language is read from the start of the text, its first 2,048 characters. A text that
  ended with a line break keeps one.
  - **JSON**, when the text starts with "{" or "[", spaces left out: two spaces per level; its
    strings, its numbers, the order and the repeats of its keys stay as written.
  - **SQL**, when the text starts with a statement, the comments before it skipped: `SELECT`,
    `WITH` and a name followed by `AS (`, `INSERT INTO`, `UPDATE` with its `SET`, `DELETE`,
    `MERGE INTO`, `CREATE`, `ALTER` or `DROP` of a table, a view, an index or another object,
    `TRUNCATE`, `EXPLAIN`, `GRANT`, `REVOKE`. Each clause starts its line, its items after it,
    two spaces in, one per line after each comma: `SELECT`, `FROM`, `WHERE`, `GROUP BY`, `HAVING`,
    `ORDER BY`, `LIMIT`, `OFFSET`, `UNION`, `INTERSECT`, `EXCEPT`, `INSERT INTO`, `VALUES`,
    `UPDATE`, `SET`, `DELETE FROM`, `WITH`, `RETURNING`, `WINDOW`, `QUALIFY`, and the `USING` and
    each `WHEN` of a `MERGE`; `DISTINCT`, `ALL` or `TOP n` stay on the line of their `SELECT`.
    `AND` and `OR` start their line, except
    the `AND` of a `BETWEEN`; a join starts its line under `FROM`, its `ON` after it; a subquery
    goes two spaces in from the line of its "(", its ")" back on that line's margin; `CASE` puts
    each `WHEN` and its `ELSE` on a line of their own, two spaces in, and its `END` back on its
    margin; the columns of a `CREATE TABLE` take a line each. Between the parentheses of a
    function, a list or a window (`OVER (…)`), nothing breaks. Two statements are a blank line
    apart. The words keep their case; the strings, the quoted names and the comments stay as
    written, a comment keeping its line; where two tokens touched, a line break may part them,
    never a space. The strings of PostgreSQL (`E'…'`, `$$…$$`), the `[names]` of SQL Server and
    the quotes MySQL escapes with a backslash are read as such.
  - **XML**, when the text starts with `<?xml`, a `<!DOCTYPE` or an element (`<`, a name, then
    a space, ">" or "/>"), spaces and the comments before it skipped; an HTML page, one that
    starts with `<!DOCTYPE html>`, or with `<html>` without `xmlns`, does not. Each element starts its line, its children two spaces in, its
    end tag back on its margin; one with nothing but spaces in it closes on its line,
    `<a></a>`, and `<br/>` stays as it is. An element that holds text keeps all that it holds as
    written, between its two tags: a text alone, `<name>Alice</name>`, a text mixed with
    elements, `<p>Hello <b>you</b></p>`, a CDATA section, and what `xml:space="preserve"` keeps. The comments, the processing instructions, the CDATA
    sections and the DOCTYPE stay as written, on a line of their own. Inside a tag, the
    attributes are one space apart, nothing around their "=" or before the ">" or "/>" that
    ends it; their values stay as written. Several elements side by side, a fragment, are laid
    out one after the other.
  - Otherwise "Format" is disabled and its tooltip says why: "Format works on JSON, SQL and XML
    for now: this text reads as none of them.", or "Nothing to format."
  - **Undo, and both texts.** Ctrl + Z in the text undoes it. "Format both", Alt + Shift + F, formats each text in
    its language, and the keyboard goes to the left text; its tooltip says in which, "Format both
    texts as SQL", or "Format both texts" when they differ. It names the language of the texts it
    can format: a SQL text beside one that reads as none of them, "Format both texts as SQL". When both are valid and one of them at
    least changed, its notification "Both sides formatted" offers "Undo" for 9 s, which undoes at
    once what it changed. A text already formatted stays as it is, and so does a text that reads as
    none of them: "Format both" formats what it can, and the "Format" of the other text says why
    not. When neither text reads as JSON, SQL or XML, "Format both" is disabled, its tooltip saying
    why: "Format works on JSON, SQL and XML for now: neither text reads as one.", or, both empty,
    "Nothing to format."
- **A text that is not valid** JSON, SQL or XML is left as it is: the caret goes to the error, and a box on
  `--warn-soft` with the warning icon in `--warn`, under its bar, 8 px from its edges and 12 px
  from the sides, its corners of 8 px (5), says "Left is not valid JSON: unexpected “,” at line
  3, column 14." It is an alert (11), and goes as soon as the text changes. A SQL text is read for
  what its layout needs: a string, a quoted name or a comment that is not closed, a parenthesis
  that does not match, "Right is not valid SQL: unclosed string at line 4, column 9.", the caret
  where it opens. So is an XML text: a tag, a comment, a CDATA section, a DOCTYPE, a processing
  instruction or an attribute value that is not closed, an element never closed, an end tag that
  does not close the element open or that finds none open, a "<" that starts no tag, a text
  outside any element, "Left is not valid XML: “</item>” does not close “<list>” at line 7,
  column 3.", the caret on that end tag. A JSON or XML text nested more than 1,000 levels deep is
  not formatted either. The other text keeps
  a band of the same height, empty, under its bar, so that the rows of the two texts stay level.
  "Format both" formats the text that is valid and says why the other is not.
- **The keyboard.** Tab goes through the tabs, the toolbar, then the bar of the left text and the
  text, then those of the right text; Tab in a text leaves it, as in every editor of Ramure. F8
  and Shift + F8 work from anywhere in the module, a text included, and so do Ctrl + T, Ctrl + W,
  Ctrl + Tab and Ctrl + Shift + Tab, the shortcuts of the comparisons, named in the settings
  (9.18) "New comparison", "Close comparison", "Next comparison" and "Previous comparison", so
  that they are not taken for those of the repositories, and Alt + → and Alt + ←, which copy the
  current difference. The palette has, in this module, "New
  comparison", "Close comparison", "Next comparison", "Previous comparison", "Rename comparison",
  "Reopen closed comparison", "Next difference", "Previous difference", "Copy difference to the
  right", "Copy difference to the left", "Copy all differences to the right", "Copy all
  differences to the left", "Format both sides", "Format left text", "Format
  right text", "Paste in left text", "Paste in right text", "Copy left text", "Copy right text",
  "Clear left text", "Clear right text", "Swap sides", "Ignore whitespace" or "Stop ignoring
  whitespace", and "Ignore case" or "Stop ignoring case", disabled with their reason in a
  fragment ("no difference", "no current difference", "nothing to clear", "not JSON, SQL or
  XML", "one comparison"). The texts are named "Left text" and
  "Right text" for a screen reader.
- **Large texts.** The comparison runs apart from the interface, so that the window never waits
  for it: the texts stay editable, and an answer that comes after a newer question is dropped.
  Only the lines in view are drawn. The sizes count characters, a million to the MB, as a text
  in English weighs. Up to 1 MB in all, the texts are compared a moment after each change; up
  to 20 MB, once the typing has stopped for longer.
  - **While a comparison runs**, what the toolbar said of the last comparison stays, as its marks
    do, which follow the typing: the counter, its arrows, the counts, or a sentence such as "The
    texts are identical.". The counter and its arrows act on that comparison until the new one
    answers. Past 300 ms, the waiting ring (8) and "Comparing…" take the place of the sentence,
    beside the counts.
  - **What the toolbar says of the texts themselves**, one empty, too large, or not compared, never
    stays once it no longer holds. A text emptied, or texts past the limit, are said at once, and
    the counter of the last comparison goes with its marks. Before the first answer for two texts,
    nothing is kept: up to 1 MB in all, they are compared at once, with no wait for the typing to
    stop, and the place of the sentence stays empty for that moment, a frame or two; past 1 MB, the
    ring and "Comparing…" show at once.
  - **Past 20 MB in all**, the texts are not compared, and stay editable, even when one of them is
    empty: adding a text would not help. The toolbar says "These texts are too large to compare:
    shorten them to 20 MB in all.", after the warning icon in `--warn`, the words in `--ink`, as
    the note of a text that is not valid. A screen reader hears it at once, as an error (11), once,
    when the texts go past the limit.
  - **A comparison that fails** takes the marks away from the texts: they would no longer match.
    The toolbar says "These texts could not be compared. Change one to try again.", drawn and heard
    as the sentence over the limit. A change to a text, or to an option, compares them again, and
    the sentence goes at once.

### 9.30 Cleaning up branches

The local branches whose work has landed in main, merged, often by a squash, and their remote
branches deleted after it, go in one go; a branch whose work exists nowhere else never goes
without being checked on its own.

- **Where.** "Clean up branches…", in the palette, in the group "Actions", and in the menu of a
  local branch, after "Delete branch…", among the destructive actions, in `--bad` (9.9). Disabled
  while git works, and when the current branch is the only one; the palette says why in a few
  words, "git is working", "no other branch", the menu in a sentence, "git is working: wait until
  it has finished", "There is no branch to clean up besides the current one". "Delete branch…",
  disabled on the current branch, says "You cannot delete the branch you are on".
- **Main** is the default branch of the repository: the one its remote names (`origin/HEAD`), or
  else main, or else master. A branch is compared with it here and on the remote, main and
  origin/main, so that a local main behind the remote does not hide what was merged on the
  server; the local main itself, with origin/main only. The texts name it as it is called,
  master in a repository whose main is master. With no main at all, the list says why in
  `--bad`, "No main branch to compare with: there is no main nor master, and the remote names no
  default branch.", and the last line holds "Close" alone.
- **How a branch is read.**
  - **Merged**: all its commits are in main.
  - **Its changes are in main**: its commits are not, but merging it into main would change
    nothing, as after a squash merge.
  - **Commits found nowhere else**: those of no other branch, local or remote, and of no tag.
  - **Gone**: its remote branch no longer exists (9.6).
- **The dialog**, "Clean up branches", 560 px, says what it does: "Only local branches are
  deleted. Nothing changes on the remote.", then "Compared with main and origin/main.", with the
  names it used. While Ramure reads the branches, the list holds the waiting ring and "Looking at
  the branches…" (8); when they come, the keyboard still on "Cancel", a screen reader hears "8
  branches listed, 4 checked." (11).
- **The rows**, under two headers, as in the export of hosts (9.15): a checkbox, the name of the
  branch in weight 650, its "gone" chip as in the branch list (9.6), and under the name, in
  `--muted` at 11.5 px, why it can go.
  - **"Merged into main"**, checked, its header checking its rows, partly checked when some are
    (9.3): "All its commits are in main." or "Its changes are in main, though its commits are
    not."; then, when it has a remote branch still there, "Its remote branch origin/fix/typo
    stays.", or, when it has none and was never gone, "Never pushed.". A branch at the tip of
    main that has not moved since it was created, which its reflog tells, is unchecked: "No
    commits of its own yet: it may have just been created."; one merged by a fast-forward has
    the same tip, but it moved.
  - **"Not merged"**: the gone branches whose changes are not in main, unchecked, and their
    header has no checkbox: each one is checked on its own. Under the name, the warning icon,
    then in `--warn`: "2 commits are found nowhere else, the last “Export to CSV”.", for one, "1
    commit is found nowhere else: “Export to CSV”.", or, in `--muted`, when none would be lost:
    "Not in main, but its commits are on other branches or on the remote."
  - A branch checked out in another worktree keeps its row, its checkbox disabled: "Checked out
    in ../shop-hotfix: git cannot delete it there."
  - Not listed: main, the current branch, and the branches neither merged nor gone, which the
    last line of the list says, in `--muted`: "Not listed: main, the current branch, and the
    branches neither merged nor gone.", without "main," when it is the current branch. With
    nothing to list, the list says "No branch to clean up: every branch is the current one or
    still in progress.", and the last line holds "Close" alone.
- **A warning** comes under the list as soon as a row of "Not merged" whose commits would be lost
  is checked: "feature/export has 1 commit found nowhere else. Deleting it loses it; Undo brings
  it back, until you close the repository, pull, merge or rebase.", or, for several, "2 branches
  have commits found nowhere else: feature/export, feature/old. Deleting them loses those
  commits; Undo brings them back, until you close the repository, pull, merge or rebase.".
- **The last line**: "Check at least one branch." on its left while none is, as the export of
  hosts does (9.15); "Cancel", which has the focus (9.10); "Delete 4 branches", a danger button,
  disabled while none is checked, and while git works, "git is working" then on its left. Its
  verb is not the title's: the title names the task, the button what it does to each branch.
- **Enter on a checkbox deletes nothing**, unlike the export of hosts: in a destructive dialog only
  the button deletes (9.10). With none checked, it turns "Check at least one branch." to
  `--warn`, with the warning icon (9.1).
- **Then** the dialog closes, and the deletion runs as the other actions of git: the status bar
  says "Deleting branches…" (9.13), the command log shows each `git branch -D`. A branch that
  moved since the dialog read it is kept. A success notification says "4 branches deleted", the
  names in its detail, or "Branch feature/x deleted" for one, as the single delete says it; with
  no "Undo" button, as the other actions of git: the one of the toolbar takes it back (9.28). When
  some were kept, a warning, "3 of 4 branches deleted", says which and
  why in its detail: "feature/x has moved since: kept.". It is one action of the history, "delete
  4 branches", or "delete branch feature/x" for one (9.28): undoing it brings them all back, each
  at its commit, and with its link to its remote branch, gone or not.
- **Deleting a single branch**, "Delete branch…" in its menu, reads it the same way before it
  asks "Delete branch feature/login?", under "Only the local branch is deleted.":
  - merged, or its changes in main: the text says it, "All its commits are in main." or "Its
    changes are in main, though its commits are not.", and "Delete" deletes it, with no
    checkbox: Ramure has checked what git could not, after a squash merge;
  - otherwise, a warning, "2 commits are found nowhere else, the last “Export to CSV”. Deleting
    the branch loses them; Undo brings them back, until you close the repository, pull, merge or
    rebase.", or the text "It is not merged into main, but its commits are on other branches or
    on the remote."; and the checkbox "Delete even if it is not merged", which git needs;
  - a branch that cannot be read, with no main to compare it with: "Only the local branch is
    deleted." alone, and the checkbox, git checking the branch itself.

## 10. Commit graph

### 10.1 Columns

In order: Branch / tag (220 px), Graph (420 px at most, 340 px in "Classic"), Message,
Author (150 px), Date (92 px) and SHA (66 px). The date is the date alone, in the format of the
settings (9.18): "Nov 25, 2026", the widest, holds in it.

**The message comes first.** It wants 200 px. When it would get less, the other columns give
way, in this order, each only as far as needed:

1. the SHA goes (it stays in the detail panel and in the menu of the commit);
2. the name of the author goes; the "Classic" style keeps the 34 px of its initials, and
   "Ribbon" already shows them on the graph, where the point of a merge commit, with no initial,
   gives its author in a tooltip (10.2);
3. the date goes;
4. "Branch / tag" narrows, down to 164 px;
5. last, "Graph" narrows, down to 72 px, until the message has 120 px. At the narrowest
   center card (360 px, 9.16), the message takes what is left, 80 px at the least.

The name of the author and the date that have gone from the eye stay for screen readers (11).

The lanes that no longer fit are cut at the right edge of "Graph"; hiding a side card (9.17)
gives them back. A commit on a cut lane has no dot: its band starts at the edge of the column,
and the tooltip of its message adds its author.

These steps follow the room the message would really have, after the graph: where many branches
run side by side, the graph is wider, and a card of the same width shows fewer columns.

**"Graph" is as wide as the rows on screen need**, not as the whole history: its lanes are those
of the rows on screen, with the lines that come into the first one and leave the last one. A
stretch of history where many branches run side by side widens it while it is on screen, and
gives the room back to the message once it has left: a branch that ran beside the others two
years ago does not narrow the message of today's commits. The same rows always give the same
width, wherever the scroll came from. The width changes once the scroll has stopped, after
250 ms with no scroll, at once and with no animation (8), never while the rows move under the
eye; during a scroll, the lanes that do not fit yet are cut as above.

### 10.2 Drawing

| Parameter | Value |
|---|---|
| Height of a row | 34 px |
| Width of a branch column | 24 px |
| Radius of a commit | 10 px |
| Radius of a merge commit | 5 px |
| Thickness of a line | 3 px |
| Band behind a commit | 24 px high, `--tint-veil` of the branch color (2.7) |

- **A commit** is a round dot in the color of its branch, with the initial of its author in
  `--on-accent`. A ring in the color of the card sets it apart from the lines.
- **A merge commit** is a smaller point, with no initial.
- **Hovering a dot**, in "Ribbon", gives the full name of its author in a tooltip, the point of a
  merge commit included. In "Classic", the initials of the "Author" column do (10.3).
- **Lines** are straight as long as the branch keeps its column. A change of column is a soft
  curve, with no corner.
- **The message** sits in a capsule: a background at `--tint-veil` of the branch color (2.7),
  rounded like a pill on the right, as wide as the text. A band of the same tint links it to the dot.
  On the selected row, the band and the capsule lie on the card, not on the selection: they keep
  the color of their branch (9.6).
- **A label** is linked to its commit by a thin line in the branch color.
- **The current commit** carries a halo (section 8), and the label of its branch is solid.
- **Changes in progress** take the first row: an empty circle, the words `// WIP` in the code
  font inside a dashed frame, and the number of changed files. A dashed line links the circle to the
  current commit; a branch without commits gives it none, whatever the rows under it.
- **A repository without commits** shows that row alone. With nothing changed either, it has no
  row, and the graph says so in its center: "This repository has no commits yet."
- **The lane under the pointer** stands out, so that the eye can follow a branch through the
  crossings: a sleeve of its color at `--tint-lane` (2.7), 8 px wide with round ends (6 px in
  "Classic"), under its 3 px line, along the whole branch, its curve out of the merge that takes it
  in and its curve into the commit it starts from included. The bands and the capsules of its
  commits go from `--tint-veil` to `--tint-lane-veil`: stronger in light; in dark, where a stronger
  capsule would take the contrast of its text (2.4), the sleeve alone sets the lane apart. Nothing
  else changes: no other color, no dimming of the other lanes, no halo, which is the current
  commit's.
  - The lane is that of the commit of the row under the pointer. In the "Graph" column, the line
    under the pointer, within 8 px of its axis, is taken instead: a branch can be picked where it
    passes straight, not only at its commits; a curve is not picked, the row of its commit is.
    This zone is not a target (11): nothing is clicked there, the click selects the row.
  - The WIP row gives none: the lane that stands out stays, and the one that was about to stand
    out does not.
  - It stands out after the pointer has rested `--t-fast` on a lane, so that sweeping the rows
    does not make the graph blink, and goes as soon as the pointer leaves the history. It does
    not go when the history scrolls.
  - It is an aid to the pointer only, by choice: it carries no information, and from the
    keyboard a branch is followed through the selection and the detail of each commit.

### 10.3 Rules

- The color of a commit, of its line, of its capsule and of its label is the same.
- Hover and selection follow the rule for rows (9.6).
- The graph is not animated on scroll.
- A lane is a branch, not a column: a column freed by a branch that ends is taken again by
  another one further down, which does not stand out with it (10.2). A branch goes on up as long
  as its line comes into its column from above, and down as long as its line goes on in its
  column; it stops at the curve that merges it into another branch, and at the merge that opens
  it.
- No text on the lines, no gradient, no more than eight colors.
- The "Classic" style, offered in the settings, keeps points and more compact curves. It
  follows the same colors and the same selection rules. Its points carry no initial: those of
  the author come before the name, in the "Author" column, and give it whole in a tooltip, all
  the more needed when the column has narrowed to the initials (10.1).

## 11. Accessibility

- **Contrasts.** Those of section 2.4, and its color distances, checked in light and in dark.
- **Visible focus.** Every element that takes keyboard focus shows it. An outline is never
  removed without another marker replacing it. A focus given by the application, to the main
  button of a panel or back to the button of a menu, shows the same ring as one reached with
  Tab, until the next click. A focus given back after a gesture of the mouse, a click on "Close"
  for instance, comes without the ring, as the browser does for a click. A field shows its
  focus however it gets it, as after a click on it (9.3): the caret goes there.
- **Keyboard.** Every action is possible without a mouse. The tab order follows the visual
  order, and goes round, as in a dialog (9.10): Tab from the last control of a window goes to the
  first (in the main window, the first button of the rail), and Shift + Tab from the first to
  the last. The window itself is never a stop, where the keyboard would show nowhere. Escape
  closes the topmost floating element. The labels of the graph are reached through the branch
  list (9.4).
- **The focus is never lost.** A control disabled while it has the keyboard, a button of the
  toolbar while git works, gets it back once enabled, if nothing else took it meanwhile. A
  control that goes, with what it did, gives the keyboard to the one that takes its place: after
  "Stage hunk", the "Stage hunk" of the next hunk, or the lines of the diff after the last; after
  "Continue", "Skip" or "Abort…" that end an operation, the graph, the banner keeping it while the
  operation stops again, unless the conflict editor opens another conflict (9.26); after "Show
  working changes", the first list of the changes; after a commit, the message, or, when nothing
  is left, the graph, or the terminal while the graph is hidden (9.17); after an action on a file
  of the changes, in conflict or not, its list, else the next one, else the previous one, else the
  graph, or the terminal while the graph is hidden (9.6); after "Stage all" or "Unstage all", the
  current row of the list that received the files, else that of the files in conflict, else the
  graph, or the terminal while the graph is hidden (9.6); after a closed tab, the tab shown in its
  place; after the editor of a conflict closes, its file, or the next one in conflict once it is
  resolved, else the file just resolved, now staged, else the first row of the changes, else the
  graph, or the terminal while the graph is hidden (9.17, 9.26).
  The graph that has the keyboard with its ring and loses its selected row, the working changes
  once none is left for instance, selects its first row. A target disabled for now, the
  message field while it is committed, gets the keyboard once enabled; a button that a notification
  would give it back to, only when the action of the notification is what disables it (9.11). The ring
  comes with it after a key, not after the mouse.
- **A module or a tab shown from the keyboard takes it**: a module shortcut, a command of the
  palette, Ctrl + Tab between repositories or comparisons. The part that was shown is now out of reach, and the
  keyboard left in it would be nowhere: it goes where it was last in the part shown, else to its
  main control, the graph, the filter of the host book, the list of the active pane, the left text
  of the comparator, with its ring or its caret; the settings, the entry of their navigation. A module shown with the mouse on the rail
  leaves the keyboard on the rail; nothing takes it at launch. A command of the palette chosen
  with a click gives the keyboard the same way, without the ring.
- **Shortcuts.** A shortcut belongs to the whole application or to one module, Git, SSH, Files or
  Compare. A combination has one role in each module: Ctrl + Shift + F fetches in the Git module and
  searches a terminal in the SSH module. In a terminal, only shortcuts with Shift, Alt or a
  function key are active, and Ctrl + Page Up / Page Down, which go from tab to tab in the SSH
  module as in the terminals of the system (9.15): the others belong to the shell.
- **Targets.** 24 × 24 px at least; three exceptions, the handle of a card and the overview strips
  of the conflict editor and of the text comparator, for which the keyboard makes up (9.16, 9.26,
  9.29).
- **Never color alone.** A state is backed by an icon, a sign or text: "+" and "−" in a diff, a
  letter for the state of a file, an icon for local and remote. One exception, the selected row
  of a list (9.6), on a card or on what floats: its background alone tells it from the other
  rows, kept apart from the card and from the hover by the distances of 2.4, which `npm run check`
  checks in every theme, and the hovered row is also the one under the pointer. Where the
  selection opens something, the detail of a commit or a diff, that shows it too. Screen readers
  are given it: `aria-selected` where the role of the row takes it (an option, a tree item, a
  tab), `aria-current` otherwise.
- **Reduced motion.** See section 8.
- **Screen readers.** An icon on its own has an accessible name. An error is announced at once
  (`role="alert"`), other notifications without interrupting (`role="status"`). Menus and the
  palette declare their role. A row of the graph says its message, its author and its date, even
  when their columns have given way (10.1), and a row of Files its date (9.24): they are then
  hidden from the eye only. A text meant
  for screen readers alone takes the shared class `.spoken` of `src/app.css`: hidden from the
  eye, never from the accessibility tree, which `visibility: hidden` or `display: none` would do.
- **What is announced, and how.** A status created already filled is often not read: news a
  screen reader is told without the focus moving goes through the two regions kept in the page,
  a status and an alert (`announcer.say`, `src/primary/ui/announce.svelte.ts`), or through a region
  of the component kept in the page and filled. A modal dialog hides the rest of the page from a
  screen reader: while one is open, `announcer.say` speaks through two regions of that dialog. An
  alert created with its text, the error under a field or in a dialog, is read at once, and may
  keep its `role="alert"`. Two news of the same
  instant are said one after the other. A description read through `aria-describedby` may be
  `hidden`: the reference reads it, as the reason of a disabled item of a menu (9.9). Only what the user asked for or must know is said:
  the answer to "Check for updates", an operation that stopped, what git starts doing, the line
  of the keyboard cursor in a diff, a warning that comes, a copy that starts ("Copying
  report.pdf…", its later states in its row) or stalls, the reason of a refusal (F2 on a commit that cannot
  be reworded), a note that comes under a field; never what changes on its own, an
  automatic fetch (9.13), the timings of the command log, the clock of the last fetch, each line of a clone. A count told by an
  icon says its meaning in words: "2 to pull", "3 modified"; a busy mark is an image with a name
  ("Working"); a button that opens a menu says whether it is open (`aria-expanded`).
- **Both themes.** A screen is not finished until it has been checked in light and in dark.

## 12. Tone of the interface text

The interface is written in English, in American spelling ("color", "canceled"). These rules
apply to that text.

- **Address the user directly**, in the imperative, in short sentences: "Stage the files to
  include in the commit." When a sentence needs a subject, it is "you".
- **Buttons** are verbs in the imperative, with their object when the context does not give it:
  "Create branch", "Stage all". Never "OK" or "Yes".
- **Sentence case** everywhere, buttons, titles, menus, column headers and settings included: a
  capital for the first word and for proper names only (Ramure, Git, Slate). "Create branch", not
  "Create Branch"; "Branch / tag", not "Branch / Tag".
- **A state said beside a name**, in a header, a row or after a file name, is a lower-case
  fragment, not a sentence: "connecting…", "recording log", "log saved", "partly", "opened in".
  Said alone, as a tooltip or an accessible name, it takes its capital: "Recording log". So does
  a state that stands in a column of its own with its icon, as in the rows of the tunnels:
  "Listening", "Failed" (9.15).
- **Titles** name the action: "New branch". A confirmation asks a question: "Delete web-prod?",
  "Quit Ramure?". A panel over a terminal names a state: "Unknown server", "Connection lost",
  "Shell stopped".
- **Git and git.** "Git" with a capital is the product and the module ("the Git module"); "git"
  in lower case is the program and its commands ("the output of git", `git fetch`).
- **The name of a setting** is a noun, not a verb: "Automatic fetch", "Graph style". Its help
  text follows the rules above.
- **Work in progress** takes a verb in "-ing" and the ellipsis: "Cloning…", "Switching to
  main…".
- **An error** says what happened, then what to do. The output of git follows, as it is. No
  "Oops", no exclamation mark, no blame.
- **A destructive action** says what will be lost, and whether it can be recovered.
- **"Cancel" and "Undo" are not the same word.** "Cancel" leaves a dialog or stops what has not
  happened yet; "Undo" takes back what was just done, in a notification (9.11) and in the
  toolbar, where "Redo" brings it again (9.28).
- **The git commands** that are run are shown: all of them in the command log, whole; in the
  status bar, the last one the user started that changes something, its SHAs cut to 7
  characters, whole in its tooltip (9.13).

Git vocabulary is used as git uses it: the interface says what git says, so that what is read
here is what is read in the documentation of git and in a terminal.

| Git | In the interface |
|---|---|
| fetch, pull, push | Fetch, Pull, Push; a fetch, a pull. A push that creates the upstream of a branch: "Publish branch" |
| push --force-with-lease, rejected | Force push, a force push; a push is "rejected", as git says |
| stash, stash pop | Stash, Pop stash; a stash |
| stage, unstage | Stage, Unstage |
| merge, rebase, cherry-pick | Merge, Rebase, Cherry-pick |
| checkout, switch | Switch, as `git switch` |
| remote | Remote |
| revert | "Revert this commit"; the operation in progress: "Revert in progress" |
| an operation that stopped | "Continue", "Skip", "Abort…", as `--continue`, `--skip` and `--abort`. In the banner, "Abort…" opens its confirmation (9.1); a command that names the operation says it: "Abort revert…". |
| amend | "Amend last commit" |
| reword | "Reword", "Reword message"; a reworded commit, "Commit reworded" |
| discard | "Discard changes…", for what is not committed; it asks first (9.1): "Discard changes to InfraConfig.java?", "In src/main/java/com/araxxe/infra.", then the warning |
| the changes not yet committed | "uncommitted changes" in a sentence; "working changes" in a command: "Show working changes" |
| stash apply, stash drop | "Apply stash", "Drop stash" |
| commit, tag, reset, HEAD | Kept as they are, in lower case except HEAD. |

Typography:

- curly quotation marks “ ” and a curly apostrophe ’, an ellipsis as a single character …; in the
  interface as in this document, a period or a comma goes outside the closing quotation mark
  unless it belongs to what is quoted: what is quoted is a label, a name or a value, read as it
  is (“Reconnect”, “.pub”), and a period inside would seem to be part of it;
- no space before ":", ";", "?" and "!";
- plurals agree: "1 commit", "10 commits";
- numbers in the American format, whatever the language of the system: "10,000"; dates in the
  format chosen in the settings (9.18, "Date and time"): by default a date "11-25-2026", with its
  time to the second where two moments of a day must be told apart "11-25-2026 14:30:05", a full
  date in words in a tooltip "Wednesday, November 25, 2026 at 14:30:05". Text that Ramure writes
  in a file, a session log, keeps the American format: "Nov 11, 2026 at 11:05 PM";
- keys are named as on the keyboard: "Ctrl + Shift + N", "Enter", "Escape".

## 13. Logo

Ramure's logo is a deer's head drawn in a single stroke. The muzzle is a commit dot; two lines
leave it, run along the head, spread apart and become the antlers. It shows a deer, and a commit
from which two branches start. In French, "ramure" means both the antlers of a deer and the
branches of a tree: the logo draws the first as the second, with the stroke of the icons (7) and
the curves of the graph (10).

![The logo, the icon, the symbol and their sizes](logo/overview.png)

### 13.1 Versions

| Version | File | Use |
|---|---|---|
| Icon | [`logo/ramure-icon.svg`](logo/ramure-icon.svg) | The application: taskbar, window, start page, unless the user chose an image of their own (13.7). The symbol in white on a blue tile. |
| Icon, small sizes | [`logo/ramure-icon-small.svg`](logo/ramure-icon-small.svg) | The same, under 40 px. The drawing is simplified: one tine per side, a thicker stroke. |
| Logo | [`logo/ramure-logo.svg`](logo/ramure-logo.svg), [`logo/ramure-logo-dark.svg`](logo/ramure-logo-dark.svg) | The icon followed by the name. The dark version has the name in a light color, for a dark background. |
| Symbol | [`logo/ramure-symbol.svg`](logo/ramure-symbol.svg), [`logo/ramure-symbol-small.svg`](logo/ramure-symbol-small.svg) | The drawing alone, in a single color, when the tile does not fit. |

### 13.2 Colors

| Token | Value | Role |
|---|---|---|
| `--brand` | `#2b6fdb` | The tile. |
| `--on-brand` | `#ffffff` | The symbol on the tile. |

- These two colors are fixed: they change neither in the dark theme nor with the color theme.
  The icon is the same everywhere, unless the user replaces it with an image of their own
  (13.7).
- The name is in `#171a21` on a light background, in `#e6e9ef` on a dark one.
- The symbol alone takes the color of the text, the blue of the tile, or white. No other.

### 13.3 Construction

- **The tile** is a square whose corners are rounded by 22% of its side. The symbol is centered
  in it, with a margin of 16% of the side (12% for the simplified drawing).
- **The name** is "Ramure", in DM Sans, weight 650, with a tracking of −0.01 em. Its cap height
  is 45% of the height of the tile, and it is centered on the tile.
- **The gap** between the tile and the name is a quarter of the height of the tile.
- In the files, the name is converted to outlines: it displays without the font being installed.

### 13.4 Sizes and clear space

- The full drawing from 40 px up; the simplified drawing from 16 to 39 px; nothing under 16 px.
- The logo with the name is not used under 40 px high.
- Around the logo, a margin of at least a quarter of the height of the tile stays empty.

### 13.5 What is forbidden

- Distorting the logo, slanting it or rotating it.
- Changing the color of the tile or of the symbol; adding a gradient, a shadow or an outline.
- Redrawing the symbol: adding or removing tines, changing the thickness of the stroke.
- Using the full drawing under 40 px.
- Placing the symbol alone on a photograph or a busy background: that is what the tile is for.
- Writing the name in another font, or changing its gap with the tile.

### 13.6 In the code

- `src/primary/ui/Logo.svelte` displays the symbol. It reads the files in `docs/logo`, which are the
  only source of the drawing.
- The icons in `src-tauri/icons` are derived from the same files by
  `scripts/generate-icons.cjs`. That script only needs to be run again if the drawing changes.
- `src-tauri/src/secondary/system/app_icon.rs` keeps the icon that the user chose (13.7), and on
  Linux gives it to the launcher; `src-tauri/src/primary/tauri/desktop.rs` gives it to the windows;
  `src/primary/settings/appIcon.ts` fits the image in its square;
  `src/primary/settings/appIconState.svelte.ts` holds the icon in use, which the settings change and
  the start page shows.

### 13.7 An icon chosen by the user

The user may replace the icon of the application with an image of their own, in the settings
(9.18, "App icon"). It is their choice, not a version of the logo: the rules of 13.2 to 13.5
hold for Ramure's icon, not for theirs.

- **The image is shown as it is.** It is fitted in a square without being distorted, centered,
  on a transparent background. Ramure adds no tile, no corner and no margin, and crops nothing.
  An image that is lost on the panel of one theme, a white or a black glyph on transparency,
  shows so in the preview and on the start page, as it will on a taskbar of that color: neither
  backs it.
- **Where it shows.** It replaces the icon of every window, the conflict editor's included, and
  of the taskbar, while Ramure runs; on Ubuntu, that of the dock and of the app grid too, which
  may take a moment to follow. The shortcuts that the Windows installer created keep the Ramure
  icon: they belong to the installer.
- **Inside the window, on the start page**, the image takes the place of the Ramure icon, at
  its size, 62 px, and as it is: without its blue tile, nor any other. It follows the setting at
  once. The other place that shows the icon itself is the preview of "App icon": the Ramure icon
  there is `docs/logo/ramure-icon-small.svg`, its tile included, as the taskbar shows it.
- **Going back** to the Ramure icon removes every copy of the image that Ramure wrote, and
  nothing else; the folders made for them go too, when nothing else is left in them. "Reset all"
  keeps the image aside, in the config folder, for its "Undo": that copy goes when another image
  is chosen, or at the next start.

## 14. Changing the guidelines

- A rule changes through a pull request that edits this file. The code follows, in the same pull
  request or in the next one.
- Before creating a component, look for the one that already exists. If a new one is needed, it
  goes into section 9 with its states.
- A new token goes into the relevant section, with its role and its two values, then into
  `src/app.css`.
- `npm run check` rejects a color, a text size, a weight, a radius or a duration hard-coded in
  a component.
- Every pull request that touches the interface is reviewed against these guidelines.
- The two screenshots at the top of this file show the view of a repository. A pull request that
  changes that view takes them again, in light and in dark, with `scripts/screen.sh`, on the
  repository that `scripts/demo-repo.sh` builds, the commit "Fix the log path on Windows"
  selected.

## 15. History

- **The look** was chosen on November 10, 2026, among four proposals shown on the real
  application: Sous-bois, Encre and Braise first, then Clairière, which was kept. Clairière has
  the cards and the graph of Sous-bois, without its borders, its pill-shaped buttons and its
  green. Its colors are the default theme, Slate (Ardoise, before the interface moved to English);
  the colors of the other three became the themes Undergrowth, Ink and Ember (Sous-bois, Encre
  and Braise) (2.5).
- **The logo** was chosen the same day, among three drawings on the theme of a deer's antlers.
- **The language** of the interface moved from French to English in November 2026 (#147): the
  labels, the messages, the code and its comments, and the conventions of the repository. The
  names of the proposals above are kept as they were.
- The record of both choices, with the screenshots and the sketches of every proposal, was in
  `docs/design/`. It was removed once these guidelines had become the only reference. Git keeps
  it: `git show 72eb9ec:docs/design/directions.md` for the look, and
  `git show 72eb9ec:docs/design/logo.md` for the logo.
- **The colors** were made stronger on November 18, 2026: the screen looked pale. Slate has
  darker lines, text and tints in light, deeper ones in dark, and the strengths of the tints of
  a color became tokens (2.7), stronger in light, capped in dark by the contrast of the text.
