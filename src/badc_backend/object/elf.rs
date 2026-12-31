//! ELF64 image writer for Linux aarch64 and x86_64: a PIE (`ET_DYN`), a
//! shared object, or an executable placed at its link address (`ET_EXEC`,
//! `-no-pie` and `--freestanding`). The dynamic tables are present when the
//! loader has work in the image: a position-independent placement, or a
//! shared-library binding; an executable among them also names the loader
//! in `PT_INTERP`. An `ET_DYN` image is linked at 0.

use crate::badc_backend::object::elf_abi::{
    DT_BIND_NOW, DT_DEBUG, DT_FINI_ARRAY, DT_FINI_ARRAYSZ, DT_FLAGS, DT_FLAGS_1, DT_HASH,
    DT_INIT_ARRAY, DT_INIT_ARRAYSZ, DT_NEEDED, DT_NULL, DT_RELA, DT_RELAENT, DT_RELASZ, DT_RELR,
    DT_RELRENT, DT_RELRSZ, DT_RUNPATH, DT_STRSZ, DT_STRTAB, DT_SYMBOLIC, DT_SYMENT, DT_SYMTAB,
    DT_VERSYM, ELF64_DYN_SIZE, ELFOSABI_GNU, EM_AARCH64, EM_X86_64, ET_DYN, ET_EXEC, EV_CURRENT,
    PF_R, PF_W, PF_X, PT_DYNAMIC, PT_GNU_EH_FRAME, PT_GNU_RELRO, PT_GNU_STACK, PT_INTERP, PT_LOAD,
    PT_NOTE, PT_PHDR, PT_TLS, SHF_ALLOC, SHF_EXECINSTR, SHF_INFO_LINK, SHF_MERGE, SHF_STRINGS,
    SHF_TLS, SHF_WRITE, SHN_ABS, SHN_UNDEF, SHT_DYNAMIC, SHT_DYNSYM, SHT_GNU_VERNEED,
    SHT_GNU_VERSYM, SHT_HASH, SHT_NOBITS, SHT_NOTE, SHT_PROGBITS, SHT_RELA, SHT_RELR, SHT_STRTAB,
    SHT_SYMTAB, STB_GLOBAL, STB_GNU_UNIQUE, STB_LOCAL, STB_WEAK, STT_FUNC, STT_OBJECT, STT_SECTION,
    STT_TLS, STV_PROTECTED, VER_NDX_GLOBAL,
};

use crate::badc_codegen::diag::Code;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use super::elf_reloc_types::{
    R_AARCH64_ABS64, R_AARCH64_COPY, R_AARCH64_GLOB_DAT, R_AARCH64_JUMP_SLOT, R_AARCH64_RELATIVE,
    R_AARCH64_TLS_DTPMOD64, R_AARCH64_TLS_DTPREL64, R_AARCH64_TLS_TPREL64, R_AARCH64_TLSDESC,
    R_X86_64_64, R_X86_64_COPY, R_X86_64_DTPMOD64, R_X86_64_DTPOFF64, R_X86_64_GLOB_DAT,
    R_X86_64_JUMP_SLOT, R_X86_64_RELATIVE, R_X86_64_TLSDESC, R_X86_64_TPOFF64,
};
use super::{Abi, AddrPart, Build, DataRegion, ExecForm, Machine, data_region_addr};
use super::{aarch64, dwarf, eh_frame, image, x86_64};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::layout::{round_up, write_struct};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::{BuildId, ImportKind};

mod dynamic;
mod emit;
mod fixups;
mod layout;
#[cfg(test)]
use fixups::{patch_adrp_add, patch_adrp_ldr, patch_got_data_load, patch_rip_disp32};

const EI_NIDENT: usize = 16;

const ELFMAG: [u8; 4] = [0x7F, b'E', b'L', b'F'];
const ELFCLASS64: u8 = 2;
const ELFDATA2LSB: u8 = 1;
const ELFOSABI_SYSV: u8 = 0;

const DT_VERNEED: u64 = 0x6fff_fffe;
const DT_VERNEEDNUM: u64 = 0x6fff_ffff;

const DF_SYMBOLIC: u64 = 0x2;
const DF_BIND_NOW: u64 = 0x8;
const DF_STATIC_TLS: u64 = 0x10;
const DF_1_PIE: u64 = 0x0800_0000;

const VER_NDX_FIRST: u16 = 2;

/// `PT_LOAD` segment alignment.
fn seg_align(machine: Machine) -> u64 {
    match machine {
        Machine::Aarch64 => 0x1_0000,
        Machine::X86_64 => 0x1000,
    }
}

const FILE_TAIL_ALIGN: u64 = 0x1000;

const TEXT_VMADDR_BASE: u64 = 0x40_0000;

const ELF_HEADER_SIZE: u64 = 64;
const PROGRAM_HEADER_SIZE: u64 = 56;
/// The r-x and rw loads and `PT_GNU_STACK`.
const N_BASE_PROGRAM_HEADERS: u64 = 3;
/// `PT_DYNAMIC` and `PT_GNU_RELRO`, in an image that carries the loader
/// tables.
const N_LOADER_PROGRAM_HEADERS: u64 = 2;
/// `PT_PHDR` and `PT_INTERP`, in an executable that carries them.
const N_INTERP_PROGRAM_HEADERS: u64 = 2;

const RELRO_EMPTY_END_ALIGN: u64 = 0x1000;

const ELF64_SYM_SIZE: u64 = 24;
const ELF64_RELA_SIZE: u64 = 24;
const ELF64_SHDR_SIZE: u64 = 64;

const SHT_NULL: u32 = 0;
/// The glibc version whose requirement keeps a loader that cannot apply
/// `DT_RELR` from starting the image.
const GLIBC_ABI_DT_RELR: &str = "GLIBC_ABI_DT_RELR";

// On-disk shapes. ELF is little-endian on all our targets, so a bare memcpy
// of the in-memory struct gives the right wire format.

/// Elf64_Ehdr -- the file header at offset 0.
#[repr(C)]
#[derive(Copy, Clone)]
struct Elf64Ehdr {
    e_ident: [u8; EI_NIDENT],
    e_type: u16,
    e_machine: u16,
    e_version: u32,
    e_entry: u64,
    e_phoff: u64,
    e_shoff: u64,
    e_flags: u32,
    e_ehsize: u16,
    e_phentsize: u16,
    e_phnum: u16,
    e_shentsize: u16,
    e_shnum: u16,
    e_shstrndx: u16,
}

const _: () = assert!(core::mem::size_of::<Elf64Ehdr>() == ELF_HEADER_SIZE as usize);

/// Elf64_Phdr -- one program-header table entry.
#[repr(C)]
#[derive(Copy, Clone)]
struct Elf64Phdr {
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_paddr: u64,
    p_filesz: u64,
    p_memsz: u64,
    p_align: u64,
}

const _: () = assert!(core::mem::size_of::<Elf64Phdr>() == PROGRAM_HEADER_SIZE as usize);

/// Elf64_Sym -- one entry in `.dynsym`.
#[repr(C)]
#[derive(Copy, Clone)]
struct Elf64Sym {
    st_name: u32,
    st_info: u8,
    st_other: u8,
    st_shndx: u16,
    st_value: u64,
    st_size: u64,
}

const _: () = assert!(core::mem::size_of::<Elf64Sym>() == ELF64_SYM_SIZE as usize);

/// Elf64_Rela -- one entry in `.rela.dyn`.
#[repr(C)]
#[derive(Copy, Clone)]
struct Elf64Rela {
    r_offset: u64,
    r_info: u64,
    r_addend: i64,
}

const _: () = assert!(core::mem::size_of::<Elf64Rela>() == ELF64_RELA_SIZE as usize);

/// Elf64_Dyn -- one entry in the `.dynamic` table.
#[repr(C)]
#[derive(Copy, Clone)]
struct Elf64Dyn {
    d_tag: u64,
    d_val: u64,
}

const _: () = assert!(core::mem::size_of::<Elf64Dyn>() == ELF64_DYN_SIZE as usize);

/// Elf64_Shdr -- one entry in the section header table.
#[repr(C)]
#[derive(Copy, Clone, Default)]
struct Elf64Shdr {
    sh_name: u32,
    sh_type: u32,
    sh_flags: u64,
    sh_addr: u64,
    sh_offset: u64,
    sh_size: u64,
    sh_link: u32,
    sh_info: u32,
    sh_addralign: u64,
    sh_entsize: u64,
}

const _: () = assert!(core::mem::size_of::<Elf64Shdr>() == ELF64_SHDR_SIZE as usize);

/// Section-header table layout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sec {
    Null,
    BuildId,
    Interp,
    Dynsym,
    Dynstr,
    Hash,
    GnuVersion,
    GnuVersionR,
    RelaDyn,
    RelrDyn,
    Text,
    RoData,
    EhFrameHdr,
    Tdata,
    Dynamic,
    Got,
    RelRo,
    Data,
    Tbss,
    Bss,
    Debug,
    RelaText,
    RelaData,
    Comment,
    Symtab,
    Strtab,
    Shstrtab,
}

const SECTION_ORDER: [Sec; 27] = [
    Sec::Null,
    Sec::BuildId,
    Sec::Interp,
    Sec::Dynsym,
    Sec::Dynstr,
    Sec::Hash,
    Sec::GnuVersion,
    Sec::GnuVersionR,
    Sec::RelaDyn,
    Sec::RelrDyn,
    Sec::Text,
    Sec::RoData,
    Sec::EhFrameHdr,
    Sec::Tdata,
    Sec::Dynamic,
    Sec::Got,
    Sec::RelRo,
    Sec::Data,
    Sec::Tbss,
    Sec::Bss,
    Sec::Debug,
    Sec::RelaText,
    Sec::RelaData,
    Sec::Comment,
    Sec::Symtab,
    Sec::Strtab,
    Sec::Shstrtab,
];

#[derive(Default)]
struct SectionPlan {
    counts: [usize; 27],
    /// The named code sections' headers, which precede `.text`'s.
    text_lead: usize,
}

/// A named section placed in the image: the merge grouped its bytes
/// contiguously, at the end of a data family's region or ahead of the
/// code, so it takes a header of its own that the family header leaves out.
struct NamedOut<'a> {
    name: &'a str,
    slot: Sec,
    addr: u64,
    off: u64,
    size: u64,
    align: u64,
    bss: bool,
    write: bool,
}

/// Which optional sections an image carries.
#[derive(Clone, Copy, Default)]
struct SectionsPresent {
    /// The dynamic tables, `.dynamic` and `.got`.
    dynamic: bool,
    interp: bool,
    versions: bool,
    build_id: bool,
    relr: bool,
    /// The family's own header, which a region its named sections fill
    /// omits; likewise `relro`, `data` and `bss`.
    rodata: bool,
    eh_frame_hdr: bool,
    tdata: bool,
    relro: bool,
    data: bool,
    tbss: bool,
    bss: bool,
    dwarf: usize,
    rela_text: bool,
    rela_data: bool,
    plt_symtab: bool,
    named_text: usize,
    named_rodata: usize,
    named_relro: usize,
    named_data: usize,
    named_bss: usize,
}

impl SectionPlan {
    fn new(p: SectionsPresent) -> Self {
        let mut counts = [1usize; 27];
        let mut set =
            |s: Sec, n: usize| counts[SECTION_ORDER.iter().position(|&x| x == s).unwrap()] = n;
        for s in [
            Sec::Dynsym,
            Sec::Dynstr,
            Sec::Hash,
            Sec::RelaDyn,
            Sec::Dynamic,
            Sec::Got,
        ] {
            set(s, p.dynamic as usize);
        }
        set(Sec::Interp, p.interp as usize);
        set(Sec::GnuVersion, (p.dynamic && p.versions) as usize);
        set(Sec::GnuVersionR, (p.dynamic && p.versions) as usize);
        set(Sec::BuildId, p.build_id as usize);
        set(Sec::RelrDyn, (p.dynamic && p.relr) as usize);
        set(Sec::Text, 1 + p.named_text);
        set(Sec::RoData, p.rodata as usize + p.named_rodata);
        set(Sec::EhFrameHdr, p.eh_frame_hdr as usize);
        set(Sec::Tdata, p.tdata as usize);
        set(Sec::RelRo, p.relro as usize + p.named_relro);
        set(Sec::Data, p.data as usize + p.named_data);
        set(Sec::Tbss, p.tbss as usize);
        set(Sec::Bss, p.bss as usize + p.named_bss);
        set(Sec::Debug, p.dwarf);
        set(Sec::RelaText, p.rela_text as usize);
        set(Sec::RelaData, p.rela_data as usize);
        set(Sec::Symtab, p.plt_symtab as usize);
        set(Sec::Strtab, p.plt_symtab as usize);
        Self {
            counts,
            text_lead: p.named_text,
        }
    }

    /// Plan carrying only the sections that precede `.text`, for the early
    /// `text_shndx` the symbol tables need.
    fn prefix(dynamic: bool, interp: bool, has_versions: bool, build_id: bool, relr: bool) -> Self {
        Self::new(SectionsPresent {
            dynamic,
            interp,
            versions: has_versions,
            build_id,
            relr,
            ..Default::default()
        })
    }

    fn len(&self) -> usize {
        self.counts.iter().sum()
    }

    /// The header an address in `s` is placed against when `s` has none:
    /// the nearest one before it outside the TLS template.
    fn holder_of(&self, s: Sec) -> u16 {
        let at = SECTION_ORDER.iter().position(|&x| x == s).unwrap();
        let mut end = self.index_of(s);
        for &slot in SECTION_ORDER[..at].iter().rev() {
            if self.count(slot) > 0 && !matches!(slot, Sec::Tdata | Sec::Tbss) {
                return end - 1;
            }
            end -= self.count(slot) as u16;
        }
        unreachable!("the null header precedes every slot")
    }

    fn count(&self, s: Sec) -> usize {
        self.counts[SECTION_ORDER.iter().position(|&x| x == s).unwrap()]
    }

    /// Section-header index of `s`, or of the slot it would occupy.
    fn index_of(&self, s: Sec) -> u16 {
        let at = SECTION_ORDER.iter().position(|&x| x == s).unwrap();
        self.counts[..at].iter().sum::<usize>() as u16
    }

    /// Section-header index of the family header of `s`.
    fn family_index(&self, s: Sec) -> u16 {
        let lead = if s == Sec::Text { self.text_lead } else { 0 };
        self.index_of(s) + lead as u16
    }

    /// Which slot the header at index `i` belongs to.
    fn at(&self, i: usize) -> Sec {
        let mut seen = 0;
        for (slot, &n) in self.counts.iter().enumerate() {
            seen += n;
            if i < seen {
                return SECTION_ORDER[slot];
            }
        }
        panic!("section index {i} past the plan");
    }
}

/// Dynamic linker path.
fn interp_path(machine: Machine) -> &'static str {
    match machine {
        Machine::Aarch64 => "/lib/ld-linux-aarch64.so.1",
        Machine::X86_64 => "/lib64/ld-linux-x86-64.so.2",
    }
}

/// `e_machine` field in the ELF header.
fn e_machine(machine: Machine) -> u16 {
    match machine {
        Machine::Aarch64 => EM_AARCH64,
        Machine::X86_64 => EM_X86_64,
    }
}

/// The relocation type filling an import's GOT slot: the symbol's
/// address (`R_*_GLOB_DAT`), or a thread-local's offset from the thread
/// pointer (`R_X86_64_TPOFF64`, `R_AARCH64_TLS_TPREL64`).
fn r_got_slot(machine: Machine, kind: ImportKind) -> u64 {
    match (machine, kind) {
        (Machine::Aarch64, ImportKind::ThreadLocal) => R_AARCH64_TLS_TPREL64.into(),
        (Machine::Aarch64, _) => R_AARCH64_GLOB_DAT.into(),
        (Machine::X86_64, ImportKind::ThreadLocal) => R_X86_64_TPOFF64.into(),
        (Machine::X86_64, _) => R_X86_64_GLOB_DAT.into(),
    }
}

/// The `R_*_64` / `R_*_ABS64` and `R_*_JUMP_SLOT` relocation types.
fn r_symbolic(machine: Machine) -> (u64, u64) {
    match machine {
        Machine::Aarch64 => (R_AARCH64_ABS64.into(), R_AARCH64_JUMP_SLOT.into()),
        Machine::X86_64 => (R_X86_64_64.into(), R_X86_64_JUMP_SLOT.into()),
    }
}

