// Runs a program the module compiled for wasm32-wasi: its WASI Preview 1
// imports over in-memory streams and files, its <playground.h> imports over
// the module's frame encoder (wasm/src/program.rs), and the waits of both
// through JavaScript Promise Integration.
import { decodeJson, unpackPtrLen } from "./protocol.js";
import { describeTrap } from "./traps.js";

export const canRunWasm =
  typeof WebAssembly.Suspending === "function" && typeof WebAssembly.promising === "function";

// The interpreter's limits (wasm/src/lib.rs).
const MAX_OUTPUT_BYTES = 256 * 1024;
const MAX_TMPFILES = 64;
const MAX_TMPFILE_BYTES = 16 * 1024 * 1024;

// WASI's errno values.
const OK = 0;
const EBADF = 8;
const EEXIST = 20;
const EINVAL = 28;
const ENFILE = 41;
const ENOENT = 44;
const ENOSPC = 51;
const ENOTDIR = 54;
const ENOTSUP = 58;
const EROFS = 69;
const ESPIPE = 70;
const CHARACTER_DEVICE = 2;
const DIRECTORY = 3;
const REGULAR_FILE = 4;
const O_CREAT = 1;
const O_DIRECTORY = 2;
const O_EXCL = 4;
const O_TRUNC = 8;
const CREATE_NEW = O_CREAT | O_EXCL;
const FD_APPEND = 1;
const RIGHT_READ = 2n;
const RIGHT_WRITE = 64n;
const ALL_RIGHTS = 0x1fffffffn;
const FIRST_DIR_FD = 3;

const encoder = new TextEncoder();

class ProgramExit extends Error {
  constructor(code) {
    super(`exit ${code}`);
    this.code = code;
  }
}

// An import stopped the program; the message is what the page shows.
class ProgramError extends Error {}

// The files a program sees, in memory and gone with the run: those it creates
// under /tmp and, when the run has `data`, those of /data, which it may only
// read. Opening one that exists fails without `data`, as every open does in
// the interpreter; a program that has data runs here alone, and may open,
// truncate and rename its files.
class ProgramFiles {
  constructor(data) {
    this.reopens = Boolean(data);
    // The directories, from the descriptor FIRST_DIR_FD on.
    this.dirs = [{ name: "/tmp", files: new Map() }];
    if (data) {
      const file = ({ path, bytes }) => [path.slice("/data/".length), { data: bytes, size: bytes.length }];
      this.dirs.push({ name: "/data", files: new Map(data.map(file)), readOnly: true });
    }
    // An open file by its descriptor: `{ file, pos, append, reads, writes }`.
    this.open = new Map();
    this.nextFd = FIRST_DIR_FD + this.dirs.length;
  }

  dir(fd) {
    return this.dirs[fd - FIRST_DIR_FD];
  }

  // The new descriptor, or an errno negated.
  openPath({ files, readOnly }, name, oflags, rights, append) {
    const existing = files.get(name);
    if (!this.reopens && (oflags & CREATE_NEW) !== CREATE_NEW) return -ENOENT;
    if (existing && (oflags & CREATE_NEW) === CREATE_NEW) return -EEXIST;
    if (existing && oflags & O_DIRECTORY) return -ENOTDIR;
    if (!existing && (!(oflags & O_CREAT) || name.includes("/"))) return -ENOENT;
    const writes = (rights & RIGHT_WRITE) !== 0n;
    if (readOnly && (writes || !existing || oflags & O_TRUNC)) return -EROFS;
    if (this.open.size >= MAX_TMPFILES || (!existing && files.size >= MAX_TMPFILES)) return -ENFILE;
    const file = existing || { data: new Uint8Array(0), size: 0 };
    if (oflags & O_TRUNC) this.resize(file, 0);
    files.set(name, file);
    const fd = this.nextFd++;
    this.open.set(fd, { file, pos: 0, append, reads: (rights & RIGHT_READ) !== 0n, writes });
    return fd;
  }

  rename(from, name, to, newName) {
    const file = from.files.get(name);
    if (!file || newName.includes("/")) return ENOENT;
    if (from.readOnly || to.readOnly) return EROFS;
    from.files.delete(name);
    to.files.set(newName, file);
    return OK;
  }

  unlink({ files, readOnly }, name) {
    if (!files.has(name)) return ENOENT;
    if (readOnly) return EROFS;
    files.delete(name);
    return OK;
  }

