// Pure-JS, zero-dependency structural and security inspector for native binaries
// produced by badc: PE32+ (.exe/.dll/.sys/.efi), Mach-O 64-bit, and ELF64.

function readAscii(bytes, offset, maxLen = 256) {
  if (offset < 0 || offset >= bytes.length) return "";
  const end = Math.min(bytes.length, offset + maxLen);
  let out = "";
  for (let i = offset; i < end; i++) {
    const b = bytes[i];
    if (b === 0) break;
    out += b >= 32 && b < 127 ? String.fromCharCode(b) : ".";
  }
  return out;
}

function hex(n, width = 0) {
  const s = (typeof n === "bigint" ? n : BigInt(n >>> 0)).toString(16);
  return "0x" + (width ? s.padStart(width, "0") : s);
}

// ============================================================================
// PE32+ (.exe, .dll, .sys, .efi)
// ============================================================================

const PE_MACHINES = {
  0x8664: "AMD64",
  0xaa64: "ARM64",
  0x014c: "I386",
};

const PE_SUBSYSTEMS = {
  0: "UNKNOWN",
  1: "NATIVE",
  2: "WINDOWS_GUI",
  3: "WINDOWS_CUI",
  10: "EFI_APPLICATION",
  11: "EFI_BOOT_SERVICE_DRIVER",
  12: "EFI_RUNTIME_DRIVER",
  13: "EFI_ROM",
};

function decodePeDllCharacteristics(flags) {
  const map = [
    [0x0020, "HIGH_ENTROPY_VA"],
    [0x0040, "DYNAMIC_BASE"],
    [0x0080, "FORCE_INTEGRITY"],
    [0x0100, "NX_COMPAT"],
    [0x0200, "NO_ISOLATION"],
    [0x0400, "NO_SEH"],
    [0x0800, "NO_BIND"],
    [0x2000, "WDM_DRIVER"],
    [0x4000, "GUARD_CF"],
    [0x8000, "TERMINAL_SERVER_AWARE"],
  ];
  return map.filter(([bit]) => (flags & bit) !== 0).map(([, name]) => name);
}

function rvaToFileOffset(rva, sections, maxLen) {
  for (const s of sections) {
    const span = Math.max(s.virtual_size, s.raw_size);
    if (rva >= s.rva && rva < s.rva + span) {
      const off = s.raw_offset + (rva - s.rva);
      if (off >= 0 && off < s.raw_offset + s.raw_size && off < maxLen) return off;
      return -1;
    }
  }
  return -1;
}