/// `R_*_RELATIVE` relocation type: the loader writes `load_bias + r_addend`
/// into the slot.
fn r_relative(machine: Machine) -> u64 {
    match machine {
        Machine::Aarch64 => R_AARCH64_RELATIVE.into(),
        Machine::X86_64 => R_X86_64_RELATIVE.into(),
    }
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Native offset within `build.text` of a function the entry adapter
/// targets, resolved through the merged symbol tables (`func_names` ->
/// `func_ent_pcs` -> `pc_to_native`).
fn symbol_text_offset(build: &Build, name: &str) -> Option<u64> {
    let idx = build.func_names.iter().position(|n| n == name)?;
    let ent_pc = build.func_ent_pcs[idx];
    Some(build.pc_to_native[ent_pc] as u64)
}

/// Extend `code` to `len` with `int3` / `brk #1`.
fn pad_with_traps(machine: Machine, code: &mut Vec<u8>, len: usize) {
    if code.len() >= len {
        return;
    }
    match machine {
        Machine::X86_64 => code.resize(len, 0xCC),
        Machine::Aarch64 => {
            while code.len() + 4 <= len {
                aarch64::put(code, aarch64::enc_brk(1));
            }
            code.resize(len, 0);
        }
    }
}

/// Byte length of the entry adapter -- the minimal shim that loads the
/// initial stack pointer, the image-base offset, and the function that the
/// loader asks the program to run at exit into the first three argument
/// registers and calls `__c5_entry`. x86-64 enters with the last one in
/// `%rdx`, the third argument register (System V AMD64 3.4.1).
fn entry_adapter_len(machine: Machine) -> u64 {
    match machine {
        Machine::X86_64 => 17,
        Machine::Aarch64 => 28,
    }
}

/// Emit the entry adapter at the end of `code`, the code blob so far;
/// `entry_at` is the entry function's offset in the blob.
fn emit_entry_adapter(
    machine: Machine,
    abi: Abi,
    code: &mut Vec<u8>,
    entry_at: u64,
    image_off: u64,
) {
    let start = code.len() as u64;
    match machine {
        Machine::X86_64 => {
            code.extend_from_slice(&[0x31, 0xed]);
            code.extend_from_slice(&[0x48, 0x89, 0xe7]);
            code.push(0xbe);
            code.extend_from_slice(&(image_off as u32).to_le_bytes());
            let call_end = code.len() as u64 + 5;
            let rel = entry_at as i64 - call_end as i64;
            code.push(0xe8);
            code.extend_from_slice(&(rel as i32).to_le_bytes());
            code.extend_from_slice(&[0x0f, 0x0b]);
        }
        Machine::Aarch64 => {
            use aarch64::Reg;
            let arg0 = Reg(abi.int_arg_regs[0]);
            let arg1 = Reg(abi.int_arg_regs[1]);
            let arg2 = Reg(abi.int_arg_regs[2]);
            aarch64::put(code, aarch64::enc_movz(Reg(29), 0, 0));
            aarch64::put(code, aarch64::enc_add_imm(arg2, arg0, 0));
            aarch64::put(code, aarch64::enc_add_imm(arg0, Reg::SP, 0));
            aarch64::put(
                code,
                aarch64::enc_movz(arg1, (image_off & 0xffff) as u16, 0),
            );
            aarch64::put(
                code,
                aarch64::enc_movk(arg1, ((image_off >> 16) & 0xffff) as u16, 1),
            );
            // b __c5_entry -- tail call. AAPCS64 keeps sp 16-aligned and
            // `b` doesn't disturb it; `__c5_entry` ends in `exit`, so no
            // return address is needed.
            let b_pc = code.len() as u64;
            let rel_insns = ((entry_at as i64 - b_pc as i64) / 4) as i32;
            aarch64::put(code, aarch64::enc_b(rel_insns));
            aarch64::put(code, aarch64::enc_brk(1));
        }
    }
    debug_assert_eq!(code.len() as u64 - start, entry_adapter_len(machine));
}

/// Byte length of the `_start` stub. The libc tail is one byte shorter
/// than the syscall tail on x86_64 and one instruction longer on
/// aarch64, so the call displacement the stub computes depends on which
/// tail it takes.
fn start_stub_len(machine: Machine, libc_exit: bool) -> u64 {
    match (machine, libc_exit) {
        (Machine::Aarch64, true) => 8 * 4,
        (Machine::Aarch64, false) => 7 * 4,
        (Machine::X86_64, true) => 28,
        (Machine::X86_64, false) => 29,
    }
}

/// Emit the `_start` stub at the end of `out`, the code blob so far, which
/// holds the entry function at `entry_at`: the kernel's
/// process-entry state puts argc at the stack top, argv one slot above
/// it and the environment vector past argv's null (System V AMD64 3.4.1,
/// AAPCS64), so the stub loads the three into the first three argument
/// registers, calls the entry function and exits with its return value. Returns the offset of the call site
/// through the libc `exit` GOT slot, for the writer to patch once the
/// GOT address is known.
fn emit_start_stub(
    machine: Machine,
    abi: Abi,
    out: &mut Vec<u8>,
    entry_at: u64,
    libc_exit: bool,
) -> Option<usize> {
    let start = out.len() as u64;
    let fixup = match machine {
        Machine::X86_64 => {
            let mut buf = crate::badc_codegen::ssa::code_buf::CodeBuf::from(core::mem::take(out));
            let code = &mut buf;
            let [argc, argv, envp] = [0, 1, 2].map(|k| x86_64::Reg(abi.int_arg_regs[k]));
            // Read argc through memory rather than popping it: the
            // kernel hands `_start` a 16-byte-aligned rsp, and the call
            // below then lands the entry at the `(%rsp + 8) % 16 == 0`
            // state the ABI requires of a callee.
            x86_64::emit_mov_r_mem(code, argc, x86_64::Reg::RSP, 0);
            x86_64::emit_lea_r_mem(code, argv, x86_64::Reg::RSP, 8);
            x86_64::emit_lea_sib_disp(code, envp, (argv, argc, 8, 8));
            let after_call = code.len() as i64 + 5;
            x86_64::emit_call_rel32(code, (entry_at as i64 - after_call) as i32);
            x86_64::emit_mov_rr(code, argc, x86_64::Reg::RAX);
            let exit = if libc_exit {
                let at = code.len();
                x86_64::emit_call_qword_rip32(code, 0);
                Some(at)
            } else {
                // mov eax, 231 (sys_exit_group); syscall.
                code.extend_from_slice(&[0xb8, 0xe7, 0x00, 0x00, 0x00, 0x0f, 0x05]);
                None
            };
            *out = buf.into_bytes();
            exit
        }
        Machine::Aarch64 => {
            use aarch64::Reg;
            let code = &mut *out;
            let [argc, argv, envp] = [0, 1, 2].map(|k| Reg(abi.int_arg_regs[k]));
            aarch64::put(code, aarch64::enc_ldr_imm(argc, Reg::SP, 0));
            aarch64::put(code, aarch64::enc_add_imm(argv, Reg::SP, 8));
            aarch64::put(code, aarch64::enc_add_reg_lsl(envp, argv, argc, 3));
            aarch64::put(code, aarch64::enc_add_imm(envp, envp, 8));
            let bl_pc = code.len() as i64;
            aarch64::put(
                code,
                aarch64::enc_bl(((entry_at as i64 - bl_pc) / 4) as i32),
            );
            if libc_exit {
                let at = code.len();
                aarch64::put(code, aarch64::enc_adrp(Reg::X16, 0));
                aarch64::put(code, aarch64::enc_ldr_imm(Reg::X16, Reg::X16, 0));
                aarch64::put(code, aarch64::enc_blr(Reg::X16));
                Some(at)
            } else {
                // sys_exit_group, with the status already in x0.
                aarch64::put(code, aarch64::enc_movz(Reg::X8, 94, 0));
                aarch64::put(code, aarch64::enc_svc(0));
                None
            }
        }
    };
    debug_assert_eq!(out.len() as u64 - start, start_stub_len(machine, libc_exit));
    fixup
}

/// Build .dynstr -- the dynamic string table.
type DynstrTables = (Vec<u8>, Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>, Option<u32>);

fn build_dynstr(
    imports: &super::ResolvedImports,
    export_names: &[&str],
    copy_relocs: &[super::CopyRelocReq],
    rpath: &str,
) -> DynstrTables {
    let mut bytes = Vec::new();
    bytes.push(0); // index 0 is conventionally the empty string

    let mut name_offsets = Vec::with_capacity(imports.imports.len());
    for imp in &imports.imports {
        name_offsets.push(bytes.len() as u32);
        bytes.extend_from_slice(imp.real_symbol.as_bytes());
        bytes.push(0);
    }

    let mut lib_offsets = Vec::with_capacity(imports.dylibs.len());
    for d in &imports.dylibs {
        lib_offsets.push(bytes.len() as u32);
        bytes.extend_from_slice(d.path.as_bytes());
        bytes.push(0);
    }

    let mut export_offsets = Vec::with_capacity(export_names.len());
    for name in export_names {
        export_offsets.push(bytes.len() as u32);
        bytes.extend_from_slice(name.as_bytes());
        bytes.push(0);
    }

    let mut copy_offsets = Vec::with_capacity(copy_relocs.len());
    for cr in copy_relocs {
        copy_offsets.push(bytes.len() as u32);
        bytes.extend_from_slice(cr.host_symbol.as_bytes());
        bytes.push(0);
    }

    let rpath_offset = (!rpath.is_empty()).then_some(bytes.len() as u32);
    if rpath_offset.is_some() {
        bytes.extend_from_slice(rpath.as_bytes());
        bytes.push(0);
    }

    // Pad to 8 so the next section starts aligned.
    while !bytes.len().is_multiple_of(8) {
        bytes.push(0);
    }

    (
        bytes,
        name_offsets,
        lib_offsets,
        export_offsets,
        copy_offsets,
        rpath_offset,
    )
}

/// Build the static `.symtab` + `.strtab`: the SHT_SYMTAB sentinel at index
/// 0, one local `STT_FUNC` per import trampoline, then, where no link lists
/// the image's symbols, one local `STT_FUNC` per defined function (named,
/// with its address and length) so the output is profilable without DWARF.
fn build_plt_symtab(
    build: &super::Build,
    text_vmaddr: u64,
    trampoline_size: u64,
    text_shndx: u16,
) -> (Vec<u8>, Vec<u8>) {
    let imports = &build.imports.imports;
    debug_assert_eq!(
        imports.len(),
        build.plt_trampoline_offsets.len(),
        "trampoline-offset count must match import count"
    );
    // A data import (bound through the GOT) has no trampoline (`None`
    // slot); a text symbol for it would mislabel whatever code sits at the
    // fabricated address.
    let plt_locals: Vec<(&str, usize)> = imports
        .iter()
        .zip(build.plt_trampoline_offsets.iter())
        .filter_map(|(imp, off)| off.map(|o| (imp.local_name.as_str(), o)))
        .collect();

    let mut strtab = alloc::vec![0u8];
    let mut name_offsets: Vec<u32> = Vec::with_capacity(plt_locals.len());
    for &(name, _) in &plt_locals {
        name_offsets.push(strtab.len() as u32);
        strtab.extend_from_slice(name.as_bytes());
        strtab.push(0);
    }

    let mut symtab: Vec<u8> = Vec::with_capacity((1 + plt_locals.len()) * ELF64_SYM_SIZE as usize);
    write_struct(
        &mut symtab,
        &Elf64Sym {
            st_name: 0,
            st_info: 0,
            st_other: 0,
            st_shndx: 0,
            st_value: 0,
            st_size: 0,
        },
    );
    for (i, &(_, tramp_offset)) in plt_locals.iter().enumerate() {
        let st_value = text_vmaddr + tramp_offset as u64;
        write_struct(
            &mut symtab,
            &Elf64Sym {
                st_name: name_offsets[i],
                st_info: (STB_LOCAL << 4) | STT_FUNC,
                st_other: 0,
                // .text section index. Shifts by two when the version
                // sections precede .rela.dyn (has_versions), so it is
                // passed in rather than hard-coded.
                st_shndx: text_shndx,
                st_value,
                st_size: trampoline_size,
            },
        );
    }
    // One local STT_FUNC per defined function so a profiler / `nm` / `gdb`
    // can attribute an address to a function and its length without DWARF
    // (perf maps a sample by `[st_value, st_value + st_size)`, so a zero
    // size leaves the function unattributable).
    let boundaries = text_boundaries(build);
    let unlinked = build.image_symbols.is_empty();
    for (i, name) in build.func_names.iter().enumerate().filter(|_| unlinked) {
        let start = build.pc_to_native[build.func_ent_pcs[i]] as u64;
        let st_name = strtab.len() as u32;
        strtab.extend_from_slice(name.as_bytes());
        strtab.push(0);
        write_struct(
            &mut symtab,
            &Elf64Sym {
                st_name,
                st_info: (STB_LOCAL << 4) | STT_FUNC,
                st_other: 0,
                st_shndx: text_shndx,
                st_value: text_vmaddr + start,
                st_size: text_body_len(&boundaries, start),
            },
        );
    }
    (symtab, strtab)
}

/// Sorted native `.text` offsets that end a function body: every defined
/// function entry, every import trampoline, and the end of `.text`.
fn text_boundaries(build: &super::Build) -> Vec<u64> {
    let mut boundaries: Vec<u64> = build
        .func_ent_pcs
        .iter()
        .filter_map(|&pc| build.pc_to_native.get(pc).map(|&o| o as u64))
        .collect();
    boundaries.extend(
        build
            .plt_trampoline_offsets
            .iter()
            .flatten()
            .map(|&o| o as u64),
    );
    boundaries.extend((build.named_code_sections.iter()).map(|n| n.offset + n.size));
    boundaries.push(build.text.len() as u64);
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries
}

/// Byte length of the body starting at `start`: the span to the next
/// boundary past it.
fn text_body_len(boundaries: &[u64], start: u64) -> u64 {
    boundaries
        .get(boundaries.partition_point(|&b| b <= start))
        .copied()
        .unwrap_or_else(|| boundaries.last().copied().unwrap_or(start))
        .saturating_sub(start)
}

/// The inputs' unwind tables, which the link grouped into one section.
fn eh_frame_section(build: &Build) -> Option<&crate::badc_codegen::NamedSection> {
    (build.named_sections.iter()).find(|n| n.name == eh_frame::EH_FRAME && !n.bss)
}

/// What `.eh_frame_hdr` takes: the header and an entry per FDE, nothing
/// when there is no FDE to find.
fn eh_frame_hdr_len(build: &Build) -> u64 {
    let Some(eh) = eh_frame_section(build) else {
        return 0;
    };
    let bytes = (build
        .data
        .get(eh.offset as usize..(eh.offset + eh.size) as usize))
    .unwrap_or(&[]);
    match eh_frame::count_fdes(bytes) {
        0 => 0,
        n => eh_frame::HEADER_SIZE + n as u64 * eh_frame::ENTRY_SIZE,
    }
}

/// Build .dynsym; an import's `st_value` is its canonical PLT entry's address, or 0.
fn build_dynsym(
    import_name_offsets: &[u32],
    import_kinds: &[ImportKind],
    import_values: &[u64],
    import_defs: &[(usize, DynsymExport)],
    exports: &[DynsymExport],
    copies: &DynsymCopyTargets<'_>,
) -> Vec<u8> {
    let DynsymCopyTargets {
        name_offsets: copy_name_offsets,
        addrs: copy_addrs,
        sizes: copy_sizes,
        is_bss: copy_is_bss,
        data_shndx,
        bss_shndx,
    } = *copies;
    debug_assert_eq!(copy_name_offsets.len(), copy_addrs.len());
    debug_assert_eq!(copy_name_offsets.len(), copy_sizes.len());
    let n_total = 1 + import_name_offsets.len() + exports.len() + copy_name_offsets.len();
    let mut out = Vec::with_capacity(n_total * ELF64_SYM_SIZE as usize);

    write_struct(
        &mut out,
        &Elf64Sym {
            st_name: 0,
            st_info: 0,
            st_other: 0,
            st_shndx: 0,
            st_value: 0,
            st_size: 0,
        },
    );

    debug_assert_eq!(import_name_offsets.len(), import_kinds.len());
    for (i, (&name_off, kind)) in import_name_offsets.iter().zip(import_kinds).enumerate() {
        if let Ok(k) = import_defs.binary_search_by_key(&i, |d| d.0) {
            let def = &import_defs[k].1;
            write_struct(
                &mut out,
                &Elf64Sym {
                    st_name: name_off,
                    st_info: def.st_info,
                    st_other: 0,
                    st_shndx: def.shndx,
                    st_value: def.addr,
                    st_size: def.size,
                },
            );
            continue;
        }
        write_struct(
            &mut out,
            &Elf64Sym {
                st_name: name_off,
                st_info: (STB_GLOBAL << 4)
                    | match kind {
                        ImportKind::Function => STT_FUNC,
                        ImportKind::Object => STT_OBJECT,
                        ImportKind::ThreadLocal => STT_TLS,
                    },
                st_other: 0, // STV_DEFAULT
                st_shndx: SHN_UNDEF,
                st_value: import_values.get(i).copied().unwrap_or(0),
                st_size: 0,
            },
        );
    }

    for e in exports {
        write_struct(
            &mut out,
            &Elf64Sym {
                st_name: e.name_off,
                st_info: e.st_info,
                st_other: e.st_other,
                st_shndx: e.shndx,
                st_value: e.addr,
                st_size: e.size,
            },
        );
    }
    // Copy-relocation targets: a defined `STT_OBJECT` per data import. The
    // loader resolves the matching `R_*_COPY` by copying the host object's
    // initial value here and binding the host symbol to this address, so
    // every other module's reference reaches this slot.
    for (((&name_off, &addr), &size), &is_bss) in copy_name_offsets
        .iter()
        .zip(copy_addrs.iter())
        .zip(copy_sizes.iter())
        .zip(copy_is_bss.iter())
    {
        write_struct(
            &mut out,
            &Elf64Sym {
                st_name: name_off,
                st_info: (STB_GLOBAL << 4) | STT_OBJECT,
                st_other: 0,
                st_shndx: if is_bss { bss_shndx } else { data_shndx },
                st_value: addr,
                st_size: size,
            },
        );
    }
    debug_assert_eq!(out.len() as u64, n_total as u64 * ELF64_SYM_SIZE);
    out
}

/// SysV ELF hash function -- the one DT_HASH wants.
fn elf_hash(name: &[u8]) -> u32 {
    let mut h: u32 = 0;
    for &b in name {
        h = (h << 4).wrapping_add(b as u32);
        let g = h & 0xF000_0000;
        if g != 0 {
            h ^= g >> 24;
        }
        h &= !g;
    }
    h
}

/// Build the DT_HASH table over `.dynsym`.
fn build_hash(name_offsets: &[u32], dynstr: &[u8]) -> Vec<u8> {
    let nsyms = (1 + name_offsets.len()) as u32;
    let nbucket = 7u32.min(nsyms.max(1));
    let mut buckets = vec![0u32; nbucket as usize];
    let mut chain = vec![0u32; nsyms as usize];

    for (i, &name_off) in name_offsets.iter().enumerate() {
        let sym_idx = (i + 1) as u32; // sentinel is index 0
        let name = name_bytes(dynstr, name_off as usize);
        let bkt = (elf_hash(name) % nbucket) as usize;
        chain[sym_idx as usize] = buckets[bkt];
        buckets[bkt] = sym_idx;
    }

    let mut out = Vec::with_capacity((2 + nbucket as usize + nsyms as usize) * 4);
    put_u32(&mut out, nbucket);
    put_u32(&mut out, nsyms);
    for b in &buckets {
        put_u32(&mut out, *b);
    }
    for c in &chain {
        put_u32(&mut out, *c);
    }
    while !out.len().is_multiple_of(8) {
        out.push(0);
    }
    out
}

/// Slice a NUL-terminated name out of a string table at `offset`.
fn name_bytes(strtab: &[u8], offset: usize) -> &[u8] {
    let end = strtab[offset..]
        .iter()
        .position(|&b| b == 0)
        .map(|p| offset + p)
        .unwrap_or(strtab.len());
    &strtab[offset..end]
}

/// Build .rela.dyn -- one relocation per import filling its GOT slot.
fn build_rela_dyn(
    got_vmaddr: u64,
    import_kinds: &[ImportKind],
    machine: Machine,
    shared: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(import_kinds.len() * ELF64_RELA_SIZE as usize);
    for (i, &kind) in import_kinds.iter().enumerate() {
        if !import_slot_relocated(kind, shared) {
            continue;
        }
        let sym_idx = (i as u64) + 1;
        write_struct(
            &mut out,
            &Elf64Rela {
                r_offset: got_vmaddr + (i as u64) * 8,
                r_info: (sym_idx << 32) | r_got_slot(machine, kind),
                r_addend: 0,
            },
        );
    }
    out
}

/// The thread-local `.got` entries' `(word, r_info, r_addend)` relocations
/// and `(word, value)` words the link writes.
type TlsGotFill = (Vec<(usize, u64, i64)>, Vec<(usize, u64)>);

/// Whether an import's own `.got` slot takes a relocation: a shared
/// object reaches a thread-local import only through its TLS entries.
fn import_slot_relocated(kind: ImportKind, shared: bool) -> bool {
    !(shared && kind == ImportKind::ThreadLocal)
}

/// Build .dynamic -- the table the loader walks to find every other
/// section.
fn build_dynamic(lib_strtab_offsets: &[u32], info: DynamicInfo) -> Vec<u8> {
    let mut out = Vec::with_capacity((lib_strtab_offsets.len() + 11) * ELF64_DYN_SIZE as usize);
    for &off in lib_strtab_offsets {
        write_struct(
            &mut out,
            &Elf64Dyn {
                d_tag: DT_NEEDED,
                d_val: off as u64,
            },
        );
    }
    let mut entries: Vec<(u64, u64)> = Vec::new();
    entries.extend(info.runpath.map(|at| (DT_RUNPATH, at)));
    entries.extend([
        (DT_HASH, info.hash_vmaddr),
        (DT_STRTAB, info.strtab_vmaddr),
        (DT_SYMTAB, info.symtab_vmaddr),
        (DT_STRSZ, info.strtab_size),
        (DT_SYMENT, ELF64_SYM_SIZE),
    ]);
    if info.executable {
        entries.push((DT_DEBUG, 0));
    }
    if info.symbolic {
        entries.push((DT_SYMBOLIC, 0));
    }
    let symbolic = if info.symbolic { DF_SYMBOLIC } else { 0 };
    let static_tls = if info.static_tls { DF_STATIC_TLS } else { 0 };
    if info.rela_size > 0 {
        entries.extend([
            (DT_RELA, info.rela_vmaddr),
            (DT_RELASZ, info.rela_size),
            (DT_RELAENT, ELF64_RELA_SIZE),
        ]);
    }
    entries.extend([
        (DT_BIND_NOW, 0),
        (DT_FLAGS, DF_BIND_NOW | symbolic | static_tls),
    ]);
    if info.pie {
        entries.push((DT_FLAGS_1, DF_1_PIE));
    }
    // Constructor / destructor arrays the loader runs around the program.
    // Emitted only when present so a program with no constructors keeps the
    // same dynamic section it had before.
    if let Some((vmaddr, size)) = info.init_array {
        entries.push((DT_INIT_ARRAY, vmaddr));
        entries.push((DT_INIT_ARRAYSZ, size));
    }
    if let Some((vmaddr, size)) = info.fini_array {
        entries.push((DT_FINI_ARRAY, vmaddr));
        entries.push((DT_FINI_ARRAYSZ, size));
    }
    if let Some(v) = info.versions {
        entries.push((DT_VERSYM, v.versym_vmaddr));
        entries.push((DT_VERNEED, v.verneed_vmaddr));
        entries.push((DT_VERNEEDNUM, v.verneed_num));
    }
    if let Some((vmaddr, size)) = info.relr {
        entries.push((DT_RELR, vmaddr));
        entries.push((DT_RELRSZ, size));
        entries.push((DT_RELRENT, 8));
    }
    entries.push((DT_NULL, 0));
    for (d_tag, d_val) in entries {
        write_struct(&mut out, &Elf64Dyn { d_tag, d_val });
    }
    out
}

/// Group of vmaddr/size values [`build_dynamic`] consumes.
#[derive(Debug, Clone, Copy)]
struct DynamicInfo {
    hash_vmaddr: u64,
    strtab_vmaddr: u64,
    symtab_vmaddr: u64,
    rela_vmaddr: u64,
    rela_size: u64,
    strtab_size: u64,
    /// The offset in `.dynstr` of the search path that `-rpath` gives, which
    /// GNU ld and lld record as `DT_RUNPATH` by default.
    runpath: Option<u64>,
    versions: Option<VersionInfo>,
    init_array: Option<(u64, u64)>,
    fini_array: Option<(u64, u64)>,
    /// An executable rather than a shared object: `DT_DEBUG`, where the
    /// loader publishes its `r_debug` for a debugger.
    executable: bool,
    /// A position-independent executable: `DF_1_PIE`.
    pie: bool,
    /// `-Bsymbolic`: `DT_SYMBOLIC` and `DF_SYMBOLIC`.
    symbolic: bool,
    /// An initial-exec thread-local access: `DF_STATIC_TLS`.
    static_tls: bool,
    /// `.relr.dyn`'s address and size: `DT_RELR`.
    relr: Option<(u64, u64)>,
}

/// Where a load-time `R_*_RELATIVE` fixup's slot lies in the file image.
#[derive(Clone, Copy)]
enum RelativeSlot {
    /// An offset in the data stream.
    Data(u64),
    /// An offset in the TLS template.
    Tls(u64),
}

/// A load-time `R_*_RELATIVE` fixup: the slot's address, the value it
/// takes at the link-time address, and where the slot lies.
#[derive(Clone, Copy)]
struct RelativeSite {
    at: u64,
    addend: u64,
    slot: RelativeSlot,
}

/// A defined dynamic-symbol export for the ELF writer.
struct ElfExport {
    name: String,
    section: super::DynamicExportSection,
    offset: u64,
    size: u64,
    is_object: bool,
    weak: bool,
}

/// The copy-relocation targets `.dynsym` publishes: one defined
/// `STT_OBJECT` per data binding, in `Build::copy_relocs` order.
#[derive(Clone, Copy)]
struct DynsymCopyTargets<'a> {
    name_offsets: &'a [u32],
    addrs: &'a [u64],
    sizes: &'a [u64],
    is_bss: &'a [bool],
    data_shndx: u16,
    bss_shndx: u16,
}