  // The bytes of every file a program wrote and still can reach.
  used() {
    const files = new Set(this.dirs[0].files.values());
    for (const { file, writes } of this.open.values()) if (writes) files.add(file);
    let total = 0;
    for (const file of files) total += file.size;
    return total;
  }

  resize(file, size) {
    if (size > file.size && this.used() + size - file.size > MAX_TMPFILE_BYTES) return ENOSPC;
    if (size > file.data.length) {
      const grown = new Uint8Array(Math.max(size, file.data.length * 2));
      grown.set(file.data.subarray(0, file.size));
      file.data = grown;
    } else if (size < file.size) {
      file.data.fill(0, size, file.size);
    }
    file.size = size;
    return OK;
  }

  write(file, at, bytes) {
    const end = at + bytes.length;
    const failed = end > file.size ? this.resize(file, end) : OK;
    if (!failed) file.data.set(bytes, at);
    return failed;
  }
}

// One run of a program. `write(fd, bytes)` takes its output, and
// `waitFrame(tag, runMs)`, given the time the program has run, resolves to the
// encoded input of the page's next frame. `data`, when given, is the files of
// /data, as `[{ path, bytes }]`.
class ProgramRun {
  constructor(host, { argv, write, waitFrame, data, debug }) {
    this.host = host;
    this.debug = debug;
    this.argv = argv.map((a) => encoder.encode(`${a}\0`));
    this.write = write;
    this.waitFrame = waitFrame;
    this.written = { 1: 0, 2: 0 };
    this.files = new ProgramFiles(data);
    this.memory = null;
    this.startMs = performance.now();
    this.sliceMs = this.startMs;
    this.runMs = 0;
  }

  view() {
    return new DataView(this.memory.buffer);
  }

  bytes(ptr, len) {
    return new Uint8Array(this.memory.buffer, ptr >>> 0, len >>> 0);
  }

  u32(ptr, value) {
    this.view().setUint32(ptr >>> 0, value, true);
  }

  u64(ptr, value) {
    this.view().setBigUint64(ptr >>> 0, BigInt(value), true);
  }

  // Waits with the program suspended; the time it takes is not the program's.
  // A program dropped meanwhile never continues.
  async suspended(wait) {
    this.runMs += performance.now() - this.sliceMs;
    const value = await wait();
    if (this.host.current !== this) await new Promise(() => {});
    this.sliceMs = performance.now();
    return value;
  }

  buffers(iovs, count) {
    const view = this.view();
    return Array.from({ length: count }, (_, i) => {
      const at = (iovs >>> 0) + i * 8;
      return this.bytes(view.getUint32(at, true), view.getUint32(at + 4, true));
    });
  }

  output(fd, bytes) {
    const room = MAX_OUTPUT_BYTES - this.written[fd];
    if (room < 0) return;
    this.written[fd] += bytes.length;
    if (room > 0) this.write(fd, bytes.subarray(0, room));
    if (bytes.length > room) this.write(fd, encoder.encode("\n[output truncated at 256 KiB]\n"));
  }

  // fd_write, and fd_pwrite at `offset`.
  writeAll(fd, iovs, count, done, offset = null) {
    const handle = this.files.open.get(fd);
    if (handle ? !handle.writes : fd !== 1 && fd !== 2) return EBADF;
    if (!handle && offset !== null) return ESPIPE;
    const at = handle?.append ? handle.file.size : (offset ?? handle?.pos);
    let total = 0;
    for (const bytes of this.buffers(iovs, count)) {
      if (handle) {
        const failed = this.files.write(handle.file, at + total, bytes);
        if (failed) return failed;
      } else {
        this.output(fd, bytes);
      }
      total += bytes.length;
    }
    if (handle && offset === null) handle.pos = at + total;
    this.u32(done, total);
    return OK;
  }

  // fd_read, and fd_pread at `offset`. Standard input is at its end.
  readAll(fd, iovs, count, done, offset = null) {
    const handle = this.files.open.get(fd);
    if (handle ? !handle.reads : fd !== 0) return EBADF;
    const file = handle?.file;
    let total = 0;
    for (const bytes of file ? this.buffers(iovs, count) : []) {
      const from = (offset ?? handle.pos) + total;
      const part = file.data.subarray(from, Math.max(from, Math.min(file.size, from + bytes.length)));
      bytes.set(part);
      total += part.length;
    }
    if (file && offset === null) handle.pos += total;
    this.u32(done, total);
    return OK;
  }

