// The files of a list of changes as a tree (guidelines, 9.6, "A tree"): folders first, then
// files, each from A to Z, case ignored; a folder that holds one folder and no file is one row
// with it ("src/lib/git"). Pure, so that `npm test` reads it as it is.

/** A row of the tree: a folder, or a file under its folder. */
export type TreeRow<F> =
  | {
      kind: 'folder';
      /** Its path from the root, "src/lib/git": its key, and what a fold keeps. */
      path: string;
      /** What the row says: the folders merged into it, "lib/git" under "src". */
      name: string;
      depth: number;
      /** Every file under it, at any depth. */
      files: F[];
      open: boolean;
    }
  | { kind: 'file'; file: F; name: string; depth: number };

interface Folder<F> {
  name: string;
  path: string;
  folders: Map<string, Folder<F>>;
  files: F[];
}

const byName = (a: string, b: string) => a.localeCompare(b, 'en', { sensitivity: 'base' }) || (a < b ? -1 : a > b ? 1 : 0);
const baseName = (path: string) => path.slice(path.lastIndexOf('/') + 1);

/** The folders of `files`, nested, before the chains are merged. */
function nest<F extends { path: string }>(files: F[]): Folder<F> {
  const root: Folder<F> = { name: '', path: '', folders: new Map(), files: [] };
  for (const file of files) {
    const parts = file.path.split('/');
    let at = root;
    for (const part of parts.slice(0, -1)) {
      let next = at.folders.get(part);
      if (!next) {
        next = { name: part, path: at.path ? `${at.path}/${part}` : part, folders: new Map(), files: [] };
        at.folders.set(part, next);
      }
      at = next;
    }
    at.files.push(file);
  }
  return root;
}

/** A folder with one folder and no file of its own is one row with it, its path the deepest. */
function merged<F>(folder: Folder<F>): Folder<F> {
  let at = folder;
  let name = folder.name;
  while (at.files.length === 0 && at.folders.size === 1) {
    at = [...at.folders.values()][0];
    name = `${name}/${at.name}`;
  }
  return { ...at, name };
}

function allFiles<F>(folder: Folder<F>): F[] {
  return [...folder.files, ...[...folder.folders.values()].flatMap(allFiles)];
}

/**
 * The rows of `files` as a tree, those of folded folders left out. `folded` holds the paths of the
 * folded folders. `folders` lists every folder of the tree, shown or not: what a fold may keep.
 */
export function treeRows<F extends { path: string }>(files: F[], folded: ReadonlySet<string>): { rows: TreeRow<F>[]; folders: Set<string> } {
  const rows: TreeRow<F>[] = [];
  const folders = new Set<string>();
  const walk = (folder: Folder<F>, depth: number, shown: boolean) => {
    // By the name of the folder at this level, before the chain is merged: "src" before "src-tauri".
    for (const child of [...folder.folders.values()].sort((a, b) => byName(a.name, b.name)).map(merged)) {
      folders.add(child.path);
      const open = !folded.has(child.path);
      if (shown) rows.push({ kind: 'folder', path: child.path, name: child.name, depth, files: allFiles(child), open });
      walk(child, depth + 1, shown && open);
    }
    if (!shown) return;
    for (const file of [...folder.files].sort((a, b) => byName(baseName(a.path), baseName(b.path)))) {
      rows.push({ kind: 'file', file, name: baseName(file.path), depth });
    }
  };
  walk(nest(files), 0, true);
  return { rows, folders };
}

/** The rows of `files` as a list: in their order, each by its whole path. */
export function listRows<F extends { path: string }>(files: F[]): TreeRow<F>[] {
  return files.map((file) => ({ kind: 'file', file, name: file.path, depth: 0 }));
}

/** The key of a row: a folder and a file never share one. */
export const rowKey = <F extends { path: string }>(row: TreeRow<F>) => (row.kind === 'folder' ? `d:${row.path}` : `f:${row.file.path}`);

/** The folders above a file, which a diff opened on it unfolds. */
export const above = (path: string, folded: Iterable<string>) => [...folded].filter((folder) => path.startsWith(`${folder}/`));