/// An `ElfExport` resolved against the final layout, ready to write.
struct DynsymExport {
    name_off: u32,
    addr: u64,
    size: u64,
    st_info: u8,
    st_other: u8,
    shndx: u16,
}

/// One `.gnu.version_r` Vernaux: `(version dynstr offset, elf_hash,
/// assigned version index)`.
type Vernaux = (u32, u32, u16);
/// One `.gnu.version_r` Verneed: `(soname dynstr offset, its Vernaux
/// list)`.
type VerneedGroup = (u32, Vec<Vernaux>);

/// `.gnu.version` / `.gnu.version_r` placement for [`build_dynamic`].
#[derive(Debug, Clone, Copy)]
struct VersionInfo {
    versym_vmaddr: u64,
    verneed_vmaddr: u64,
    verneed_num: u64,
}

/// Where the written code blob sits: its byte offset in the image and the
/// runtime address of that same byte.
#[derive(Clone, Copy)]
struct CodePlacement {
    file_off: u64,
    vmaddr: u64,
}

impl CodePlacement {
    fn file_at(self, offset_in_code: u64) -> usize {
        (self.file_off + offset_in_code) as usize
    }

    fn vmaddr_at(self, offset_in_code: u64) -> u64 {
        self.vmaddr + offset_in_code
    }
}

// Adrp/ldr/add fixup patching. The codegen records GotFixup, DataFixup, and
// FuncFixup entries against `Build::text` byte offsets; the writer shifts
// them by the entry adapter's length, since the adapter sits in front of
// build.text in the final code blob, and patches the immediates the same
// way the Mach-O writer does.

/// The version requirement of each import, parallel to
/// `imports.imports`: `Some((soname, version))` for an import that
/// binds a versioned definition, `None` otherwise.
///
/// A library the link read states the version itself, including that it
/// states none; only a library no input supplied falls back to the
/// target's manifest. A flat-lookup import names no library, so it
/// carries no requirement.
fn resolve_import_version_reqs(
    imports: &super::ResolvedImports,
    copies: &[super::CopyRelocReq],
    machine: super::Machine,
) -> Vec<Option<(String, String)>> {
    let req = |dylib: usize, read: Option<&Option<String>>, symbol: &str| {
        let soname = &imports.dylibs.get(dylib)?.path;
        let version = match read {
            Some(read) => read.clone()?,
            None => super::so_versions::manifest_version(machine, soname, symbol)?.into(),
        };
        Some((soname.clone(), version))
    };
    let imported = (imports.imports.iter()).map(|imp| {
        let read = imports.import_versions.get(&imp.local_name);
        (!imp.flat_lookup).then(|| req(imp.dylib_index, read, &imp.real_symbol))?
    });
    let copied = (copies.iter()).map(|c| {
        let (dylib, read) = c.library.as_ref()?;
        req(*dylib, read.as_ref(), &c.host_symbol)
    });
    imported.chain(copied).collect()
}

/// The dynamic-linking tables, built up front so the layout knows their
/// sizes.
#[derive(Default)]
struct DynTables {
    dynstr: Vec<u8>,
    name_offsets: Vec<u32>,
    lib_strtab_offsets: Vec<u32>,
    export_name_offsets: Vec<u32>,
    copy_name_offsets: Vec<u32>,
    rpath_offset: Option<u32>,
    import_kinds: Vec<ImportKind>,
    copy_sizes: Vec<u64>,
    copy_is_bss: Vec<bool>,
    dynsym: Vec<u8>,
    hash: Vec<u8>,
    import_versym: Vec<u16>,
    verneed_groups: Vec<VerneedGroup>,
    has_versions: bool,
    text_shndx: u16,
    gnu_version: Vec<u8>,
    gnu_version_r: Vec<u8>,
    interp: Vec<u8>,
}

/// File offsets and sizes of the loaded segments.
#[derive(Default)]
struct Segments {
    /// The address of file offset 0.
    base: u64,
    has_tls: bool,
    ro_len: u64,
    relro_total: u64,
    relro_size: u64,
    jt_len: u64,
    jt_off: u64,
    /// The `.rodata` family's extent: the read-only data and the tables.
    rodata_len: u64,
    /// `.eh_frame_hdr` past the tables, at this offset in the read-only
    /// image; no FDE, no table.
    eh_hdr_off: u64,
    eh_hdr_len: u64,
    ro_total: u64,
    has_rodata: bool,
    /// The relro region rides a read-only load: in a placed image, and in
    /// one whose loader writes none of its slots.
    relro_ro: bool,
    n_program_headers: u64,
    phoff: u64,
    phsize: u64,
    note_off: u64,
    interp_off: u64,
    dynsym_off: u64,
    dynstr_off: u64,
    hash_off: u64,
    gnu_version_off: u64,
    gnu_version_r_off: u64,
    rela_off: u64,
    rela_size: u64,
    relr_off: u64,
    relr_size: u64,
    code_off: u64,
    code: Vec<u8>,
    /// Offset in the code blob of the `_start` stub's call through the
    /// libc `exit` GOT slot, when the stub takes that tail.
    exit_call_offset: Option<usize>,
    segment1_filesize: u64,
    align: u64,
    code_seg_align: u64,
    ro_seg_align: u64,
    rodata_off: u64,
    rodata_end: u64,
    segment2_off: u64,
    /// Distance between the read-write load's address and its file
    /// offset. Zero when each load starts on its own page of the file.
    rw_bias: u64,
    dynamic_off: u64,
    dynamic_size: u64,
    got_off: u64,
    got_size: u64,
    data_align: u64,
    relro_off: u64,
    relro_end: u64,
    data_off: u64,
    data_size: u64,
    rw_seg_align: u64,
    tls_align: u64,
    tdata_off: u64,
    tdata_size: u64,
    tbss_size: u64,
    segment2_filesize: u64,
    bss_align: u64,
    bss_off: u64,
    bss_vmaddr: u64,
    file_data_len: u64,
    segment2_memsize: u64,
    segment2_end: u64,
}

/// The non-loaded tail: DWARF, the emitted relocation tables, the static
/// symbol table and the section-header string table, with the section plan
/// that numbers every header.
#[derive(Default)]
struct Tail<'a> {
    emit_dwarf: bool,
    start_stub_range: Option<(u64, u64)>,
    dwarf: dwarf::DwarfSections,
    dwarf_off: u64,
    dwarf_abbrev_off: u64,
    dwarf_line_off: u64,
    dwarf_str_off: u64,
    dwarf_frame_off: u64,
    /// File offset of each of `dwarf.other`, after `.debug_frame`.
    dwarf_other_offs: Vec<u64>,
    emit_symtab: bool,
    er_text: Vec<&'a crate::badc_codegen::EmittedFinalReloc>,
    er_data: Vec<&'a crate::badc_codegen::EmittedFinalReloc>,
    has_relro: bool,
    has_data: bool,
    has_tdata: bool,
    has_tbss: bool,
    has_bss: bool,
    named_out: Vec<NamedOut<'a>>,
    plan: SectionPlan,
    sec_syms: Vec<(Sec, u64)>,
    rela_text: Vec<u8>,
    rela_data: Vec<u8>,
    symtab: Vec<u8>,
    strtab: Vec<u8>,
    /// Index of the first non-local `.symtab` entry, its `sh_info`.
    symtab_locals: u32,
    rela_text_off: u64,
    rela_data_off: u64,
    comment: Vec<u8>,
    comment_off: u64,
    symtab_off: u64,
    strtab_off: u64,
    shstrtab_off: u64,
    shstrtab_names: Vec<&'a str>,
    shstrtab: Vec<u8>,
    shstrtab_offsets: Vec<u32>,
    symtab_name_idx: Option<usize>,
    shstrtab_name_idx: usize,
    shdr_off: u64,
    total_filesize: u64,
}

/// Runtime address of a file offset in a loaded segment. The read-write
/// load carries `seg.rw_bias`, which the psABI's congruence of `p_vaddr`
/// and `p_offset` modulo the segment alignment permits.
fn segment_vaddr(seg: &Segments, off: u64) -> u64 {
    let bias = if off >= seg.segment2_off {
        seg.rw_bias
    } else {
        0
    };
    seg.base + off + bias
}

/// How the image is entered.
#[derive(Clone, Copy)]
enum Entry {
    /// A shared object is reached through its exports, not an entry.
    Exports,
    /// The startup runtime is linked: the adapter hands `__c5_entry`,
    /// at this offset in `build.text`, the initial stack pointer.
    Adapter(u64),
    /// A freestanding image supplies its own entry, which the kernel
    /// reaches directly.
    Program,
    /// No startup runtime: the writer's `_start` passes argc and argv to
    /// the entry function and exits with its return value.
    Stub {
        /// Exit through libc's `exit`, so its `atexit` handlers run and
        /// its stdio buffers are flushed; `exit_group` otherwise.
        libc_exit: bool,
    },
}

/// One ELF image's writer. [`write`](fn@write) runs the phases in order.
struct ElfImageWriter<'a> {
    program: &'a Program,
    build: &'a Build,
    machine: Machine,
    /// `ET_DYN`: a shared object, or an executable that is position-
    /// independent like the Mach-O output, with a `.rela.dyn`
    /// R_*_RELATIVE entry for every internal absolute pointer in static
    /// data. A freestanding executable is `ET_EXEC` at its link address.
    emit_dyn: bool,
    /// `.interp` and the dynamic tables: an `ET_DYN` image, or one that
    /// binds a shared-library symbol or exports its own.
    loader_tables: bool,
    n_imports: usize,
    /// `R_*_RELATIVE` fixups go to `.relr.dyn` where their slot is aligned.
    relr: bool,
    /// The `.relr.dyn` words, and the fixups left to `.rela.dyn`.
    relr_words: Vec<u64>,
    n_rela_relative: usize,
    entry: Entry,
    text_align: u64,
    /// The code blob's bytes ahead of `build.text`: the entry stub and its
    /// padding, or none where the stub follows the code.
    stub_len: u64,
    /// The entry stub's offset in the code blob and its length.
    stub_at: u64,
    stub_body: u64,
    exports: Vec<ElfExport>,
    defined_imports: Vec<(usize, ElfExport)>,
    dynamic: DynTables,
    seg: Segments,
    tail: Tail<'a>,
    out: Vec<u8>,
    shdr_cursor: usize,
}