  seek(fd, offset, whence, result) {
    const handle = this.files.open.get(fd);
    if (!handle) return fd <= 2 ? ESPIPE : EBADF;
    const next = Number(offset) + [0, handle.pos, handle.file.size][whence];
    if (!(next >= 0)) return EINVAL;
    handle.pos = next;
    this.u64(result, next);
    return OK;
  }

  // The type of the file `fd` names, 0 when it is not open.
  filetype(fd) {
    if (fd >= 0 && fd <= 2) return CHARACTER_DEVICE;
    if (this.files.dir(fd)) return DIRECTORY;
    return this.files.open.has(fd) ? REGULAR_FILE : 0;
  }

  fdstat(fd, ptr) {
    const type = this.filetype(fd);
    if (!type) return EBADF;
    this.bytes(ptr, 24).fill(0);
    this.view().setUint8(ptr, type);
    this.u64(ptr + 8, ALL_RIGHTS);
    this.u64(ptr + 16, ALL_RIGHTS);
    return OK;
  }

  filestat(type, size, ptr) {
    this.bytes(ptr, 64).fill(0);
    this.view().setUint8(ptr + 16, type);
    this.u64(ptr + 24, 1);
    this.u64(ptr + 32, size);
    return OK;
  }

  // The clock `id` in milliseconds: the time of day, a monotonic clock, or
  // the processor time, which counts from the program's start.
  clock(id) {
    if (id === 0) return Date.now();
    return id === 1 ? performance.now() : performance.now() - this.startMs;
  }

  // Clock subscriptions alone, which the C library's sleeps make.
  poll(subs, events, count, done) {
    const view = this.view();
    let wait = Infinity;
    for (let at = subs; at < subs + count * 48; at += 48) {
      if (view.getUint8(at + 8) !== 0) return ENOTSUP;
      const timeout = Number(view.getBigUint64(at + 24, true)) / 1e6;
      const absolute = view.getUint16(at + 40, true) & 1;
      wait = Math.min(wait, absolute ? timeout - this.clock(view.getUint32(at + 16, true)) : timeout);
    }
    if (count === 0) return EINVAL;
    const slept = () => new Promise((resolve) => setTimeout(resolve, Math.max(0, wait)));
    return this.suspended(slept).then(() => {
      this.bytes(events, 32).fill(0);
      this.u64(events, this.view().getBigUint64(subs, true));
      this.u32(done, 1);
      return OK;
    });
  }

  args(pointers, buffer) {
    for (const [i, arg] of this.argv.entries()) {
      this.u32(pointers + i * 4, buffer);
      this.bytes(buffer, arg.length).set(arg);
      buffer += arg.length;
    }
    return OK;
  }

  counts(list, count, size) {
    this.u32(count, list.length);
    this.u32(size, list.reduce((n, s) => n + s.length, 0));
    return OK;
  }

  text(ptr, len) {
    return new TextDecoder().decode(this.bytes(ptr, len).slice());
  }

  openPath(dirFd, path, len, oflags, rights, flags, ptr) {
    const dir = this.files.dir(dirFd);
    if (!dir) return EBADF;
    const fd = this.files.openPath(dir, this.text(path, len), oflags, rights, (flags & FD_APPEND) !== 0);
    if (fd < 0) return -fd;
    this.u32(ptr, fd);
    return OK;
  }