function inspectPe(bytes, dv) {
  if (bytes.length < 0x40) return { format: "PE", error: "Truncated DOS header" };
  const peOff = dv.getUint32(0x3c, true);
  if (peOff + 24 > bytes.length || dv.getUint32(peOff, true) !== 0x00004550) {
    return { format: "PE", error: "Missing PE\\0\\0 signature" };
  }

  const machine = dv.getUint16(peOff + 4, true);
  const numSections = dv.getUint16(peOff + 6, true);
  const optSize = dv.getUint16(peOff + 20, true);
  const characteristics = dv.getUint16(peOff + 22, true);
  const optOff = peOff + 24;
  if (optOff + optSize > bytes.length || optSize < 112) {
    return { format: "PE", error: "Truncated PE optional header" };
  }

  const optMagic = dv.getUint16(optOff, true);
  const isPe32Plus = optMagic === 0x020b;
  if (!isPe32Plus) {
    return { format: "PE32", machine: PE_MACHINES[machine] || hex(machine, 4), note: "Only PE32+ is deeply inspected" };
  }

  const entryRva = dv.getUint32(optOff + 16, true);
  const imageBase = dv.getBigUint64(optOff + 24, true);
  const subsystem = dv.getUint16(optOff + 68, true);
  const dllChars = dv.getUint16(optOff + 70, true);
  const numDirs = Math.min(16, dv.getUint32(optOff + 108, true));
  const dirBase = optOff + 112;
  const dirs = [];
  for (let i = 0; i < numDirs; i++) {
    const off = dirBase + i * 8;
    if (off + 8 > bytes.length) break;
    dirs.push({ rva: dv.getUint32(off, true), size: dv.getUint32(off + 4, true) });
  }

  const secOff = optOff + optSize;
  const sections = [];
  for (let i = 0; i < numSections; i++) {
    const o = secOff + i * 40;
    if (o + 40 > bytes.length) break;
    const name = readAscii(bytes, o, 8);
    const vsize = dv.getUint32(o + 8, true);
    const rva = dv.getUint32(o + 12, true);
    const rawSize = dv.getUint32(o + 16, true);
    const rawOffset = dv.getUint32(o + 20, true);
    const ch = dv.getUint32(o + 36, true);
    const perms =
      (ch & 0x40000000 ? "R" : "-") +
      (ch & 0x80000000 ? "W" : "-") +
      (ch & 0x20000000 ? "X" : "-");
    sections.push({ name, rva, virtual_size: vsize, raw_size: rawSize, raw_offset: rawOffset, perms });
  }

  // Imports (DataDirectory[1])
  const imports = [];
  const impDir = dirs[1];
  if (impDir && impDir.rva && impDir.size) {
    const impOff = rvaToFileOffset(impDir.rva, sections, bytes.length);
    if (impOff >= 0) {
      for (let i = 0; i < 64; i++) {
        const desc = impOff + i * 20;
        if (desc + 20 > bytes.length) break;
        const origFirstThunk = dv.getUint32(desc, true);
        const nameRva = dv.getUint32(desc + 12, true);
        const firstThunk = dv.getUint32(desc + 16, true);
        if (!origFirstThunk && !nameRva && !firstThunk) break;
        const dllOff = rvaToFileOffset(nameRva, sections, bytes.length);
        const dll = dllOff >= 0 ? readAscii(bytes, dllOff, 128) : hex(nameRva);
        const symbols = [];
        const thunkRva = origFirstThunk || firstThunk;
        const thunkOff = rvaToFileOffset(thunkRva, sections, bytes.length);
        if (thunkOff >= 0) {
          for (let k = 0; k < 256; k++) {
            const tPos = thunkOff + k * 8;
            if (tPos + 8 > bytes.length) break;
            const entry = dv.getBigUint64(tPos, true);
            if (entry === 0n) break;
            if ((entry & (1n << 63n)) !== 0n) {
              symbols.push(`#${Number(entry & 0xffffn)}`);
            } else {
              const hnOff = rvaToFileOffset(Number(entry & 0x7fffffffn), sections, bytes.length);
              if (hnOff >= 0 && hnOff + 2 < bytes.length) {
                symbols.push(readAscii(bytes, hnOff + 2, 128));
              }
            }
          }
        }
        imports.push({ dll, count: symbols.length, symbols: symbols.slice(0, 48) });
      }
    }
  }

  // Exports (DataDirectory[0])
  let exportsInfo = null;
  const expDir = dirs[0];
  if (expDir && expDir.rva && expDir.size) {
    const expOff = rvaToFileOffset(expDir.rva, sections, bytes.length);
    if (expOff >= 0 && expOff + 40 <= bytes.length) {
      const dllNameOff = rvaToFileOffset(dv.getUint32(expOff + 12, true), sections, bytes.length);
      const numNames = Math.min(256, dv.getUint32(expOff + 24, true));
      const namesRva = dv.getUint32(expOff + 32, true);
      const namesOff = rvaToFileOffset(namesRva, sections, bytes.length);
      const names = [];
      if (namesOff >= 0) {
        for (let i = 0; i < numNames; i++) {
          if (namesOff + i * 4 + 4 > bytes.length) break;
          const nOff = rvaToFileOffset(dv.getUint32(namesOff + i * 4, true), sections, bytes.length);
          if (nOff >= 0) names.push(readAscii(bytes, nOff, 128));
        }
      }
      exportsInfo = {
        dll: dllNameOff >= 0 ? readAscii(bytes, dllNameOff, 128) : "",
        count: dv.getUint32(expOff + 20, true),
        names: names.slice(0, 64),
      };
    }
  }

  // Exception Directory / SEH .pdata (DataDirectory[3])
  const seh = { present: false, runtime_functions: 0, with_ehandler: 0, with_uhandler: 0, sample: [] };
  const excDir = dirs[3];
  if (excDir && excDir.rva && excDir.size) {
    const pdataOff = rvaToFileOffset(excDir.rva, sections, bytes.length);
    if (pdataOff >= 0) {
      seh.present = true;
      if (machine === 0x8664) {
        const count = Math.floor(Math.min(excDir.size, bytes.length - pdataOff) / 12);
        seh.runtime_functions = count;
        for (let i = 0; i < count; i++) {
          const o = pdataOff + i * 12;
          const beginRva = dv.getUint32(o, true);
          const endRva = dv.getUint32(o + 4, true);
          const unwindRva = dv.getUint32(o + 8, true);
          let flags = 0;
          let handlerRva = null;
          const unwOff = rvaToFileOffset(unwindRva, sections, bytes.length);
          if (unwOff >= 0 && unwOff + 4 <= bytes.length) {
            const verFlags = bytes[unwOff];
            flags = (verFlags >> 3) & 0x1f;
            const codeCount = bytes[unwOff + 2];
            const alignedCodes = (codeCount + 1) & ~1;
            const handlerOff = unwOff + 4 + alignedCodes * 2;
            if ((flags & 0x03) !== 0 && handlerOff + 4 <= bytes.length) {
              handlerRva = dv.getUint32(handlerOff, true);
            }
          }
          if (flags & 0x01) seh.with_ehandler++;
          if (flags & 0x02) seh.with_uhandler++;
          if (seh.sample.length < 12) {
            const flagNames = [];
            if (flags & 0x01) flagNames.push("EHANDLER");
            if (flags & 0x02) flagNames.push("UHANDLER");
            if (flags & 0x04) flagNames.push("CHAININFO");
            seh.sample.push({
              begin_rva: hex(beginRva),
              end_rva: hex(endRva),
              unwind_flags: flagNames.length ? flagNames : ["NONE"],
              ...(handlerRva != null ? { handler_rva: hex(handlerRva) } : {}),
            });
          }
        }
      } else if (machine === 0xaa64) {
        const count = Math.floor(Math.min(excDir.size, bytes.length - pdataOff) / 8);
        seh.runtime_functions = count;
      }
    }
  }

  // Authenticode Security Directory (DataDirectory[4] uses raw FILE OFFSET!)
  const auth = { signed: false };
  const secDir = dirs[4];
  if (secDir && secDir.rva > 0 && secDir.size >= 8 && secDir.rva + 8 <= bytes.length) {
    const certLen = dv.getUint32(secDir.rva, true);
    const certRev = dv.getUint16(secDir.rva + 4, true);
    const certType = dv.getUint16(secDir.rva + 6, true);
    auth.signed = certType === 2 && certLen > 8 && secDir.rva + certLen <= bytes.length;
    auth.file_offset = hex(secDir.rva);
    auth.size_bytes = secDir.size;
    auth.cert_length = certLen;
    auth.revision = hex(certRev, 4);
    auth.type = certType === 2 ? "WIN_CERT_TYPE_PKCS_SIGNED_DATA" : hex(certType, 4);
  }

  return {
    format: "PE32+",
    size_bytes: bytes.length,
    machine: PE_MACHINES[machine] || hex(machine, 4),
    subsystem: PE_SUBSYSTEMS[subsystem] || `SUBSYSTEM_${subsystem}`,
    is_dll: (characteristics & 0x2000) !== 0,
    entry_rva: hex(entryRva),
    image_base: hex(imageBase),
    dll_characteristics: decodePeDllCharacteristics(dllChars),
    sections: sections.map((s) => ({
      name: s.name,
      rva: hex(s.rva),
      virtual_size: s.virtual_size,
      raw_size: s.raw_size,
      perms: s.perms,
    })),
    imports,
    exports: exportsInfo,
    seh,
    authenticode: auth,
  };
}