pub(super) fn write(
    program: &Program,
    build: &Build,
    machine: Machine,
) -> Result<super::NativeImage, C5Error> {
    if build.exec_form == ExecForm::Freestanding
        && build.output_kind != super::OutputKind::SharedLibrary
    {
        refuse_c_library_imports(build, machine)?;
    }
    let mut w = ElfImageWriter::new(program, build, machine)?;
    w.collect_exports()?;
    w.build_dynamic_tables();
    w.build_version_tables();
    w.lay_out()?;
    w.build_dwarf()?;
    w.plan_section_table();
    w.build_static_symtab();
    w.layout_tail();
    w.emit_file_headers();
    w.emit_build_id_note();
    w.emit_dynamic_sections()?;
    w.emit_code_and_rodata()?;
    w.emit_rw_segment()?;
    w.fill_eh_frame_hdr()?;
    w.emit_tail();
    w.emit_dynamic_headers();
    w.emit_segment_headers();
    w.emit_tail_headers();
    w.patch_fixups()?;
    w.fill_build_id();
    let placement = w.placement();
    Ok(super::NativeImage {
        image: w.out,
        pdb: None,
        dsym: None,
        placement,
    })
}

/// A freestanding executable has no C library (C17 5.1.2.1): a name the
/// image would import from it is undefined, as for a driver.
fn refuse_c_library_imports(build: &Build, machine: Machine) -> Result<(), C5Error> {
    use crate::badc_codegen::diag::{Code, Diagnostic, Level};
    let undefined: Vec<Diagnostic> = (build.imports.imports.iter())
        .filter(|imp| {
            let soname = &build.imports.dylibs[imp.dylib_index].path;
            super::so_versions::describes_library(machine, soname)
        })
        .map(|imp| {
            let text = format!(
                "undefined reference to `{}`: a freestanding image has no C library",
                imp.real_symbol
            );
            Diagnostic::new(Code::UNDEFINED_SYMBOL, Level::Error, None, text)
        })
        .collect();
    if undefined.is_empty() {
        Ok(())
    } else {
        Err(C5Error::Compile(undefined))
    }
}

impl<'a> ElfImageWriter<'a> {
    fn new(program: &'a Program, build: &'a Build, machine: Machine) -> Result<Self, C5Error> {
        let is_shared = build.output_kind == super::OutputKind::SharedLibrary;
        // A freestanding image supplies its own entry and is reached at
        // it. Otherwise the image needs a prologue that turns the
        // kernel's process-entry state into a C call and does not return:
        // the adapter when the startup runtime is linked, the writer's
        // own `_start` when it is not, as on the library emission path.
        let entry = if is_shared {
            Entry::Exports
        } else if build.exec_form == ExecForm::Freestanding {
            Entry::Program
        } else if let Some(off) = symbol_text_offset(build, "__c5_entry") {
            Entry::Adapter(off)
        } else {
            Entry::Stub {
                libc_exit: build.imports.imports.iter().any(|i| i.local_name == "exit"),
            }
        };
        let stub_body_len = match entry {
            Entry::Exports | Entry::Program => 0,
            Entry::Adapter(_) => entry_adapter_len(machine),
            Entry::Stub { libc_exit } => start_stub_len(machine, libc_exit),
        };
        let text_align = build.text_align.max(16) as u64;
        // The stub opens the code, or follows it where the named code
        // sections open the text stream, as on PE.
        let (stub_len, stub_at) = match build.named_code_sections.is_empty() {
            true => (round_up(stub_body_len, text_align), 0),
            false => (0, round_up(build.text.len() as u64, text_align)),
        };
        let emit_dyn = is_shared || !build.exec_form.placed();
        Ok(ElfImageWriter {
            program,
            build,
            machine,
            emit_dyn,
            loader_tables: false,
            n_imports: build.imports.imports.len(),
            relr: false,
            relr_words: Vec::new(),
            n_rela_relative: 0,
            entry,
            text_align,
            stub_len,
            stub_at,
            stub_body: stub_body_len,
            exports: Vec::new(),
            defined_imports: Vec::new(),
            dynamic: DynTables::default(),
            seg: Segments {
                base: if emit_dyn { 0 } else { TEXT_VMADDR_BASE },
                ..Default::default()
            },
            tail: Tail::default(),
            out: Vec::new(),
            shdr_cursor: 0,
        })
    }

    fn internal(msg: String) -> C5Error {
        C5Error::internal(&msg)
    }

    /// An `ET_EXEC` image, loaded at the addresses it was linked for.
    fn placed(&self) -> bool {
        !self.emit_dyn
    }

    /// `PT_PHDR`, `PT_INTERP` and `.interp`: an executable with the loader
    /// tables. The loader maps a shared object without consulting either.
    fn interpreted(&self) -> bool {
        self.loader_tables && !matches!(self.entry, Entry::Exports)
    }

    /// Runtime address of a file offset in a loaded segment.
    fn va(&self, off: u64) -> u64 {
        segment_vaddr(&self.seg, off)
    }

    /// Runtime address of `build.text[0]`.
    fn text_vmaddr(&self) -> u64 {
        self.va(self.seg.code_off) + self.stub_len
    }

    /// The entry stub's addresses, its padding ahead of the code included.
    fn stub_range(&self) -> Option<(u64, u64)> {
        let at = self.va(self.seg.code_off) + self.stub_at;
        (self.stub_body > 0).then(|| (at, at + self.stub_len.max(self.stub_body)))
    }

    /// Where `.text` starts in the code blob: past the named code sections
    /// that open it.
    fn text_head(&self) -> u64 {
        let named_end = (self.build.named_code_sections.iter())
            .map(|n| n.offset + n.size)
            .max();
        named_end.map_or(0, |end| self.stub_len + round_up(end, self.text_align))
    }

    /// Header index for a text-stream offset: the named code section
    /// holding it, else `.text`.
    fn text_shndx_at(&self, o: u64) -> u16 {
        let addr = self.text_vmaddr() + o;
        match (self.named_in(Sec::Text)).position(|n| addr >= n.addr && addr < n.addr + n.size) {
            Some(k) => self.tail.plan.index_of(Sec::Text) + k as u16,
            None => self.dynamic.text_shndx,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::test_targets::native_target_enabled;

    /// A displacement the image's layout puts out of a 32-bit field's
    /// reach follows from the inputs' sizes and alignments: it is a
    /// relocation error (GNU ld's "relocation truncated to fit"), not an
    /// internal one.
    #[test]
    fn an_out_of_reach_displacement_is_a_relocation_error() {
        let code = CodePlacement {
            file_off: 0,
            vmaddr: 0x1000,
        };
        let mut out = [0u8; 16];
        patch_rip_disp32(&mut out, code, 0, 0x2000, "GOT fixup").expect("in reach");
        assert_eq!(out[..4], 0xffcu32.to_le_bytes());
        for target in [0x1_0000_0000u64, 0xc000_0000] {
            let err = patch_rip_disp32(&mut out, code, 0, target, "GOT fixup").unwrap_err();
            let text = err.to_string();
            assert!(
                text.contains("relocation truncated to fit: ELF GOT fixup")
                    && text.contains("[B6012]"),
                "{text}"
            );
            assert!(!text.contains("internal compiler error"), "{text}");
        }
    }

    fn tiny_program() -> Program {
        super::super::test_support::empty_program()
    }

    /// One imported function and one dylib, over a `movz x0, #42; ret`.
    fn tiny_build() -> Build {
        use super::super::{ResolvedImport, ResolvedImports};
        use crate::badc_codegen::ResolvedDylib;
        let mut build = super::super::test_support::empty_build();
        build.text = vec![0x40, 0x05, 0x80, 0xD2, 0xC0, 0x03, 0x5F, 0xD6];
        build.imports = ResolvedImports {
            data_bindings: Default::default(),
            import_versions: Default::default(),
            imports: vec![ResolvedImport {
                binding_idx: 0,
                local_name: "exit".into(),
                real_symbol: "exit".into(),
                dylib_index: 0,
                flat_lookup: false,
                weak: false,
                ordinal: None,
                kind: crate::badc_codegen::ImportKind::Function,
                is_variadic: false,
                prototyped: false,
                fixed_args: 1,
                return_type_tag: None,
            }],
            dylibs: vec![ResolvedDylib {
                name: "libc".into(),
                path: "libc.so.6".into(),
                load: Default::default(),
            }],
        };
        build.abi = crate::badc_codegen::Target::LinuxAarch64.abi();
        build.output_kind = crate::badc_codegen::OutputKind::Executable;
        build.debug_info = true;
        build
    }

    const PLACE_1000: CodePlacement = CodePlacement {
        file_off: 0,
        vmaddr: 0x1000,
    };

    #[test]
    fn patch_adrp_add_scales_load_store_imm12() {
        // `adrp x0, page ; ldrh w0, [x0, #:lo12:sym]`: the ldrh keeps its
        // opcode and gets imm12 = low-12 offset scaled by the 2-byte
        // access.
        let ldrh: u32 = 0x7940_0000; // ldrh w0, [x0]
        let mut out = aarch64::enc_adrp(aarch64::Reg(0), 0)
            .word
            .to_le_bytes()
            .to_vec();
        out.extend_from_slice(&ldrh.to_le_bytes());
        patch_adrp_add(&mut out, PLACE_1000, 0, 0x2008, AddrPart::Whole, "test").unwrap();
        let ldst = u32::from_le_bytes([out[4], out[5], out[6], out[7]]);
        assert_eq!(
            ldst & !(0xFFF << 10),
            ldrh & !(0xFFF << 10),
            "load/store opcode and registers preserved"
        );
        assert_eq!((ldst >> 10) & 0xFFF, 4, "imm12 = 8 / 2");

        let addi = aarch64::enc_add_imm(aarch64::Reg(0), aarch64::Reg(0), 0).word;
        let mut out2 = aarch64::enc_adrp(aarch64::Reg(0), 0)
            .word
            .to_le_bytes()
            .to_vec();
        out2.extend_from_slice(&addi.to_le_bytes());
        patch_adrp_add(&mut out2, PLACE_1000, 0, 0x2008, AddrPart::Whole, "test").unwrap();
        let add = u32::from_le_bytes([out2[4], out2[5], out2[6], out2[7]]);
        assert_eq!((add >> 10) & 0xFFF, 8, "add imm12 unscaled");
    }

    /// Smallest plausible Build that exercises the writer end to end.
    #[test]
    fn section_indices_resolve_to_their_own_section() {
        for bits in 0u16..1024 {
            let dynamic = bits & 256 != 0;
            let interp = dynamic && bits & 512 != 0;
            let plan = SectionPlan::new(SectionsPresent {
                dynamic,
                interp,
                versions: bits & 1 != 0,
                build_id: false,
                relr: false,
                rodata: bits & 64 != 0,
                eh_frame_hdr: bits & 64 != 0,
                tdata: bits & 2 != 0,
                relro: bits & 128 != 0,
                data: bits & 4 != 0,
                tbss: bits & 8 != 0,
                bss: bits & 16 != 0,
                dwarf: if bits & 32 != 0 { 5 } else { 0 },
                rela_text: bits & 64 != 0,
                rela_data: bits & 2 != 0,
                plt_symtab: bits & 1 != 0,
                // Named sections ride in their family's slot, so the
                // indices past it have to move by their count.
                named_text: (bits & 8 != 0) as usize * 2,
                named_rodata: (bits & 64 != 0) as usize * 2,
                named_relro: (bits & 128 != 0) as usize,
                named_data: (bits & 4 != 0) as usize * 3,
                named_bss: (bits & 16 != 0) as usize,
            });
            let mut expected = 4 + 6 * dynamic as usize + interp as usize;
            expected += 2 * (dynamic && bits & 1 != 0) as usize; // .gnu.version{,_r}
            expected += (bits & 64 != 0) as usize * 4; // .rodata + 2 named + .eh_frame_hdr
            expected += (bits & 2 != 0) as usize; // .tdata
            expected += (bits & 128 != 0) as usize * 2; // .data.rel.ro + 1
            expected += (bits & 4 != 0) as usize * 4; // .data + 3 named
            expected += (bits & 8 != 0) as usize; // .tbss
            expected += (bits & 8 != 0) as usize * 2; // 2 named code sections
            expected += (bits & 16 != 0) as usize * 2; // .bss + 1 named
            expected += if bits & 32 != 0 { 5 } else { 0 }; // .debug_*
            expected += (bits & 64 != 0) as usize; // .rela.text
            expected += (bits & 2 != 0) as usize; // .rela.data
            expected += 2 * (bits & 1 != 0) as usize; // .symtab + .strtab
            assert_eq!(plan.len(), expected, "bits={bits}");
            let present: &[Sec] = if dynamic {
                &[Sec::Null, Sec::Text, Sec::Dynamic, Sec::Got, Sec::Shstrtab]
            } else {
                &[Sec::Null, Sec::Text, Sec::Shstrtab]
            };
            for &s in present {
                assert_eq!(plan.at(plan.index_of(s) as usize), s, "bits={bits} {s:?}");
            }
            assert_eq!(plan.index_of(Sec::Shstrtab) as usize, plan.len() - 1);
            let text = plan.family_index(Sec::Text) as usize;
            let lead = (bits & 8 != 0) as usize * 2;
            assert_eq!(
                (plan.at(text), text - lead),
                (Sec::Text, plan.index_of(Sec::Text) as usize)
            );
        }
    }

    fn read_u32(buf: &[u8], off: usize) -> u32 {
        u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
    }
    fn read_u64(buf: &[u8], off: usize) -> u64 {
        u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
    }
    /// Read a `#[repr(C)]` record back from the emitted image, the inverse
    /// of `write_struct`, so a test reads named fields instead of
    /// hand-computed byte offsets.
    fn read_struct<T: Copy>(buf: &[u8], off: usize) -> T {
        assert!(off + core::mem::size_of::<T>() <= buf.len());
        // SAFETY: `T` is `Copy + #[repr(C)]` at every call site, the bound
        // is checked above, and the little-endian field order matches the
        // host (asserted in `write_struct`).
        unsafe { core::ptr::read_unaligned(buf.as_ptr().add(off) as *const T) }
    }

    #[test]
    fn writes_elf_magic() {
        let bytes = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        assert_eq!(&bytes[0..4], &ELFMAG);
    }

    #[test]
    fn class_is_64_bit_le() {
        let bytes = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        assert_eq!(bytes[4], ELFCLASS64);
        assert_eq!(bytes[5], ELFDATA2LSB);
    }

    #[test]
    fn machine_is_aarch64() {
        let bytes = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        let e_machine = u16::from_le_bytes(bytes[18..20].try_into().unwrap());
        assert_eq!(e_machine, EM_AARCH64);
    }

    /// An export whose ent_pc misses `pc_to_native` must fail the write
    /// with a diagnostic; it was previously dropped from `.dynsym`
    /// silently, shipping a shared library without the symbol.
    #[test]
    fn export_with_unmapped_ent_pc_errors() {
        let mut build = tiny_build();
        build.output_kind = crate::badc_codegen::OutputKind::SharedLibrary;
        build.exports = vec![crate::badc_codegen::program::ExportedFunction {
            name: "ghost".into(),
            ent_pc: 999,
        }];
        let err = write(&tiny_program(), &build, Machine::Aarch64).unwrap_err();
        assert!(
            err.to_string().contains("ghost"),
            "error must name the export: {err}"
        );
    }

    #[test]
    fn program_header_table_self_describes() {
        let bytes = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        let phoff = read_u64(&bytes, 32);
        let phentsize = u16::from_le_bytes(bytes[54..56].try_into().unwrap()) as u64;
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;

        let mut found = false;
        for i in 0..phnum {
            let off = (phoff + i * phentsize) as usize;
            let p_type = read_u32(&bytes, off);
            if p_type == PT_PHDR {
                let p_offset = read_u64(&bytes, off + 8);
                let p_filesz = read_u64(&bytes, off + 32);
                assert_eq!(p_offset, phoff);
                assert_eq!(p_filesz, phnum * phentsize);
                found = true;
                break;
            }
        }
        assert!(found, "PT_PHDR entry not found");
    }

    #[test]
    fn pt_load_covers_entry_point() {
        let bytes = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        let e_entry = read_u64(&bytes, 24);
        let phoff = read_u64(&bytes, 32);
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;

        let mut covered = false;
        for i in 0..phnum {
            let off = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
            let p_type = read_u32(&bytes, off);
            if p_type != PT_LOAD {
                continue;
            }
            let p_flags = read_u32(&bytes, off + 4);
            if p_flags & PF_X == 0 {
                continue;
            }
            let p_vaddr = read_u64(&bytes, off + 16);
            let p_memsz = read_u64(&bytes, off + 40);
            if e_entry >= p_vaddr && e_entry < p_vaddr + p_memsz {
                covered = true;
                break;
            }
        }
        assert!(covered, "no executable PT_LOAD covers e_entry {e_entry:#x}");
    }

    #[test]
    fn interp_string_is_correct() {
        let bytes = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        let phoff = read_u64(&bytes, 32);
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;
        for i in 0..phnum {
            let off = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
            if read_u32(&bytes, off) != PT_INTERP {
                continue;
            }
            let p_offset = read_u64(&bytes, off + 8) as usize;
            let p_filesz = read_u64(&bytes, off + 32) as usize;
            let s = &bytes[p_offset..p_offset + p_filesz - 1]; // drop NUL
            assert_eq!(s, interp_path(Machine::Aarch64).as_bytes());
            return;
        }
        panic!("PT_INTERP not found");
    }

    #[test]
    fn dynamic_section_present_and_terminated() {
        let bytes = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        let phoff = read_u64(&bytes, 32);
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;
        let mut dyn_off = 0u64;
        let mut dyn_sz = 0u64;
        for i in 0..phnum {
            let off = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
            if read_u32(&bytes, off) == PT_DYNAMIC {
                dyn_off = read_u64(&bytes, off + 8);
                dyn_sz = read_u64(&bytes, off + 32);
                break;
            }
        }
        assert!(dyn_off > 0 && dyn_sz > 0, "PT_DYNAMIC missing");
        // Last entry must be DT_NULL.
        let last = (dyn_off + dyn_sz - ELF64_DYN_SIZE) as usize;
        assert_eq!(read_u64(&bytes, last), DT_NULL);
    }

    fn dynamic_entries(bytes: &[u8]) -> Vec<(u64, u64)> {
        let phoff = read_u64(bytes, 32);
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;
        let (mut off, mut sz) = (0u64, 0u64);
        for i in 0..phnum {
            let p = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
            if read_u32(bytes, p) == PT_DYNAMIC {
                off = read_u64(bytes, p + 8);
                sz = read_u64(bytes, p + 32);
                break;
            }
        }
        let mut out = Vec::new();
        let mut e = off as usize;
        while (e as u64) < off + sz {
            out.push((read_u64(bytes, e), read_u64(bytes, e + 8)));
            e += ELF64_DYN_SIZE as usize;
        }
        out
    }

    /// `DF_1_PIE` marks a position-independent executable (a `-pie` link);
    /// a placed image and a shared object carry no `DT_FLAGS_1`.
    #[test]
    fn only_a_position_independent_executable_carries_df_1_pie() {
        use crate::Compiler;
        let src = "int answer() { return 42; }\n#pragma export(answer)\nint main() { return 0; }";
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let program = Compiler::with_target(crate::c5::tests::with_prelude(src), target)
                .compile()
                .expect("compile");
            for (form, shared, want) in [
                (ExecForm::Pie, false, Some(DF_1_PIE)),
                (ExecForm::Placed, false, None),
                (ExecForm::Pie, true, None),
            ] {
                let opts = if shared {
                    crate::badc_codegen::NativeOptions::new().with_shared_library()
                } else {
                    crate::badc_codegen::NativeOptions::default()
                };
                let mut build = super::super::lower_for(&program, target, opts).expect("lower");
                build.exec_form = form;
                let bytes = write(&tiny_program(), &build, machine).unwrap().image;
                let tags = dynamic_entries(&bytes);
                assert!(
                    tags.contains(&(DT_NULL, 0)),
                    "{machine:?} {form:?}: no .dynamic"
                );
                let flags_1 = tags
                    .iter()
                    .find(|&&(t, _)| t == DT_FLAGS_1)
                    .map(|&(_, v)| v);
                assert_eq!(flags_1, want, "{machine:?} {form:?} shared={shared}");
            }
        }
    }

    #[test]
    fn dynamic_section_emits_init_fini_array_when_present() {
        // A program with constructors / destructors must carry
        // DT_INIT_ARRAY / DT_FINI_ARRAY (plus the size tags) so the dynamic
        // loader runs the pointer arrays; without them the constructors
        // never fire on the self-linked path.
        let mut build = tiny_build();
        build.data = alloc::vec![0u8; 16];
        build.init_fini_arrays = crate::badc_codegen::InitFiniArrays {
            init: Some((0, 8)),
            fini: Some((8, 8)),
            ..Default::default()
        };
        let bytes = write(&tiny_program(), &build, Machine::Aarch64)
            .unwrap()
            .image;
        let dyn_ = dynamic_entries(&bytes);
        let val = |tag| dyn_.iter().find(|(t, _)| *t == tag).map(|(_, v)| *v);
        assert_eq!(val(DT_INIT_ARRAYSZ), Some(8), "DT_INIT_ARRAYSZ");
        assert_eq!(val(DT_FINI_ARRAYSZ), Some(8), "DT_FINI_ARRAYSZ");
        assert!(val(DT_INIT_ARRAY).is_some(), "DT_INIT_ARRAY present");
        assert!(val(DT_FINI_ARRAY).is_some(), "DT_FINI_ARRAY present");

        let plain = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        let pd = dynamic_entries(&plain);
        assert!(!pd.iter().any(|(t, _)| *t == DT_INIT_ARRAY));
        assert!(!pd.iter().any(|(t, _)| *t == DT_FINI_ARRAY));
    }

    #[test]
    fn patch_adrp_ldr_preserves_destination_register() {
        // A GOT load `adrp xD; ldr xD, [xD, #off]` must keep xD after
        // patching.
        for rd in [0u8, 5, 16] {
            let mut out = Vec::new();
            out.extend_from_slice(&aarch64::enc_adrp(aarch64::Reg(rd), 0).word.to_le_bytes());
            out.extend_from_slice(
                &aarch64::enc_ldr_imm(aarch64::Reg(rd), aarch64::Reg(rd), 0)
                    .word
                    .to_le_bytes(),
            );
            patch_adrp_ldr(&mut out, PLACE_1000, 0, 0x5008, AddrPart::Whole, "test").unwrap();
            let adrp = u32::from_le_bytes(out[0..4].try_into().unwrap());
            let ldr = u32::from_le_bytes(out[4..8].try_into().unwrap());
            assert_eq!(adrp & 0x1f, rd as u32, "adrp Rd preserved (rd={rd})");
            assert_eq!(ldr & 0x1f, rd as u32, "ldr Rt preserved (rd={rd})");
            assert_eq!((ldr >> 5) & 0x1f, rd as u32, "ldr Rn preserved (rd={rd})");
            assert_eq!(adrp & 0x9f00_0000, 0x9000_0000, "still an ADRP (rd={rd})");
        }
    }

    #[test]
    fn elf_hash_matches_known_values() {
        assert_eq!(elf_hash(b""), 0);
        assert_eq!(elf_hash(b"printf"), 0x077905a6);
        assert_eq!(elf_hash(b"malloc"), 0x07383353);
        assert_eq!(elf_hash(b"exit"), 0x0006cf04);
    }

    #[test]
    fn got_data_load_rewrites_lea_to_mov_against_slot() {
        // A data import (a shared-library data object, STT_OBJECT) is
        // referenced as a load of its address from the GOT slot. GOT
        // relaxation leaves a `lea rax, [rip+disp32]` (48 8D 05 ..); the
        // writer must flip it to `mov rax, [rip+disp32]` (48 8B 05 ..)
        // loading the slot, preserving the ModRM.
        let mut out = vec![0x48, 0x8D, 0x05, 0x00, 0x00, 0x00, 0x00, 0xC3];
        patch_got_data_load(&mut out, PLACE_1000, 0, 0x2000, "test").unwrap();
        assert_eq!(out[0], 0x48, "REX.W preserved");
        assert_eq!(out[1], 0x8B, "lea (0x8D) flipped to mov (0x8B)");
        assert_eq!(out[2], 0x05, "ModRM preserved (rax, RIP-relative)");
        assert_ne!(out[2], 0x8A, "ModRM not clobbered by the call-form patcher");
        let disp = i32::from_le_bytes(out[3..7].try_into().unwrap());
        assert_eq!(disp, 0x2000 - (0x1000 + 7), "RIP-relative disp to GOT slot");
    }

    #[test]
    fn rela_dyn_targets_got_slots() {
        // Each .rela.dyn entry must target a valid GOT slot.
        let bytes = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        let phoff = read_u64(&bytes, 32);
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;

        let mut dyn_off = 0u64;
        let mut dyn_sz = 0u64;
        let mut rw_lo = u64::MAX;
        let mut rw_hi = 0u64;
        for i in 0..phnum {
            let off = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
            let p_type = read_u32(&bytes, off);
            if p_type == PT_DYNAMIC {
                dyn_off = read_u64(&bytes, off + 8);
                dyn_sz = read_u64(&bytes, off + 32);
            }
            if p_type == PT_LOAD {
                let p_flags = read_u32(&bytes, off + 4);
                if p_flags & PF_W != 0 {
                    rw_lo = read_u64(&bytes, off + 16);
                    rw_hi = rw_lo + read_u64(&bytes, off + 40);
                }
            }
        }

        let mut rela_vmaddr = 0u64;
        let mut rela_size = 0u64;
        let mut p = dyn_off as usize;
        while (p as u64) < dyn_off + dyn_sz {
            let tag = read_u64(&bytes, p);
            let val = read_u64(&bytes, p + 8);
            if tag == DT_RELA {
                rela_vmaddr = val;
            }
            if tag == DT_RELASZ {
                rela_size = val;
            }
            p += ELF64_DYN_SIZE as usize;
        }
        assert!(rela_vmaddr > 0 && rela_size > 0);
        // An `ET_DYN` image maps file offset 0 at address 0.
        let rela_file_off = rela_vmaddr as usize;
        let n = (rela_size / ELF64_RELA_SIZE) as usize;
        for i in 0..n {
            let r_offset = read_u64(&bytes, rela_file_off + i * ELF64_RELA_SIZE as usize);
            assert!(
                r_offset >= rw_lo && r_offset < rw_hi,
                "rela {i} r_offset {r_offset:#x} not inside rw PT_LOAD [{rw_lo:#x}, {rw_hi:#x})"
            );
        }
    }

    /// Walk the program-header table for the first phdr matching `p_type`.
    /// An `ET_DYN` image is linked at 0 and an `ET_EXEC` one at its
    /// placement; only an executable names the loader in `PT_INTERP`, and
    /// `DT_RELA` appears with a non-empty `.rela.dyn`.
    #[test]
    fn a_shared_object_is_linked_at_zero_and_names_no_loader() {
        use crate::Compiler;
        let src = "int answer() { return 42; }\n#pragma export(answer)\nint main() { return 0; }";
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let compile = |src: String| {
                Compiler::with_target(src, target)
                    .compile()
                    .expect("compile")
            };
            let program = compile(crate::c5::tests::with_prelude(src));
            let no_imports = compile(String::from(
                "int answer(void) { return 42; }\n#pragma export(answer)\n",
            ));
            for (program, form, shared, base, interp) in [
                (&program, ExecForm::Pie, false, 0, true),
                (&program, ExecForm::Placed, false, TEXT_VMADDR_BASE, true),
                (&program, ExecForm::Pie, true, 0, false),
                (&no_imports, ExecForm::Pie, true, 0, false),
            ] {
                let opts = if shared {
                    crate::badc_codegen::NativeOptions::new().with_shared_library()
                } else {
                    crate::badc_codegen::NativeOptions::default()
                };
                let mut build = super::super::lower_for(program, target, opts).expect("lower");
                build.exec_form = form;
                let bytes = write(&tiny_program(), &build, machine).unwrap().image;
                let what = format!("{machine:?} {form:?} shared={shared}");
                let load = find_phdr(&bytes, PT_LOAD).expect("PT_LOAD");
                assert_eq!(read_u64(&bytes, load + 16), base, "{what}: first load");
                assert_eq!(
                    find_phdr(&bytes, PT_PHDR).is_some(),
                    interp,
                    "{what}: PT_PHDR"
                );
                assert_eq!(
                    find_phdr(&bytes, PT_INTERP).is_some(),
                    interp,
                    "{what}: PT_INTERP"
                );
                assert_eq!(
                    find_section(&bytes, ".interp").is_some(),
                    interp,
                    "{what}: .interp"
                );
                let rela_size = find_section(&bytes, ".rela.dyn").expect(".rela.dyn").3;
                let tags = dynamic_entries(&bytes);
                for tag in [DT_RELA, DT_RELASZ, DT_RELAENT] {
                    let present = tags.iter().any(|&(t, _)| t == tag);
                    assert_eq!(present, rela_size > 0, "{what}: tag {tag} with {rela_size}");
                }
            }
        }
    }