  wasi() {
    const isOpen = (fd) => (this.filetype(fd) ? OK : EBADF);
    const files = this.files;
    return {
      args_sizes_get: (count, size) => this.counts(this.argv, count, size),
      args_get: (argv, buffer) => this.args(argv, buffer),
      environ_sizes_get: (count, size) => this.counts([], count, size),
      environ_get: () => OK,
      clock_res_get: (id, ptr) => {
        this.u64(ptr, 1000);
        return id <= 3 ? OK : EINVAL;
      },
      clock_time_get: (id, _precision, ptr) => {
        this.u64(ptr, Math.round(this.clock(id) * 1e6));
        return id <= 3 ? OK : EINVAL;
      },
      poll_oneoff: new WebAssembly.Suspending((...args) => this.poll(...args)),
      sched_yield: () => OK,
      random_get: (ptr, len) => {
        const out = this.bytes(ptr, len);
        for (let i = 0; i < out.length; i += 65536) crypto.getRandomValues(out.subarray(i, i + 65536));
        return OK;
      },
      proc_exit: (code) => {
        throw new ProgramExit(code);
      },
      fd_write: (fd, iovs, count, done) => this.writeAll(fd, iovs, count, done),
      fd_pwrite: (fd, iovs, count, offset, done) => this.writeAll(fd, iovs, count, done, Number(offset)),
      fd_read: (fd, iovs, count, done) => this.readAll(fd, iovs, count, done),
      fd_pread: (fd, iovs, count, offset, done) => this.readAll(fd, iovs, count, done, Number(offset)),
      fd_seek: (fd, offset, whence, ptr) => this.seek(fd, offset, whence, ptr),
      fd_close: (fd) => (files.open.delete(fd) || (fd >= 0 && fd <= 2) ? OK : EBADF),
      fd_sync: isOpen,
      fd_datasync: isOpen,
      fd_fdstat_get: (fd, ptr) => this.fdstat(fd, ptr),
      fd_filestat_get: (fd, ptr) => {
        const type = this.filetype(fd);
        return type ? this.filestat(type, files.open.get(fd)?.file.size ?? 0, ptr) : EBADF;
      },
      fd_filestat_set_size: (fd, size) => {
        const handle = files.open.get(fd);
        return handle?.writes ? files.resize(handle.file, Number(size)) : EBADF;
      },
      fd_prestat_get: (fd, ptr) => {
        const dir = files.dir(fd);
        if (!dir) return EBADF;
        this.u32(ptr, 0);
        this.u32(ptr + 4, dir.name.length);
        return OK;
      },
      fd_prestat_dir_name: (fd, ptr, len) => {
        const dir = files.dir(fd);
        if (!dir) return EBADF;
        this.bytes(ptr, len).set(encoder.encode(dir.name).subarray(0, len));
        return OK;
      },
      path_open: (dir, _lookup, path, len, oflags, rights, _inheriting, flags, ptr) =>
        this.openPath(dir, path, len, oflags, rights, flags, ptr),
      path_unlink_file: (fd, path, len) => {
        const dir = files.dir(fd);
        return dir ? files.unlink(dir, this.text(path, len)) : EBADF;
      },
      path_rename: (from, path, len, to, newPath, newLen) => {
        const [old, next] = [files.dir(from), files.dir(to)];
        return old && next ? files.rename(old, this.text(path, len), next, this.text(newPath, newLen)) : EBADF;
      },
      // There is no directory in either of the two.
      path_remove_directory: (fd, path, len) => {
        const dir = files.dir(fd);
        if (!dir) return EBADF;
        return dir.files.has(this.text(path, len)) ? ENOTDIR : ENOENT;
      },
      path_filestat_get: (fd, _flags, path, len, ptr) => {
        const dir = files.dir(fd);
        if (!dir) return EBADF;
        const name = this.text(path, len);
        if (name === ".") return this.filestat(DIRECTORY, 0, ptr);
        const file = dir.files.get(name);
        return file ? this.filestat(REGULAR_FILE, file.size, ptr) : ENOENT;
      },
    };
  }

  async nextFrame(tag) {
    return this.host.applyInput(await this.suspended(() => this.waitFrame(tag, this.runMs)));
  }

  importObject(module) {
    const wasi = this.wasi();
    const imports = {};
    for (const { module: from, name } of WebAssembly.Module.imports(module)) {
      let supplied = null;
      if (from === "wasi_snapshot_preview1") supplied = wasi[name];
      else if (from === "playground" && name === "__debug_stop" && this.debug) {
        supplied = new WebAssembly.Suspending((id, fp) => this.suspended(() => this.debug.pause(id, fp)));
      } else if (from === "playground") supplied = this.host.graphicsImport(name, (tag) => this.nextFrame(tag));
      (imports[from] ??= {})[name] =
        supplied ||
        (() => {
          throw new ProgramError(`error: runtime: the playground does not supply \`${name}\` of \`${from}\``);
        });
    }
    return imports;
  }