// ============================================================================
// Mach-O 64-bit
// ============================================================================

const MACHO_FILETYPES = {
  1: "MH_OBJECT",
  2: "MH_EXECUTE",
  6: "MH_DYLIB",
  8: "MH_BUNDLE",
};

function inspectMachO64(bytes, dv, le) {
  if (bytes.length < 32) return { format: "Mach-O 64", error: "Truncated header" };
  const cpuType = dv.getUint32(4, le);
  const fileType = dv.getUint32(12, le);
  const ncmds = dv.getUint32(16, le);
  const flags = dv.getUint32(24, le);

  const segments = [];
  const dylibs = [];
  let entryOffset = null;
  let codeSig = { present: false };

  let off = 32;
  for (let i = 0; i < ncmds && off + 8 <= bytes.length; i++) {
    const cmd = dv.getUint32(off, le);
    const cmdsize = dv.getUint32(off + 4, le);
    if (cmdsize < 8 || off + cmdsize > bytes.length) break;

    if (cmd === 0x19 && cmdsize >= 72) {
      // LC_SEGMENT_64
      const segname = readAscii(bytes, off + 8, 16);
      const vmsize = Number(dv.getBigUint64(off + 32, le));
      const filesize = Number(dv.getBigUint64(off + 48, le));
      const nsects = dv.getUint32(off + 64, le);
      const sects = [];
      let sOff = off + 72;
      for (let s = 0; s < nsects && sOff + 80 <= off + cmdsize; s++) {
        sects.push(readAscii(bytes, sOff, 16));
        sOff += 80;
      }
      segments.push({ name: segname, vmsize, filesize, sections: sects });
    } else if ((cmd === 0x0c || cmd === 0x0d) && cmdsize >= 24) {
      // LC_LOAD_DYLIB / LC_ID_DYLIB
      const strOff = dv.getUint32(off + 8, le);
      if (strOff < cmdsize) {
        const path = readAscii(bytes, off + strOff, cmdsize - strOff);
        dylibs.push({ kind: cmd === 0x0d ? "id" : "load", path });
      }
    } else if (cmd === 0x80000028 && cmdsize >= 24) {
      // LC_MAIN
      entryOffset = hex(dv.getBigUint64(off + 8, le));
    } else if (cmd === 0x1d && cmdsize >= 16) {
      // LC_CODE_SIGNATURE
      const dataoff = dv.getUint32(off + 8, le);
      const datasize = dv.getUint32(off + 12, le);
      codeSig = parseMachOCodeSignature(bytes, dv, dataoff, datasize);
    }
    off += cmdsize;
  }

  return {
    format: "Mach-O 64",
    size_bytes: bytes.length,
    cpu: cpuType === 0x0100000c ? "ARM64" : cpuType === 0x01000007 ? "X86_64" : hex(cpuType),
    filetype: MACHO_FILETYPES[fileType] || `FILETYPE_${fileType}`,
    pie: (flags & 0x200000) !== 0,
    entry_offset: entryOffset,
    segments,
    dylibs,
    code_signature: codeSig,
  };
}