    fn find_phdr(bytes: &[u8], p_type: u32) -> Option<usize> {
        let phoff = read_u64(bytes, 32);
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;
        for i in 0..phnum {
            let off = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
            if read_u32(bytes, off) == p_type {
                return Some(off);
            }
        }
        None
    }

    /// `_Thread_local`-free programs must NOT carry a `PT_TLS` program
    /// header.
    #[test]
    fn no_thread_local_means_no_pt_tls() {
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            let mut b = tiny_build();
            b.abi = target.abi();
            let bytes = write(&tiny_program(), &b, machine).unwrap().image;
            assert!(
                find_phdr(&bytes, PT_TLS).is_none(),
                "{machine:?}: unexpected PT_TLS phdr in TLS-free image"
            );
        }
    }

    /// A freestanding image is placed at its link address and enters at
    /// the entry symbol itself; with nothing bound it carries no loader
    /// tables.
    #[test]
    fn freestanding_image_is_a_static_executable() {
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            let mut b = tiny_build();
            b.abi = target.abi();
            b.exec_form = ExecForm::Freestanding;
            b.imports.imports.clear();
            b.imports.dylibs.clear();
            b.entry_offset = 4;
            let bytes = write(&tiny_program(), &b, machine).unwrap().image;
            let eh: Elf64Ehdr = read_struct(&bytes, 0);
            assert_eq!(eh.e_type, ET_EXEC, "{machine:?}");
            for p_type in [PT_PHDR, PT_INTERP, PT_DYNAMIC, PT_GNU_RELRO] {
                assert!(
                    find_phdr(&bytes, p_type).is_none(),
                    "{machine:?}: program header {p_type:#x}"
                );
            }
            let (_, _, text_addr, _, _) = find_section(&bytes, ".text").expect(".text");
            assert_eq!(eh.e_entry, text_addr + 4, "{machine:?}: entry");
            for name in [".interp", ".dynsym", ".rela.dyn", ".dynamic", ".got"] {
                assert!(find_section(&bytes, name).is_none(), "{machine:?}: {name}");
            }
        }
    }

    /// A freestanding executable's export has no reader without the loader,
    /// so it alone leaves the image static, as a static link does; a hosted
    /// placed image publishes it in `.dynsym`.
    #[test]
    fn a_freestanding_export_leaves_the_image_static() {
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            for (form, loader) in [(ExecForm::Freestanding, false), (ExecForm::Placed, true)] {
                let mut b = tiny_build();
                b.abi = target.abi();
                b.exec_form = form;
                b.imports.imports.clear();
                b.imports.dylibs.clear();
                b.func_names = vec![String::from("_start")];
                b.func_ent_pcs = vec![0];
                b.pc_to_native = vec![0].into();
                b.exports
                    .push(crate::badc_codegen::program::ExportedFunction {
                        name: String::from("_start"),
                        ent_pc: 0,
                    });
                let bytes = write(&tiny_program(), &b, machine).unwrap().image;
                for p_type in [PT_INTERP, PT_DYNAMIC] {
                    assert_eq!(
                        find_phdr(&bytes, p_type).is_some(),
                        loader,
                        "{machine:?} {form:?}: program header {p_type:#x}"
                    );
                }
                let dynsym = find_section(&bytes, ".dynsym").is_some();
                assert_eq!(dynsym, loader, "{machine:?} {form:?}: .dynsym");
            }
        }
    }

    /// The image's entry is chosen three ways. A freestanding image is
    /// entered at its own entry symbol. A hosted one is entered at a
    /// prologue the writer places ahead of `.text`: the adapter when the
    /// startup runtime's `__c5_entry` is linked, and the `_start` stub
    /// when it is not -- the library emission path links no runtime, and
    /// entering its `main` directly would return onto the argc the kernel
    /// leaves at the stack top.
    #[test]
    fn the_image_entry_follows_the_runtime_that_is_linked() {
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            let program = tiny_program();
            let shaped = |shape: fn(&mut Build)| -> Build {
                let mut b = tiny_build();
                b.abi = target.abi();
                b.entry_offset = 4;
                shape(&mut b);
                b
            };
            // `.text` covers the prologue and the code blob, so what the
            // section adds to the input is the prologue's length.
            let image = |b: &Build| -> (u64, u64, u64) {
                let bytes = write(&program, b, machine).unwrap().image;
                let eh: Elf64Ehdr = read_struct(&bytes, 0);
                let (_, _, addr, size, _) = find_section(&bytes, ".text").expect(".text");
                (eh.e_entry, addr, size - b.text.len() as u64)
            };

            let b = shaped(|_| {});
            let w = ElfImageWriter::new(&program, &b, machine).unwrap();
            assert!(
                matches!(w.entry, Entry::Stub { libc_exit: true }),
                "{machine:?}: no runtime is linked, so the writer's `_start` stands in"
            );
            let (entry, text_addr, prologue) = image(&b);
            assert!(prologue > 0, "{machine:?}: the stub precedes the code");
            assert_eq!(entry, text_addr, "{machine:?}: entry at the stub");
            assert_ne!(
                entry,
                text_addr + prologue + 4,
                "{machine:?}: the entry function is not the image's entry"
            );

            let b = shaped(|b| {
                b.func_names = vec![String::from("__c5_entry")];
                b.func_ent_pcs = vec![0];
                b.pc_to_native = vec![0].into();
            });
            let w = ElfImageWriter::new(&program, &b, machine).unwrap();
            assert!(
                matches!(w.entry, Entry::Adapter(0)),
                "{machine:?}: the linked runtime is reached through the adapter"
            );
            let (entry, text_addr, prologue) = image(&b);
            assert!(prologue > 0, "{machine:?}: the adapter precedes the code");
            assert_eq!(entry, text_addr, "{machine:?}: entry at the adapter");

            let b = shaped(|b| {
                b.exec_form = ExecForm::Freestanding;
                b.imports.dylibs[0].path = "libfoo.so".into();
            });
            let w = ElfImageWriter::new(&program, &b, machine).unwrap();
            assert!(
                matches!(w.entry, Entry::Program),
                "{machine:?}: freestanding"
            );
            let (entry, text_addr, prologue) = image(&b);
            assert_eq!(prologue, 0, "{machine:?}: a freestanding image takes none");
            assert_eq!(entry, text_addr + 4, "{machine:?}: entry at `_start`");
        }
    }

    /// A freestanding image that binds a shared-library symbol keeps the
    /// loader tables at its link address: `ET_EXEC` with `PT_INTERP` and
    /// `DT_NEEDED`, and a `.rela.dyn` holding the import's `GLOB_DAT`
    /// alone -- the data pointer is baked, with no `R_*_RELATIVE` entry.
    #[test]
    fn freestanding_image_with_an_import_keeps_the_loader_tables() {
        let mut b = tiny_build();
        b.exec_form = ExecForm::Freestanding;
        b.imports.dylibs[0].path = "libfoo.so".into();
        b.data = vec![0; 16];
        b.data_relocs.push(crate::badc_codegen::program::DataReloc {
            data_offset: 0,
            target_offset: 8,
            target_anchor: 8,
            target_sym: None,
        });
        let bytes = write(&tiny_program(), &b, Machine::Aarch64).unwrap().image;
        let eh: Elf64Ehdr = read_struct(&bytes, 0);
        assert_eq!(eh.e_type, ET_EXEC);
        assert!(find_phdr(&bytes, PT_INTERP).is_some(), "PT_INTERP");
        assert!(
            dynamic_entries(&bytes)
                .iter()
                .any(|&(tag, _)| tag == DT_NEEDED),
            "DT_NEEDED"
        );
        let (_, _, _, rela_size, _) = find_section(&bytes, ".rela.dyn").expect(".rela.dyn");
        assert_eq!(rela_size, ELF64_RELA_SIZE, "one GLOB_DAT and no RELATIVE");
        let (_, _, data_addr, _, _) = find_section(&bytes, ".data").expect(".data");
        let slot = section_file_off(&bytes, ".data").expect(".data") as usize;
        assert_eq!(read_u64(&bytes, slot), data_addr + 8, "baked pointer");
    }

    /// A freestanding executable has no C library: a name it would import
    /// from one is undefined, where a hosted image takes the import.
    #[test]
    fn a_freestanding_image_refuses_a_c_library_import() {
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            let mut b = tiny_build();
            b.abi = target.abi();
            b.exec_form = ExecForm::Freestanding;
            let e = write(&tiny_program(), &b, machine).unwrap_err().to_string();
            assert!(
                e.contains("undefined reference to `exit`: a freestanding image has no C library"),
                "{machine:?}: {e}"
            );
            b.exec_form = ExecForm::Placed;
            assert!(write(&tiny_program(), &b, machine).is_ok(), "{machine:?}");
        }
    }

    /// A shared library's thread-local is published `STT_TLS`, and its GOT
    /// slot takes the relocation by which the loader stores the variable's
    /// offset from the thread pointer instead of an address.
    #[test]
    fn a_thread_local_import_slot_takes_its_thread_pointer_offset() {
        for (machine, target, glob_dat, tpoff) in [
            (
                Machine::Aarch64,
                crate::badc_codegen::Target::LinuxAarch64,
                R_AARCH64_GLOB_DAT,
                R_AARCH64_TLS_TPREL64,
            ),
            (
                Machine::X86_64,
                crate::badc_codegen::Target::LinuxX64,
                R_X86_64_GLOB_DAT,
                R_X86_64_TPOFF64,
            ),
        ] {
            let mut b = tiny_build();
            b.abi = target.abi();
            let mut tv = b.imports.imports[0].clone();
            tv.binding_idx = 1;
            tv.local_name = "tv".into();
            tv.real_symbol = "tv".into();
            tv.kind = ImportKind::ThreadLocal;
            b.imports.imports.push(tv);
            let bytes = write(&tiny_program(), &b, machine).unwrap().image;
            let dynsym = section_file_off(&bytes, ".dynsym").expect(".dynsym") as usize;
            let st_info = |i: usize| bytes[dynsym + i * ELF64_SYM_SIZE as usize + 4];
            assert_eq!(
                (st_info(1), st_info(2)),
                (STB_GLOBAL << 4 | STT_FUNC, STB_GLOBAL << 4 | STT_TLS),
                "{machine:?}"
            );
            let (_, _, got, _, _) = find_section(&bytes, ".got").expect(".got");
            let rela = section_file_off(&bytes, ".rela.dyn").expect(".rela.dyn") as usize;
            let entry = |i: u64| {
                let r: Elf64Rela = read_struct(&bytes, rela + (i * ELF64_RELA_SIZE) as usize);
                (r.r_offset, r.r_info, r.r_addend)
            };
            assert_eq!(
                (entry(0), entry(1)),
                (
                    (got, 1 << 32 | u64::from(glob_dat), 0),
                    (got + 8, 2 << 32 | u64::from(tpoff), 0)
                ),
                "{machine:?}"
            );
        }
    }

    /// A shared library's thread-local GOT entries follow the imports' slots,
    /// each filled by its TLS dynamic relocation; the module's own variables
    /// take symbol 0, and an initial-exec entry marks it `DF_STATIC_TLS`.
    #[test]
    fn a_shared_librarys_thread_local_entries_take_the_tls_relocations() {
        use crate::badc_codegen::elf_reloc_types::{
            R_AARCH64_TLS_DTPMOD64, R_AARCH64_TLSDESC, R_X86_64_DTPMOD64, R_X86_64_TLSDESC,
        };
        use crate::badc_codegen::{TlsGotEntry, TlsGotKind as K, TlsGotTarget as T};
        for (machine, target, desc, dtpmod, tpoff) in [
            (
                Machine::X86_64,
                crate::badc_codegen::Target::LinuxX64,
                R_X86_64_TLSDESC,
                R_X86_64_DTPMOD64,
                R_X86_64_TPOFF64,
            ),
            (
                Machine::Aarch64,
                crate::badc_codegen::Target::LinuxAarch64,
                R_AARCH64_TLSDESC,
                R_AARCH64_TLS_DTPMOD64,
                R_AARCH64_TLS_TPREL64,
            ),
        ] {
            let mut b = tiny_build();
            b.abi = target.abi();
            b.output_kind = crate::badc_codegen::OutputKind::SharedLibrary;
            b.tls_data = alloc::vec![0; 32];
            b.tls_init_size = 32;
            b.tls_align = 8;
            b.tls_got = [
                (K::Descriptor, 8),
                (K::ModuleOffset, 16),
                (K::Module, 0),
                (K::TpOffset, 24),
            ]
            .map(|(kind, off)| TlsGotEntry {
                kind,
                target: T::Local(off),
            })
            .to_vec();
            b.static_tls = true;
            let bytes = write(&tiny_program(), &b, machine).unwrap().image;
            let (_, _, got, _, _) = find_section(&bytes, ".got").expect(".got");
            let n_imports = b.imports.imports.len() as u64;
            let base = got + n_imports * 8;
            let tls: Vec<(u64, u64, i64)> = rela_dyn(&bytes)
                .into_iter()
                .filter(|&(at, _, _)| at >= base)
                .collect();
            assert_eq!(
                tls,
                [
                    (base, u64::from(desc), 8),
                    (base + 16, u64::from(dtpmod), 0),
                    (base + 32, u64::from(dtpmod), 0),
                    (base + 48, u64::from(tpoff), 24),
                ],
                "{machine:?}"
            );
            let got_off = section_file_off(&bytes, ".got").expect(".got") as usize;
            let word = |i: u64| {
                let at = got_off + ((n_imports + i) * 8) as usize;
                u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
            };
            assert_eq!(word(3), 16, "{machine:?}: the general-dynamic offset word");
            let flags = dynamic_tags(&bytes)
                .into_iter()
                .find(|&(t, _)| t == DT_FLAGS)
                .map(|(_, v)| v);
            assert_eq!(
                flags.map(|f| f & DF_STATIC_TLS),
                Some(DF_STATIC_TLS),
                "{machine:?}"
            );
        }
    }

    /// A `-no-pie` image is placed as a freestanding one is and keeps
    /// what a hosted one has: the adapter into the startup runtime and
    /// the loader tables. A data pointer is baked with no `R_*_RELATIVE`
    /// entry, and an absolute text field takes the address, which the
    /// PIE of the same build has no value for.
    #[test]
    fn a_placed_hosted_image_keeps_the_runtime_entry_and_the_loader_tables() {
        use crate::badc_codegen::elf_reloc_types::{R_AARCH64_ABS32, R_X86_64_32S};
        for (machine, target, rtype) in [
            (
                Machine::Aarch64,
                crate::badc_codegen::Target::LinuxAarch64,
                R_AARCH64_ABS32,
            ),
            (
                Machine::X86_64,
                crate::badc_codegen::Target::LinuxX64,
                R_X86_64_32S,
            ),
        ] {
            let program = tiny_program();
            let mut b = tiny_build();
            b.abi = target.abi();
            b.exec_form = ExecForm::Placed;
            b.func_names = vec![String::from("__c5_entry")];
            b.func_ent_pcs = vec![0];
            b.pc_to_native = vec![0].into();
            b.data = vec![0; 16];
            b.data_relocs.push(crate::badc_codegen::program::DataReloc {
                data_offset: 0,
                target_offset: 8,
                target_anchor: 8,
                target_sym: None,
            });
            b.text_abs_relocs.push(crate::badc_codegen::TextAbsReloc {
                site_text_offset: 0,
                target_offset: 8,
                target_anchor: 8,
                target_in_text: false,
                rtype,
            });
            let w = ElfImageWriter::new(&program, &b, machine).unwrap();
            assert!(matches!(w.entry, Entry::Adapter(0)), "{machine:?}: adapter");
            let bytes = write(&program, &b, machine).unwrap().image;
            let eh: Elf64Ehdr = read_struct(&bytes, 0);
            assert_eq!(eh.e_type, ET_EXEC, "{machine:?}");
            assert!(
                find_phdr(&bytes, PT_INTERP).is_some(),
                "{machine:?}: PT_INTERP"
            );
            assert!(
                dynamic_entries(&bytes)
                    .iter()
                    .any(|&(tag, _)| tag == DT_NEEDED),
                "{machine:?}: DT_NEEDED"
            );
            let (_, _, _, rela_size, _) = find_section(&bytes, ".rela.dyn").expect(".rela.dyn");
            assert_eq!(rela_size, ELF64_RELA_SIZE, "{machine:?}: one GLOB_DAT");
            let (_, _, text_addr, text_size, _) = find_section(&bytes, ".text").expect(".text");
            assert_eq!(eh.e_entry, text_addr, "{machine:?}: entry at the adapter");
            let (_, _, data_addr, _, _) = find_section(&bytes, ".data").expect(".data");
            let slot = section_file_off(&bytes, ".data").expect(".data") as usize;
            assert_eq!(read_u64(&bytes, slot), data_addr + 8, "{machine:?}: baked");
            let field = section_file_off(&bytes, ".text").expect(".text") as usize
                + text_size as usize
                - b.text.len();
            assert_eq!(
                u64::from(read_u32(&bytes, field)),
                data_addr + 8,
                "{machine:?}: the text field holds the address"
            );
            b.exec_form = ExecForm::Pie;
            assert!(write(&program, &b, machine).is_err(), "{machine:?}: PIE");
        }
    }

    /// A placed image carries its relro region in the read-execute load,
    /// not writable: every slot in it holds a link-time address, and a
    /// static image has no `PT_GNU_RELRO` to re-protect it. A PIE keeps
    /// the region in the read-write load under `PT_GNU_RELRO`, where the
    /// loader applies its `R_*_RELATIVE` entries.
    #[test]
    fn a_placed_image_maps_its_relro_region_read_only() {
        let rw_load = |bytes: &[u8]| -> (u64, u64) {
            let phoff = read_u64(bytes, 32);
            let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;
            (0..phnum)
                .map(|i| (phoff + i * PROGRAM_HEADER_SIZE) as usize)
                .filter(|&ph| read_u32(bytes, ph) == PT_LOAD && read_u32(bytes, ph + 4) & PF_W != 0)
                .map(|ph| (read_u64(bytes, ph + 16), read_u64(bytes, ph + 40)))
                .next()
                .expect("a read-write load")
        };
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            for form in [ExecForm::Freestanding, ExecForm::Placed, ExecForm::Pie] {
                let mut b = tiny_build();
                b.abi = target.abi();
                b.exec_form = form;
                if form == ExecForm::Freestanding {
                    b.imports.imports.clear();
                    b.imports.dylibs.clear();
                }
                // 8 read-only bytes, then a relro slot naming the first.
                b.data = vec![0; 16];
                b.data_ro_len = 8;
                b.data_relro_len = 16;
                b.data_relocs.push(crate::badc_codegen::program::DataReloc {
                    data_offset: 8,
                    target_offset: 0,
                    target_anchor: 0,
                    target_sym: None,
                });
                let bytes = write(&tiny_program(), &b, machine).unwrap().image;
                let (_, flags, addr, _, _) =
                    find_section(&bytes, ".data.rel.ro").expect(".data.rel.ro");
                let (_, _, ro_addr, _, _) = find_section(&bytes, ".rodata").expect(".rodata");
                let slot = section_file_off(&bytes, ".data.rel.ro").unwrap() as usize;
                let (rw_vaddr, rw_memsz) = rw_load(&bytes);
                let in_rw = (rw_vaddr..rw_vaddr + rw_memsz).contains(&addr);
                let what = alloc::format!("{machine:?} {form:?}");
                if form.placed() {
                    assert_eq!(flags & SHF_WRITE, 0, "{what}: not writable");
                    assert!(!in_rw, "{what}: outside the rw load");
                    assert_eq!(read_u64(&bytes, slot), ro_addr, "{what}: baked");
                } else {
                    assert_ne!(flags & SHF_WRITE, 0, "{what}: the loader writes it");
                    assert!(in_rw, "{what}: in the rw load");
                    let relro = find_phdr(&bytes, PT_GNU_RELRO).expect("PT_GNU_RELRO");
                    let (start, len) = (read_u64(&bytes, relro + 16), read_u64(&bytes, relro + 40));
                    assert!(
                        (start..start + len).contains(&addr),
                        "{what}: under PT_GNU_RELRO"
                    );
                }
            }
        }
    }

    /// A PIE with `n` pointer slots in `.data`, each naming the first byte.
    fn pie_with_pointers(machine: Machine, n: usize) -> Build {
        let mut b = tiny_build();
        b.abi = match machine {
            Machine::Aarch64 => crate::badc_codegen::Target::LinuxAarch64.abi(),
            Machine::X86_64 => crate::badc_codegen::Target::LinuxX64.abi(),
        };
        b.data = vec![0; 8 * n];
        for i in 0..n {
            b.data_relocs.push(crate::badc_codegen::program::DataReloc {
                data_offset: 8 * i as u64,
                target_offset: 0,
                target_anchor: 0,
                target_sym: None,
            });
        }
        b
    }

    /// The `DT_*` entries of `.dynamic`, in order.
    fn dynamic_tags(bytes: &[u8]) -> Vec<(u64, u64)> {
        let off = section_file_off(bytes, ".dynamic").expect(".dynamic") as usize;
        let size = find_section(bytes, ".dynamic").unwrap().3 as usize;
        (0..size / 16)
            .map(|i| {
                (
                    read_u64(bytes, off + 16 * i),
                    read_u64(bytes, off + 16 * i + 8),
                )
            })
            .collect()
    }

    /// `--build-id`: a note the loader maps, whose descriptor is the SHA-1
    /// of the image with the descriptor zero.
    #[test]
    fn a_build_id_note_holds_the_image_digest() {
        type Digest = fn(&[u8]) -> Vec<u8>;
        let sha1: Digest = |b| super::super::sha1::sha1(b).to_vec();
        let fast: Digest = |b| super::super::xxh3::build_id_fast(b).to_vec();
        for machine in [Machine::Aarch64, Machine::X86_64] {
            for (style, len, digest) in [(BuildId::Sha1, 20, sha1), (BuildId::Fast, 8, fast)] {
                let mut b = pie_with_pointers(machine, 2);
                b.elf.build_id = style;
                let bytes = write(&tiny_program(), &b, machine).unwrap().image;
                let (sh_type, flags, addr, size, _) =
                    find_section(&bytes, ".note.gnu.build-id").expect("the note");
                assert_eq!(
                    (sh_type, flags & SHF_ALLOC, size),
                    (SHT_NOTE, SHF_ALLOC, 16 + len as u64)
                );
                let note = find_phdr(&bytes, PT_NOTE).expect("PT_NOTE");
                assert_eq!(read_u64(&bytes, note + 16), addr, "{machine:?}");
                let off = section_file_off(&bytes, ".note.gnu.build-id").unwrap() as usize;
                assert_eq!(bytes[off..off + 4], 4u32.to_le_bytes());
                assert_eq!(bytes[off + 4..off + 8], (len as u32).to_le_bytes());
                assert_eq!(&bytes[off + 8..off + 16], b"\x03\0\0\0GNU\0");
                let mut zeroed = bytes.clone();
                zeroed[off + 16..off + 16 + len].fill(0);
                assert_eq!(bytes[off + 16..off + 16 + len], digest(&zeroed));
                let again = write(&tiny_program(), &b, machine).unwrap().image;
                assert_eq!(
                    again, bytes,
                    "{machine:?} {style:?}: the same image, the same id"
                );
            }
        }
    }

    /// `-z pack-relative-relocs`: the aligned `R_*_RELATIVE` fixups leave
    /// `.rela.dyn` for `.relr.dyn`, whose words decode to exactly their
    /// slots, with the tags and the `GLIBC_ABI_DT_RELR` requirement glibc
    /// checks; `--no-apply-dynamic-relocs` zeroes a slot RELA fills and
    /// keeps a RELR slot's value, which RELR adds to.
    #[test]
    fn relative_relocations_pack_into_relr() {
        for machine in [Machine::Aarch64, Machine::X86_64] {
            let plain = write(&tiny_program(), &pie_with_pointers(machine, 5), machine)
                .unwrap()
                .image;
            let mut b = pie_with_pointers(machine, 5);
            b.elf.pack_relative_relocs = true;
            b.elf.no_apply_dynamic_relocs = true;
            let bytes = write(&tiny_program(), &b, machine).unwrap().image;
            let rela = |img: &[u8]| find_section(img, ".rela.dyn").unwrap().3;
            assert_eq!(
                rela(&plain) - rela(&bytes),
                5 * ELF64_RELA_SIZE,
                "{machine:?}"
            );
            let (sh_type, _, relr_addr, relr_size, _) =
                find_section(&bytes, ".relr.dyn").expect(".relr.dyn");
            assert_eq!(sh_type, SHT_RELR);
            let off = section_file_off(&bytes, ".relr.dyn").unwrap() as usize;
            let words: Vec<u64> = (0..relr_size as usize / 8)
                .map(|i| read_u64(&bytes, off + 8 * i))
                .collect();
            let data_addr = find_section(&bytes, ".data").unwrap().2;
            let slots: Vec<u64> = (0..5).map(|i| data_addr + 8 * i).collect();
            assert_eq!(super::super::relr::decode_relr(&words), slots);
            let tags = dynamic_tags(&bytes);
            for (tag, value) in [
                (DT_RELR, relr_addr),
                (DT_RELRSZ, relr_size),
                (DT_RELRENT, 8),
            ] {
                assert!(tags.contains(&(tag, value)), "{machine:?}: {tag:#x}");
            }
            let dynstr = section_file_off(&bytes, ".dynstr").unwrap() as usize;
            let dynstr_len = find_section(&bytes, ".dynstr").unwrap().3 as usize;
            let names = &bytes[dynstr..dynstr + dynstr_len];
            assert!(names.windows(17).any(|w| w == b"GLIBC_ABI_DT_RELR"));
            // The first slot names the first data byte, the value RELR adds
            // the load bias to.
            let slot = section_file_off(&bytes, ".data").unwrap() as usize;
            assert_eq!(read_u64(&bytes, slot), data_addr, "{machine:?}");
            let mut b = pie_with_pointers(machine, 1);
            b.elf.no_apply_dynamic_relocs = true;
            let bytes = write(&tiny_program(), &b, machine).unwrap().image;
            let slot = section_file_off(&bytes, ".data").unwrap() as usize;
            assert_eq!(read_u64(&bytes, slot), 0, "{machine:?}: RELA fills it");
        }
    }

    /// `-z max-page-size` aligns every load to the page it names, and `-z
    /// execstack` makes the stack executable.
    #[test]
    fn the_page_size_and_the_stack_follow_the_link_options() {
        let mut b = pie_with_pointers(Machine::X86_64, 1);
        b.elf.max_page_size = Some(0x1_0000);
        b.elf.exec_stack = true;
        let bytes = write(&tiny_program(), &b, Machine::X86_64).unwrap().image;
        let phoff = read_u64(&bytes, 32);
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;
        let loads: Vec<usize> = (0..phnum)
            .map(|i| (phoff + i * PROGRAM_HEADER_SIZE) as usize)
            .filter(|&ph| read_u32(&bytes, ph) == PT_LOAD)
            .collect();
        assert!(loads.len() >= 2);
        for ph in loads {
            let (off, vaddr, align) = (
                read_u64(&bytes, ph + 8),
                read_u64(&bytes, ph + 16),
                read_u64(&bytes, ph + 48),
            );
            assert_eq!(align, 0x1_0000);
            assert_eq!(off % align, vaddr % align, "load at {vaddr:#x}");
        }
        let stack = find_phdr(&bytes, PT_GNU_STACK).expect("PT_GNU_STACK");
        assert_eq!(read_u32(&bytes, stack + 4), PF_R | PF_W | PF_X);
    }

    /// Compile a `_Thread_local`-using program for Linux/aarch64, confirm a
    /// `PT_TLS` phdr is emitted, and check its `p_filesz` / `p_memsz` match
    /// `tls_init_size` / total TLS size.
    #[cfg(badc_aarch64)]
    #[test]
    fn thread_local_emits_well_formed_pt_tls_aarch64() {
        use crate::Compiler;
        let src = "_Thread_local int counter; _Thread_local int marker; \
             int main() { counter = 1; marker = 2; return counter + marker; }";
        let program = Compiler::with_target(
            crate::c5::tests::with_prelude(src),
            crate::badc_codegen::Target::LinuxAarch64,
        )
        .compile()
        .expect("compile");
        let build = super::super::lower_for(
            &program,
            crate::badc_codegen::Target::LinuxAarch64,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(&tiny_program(), &build, Machine::Aarch64)
            .expect("write ELF")
            .image;

        let phdr_off = find_phdr(&bytes, PT_TLS).expect("expected PT_TLS phdr");
        let p_flags = read_u32(&bytes, phdr_off + 4);
        let p_offset = read_u64(&bytes, phdr_off + 8);
        let p_filesz = read_u64(&bytes, phdr_off + 32);
        let p_memsz = read_u64(&bytes, phdr_off + 40);
        let p_align = read_u64(&bytes, phdr_off + 48);

        assert_eq!(p_flags, PF_R, "PT_TLS flags should be PF_R");
        assert_eq!(
            p_filesz, build.tls_init_size as u64,
            "PT_TLS p_filesz must equal .tdata size"
        );
        assert_eq!(
            p_memsz,
            build.tls_len() as u64,
            "PT_TLS p_memsz must equal .tdata + .tbss size"
        );
        assert_eq!(p_memsz, 8, "two int TLS vars => 8 bytes per thread");
        // Two ints: the image's alignment is the 8-byte placement boundary.
        assert_eq!(p_align, 8);
        // The TLS image must lie inside an rw PT_LOAD so the loader can
        // read .tdata as the per-thread initial image.
        let phoff = read_u64(&bytes, 32);
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;
        let mut covered = false;
        for i in 0..phnum {
            let off = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
            if read_u32(&bytes, off) != PT_LOAD {
                continue;
            }
            let p_off = read_u64(&bytes, off + 8);
            let p_fsz = read_u64(&bytes, off + 32);
            if p_offset >= p_off && p_offset + p_filesz <= p_off + p_fsz {
                covered = true;
                break;
            }
        }
        assert!(
            covered || p_filesz == 0,
            "PT_TLS image not covered by any PT_LOAD"
        );
    }

    /// x86_64 mirror of the aarch64 PT_TLS structural test.
    #[cfg(badc_x86_64)]
    #[test]
    fn thread_local_emits_well_formed_pt_tls_x86_64() {
        use crate::Compiler;
        let src = "_Thread_local int counter; \
             int main() { counter = 7; return counter; }";
        let program = Compiler::with_target(
            crate::c5::tests::with_prelude(src),
            crate::badc_codegen::Target::LinuxX64,
        )
        .compile()
        .expect("compile");
        let build = super::super::lower_for(
            &program,
            crate::badc_codegen::Target::LinuxX64,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(&tiny_program(), &build, Machine::X86_64)
            .expect("write ELF")
            .image;

        let phdr_off = find_phdr(&bytes, PT_TLS).expect("expected PT_TLS phdr");
        let p_filesz = read_u64(&bytes, phdr_off + 32);
        let p_memsz = read_u64(&bytes, phdr_off + 40);
        assert_eq!(
            p_filesz, build.tls_init_size as u64,
            "PT_TLS p_filesz must equal .tdata size"
        );
        assert_eq!(
            p_memsz,
            build.tls_len() as u64,
            "PT_TLS p_memsz must equal .tdata + .tbss size"
        );
        assert_eq!(p_memsz, 4, "single int TLS var => 4 bytes per thread");
    }

    /// `PT_TLS` takes the widest alignment among the thread-locals and
    /// starts on it, and the offsets the code bakes take the image size
    /// rounded up to it (x86_64) or the TCB reserve rounded up to it
    /// (aarch64), where the loader places the block.
    #[test]
    fn pt_tls_alignment_follows_the_widest_thread_local() {
        use super::super::ElfTpoffTarget;
        use crate::Compiler;
        let src = "typedef struct __attribute__((aligned(32))) { long a, b, c, d; } S32; \
             _Thread_local char c; _Thread_local S32 w; _Thread_local char d; \
             int main() { w.a = 1; c = 2; d = 3; return w.a + c + d; }";
        for (target, machine) in [
            (crate::badc_codegen::Target::LinuxX64, Machine::X86_64),
            (crate::badc_codegen::Target::LinuxAarch64, Machine::Aarch64),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let program = Compiler::with_target(crate::c5::tests::with_prelude(src), target)
                .compile()
                .expect("compile");
            let build = super::super::lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::default(),
            )
            .expect("lower");
            assert_eq!((build.tls_len(), build.tls_align), (65, 32));
            let bytes = write(&tiny_program(), &build, machine)
                .expect("write ELF")
                .image;
            let phdr_off = find_phdr(&bytes, PT_TLS).expect("expected PT_TLS phdr");
            let p_vaddr = read_u64(&bytes, phdr_off + 16);
            let p_memsz = read_u64(&bytes, phdr_off + 40);
            let p_align = read_u64(&bytes, phdr_off + 48);
            assert_eq!((p_memsz, p_align), (65, 32), "{machine:?}");
            assert_eq!(
                p_vaddr % 32,
                0,
                "{machine:?}: the template starts on p_align"
            );
            assert!(!build.elf_tpoff_fixups.is_empty());
            for f in &build.elf_tpoff_fixups {
                let ElfTpoffTarget::Local(off) = &f.target else {
                    panic!("every access is unit-local");
                };
                let at = f.imm_offset;
                let word = |o: usize| u32::from_le_bytes(build.text[o..o + 4].try_into().unwrap());
                match machine {
                    Machine::X86_64 => assert_eq!(
                        word(at) as i32 as i64,
                        *off as i64 - 96,
                        "x86_64: tp - roundup(65, 32) + offset"
                    ),
                    Machine::Aarch64 => assert_eq!(
                        (((word(at) >> 10) & 0xFFF) << 12) + ((word(at + 4) >> 10) & 0xFFF),
                        32 + *off as u32,
                        "aarch64: tp + roundup(16, 32) + offset"
                    ),
                }
            }
        }
    }

    /// The R+E and RW `PT_LOAD` segments must fall on separate
    /// max-page-size pages (4K x86_64, 64K aarch64) so the loader can set
    /// their permissions independently -- one unavoidable page at that
    /// boundary.
    #[test]
    fn executable_file_size_tracks_content_not_max_page() {
        use crate::Compiler;
        let src = "const char *g_msg = \"data-segment string literal for size accounting\"; \
             int main() { return g_msg[0]; }";
        for (machine, target, max_bytes) in [
            (
                Machine::X86_64,
                crate::badc_codegen::Target::LinuxX64,
                32 * 1024usize,
            ),
            (
                Machine::Aarch64,
                crate::badc_codegen::Target::LinuxAarch64,
                96 * 1024usize,
            ),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let program = Compiler::with_target(crate::c5::tests::with_prelude(src), target)
                .compile()
                .expect("compile");
            let build = super::super::lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::default(),
            )
            .expect("lower");
            let bytes = write(&tiny_program(), &build, machine)
                .expect("write ELF")
                .image;
            assert!(
                bytes.len() < max_bytes,
                "{machine:?} executable is {} bytes; a single page at the R+E/RW boundary plus a compact \
                 tail must keep it under {max_bytes} (rounding the file to the segment alignment twice \
                 would push it past ~130K)",
                bytes.len(),
            );
        }
    }

    /// Every `PT_LOAD` must advertise `p_align` equal to the arch
    /// max-page-size (64K on aarch64, 4K on x86_64), keep `p_vaddr`
    /// congruent to `p_offset` modulo it -- what the kernel's mmap of
    /// the file requires -- and claim no page another load claims, so
    /// the loader sets each one's permissions on its own. A placed
    /// image, which reaches the second load without a page of file
    /// padding, has to hold all three.
    #[test]
    fn pt_load_alignment_matches_max_page_size() {
        use crate::Compiler;
        let src = "int main() { return 0; }";
        let le16 = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
        let le32 = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let le64 = |b: &[u8], o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
        for (machine, target, want_align) in [
            (
                Machine::Aarch64,
                crate::badc_codegen::Target::LinuxAarch64,
                0x1_0000u64,
            ),
            (
                Machine::X86_64,
                crate::badc_codegen::Target::LinuxX64,
                0x1000u64,
            ),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let program = Compiler::with_target(crate::c5::tests::with_prelude(src), target)
                .compile()
                .expect("compile");
            let mut build = super::super::lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::default(),
            )
            .expect("lower");
            for form in [ExecForm::Pie, ExecForm::Placed] {
                let placed = form.placed();
                build.exec_form = form;
                let b = write(&tiny_program(), &build, machine)
                    .expect("write ELF")
                    .image;
                let (phoff, phentsize, phnum) = (
                    le64(&b, 0x20) as usize,
                    le16(&b, 0x36) as usize,
                    le16(&b, 0x38) as usize,
                );
                let mut pages: Vec<(u64, u64)> = Vec::new();
                for i in 0..phnum {
                    let ph = phoff + i * phentsize;
                    if le32(&b, ph) != PT_LOAD {
                        continue;
                    }
                    let (off, vaddr, memsz, align) = (
                        le64(&b, ph + 8),
                        le64(&b, ph + 16),
                        le64(&b, ph + 40),
                        le64(&b, ph + 48),
                    );
                    assert_eq!(
                        align, want_align,
                        "{machine:?} placed={placed}: PT_LOAD p_align must be the \
                         {want_align:#x} max-page-size",
                    );
                    assert_eq!(
                        vaddr % align,
                        off % align,
                        "{machine:?} placed={placed}: p_vaddr {vaddr:#x} must be congruent \
                         to p_offset {off:#x} modulo {align:#x}",
                    );
                    let page = (vaddr - vaddr % align, round_up(vaddr + memsz, align));
                    assert!(
                        pages.iter().all(|&(lo, hi)| page.1 <= lo || page.0 >= hi),
                        "{machine:?} placed={placed}: PT_LOAD pages [{:#x}, {:#x}) overlap \
                         {pages:x?}",
                        page.0,
                        page.1,
                    );
                    pages.push(page);
                }
                assert!(
                    pages.len() >= 2,
                    "{machine:?} placed={placed}: expected R+E and RW PT_LOADs, saw {}",
                    pages.len()
                );
            }
        }
    }

    /// C11 6.7.5: each data region, `.bss` past a TLS template included,
    /// starts on an alignment past the page, and so does its load's `p_align`,
    /// in a position-independent and a placed image; wider ones are refused.
    #[test]
    fn a_load_covers_the_alignment_of_the_data_it_holds() {
        const ALIGN: u64 = 0x2_0000;
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            let mut build = tiny_build();
            build.abi = target.abi();
            build.data = vec![1; 3 * ALIGN as usize];
            build.data_ro_len = ALIGN as usize;
            build.data_relro_len = 2 * ALIGN as usize;
            build.data_align = ALIGN as usize;
            build.bss_size = 4;
            build.tls_data = vec![7; 12];
            build.tls_init_size = 12;
            for form in [ExecForm::Pie, ExecForm::Placed] {
                build.exec_form = form;
                let b = write(&tiny_program(), &build, machine)
                    .expect("write ELF")
                    .image;
                let phoff = read_u64(&b, 32);
                let phnum = u16::from_le_bytes(b[56..58].try_into().unwrap()) as u64;
                let loads: Vec<(u64, u64, u64, u64)> = (0..phnum)
                    .map(|i| (phoff + i * PROGRAM_HEADER_SIZE) as usize)
                    .filter(|&p| read_u32(&b, p) == PT_LOAD)
                    .map(|p| {
                        let field = |at: usize| read_u64(&b, p + at);
                        (field(8), field(16), field(40), field(48))
                    })
                    .collect();
                for (off, vaddr, _, align) in &loads {
                    assert_eq!(vaddr % align, off % align, "{machine:?} {form:?}");
                }
                for name in [".rodata", ".data.rel.ro", ".data", ".bss"] {
                    let (_, _, at, _, sh_align) = find_section(&b, name)
                        .unwrap_or_else(|| panic!("{machine:?} {form:?}: no `{name}`"));
                    let what = format!("{machine:?} {form:?}: `{name}` at {at:#x}");
                    assert_eq!(sh_align % ALIGN, 0, "{what}");
                    assert_eq!(at % ALIGN, 0, "{what}");
                    let (_, _, _, align) = loads
                        .iter()
                        .find(|(_, vaddr, memsz, _)| (*vaddr..vaddr + memsz).contains(&at))
                        .unwrap_or_else(|| panic!("{what}: in no load"));
                    assert_eq!(align % ALIGN, 0, "{what}");
                }
            }
            build.data_align = 0x80_0000;
            let err = write(&tiny_program(), &build, machine).expect_err("past the base");
            assert!(
                err.to_string().contains("exceeds the 0x400000 boundary"),
                "{err}"
            );
        }
    }

    /// `DT_DEBUG` is the slot the loader writes its `r_debug` into, where a
    /// debugger finds the link map: an executable carries it in a load the
    /// loader can write, a shared object carries none.
    #[test]
    fn an_executable_gives_the_loader_its_debug_slot() {
        let exe = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        let entries = dynamic_entries(&exe);
        assert!(entries.contains(&(DT_DEBUG, 0)), "{entries:x?}");
        let at = find_phdr(&exe, PT_DYNAMIC).expect("PT_DYNAMIC");
        let slot = read_u64(&exe, at + 16)
            + (entries.iter().position(|e| e.0 == DT_DEBUG).unwrap() as u64) * ELF64_DYN_SIZE;
        let phoff = read_u64(&exe, 32);
        let phnum = u16::from_le_bytes(exe[56..58].try_into().unwrap()) as u64;
        let writable = (0..phnum).any(|i| {
            let p = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
            let (vaddr, memsz) = (read_u64(&exe, p + 16), read_u64(&exe, p + 40));
            read_u32(&exe, p) == PT_LOAD
                && read_u32(&exe, p + 4) & PF_W != 0
                && (vaddr..vaddr + memsz).contains(&slot)
        });
        assert!(writable, "DT_DEBUG at {slot:#x} lies in a writable load");
        let mut lib = tiny_build();
        lib.output_kind = crate::badc_codegen::OutputKind::SharedLibrary;
        let lib = write(&tiny_program(), &lib, Machine::Aarch64)
            .unwrap()
            .image;
        let entries = dynamic_entries(&lib);
        assert!(!entries.iter().any(|e| e.0 == DT_DEBUG), "{entries:x?}");
    }

    /// Shared-library output (`OutputKind::SharedLibrary`) flips `e_type`
    /// to `ET_DYN` and adds the `#pragma export(<name>)` symbols to
    /// `.dynsym` as `STB_GLOBAL | STT_FUNC` defined entries.
    #[test]
    fn shared_library_output_emits_et_dyn_with_exports() {
        use crate::Compiler;
        let src = "
            int answer() { return 42; }
            #pragma export(answer)
            int main() { return 0; }
        ";
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let program = Compiler::with_target(crate::c5::tests::with_prelude(src), target)
                .compile()
                .expect("compile");
            let build = super::super::lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::new().with_shared_library(),
            )
            .expect("lower");
            let bytes = write(&tiny_program(), &build, machine)
                .expect("write ELF")
                .image;

            let e_type = u16::from_le_bytes(bytes[16..18].try_into().unwrap());
            assert_eq!(e_type, ET_DYN, "{machine:?}: expected ET_DYN");

            let phoff = read_u64(&bytes, 32);
            let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;
            let mut dynsym_vmaddr = 0u64;
            let mut dynstr_vmaddr = 0u64;
            let mut load_min = u64::MAX;
            for i in 0..phnum {
                let off = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
                if read_u32(&bytes, off) == PT_LOAD {
                    load_min = load_min.min(read_u64(&bytes, off + 16));
                }
                if read_u32(&bytes, off) == PT_DYNAMIC {
                    let dyn_off = read_u64(&bytes, off + 8);
                    let dyn_sz = read_u64(&bytes, off + 32);
                    let mut p = dyn_off as usize;
                    while (p as u64) < dyn_off + dyn_sz {
                        let tag = read_u64(&bytes, p);
                        let val = read_u64(&bytes, p + 8);
                        if tag == DT_SYMTAB {
                            dynsym_vmaddr = val;
                        }
                        if tag == DT_STRTAB {
                            dynstr_vmaddr = val;
                        }
                        p += ELF64_DYN_SIZE as usize;
                    }
                }
            }
            assert!(dynsym_vmaddr > 0 && dynstr_vmaddr > 0);
            let dynstr_file_off = (dynstr_vmaddr - load_min) as usize;
            let dynstr_slice = &bytes[dynstr_file_off..];
            let mut found_export = false;
            for off in 0..dynstr_slice.len().saturating_sub(7) {
                if &dynstr_slice[off..off + 7] == b"answer\0" {
                    found_export = true;
                    break;
                }
            }
            assert!(found_export, "{machine:?}: `answer` missing from .dynstr");

            let dynsym_file_off = (dynsym_vmaddr - load_min) as usize;
            let last_sym_off =
                dynsym_file_off + (1 + build.imports.imports.len()) * ELF64_SYM_SIZE as usize;
            let sym: super::Elf64Sym = read_struct(&bytes, last_sym_off);
            assert_eq!(
                sym.st_info,
                (STB_GLOBAL << 4) | STT_FUNC,
                "{machine:?}: export symbol must be STB_GLOBAL | STT_FUNC"
            );
            assert!(
                sym.st_value > 0,
                "{machine:?}: export st_value must be the function VA"
            );
            // A code export must name its real section (.text), not the
            // .interp placeholder, so section-attributing tools classify it
            // correctly.
            let eh: super::Elf64Ehdr = read_struct(&bytes, 0);
            let shdr_at = |idx: u16| eh.e_shoff as usize + idx as usize * eh.e_shentsize as usize;
            let shstrtab: super::Elf64Shdr = read_struct(&bytes, shdr_at(eh.e_shstrndx));
            let sec: super::Elf64Shdr = read_struct(&bytes, shdr_at(sym.st_shndx));
            let name_start = shstrtab.sh_offset as usize + sec.sh_name as usize;
            let name_len = bytes[name_start..].iter().position(|&b| b == 0).unwrap();
            let sec_name = core::str::from_utf8(&bytes[name_start..name_start + name_len]).unwrap();
            assert_eq!(
                sec_name, ".text",
                "{machine:?}: code export st_shndx must name .text, got `{sec_name}`"
            );
        }
    }

    /// A section's `sh_offset`.
    fn section_file_off(bytes: &[u8], want: &str) -> Option<u64> {
        let eh: super::Elf64Ehdr = read_struct(bytes, 0);
        let shdr_at = |idx: u64| eh.e_shoff as usize + idx as usize * eh.e_shentsize as usize;
        let strtab: super::Elf64Shdr = read_struct(bytes, shdr_at(eh.e_shstrndx as u64));
        (0..eh.e_shnum as u64)
            .map(|i| read_struct::<super::Elf64Shdr>(bytes, shdr_at(i)))
            .find(|sh| {
                let at = strtab.sh_offset as usize + sh.sh_name as usize;
                let len = bytes[at..].iter().position(|&b| b == 0).unwrap();
                &bytes[at..at + len] == want.as_bytes()
            })
            .map(|sh| sh.sh_offset)
    }

    fn find_section(bytes: &[u8], want: &str) -> Option<(u32, u64, u64, u64, u64)> {
        let eh: super::Elf64Ehdr = read_struct(bytes, 0);
        let shdr_at = |idx: u64| eh.e_shoff as usize + idx as usize * eh.e_shentsize as usize;
        let strtab: super::Elf64Shdr = read_struct(bytes, shdr_at(eh.e_shstrndx as u64));
        for i in 0..eh.e_shnum as u64 {
            let sh: super::Elf64Shdr = read_struct(bytes, shdr_at(i));
            let name_start = strtab.sh_offset as usize + sh.sh_name as usize;
            let len = bytes[name_start..].iter().position(|&b| b == 0).unwrap();
            if core::str::from_utf8(&bytes[name_start..name_start + len]).unwrap() == want {
                return Some((
                    sh.sh_type,
                    sh.sh_flags,
                    sh.sh_addr,
                    sh.sh_size,
                    sh.sh_addralign,
                ));
            }
        }
        None
    }

    // The `.bss` writer path is arch-independent; tiny_build carries an
    // aarch64 text fixture, so the structural assertions run on aarch64
    // like the other tiny_build writer tests.
    #[test]
    fn bss_section_header_present_and_memsz_reserved() {
        use crate::badc_backend::object::elf_abi::SHT_NOBITS;
        let mut build = tiny_build();
        build.data = vec![1u8, 2, 3, 4, 5, 6, 7, 8];
        build.bss_size = 4096;
        let bytes = write(&tiny_program(), &build, Machine::Aarch64)
            .unwrap()
            .image;
        let (sh_type, sh_flags, sh_addr, sh_size, sh_align) =
            find_section(&bytes, ".bss").expect("`.bss` section header");
        assert_eq!(sh_type, SHT_NOBITS, ".bss must be SHT_NOBITS");
        assert_eq!(sh_flags & SHF_ALLOC, SHF_ALLOC, ".bss SHF_ALLOC");
        assert_eq!(sh_flags & SHF_WRITE, SHF_WRITE, ".bss SHF_WRITE");
        assert_eq!(sh_size, build.bss_size as u64, ".bss sh_size");
        assert!(
            sh_align > 0 && sh_addr % sh_align == 0,
            ".bss sh_addr {sh_addr:#x} not congruent to align {sh_align}"
        );

        assert_eq!(
            sh_align,
            crate::badc_codegen::layout::BSS_ALIGN_MIN as u64,
            ".bss sh_addralign"
        );

        // The rw PT_LOAD reserves the bss bytes past its file image
        // (p_memsz > p_filesz), through the end of `.bss`.
        let phoff = read_u64(&bytes, 32);
        let phnum = u16::from_le_bytes(bytes[56..58].try_into().unwrap()) as u64;
        let mut load = None;
        for i in 0..phnum {
            let off = (phoff + i * PROGRAM_HEADER_SIZE) as usize;
            if read_u32(&bytes, off) == PT_LOAD && read_u32(&bytes, off + 4) & PF_W != 0 {
                load = Some((
                    read_u64(&bytes, off + 16),
                    read_u64(&bytes, off + 32),
                    read_u64(&bytes, off + 40),
                ));
            }
        }
        let (vaddr, filesz, memsz) = load.expect("rw PT_LOAD");
        assert!(sh_addr >= vaddr + filesz, ".bss starts past the file image");
        assert_eq!(
            vaddr + memsz,
            sh_addr + sh_size,
            "rw PT_LOAD memsz must reach the end of .bss"
        );
    }

    /// The `.rela.dyn` entries, as `(r_offset, r_info, r_addend)`.
    fn rela_dyn(bytes: &[u8]) -> Vec<(u64, u64, i64)> {
        let off = section_file_off(bytes, ".rela.dyn").expect(".rela.dyn") as usize;
        let size = find_section(bytes, ".rela.dyn").unwrap().3 as usize;
        (0..size / 24)
            .map(|i| off + 24 * i)
            .map(|e| {
                (
                    read_u64(bytes, e),
                    read_u64(bytes, e + 8),
                    read_u64(bytes, e + 16) as i64,
                )
            })
            .collect()
    }

    /// A label past the last data byte of an image without `.bss` is
    /// placed against `.data`, the nearest section before it, not against
    /// the header after it.
    #[test]
    fn a_label_at_the_end_of_data_without_bss_is_placed_against_data() {
        use crate::Compiler;
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let src = "int answer(void) { return 42; }\n#pragma export(answer)\n";
            let program = Compiler::with_target(String::from(src), target)
                .compile()
                .expect("compile");
            let opts = crate::badc_codegen::NativeOptions::new().with_shared_library();
            let mut build = super::super::lower_for(&program, target, opts).expect("lower");
            build.bss_size = 0;
            build.image_symbols.push(crate::badc_codegen::ImageSymbol {
                name: String::from("data_end"),
                place: crate::badc_codegen::SymbolPlace::Data(build.data.len() as u64),
                size: 0,
                info: 0,
                other: 0,
            });
            let bytes = write(&tiny_program(), &build, machine).unwrap().image;
            assert!(find_section(&bytes, ".bss").is_none(), "{machine:?}: .bss");
            let data = section_index(&bytes, ".data").expect(".data");
            assert_eq!(symtab_shndx(&bytes, "data_end"), data, "{machine:?}");
        }
    }

    fn section_index(bytes: &[u8], want: &str) -> Option<u16> {
        let eh: super::Elf64Ehdr = read_struct(bytes, 0);
        let shdr_at = |idx: u64| eh.e_shoff as usize + idx as usize * eh.e_shentsize as usize;
        let strtab: super::Elf64Shdr = read_struct(bytes, shdr_at(eh.e_shstrndx as u64));
        (0..eh.e_shnum).find(|&i| {
            let sh: super::Elf64Shdr = read_struct(bytes, shdr_at(i as u64));
            let at = strtab.sh_offset as usize + sh.sh_name as usize;
            bytes[at..].split(|&b| b == 0).next() == Some(want.as_bytes())
        })
    }

    /// `st_shndx` of the first `.symtab` entry named `want`.
    fn symtab_shndx(bytes: &[u8], want: &str) -> u16 {
        let off = section_file_off(bytes, ".symtab").expect(".symtab") as usize;
        let size = find_section(bytes, ".symtab").unwrap().3 as usize;
        let strtab = section_file_off(bytes, ".strtab").expect(".strtab") as usize;
        (0..size / 24)
            .map(|i| off + 24 * i)
            .find(|&e| {
                let at = strtab + read_u32(bytes, e) as usize;
                bytes[at..].split(|&b| b == 0).next() == Some(want.as_bytes())
            })
            .map(|e| u16::from_le_bytes([bytes[e + 6], bytes[e + 7]]))
            .expect(want)
    }

    /// `st_value` of the first `.symtab` entry named `want`.
    fn symtab_value(bytes: &[u8], want: &str) -> u64 {
        let off = section_file_off(bytes, ".symtab").expect(".symtab") as usize;
        let size = find_section(bytes, ".symtab").unwrap().3 as usize;
        let strtab = section_file_off(bytes, ".strtab").expect(".strtab") as usize;
        (0..size / 24)
            .map(|i| off + 24 * i)
            .find(|&e| {
                let at = strtab + read_u32(bytes, e) as usize;
                bytes[at..].split(|&b| b == 0).next() == Some(want.as_bytes())
            })
            .map(|e| read_u64(bytes, e + 8))
            .expect(want)
    }

    /// A data slot naming an import takes a load-time relocation against the
    /// import's own symbol, with its addend, and no relative fixup.
    #[test]
    fn a_data_slot_naming_an_import_is_relocated_against_its_symbol() {
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            let mut b = tiny_build();
            b.abi = target.abi();
            b.data = vec![0; 24];
            b.data_import_binds
                .push(crate::badc_codegen::DataImportBind {
                    data_offset: 16,
                    import: 0,
                    addend: 8,
                });
            let bytes = write(&tiny_program(), &b, machine).unwrap().image;
            let slot = find_section(&bytes, ".data").expect(".data").2 + 16;
            let rela = rela_dyn(&bytes);
            let at_slot: Vec<_> = rela.iter().filter(|r| r.0 == slot).collect();
            assert_eq!(
                at_slot,
                [&(slot, (1 << 32) | r_symbolic(machine).0, 8)],
                "{machine:?}"
            );
        }
    }

    /// A canonical import publishes its stub as its `.dynsym` value; the stub
    /// branches through a `.got` slot of its own (`JUMP_SLOT`), and the
    /// import's `GLOB_DAT` slot stays for the address code reads.
    #[test]
    fn a_canonical_import_publishes_its_stub_and_branches_through_its_own_slot() {
        let ret = |machine| match machine {
            Machine::X86_64 => vec![0xc3; 16],
            Machine::Aarch64 => 0xd65f_03c0u32.to_le_bytes().repeat(4),
        };
        for (machine, target) in [
            (Machine::Aarch64, crate::badc_codegen::Target::LinuxAarch64),
            (Machine::X86_64, crate::badc_codegen::Target::LinuxX64),
        ] {
            let mut b = tiny_build();
            b.abi = target.abi();
            b.text = ret(machine);
            b.text.extend(match machine {
                Machine::X86_64 => vec![0xff, 0x25, 0, 0, 0, 0],
                Machine::Aarch64 => [0x9000_0010u32, 0xf940_0210, 0xd61f_0200]
                    .iter()
                    .flat_map(|w| w.to_le_bytes())
                    .collect(),
            });
            b.plt_trampoline_offsets = vec![Some(16)];
            b.got_fixups.push(crate::badc_codegen::GotFixup {
                instr_offset: 16,
                part: AddrPart::Whole,
                import_index: 0,
                is_data_load: false,
            });
            b.canonical_imports = vec![0];
            let bytes = write(&tiny_program(), &b, machine).unwrap().image;
            let stub = symtab_value(&bytes, "exit");
            let dynsym = section_file_off(&bytes, ".dynsym").expect(".dynsym") as usize;
            assert_eq!(read_u64(&bytes, dynsym + 24 + 8), stub, "{machine:?}");
            let (_, _, got, got_size, _) = find_section(&bytes, ".got").expect(".got");
            assert_eq!(got_size, 16, "{machine:?}");
            let rela = rela_dyn(&bytes);
            for want in [
                (got, r_got_slot(machine, ImportKind::Function)),
                (got + 8, r_symbolic(machine).1),
            ] {
                assert!(
                    rela.contains(&(want.0, (1 << 32) | want.1, 0)),
                    "{machine:?}: {rela:x?}"
                );
            }
            let (_, _, text, _, _) = find_section(&bytes, ".text").expect(".text");
            let at = section_file_off(&bytes, ".text").unwrap() as usize + (stub - text) as usize;
            let word = |k: usize| read_u32(&bytes, at + 4 * k) as u64;
            let slot = match machine {
                Machine::X86_64 => {
                    let disp = read_u32(&bytes, at + 2) as i32 as i64;
                    (stub as i64 + 6 + disp) as u64
                }
                Machine::Aarch64 => {
                    let pages = ((word(0) >> 29) & 3) | ((word(0) >> 5) & 0x7ffff) << 2;
                    (stub & !0xfff) + (pages << 12) + ((word(1) >> 10) & 0xfff) * 8
                }
            };
            assert_eq!(slot, got + 8, "{machine:?}: the stub reads its own slot");
        }
    }

    #[test]
    fn no_bss_section_header_when_bss_empty() {
        let bytes = write(&tiny_program(), &tiny_build(), Machine::Aarch64)
            .unwrap()
            .image;
        assert!(
            find_section(&bytes, ".bss").is_none(),
            "no .bss section header when bss_size == 0"
        );
    }
}
