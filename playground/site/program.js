// The module's side of a program that runs as its own Wasm module: the
// program's calls of <playground.h>, which the module encodes into frames
// (wasm/src/program.rs), and the program's memory their operands lie in.
import { decodeJson, unpackPtrLen } from "./protocol.js";

// An import stopped the program; the message is what the page shows.
class ProgramError extends Error {}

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
}