function parseMachOCodeSignature(bytes, dv, dataoff, datasize) {
  const info = { present: true, offset: hex(dataoff), size_bytes: datasize, mode: "unknown", blobs: [] };
  if (dataoff + 12 > bytes.length) return info;
  const magic = dv.getUint32(dataoff, false); // SuperBlob is big-endian!
  if (magic !== 0xfade0cc0) return info;
  const count = Math.min(32, dv.getUint32(dataoff + 8, false));
  let adhoc = false;
  let cmsSize = 0;
  let identifier = "";
  let hashType = null;

  for (let i = 0; i < count; i++) {
    const idxOff = dataoff + 12 + i * 8;
    if (idxOff + 8 > bytes.length) break;
    const slotType = dv.getUint32(idxOff, false);
    const relOff = dv.getUint32(idxOff + 4, false);
    const absOff = dataoff + relOff;
    if (absOff + 8 > bytes.length) continue;
    const bMagic = dv.getUint32(absOff, false);
    const bLen = dv.getUint32(absOff + 4, false);
    info.blobs.push({ slot: hex(slotType), magic: hex(bMagic, 8), length: bLen });

    if (bMagic === 0xfade0c02 && absOff + 44 <= bytes.length) {
      // CodeDirectory
      const cdFlags = dv.getUint32(absOff + 12, false);
      const identOff = dv.getUint32(absOff + 20, false);
      hashType = bytes[absOff + 37];
      adhoc = (cdFlags & 0x2) !== 0;
      if (identOff > 0 && absOff + identOff < bytes.length) {
        identifier = readAscii(bytes, absOff + identOff, 128);
      }
    } else if (slotType === 0x10000 && bLen >= 8 && absOff + bLen <= bytes.length) {
      cmsSize = bLen - 8;
    }
  }
  info.identifier = identifier;
  info.hash = hashType === 2 ? "SHA-256" : hashType === 1 ? "SHA-1" : String(hashType ?? "");
  info.cms_bytes = cmsSize;
  info.mode = cmsSize > 0 ? "cms-signed" : adhoc ? "ad-hoc" : "unsigned-cd";
  return info;
}

