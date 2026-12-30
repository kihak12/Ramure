// Machines whose files are in memory: this one, and the servers it can connect to.
import type { FilesCore, LocalCopies } from '../../domain/files/ports/secondary';
import { freeName, joinPath, nameOf, parentPath, type Existing, type Place, type Progress, type SftpOpened, type Summary, type TransferParams } from '../../domain/files/model/types.ts';

interface MemoryFile {
  dir: boolean;
  size: number;
  /** Seconds since the epoch. */
  modified: number;
}

/** What is at each path of a machine. */
type Tree = Map<string, MemoryFile>;

const missing = (path: string) => ({ kind: 'other', message: `${path} does not exist.` });

export class MemoryFiles implements FilesCore, LocalCopies {
  /** The files of this machine, under `/home/me`. */
  local: Tree = new Map([['/home/me', { dir: true, size: 0, modified: 1 }]]);
  servers = new Map<string, Tree>();
  /** Why the next connections are refused, in order: an `SshError` or an `FtpError`. */
  refusals: unknown[] = [];
  /** What the next connection that opens says it could not keep. */
  warnings: Partial<SftpOpened> = {};
  /** What was asked, in order: "connect staging", "disconnect 1", "transfer replace". */
  asked: string[] = [];
  /** The secrets each connection was given. */
  secrets: (string | null)[] = [];
  /** The copies wait for `report` and `finish`. */
  held = false;
  /** The files of these paths cannot be read. */
  unreadable = new Set<string>();
  /** What was opened, and in which program: "/copies/1/a.conf in code". */
  opened: string[] = [];
  #connections = new Map<number, string>();
  #closed: (id: number) => void = () => {};
  #running = new Map<number, { report: (p: Progress) => void; finish: () => void; fail: (e: unknown) => void }>();
  #last = 0;
  #folders = 0;

  // --- What a test prepares and does

  /** A server that has these files: "/srv/shop/" is a folder. */
  serve(host: string, paths: string[]) {
    const tree: Tree = new Map([['/home/deploy', { dir: true, size: 0, modified: 1 }]]);
    this.servers.set(host, tree);
    for (const path of paths) this.write(tree, path);
    return tree;
  }

  write(tree: Tree, path: string, { size = 10, modified = 100 } = {}) {
    tree.set(path.replace(/(.)\/$/, '$1'), { dir: path.endsWith('/'), size, modified });
  }

  /** The connection drops. */
  cut(id: number) {
    this.#connections.delete(id);
    this.#closed(id);
  }

  report(progress: Partial<Progress>) {
    for (const { report } of this.#running.values()) report({ counting: false, filesTotal: 1, filesDone: 0, bytesTotal: 0, bytesDone: 0, current: '', ...progress });
  }

  /** Ends the copies that wait, `why` being what made them fail. */
  finish(why?: unknown) {
    for (const { finish, fail } of this.#running.values()) (why === undefined ? finish : () => fail(why))();
  }

  // --- The connections

  connectSftp: FilesCore['connectSftp'] = ({ host, auth }) => this.#connect(host, auth.kind === 'password' ? auth.password : auth.kind === 'keyFile' ? auth.passphrase : null);
  connectFtp: FilesCore['connectFtp'] = ({ host, password }) => this.#connect(host, password);
  testFtp: FilesCore['testFtp'] = async () => ({ authMethod: 'password', connectMs: 1 });

  async #connect(host: string, secret: string | null): Promise<SftpOpened> {
    this.asked.push(`connect ${host}`);
    this.secrets.push(secret);
    if (this.refusals.length) throw this.refusals.shift();
    const id = ++this.#last;
    this.#connections.set(id, host);
    return { id, home: '/home/deploy', knownHost: true, authMethod: 'password', connectMs: 1, ...this.warnings };
  }

  disconnect = async (id: number) => {
    this.asked.push(`disconnect ${id}`);
    this.#connections.delete(id);
  };
  onClosed = async (run: (id: number) => void) => {
    this.#closed = run;
    return () => {};
  };

  // --- The folders

  #tree(place: Place): Tree {
    const tree = place.kind === 'local' ? this.local : this.servers.get(this.#connections.get(place.id) ?? '');
    if (!tree) throw { kind: 'lost' };
    return tree;
  }

  home: FilesCore['home'] = async (place) => (place.kind === 'local' ? '/home/me' : '/home/deploy');

  list: FilesCore['list'] = async (place, asked) => {
    const tree = this.#tree(place);
    const path = asked || (await this.home(place));
    if (!tree.get(path)?.dir) throw missing(path);
    const inside = [...tree].filter(([at]) => parentPath(at) === path);
    const entries = inside.map(([at, file]) => ({ ...file, name: nameOf(at), kind: file.dir ? ('dir' as const) : ('file' as const), mode: null, hidden: nameOf(at).startsWith('.') }));
    return { path, parent: parentPath(path), entries };
  };

  existing: FilesCore['existing'] = async (place, dir, names) => {
    const tree = this.#tree(place);
    return names.flatMap((name): Existing[] => {
      const file = tree.get(joinPath(dir, name));
      return file ? [{ name, ...file }] : [];
    });
  };

  stamp: FilesCore['stamp'] = async (place, path) => {
    if (this.unreadable.has(path)) throw missing(path);
    const file = this.#tree(place).get(path);
    return file ? `${file.size}:${file.modified}` : null;
  };

  async #make(place: Place, dir: string, name: string, isDir: boolean) {
    const path = joinPath(dir, name);
    this.write(this.#tree(place), isDir ? `${path}/` : path);
    return path;
  }
  createFolder: FilesCore['createFolder'] = (place, dir, name) => this.#make(place, dir, name, true);
  createFile: FilesCore['createFile'] = (place, dir, name) => this.#make(place, dir, name, false);

  rename: FilesCore['rename'] = async (place, path, name) => {
    const to = joinPath(parentPath(path) ?? '/', name);
    this.#moveTo(this.#tree(place), path, to);
    return to;
  };

  move: FilesCore['move'] = async (place, sources, dest) => {
    const tree = this.#tree(place);
    if (!tree.get(dest)?.dir) throw missing(dest);
    const taken = sources.filter((s) => tree.has(joinPath(dest, nameOf(s))));
    for (const source of sources) if (!taken.includes(source)) this.#moveTo(tree, source, joinPath(dest, nameOf(source)));
    return { moved: sources.length - taken.length, taken: taken.map(nameOf) };
  };

  #moveTo(tree: Tree, from: string, to: string) {
    const file = tree.get(from);
    if (!file) throw missing(from);
    tree.delete(from);
    tree.set(to, file);
  }