  async execute(binary, onCompiled) {
    const module = await WebAssembly.compile(binary);
    onCompiled?.(module);
    const instance = await WebAssembly.instantiate(module, this.importObject(module));
    if (this.host.current !== this) await new Promise(() => {});
    this.memory = instance.exports.memory;
    this.debug?.attach(instance.exports);
    this.startMs = this.sliceMs = performance.now();
    const outcome = { ok: true, exit_code: 0, error: "" };
    try {
      await WebAssembly.promising(instance.exports._start)();
    } catch (err) {
      if (err instanceof ProgramExit) {
        outcome.exit_code = err.code;
      } else {
        Object.assign(outcome, { ok: false, exit_code: null });
        outcome.error = err instanceof ProgramError ? err.message : describeTrap(err, module);
      }
    }
    outcome.run_ms = this.runMs + performance.now() - this.sliceMs;
    return outcome;
  }
}

// The module's side of a running program: the program's calls of
// <playground.h>, and the memory the module reads their operands from.
export class ProgramHost {
  constructor() {
    this.wasm = null;
    this.current = null;
    this.functions = null;
    this.slots = null;
    // The module handles a call of the program.
    this.calling = false;
    // The trap of the module itself within a program's call, which leaves
    // the module's instance unusable.
    this.moduleTrap = null;
  }

  // The imports the module takes to reach the program's memory.
  moduleImports() {
    const at = (memory, ptr, len) => new Uint8Array(memory.buffer, ptr >>> 0, len >>> 0);
    return {
      host_program_size: () => this.current?.memory.buffer.byteLength ?? 0,
      host_program_read: (addr, dst, len) =>
        at(this.wasm.memory, dst, len).set(at(this.current.memory, addr, len)),
      host_program_write: (addr, src, len) =>
        at(this.current.memory, addr, len).set(at(this.wasm.memory, src, len)),
    };
  }

  // Takes the exports of the module, and of an instance that replaces it.
  attach(exports) {
    this.wasm = exports;
    this.current = this.functions = this.slots = this.moduleTrap = null;
    this.calling = false;
  }

  takeJson(packed) {
    const [ptr, len] = unpackPtrLen(packed);
    const reply = new Uint8Array(this.wasm.memory.buffer, ptr, len).slice();
    this.wasm.wasm_dealloc(ptr, len);
    return decodeJson(reply);
  }

  // The module's f64 slots, viewed anew once its memory grew.
  slotView() {
    if (!this.slots?.length) {
      this.slots = new Float64Array(this.wasm.memory.buffer, this.wasm.wasm_program_slots(), 10);
    }
    return this.slots;
  }

  graphicsImport(name, nextFrame) {
    this.functions ??= this.takeJson(this.wasm.wasm_program_functions());
    const index = this.functions.indexOf(name);
    if (index < 0) return null;
    const call = (...args) => {
      const slots = this.slotView();
      for (let i = 0; i < args.length; i++) slots[i] = args[i];
      let tag;
      this.calling = true;
      try {
        tag = this.wasm.wasm_program_call(index);
      } catch (err) {
        this.moduleTrap = err;
        throw new ProgramError(`error: runtime: the playground failed in \`${name}\`: ${err.message}`);
      } finally {
        this.calling = false;
      }
      if (tag === 0) return this.slotView()[0];
      if (tag < 0) throw new ProgramError(this.takeJson(this.wasm.wasm_program_error()));
      return nextFrame(tag);
    };
    return name === "pg_frame" || name === "pg_present" ? new WebAssembly.Suspending(call) : call;
  }

  applyInput(input) {
    const ptr = this.wasm.wasm_alloc(input.length);
    new Uint8Array(this.wasm.memory.buffer, ptr, input.length).set(input);
    const go = this.wasm.wasm_program_input(ptr, input.length);
    this.wasm.wasm_dealloc(ptr, input.length);
    return go;
  }

  // Runs `binary` to its end: `{ ok, exit_code, error, run_ms, gfx_used }`.
  // The promise of a program dropped while it waits never settles.
  async run(binary, options) {
    this.drop();
    const run = new ProgramRun(this, options);
    this.current = run;
    const outcome = await run.execute(binary, options.onCompiled);
    this.calling = true;
    outcome.gfx_used = this.moduleTrap !== null || this.wasm.wasm_program_finish() !== 0;
    this.calling = false;
    this.current = null;
    return outcome;
  }

  // Forgets the program that waits: its frame never arrives, and its instance
  // goes with the promise.
  drop() {
    this.current = null;
    this.wasm.wasm_program_start();
  }
}