// ============================================================================
// ELF64
// ============================================================================

const ELF_TYPES = { 1: "ET_REL", 2: "ET_EXEC", 3: "ET_DYN", 4: "ET_CORE" };
const ELF_MACHINES = { 62: "x86_64", 183: "AArch64", 3: "i386", 40: "ARM" };
const PT_TYPES = {
  1: "PT_LOAD",
  2: "PT_DYNAMIC",
  3: "PT_INTERP",
  4: "PT_NOTE",
  6: "PT_PHDR",
  0x6474e550: "PT_GNU_EH_FRAME",
  0x6474e551: "PT_GNU_STACK",
  0x6474e552: "PT_GNU_RELRO",
};

function inspectElf64(bytes, dv) {
  if (bytes.length < 64) return { format: "ELF64", error: "Truncated ELF64 header" };
  const le = bytes[5] === 1;
  const eType = dv.getUint16(16, le);
  const eMachine = dv.getUint16(18, le);
  const eEntry = dv.getBigUint64(24, le);
  const ePhoff = Number(dv.getBigUint64(32, le));
  const eShoff = Number(dv.getBigUint64(40, le));
  const ePhentsize = dv.getUint16(54, le);
  const ePhnum = dv.getUint16(56, le);
  const eShentsize = dv.getUint16(58, le);
  const eShnum = dv.getUint16(60, le);
  const eShstrndx = dv.getUint16(62, le);

  let interp = null;
  let nxStack = null;
  const programHeaders = [];
  const phLimit = ePhentsize >= 56 ? Math.min(ePhnum, 256) : 0;
  for (let i = 0; i < phLimit && ePhoff > 0; i++) {
    const o = ePhoff + i * ePhentsize;
    if (o + 56 > bytes.length) break;
    const pType = dv.getUint32(o, le);
    const pFlags = dv.getUint32(o + 4, le);
    const pOffset = Number(dv.getBigUint64(o + 8, le));
    const pVaddr = dv.getBigUint64(o + 16, le);
    const pFilesz = Number(dv.getBigUint64(o + 32, le));
    const pMemsz = Number(dv.getBigUint64(o + 40, le));
    const perms =
      (pFlags & 4 ? "R" : "-") + (pFlags & 2 ? "W" : "-") + (pFlags & 1 ? "X" : "-");
    if (pType === 3 && pOffset + pFilesz <= bytes.length) {
      interp = readAscii(bytes, pOffset, pFilesz);
    }
    if (pType === 0x6474e551) {
      nxStack = (pFlags & 1) === 0;
    }
    programHeaders.push({
      type: PT_TYPES[pType] || hex(pType),
      vaddr: hex(pVaddr),
      filesz: pFilesz,
      memsz: pMemsz,
      perms,
    });
  }

  const shLimit = eShentsize >= 64 ? Math.min(eShnum, 4096) : 0;
  let shstrOff = -1;
  if (eShoff > 0 && shLimit > 0 && eShstrndx < shLimit) {
    const so = eShoff + eShstrndx * eShentsize;
    if (so + 64 <= bytes.length) shstrOff = Number(dv.getBigUint64(so + 24, le));
  }

  const sections = [];
  let dynSec = null;
  let dynstrSec = null;
  for (let i = 0; i < shLimit && eShoff > 0; i++) {
    const o = eShoff + i * eShentsize;
    if (o + 64 > bytes.length) break;
    const shName = dv.getUint32(o, le);
    const shType = dv.getUint32(o + 4, le);
    const shFlags = Number(dv.getBigUint64(o + 8, le));
    const shAddr = dv.getBigUint64(o + 16, le);
    const shOffset = Number(dv.getBigUint64(o + 24, le));
    const shSize = Number(dv.getBigUint64(o + 32, le));
    const name = shstrOff >= 0 ? readAscii(bytes, shstrOff + shName, 64) : `#${i}`;
    if (shType === 6) dynSec = { offset: shOffset, size: shSize };
    if (name === ".dynstr") dynstrSec = { offset: shOffset, size: shSize };
    if (name || shSize > 0) {
      const perms =
        (shFlags & 2 ? "A" : "-") + (shFlags & 1 ? "W" : "-") + (shFlags & 4 ? "X" : "-");
      sections.push({ name: name || "(null)", addr: hex(shAddr), size: shSize, perms });
    }
  }

  const needed = [];
  let soname = null;
  if (dynSec && dynstrSec && dynSec.offset + dynSec.size <= bytes.length) {
    for (let p = dynSec.offset; p + 16 <= dynSec.offset + dynSec.size; p += 16) {
      const tag = dv.getBigInt64(p, le);
      const val = Number(dv.getBigUint64(p + 8, le));
      if (tag === 0n) break;
      if (tag === 1n) needed.push(readAscii(bytes, dynstrSec.offset + val, 128));
      if (tag === 14n) soname = readAscii(bytes, dynstrSec.offset + val, 128);
    }
  }

  return {
    format: "ELF64",
    size_bytes: bytes.length,
    type: ELF_TYPES[eType] || `TYPE_${eType}`,
    machine: ELF_MACHINES[eMachine] || `MACHINE_${eMachine}`,
    entry_vaddr: hex(eEntry),
    interpreter: interp,
    nx_stack: nxStack,
    needed_libs: needed,
    soname,
    program_headers: programHeaders,
    sections: sections.slice(0, 48),
  };
}