  remove: FilesCore['remove'] = async (place, paths) => {
    for (const path of paths) this.#tree(place).delete(path);
  };

  // --- The copies

  transfer: FilesCore['transfer'] = async (params, onprogress = () => {}) => {
    this.asked.push(`transfer ${params.taken}`);
    if (this.held) {
      await new Promise<void>((finish, fail) => this.#running.set(params.id, { report: onprogress, finish, fail })).finally(() => this.#running.delete(params.id));
    }
    return this.#copy(params);
  };

  #copy({ from, to, sources, dest, taken }: TransferParams): Summary {
    const [source, target] = [this.#tree(from), this.#tree(to)];
    const summary: Summary = { files: 0, folders: 0, bytes: 0, skipped: [], renamed: [], links: [], failed: [] };
    for (const path of sources) {
      const file = source.get(path);
      const name = nameOf(path);
      if (!file) {
        summary.failed.push({ path, reason: `${path} does not exist.` });
        continue;
      }
      const there = target.has(joinPath(dest, name));
      if (there && taken === 'skip') {
        summary.skipped.push(name);
        continue;
      }
      const used = [...target.keys()].filter((at) => parentPath(at) === dest).map(nameOf);
      const kept = there && taken === 'keepBoth' ? freeName(name, file.dir, used) : name;
      if (kept !== name) summary.renamed.push([name, kept]);
      target.set(joinPath(dest, kept), { ...file });
      summary.files++;
      summary.bytes += file.size;
    }
    return summary;
  }

  cancelTransfer: FilesCore['cancelTransfer'] = async (id) => this.#running.get(id)?.fail({ kind: 'canceled' });

  dragged: FilesCore['dragged'] = async () => [];
  onDragged: FilesCore['onDragged'] = async () => () => {};
  onDropped: FilesCore['onDropped'] = async () => () => {};

  // --- The copies opened from this machine

  newCopyFolder = async () => {
    const folder = `/copies/${++this.#folders}`;
    this.write(this.local, `${folder}/`);
    return folder;
  };
  cleanCopies = async (folders: string[]) => {
    for (const path of [...this.local.keys()]) if (folders.some((folder) => path === folder || path.startsWith(`${folder}/`))) this.local.delete(path);
  };
  fileStamp = async (path: string) => {
    const file = this.local.get(path);
    return file ? `${file.size}:${file.modified}` : null;
  };
  openFile = async (path: string, program: string | null, editor: string | null) => {
    if (program === 'missing') throw 'No program named missing was found.';
    this.opened.push(`${path} in ${program ?? editor ?? 'the system'}`);
  };
}
