// The icon of a file in a list of files, told by its name (guidelines, 7): one of the set of
// `./file-icons/`, in the style chosen in the settings (9.18). A file whose extension has an icon
// of its own takes it; else that of its family; else the empty sheet. Its picture tells what the
// file holds, its color names its family. The Files module (9.24), the changed files of the Git module (9.6) and the
// items of a dialog (9.10) show it.

/** The names of the icons of `./file-icons/outline/` and `./file-icons/solid/`, without `.svg`. */
export type FileIconName = string;

/** The extensions that have an icon of their own, and the other extensions written the same way. */
const OWN: Record<string, string> = {
  aep: '', ai: '', avi: '', css: '', csv: '', dmg: '', doc: '', docx: '', eps: '', exe: '', fig: '',
  gif: '', html: 'htm xhtml', img: '', indd: '', java: '', jpeg: '', jpg: 'jpe jfif', js: 'mjs cjs',
  json: '', mkv: '', mp3: '', mp4: 'm4v', mpeg: 'mpg', pdf: '', png: '', ppt: '', pptx: '', psd: '',
  rar: '', rss: '', sql: '', svg: 'svgz', tiff: 'tif', txt: 'text', wav: '', webp: '', xls: '',
  xlsx: '', xml: '',
  // An archive of another format takes the icon of ZIP: its color tells an archive (guidelines, 7).
  zip: 'tar gz tgz bz2 tbz tbz2 xz txz zst tzst lz lzma lz4 7z cab z br',
};

/**
 * Each family: its icon, a picture with no word, the extensions that tell it, and the whole names
 * of the files that have none.
 */
export const FAMILIES: [FileIconName, string, string?][] = [
  [
    'code',
    'jsx ts mts cts tsx svelte vue astro scss sass less styl jsonc json5 yaml yml toml xsd xsl ' +
      'xslt ini cfg conf config properties env plist c h cpp cc cxx hpp hh hxx cs fs fsx vb kt ' +
      'kts scala groovy gradle clj cljs go rs py pyw pyi rb php pl pm lua r swift m mm dart zig ' +
      'nim ex exs erl hrl hs ml mli elm jl sh bash zsh fish ksh ps1 psm1 psd1 bat cmd vbs mk mak ' +
      'cmake tf tfvars hcl nix vim el graphql gql proto ipynb diff patch lock editorconfig ' +
      'gitignore gitattributes gitmodules',
    'makefile gnumakefile dockerfile containerfile jenkinsfile vagrantfile gemfile rakefile ' +
      'procfile justfile brewfile .bashrc .bash_profile .bash_aliases .bash_logout .zshrc ' +
      '.zprofile .zshenv .profile .vimrc .inputrc .gitconfig .npmrc .nvmrc .env',
  ],
  [
    'document',
    'md markdown mdx rst adoc asciidoc org log nfo rtf odt pages tex epub',
    'readme license licence copying authors changelog notice contributing todo',
  ],
  ['image', 'avif jxl bmp ico icns cur heic heif xcf kra raw cr2 cr3 nef arw dng orf sketch'],
  ['video', 'mov wmv webm flv f4v m2v m2ts 3gp 3g2 ogv vob'],
  ['audio', 'flac ogg oga opus m4a aac wma aif aiff aifc mid midi ape alac amr'],
  ['spreadsheets', 'xlsm xlsb ods tsv numbers'],
];

/**
 * The color of each icon, a token: a branch color by family, `--l1` to `--l6`, never `--l0`, the
 * accent's, which marks a folder, nor `--l7`, too near another one (guidelines, 2.2, 2.3 and 7),
 * else the gray of the theme.
 */
const HUES: Record<string, string> = {
  '--l1': 'pdf ppt pptx',
  '--l2': 'spreadsheets xls xlsx csv',
  '--l3': 'image png jpg jpeg gif webp svg tiff eps ai psd fig indd aep',
  '--l4': 'code js css html java json sql xml rss',
  '--l5': 'audio mp3 wav video avi mkv mp4 mpeg',
  '--l6': 'document doc docx txt',
  '--muted': 'empty zip rar exe dmg img',
};

const words = (list = '') => list.split(' ').filter(Boolean);
const HUE = new Map(Object.entries(HUES).flatMap(([token, icons]) => words(icons).map((i) => [i, token] as const)));

/** The color token of an icon, `--muted` for one not listed. */
export function fileHue(icon: FileIconName): string {
  return HUE.get(icon) ?? '--muted';
}

/** Each icon listed with its color, once each: for the tests. */
export function hues(): [FileIconName, string][] {
  return Object.entries(HUES).flatMap(([token, icons]) => words(icons).map((i) => [i, token] as [string, string]));
}
const BY_EXTENSION = new Map<string, FileIconName>([
  ...FAMILIES.flatMap(([icon, extensions]) => words(extensions).map((e) => [e, icon] as const)),
  ...Object.entries(OWN).flatMap(([icon, others]) => [icon, ...words(others)].map((e) => [e, icon] as const)),
]);
const BY_NAME = new Map(FAMILIES.flatMap(([icon, , names]) => words(names).map((n) => [n, icon] as const)));

/** Every extension and whole name known, with its icon, listed once each way: for the tests. */
export function known(): [string, FileIconName][] {
  return [
    ...FAMILIES.flatMap(([icon, extensions, names]) => [...words(extensions), ...words(names)].map((w) => [w, icon] as [string, string])),
    ...Object.entries(OWN).flatMap(([icon, others]) => [icon, ...words(others)].map((w) => [w, icon] as [string, string])),
  ];
}

/**
 * The icon of a file by its name, or its path: its last extension, in any case, else the whole
 * name of those that have none. `empty` for a file of no kind known.
 */
export function fileIcon(path: string): FileIconName {
  const lower = path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1).toLowerCase();
  const named = BY_NAME.get(lower);
  if (named) return named;
  // ".env.local", ".env.production": the variables of an environment, as ".env".
  if (lower.startsWith('.env.')) return 'code';
  const dot = lower.lastIndexOf('.');
  if (dot < 0) return 'empty';
  // A dotfile with no other dot, ".gitignore": its name is its kind.
  return BY_EXTENSION.get(lower.slice(dot + 1)) ?? 'empty';
}