// ============================================================================
// Public entry point
// ============================================================================

export function inspectBinary(input) {
  const bytes = input instanceof Uint8Array ? input : new Uint8Array(input || []);
  if (bytes.length < 4) {
    return { ok: false, error: `Binary too small (${bytes.length} bytes)` };
  }
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);

  // ELF
  if (bytes[0] === 0x7f && bytes[1] === 0x45 && bytes[2] === 0x4c && bytes[3] === 0x46) {
    if (bytes[4] !== 2) return { ok: true, format: "ELF32", size_bytes: bytes.length };
    return { ok: true, ...inspectElf64(bytes, dv) };
  }

  // PE / MZ
  if (bytes[0] === 0x4d && bytes[1] === 0x5a) {
    return { ok: true, ...inspectPe(bytes, dv) };
  }

  // Mach-O 64-bit
  const magicLE = dv.getUint32(0, true);
  if (magicLE === 0xfeedfacf) {
    return { ok: true, ...inspectMachO64(bytes, dv, true) };
  }
  if (magicLE === 0xcffaedfe) {
    return { ok: true, ...inspectMachO64(bytes, dv, false) };
  }

  return {
    ok: false,
    error: `Unrecognized binary magic: ${hex(magicLE, 8)} (${bytes.length} bytes)`,
  };
}
