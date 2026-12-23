//! ELF64 image writer for Linux aarch64 and x86_64: a PIE (`ET_DYN`), a
//! shared object, or an executable placed at its link address (`ET_EXEC`,
//! `-no-pie` and `--freestanding`). The dynamic tables are present when the
//! loader has work in the image: a position-independent placement, or a
//! shared-library binding; an executable among them also names the loader
//! in `PT_INTERP`. An `ET_DYN` image is linked at 0.

use crate::badc_backend::object::elf_abi::{
    DT_BIND_NOW, DT_DEBUG, DT_FINI_ARRAY, DT_FINI_ARRAYSZ, DT_FLAGS, DT_FLAGS_1, DT_HASH,
    DT_INIT_ARRAY, DT_INIT_ARRAYSZ, DT_NEEDED, DT_NULL, DT_RELA, DT_RELAENT, DT_RELASZ, DT_RELR,
    DT_RELRENT, DT_RELRSZ, DT_STRSZ, DT_STRTAB, DT_SYMBOLIC, DT_SYMENT, DT_SYMTAB, DT_VERSYM,
    ELF64_DYN_SIZE, ELFOSABI_GNU, EM_AARCH64, EM_X86_64, ET_DYN, ET_EXEC, EV_CURRENT, PF_R, PF_W,
    PF_X, PT_DYNAMIC, PT_GNU_EH_FRAME, PT_GNU_RELRO, PT_GNU_STACK, PT_INTERP, PT_LOAD, PT_NOTE,
    PT_PHDR, PT_TLS, SHF_ALLOC, SHF_EXECINSTR, SHF_INFO_LINK, SHF_MERGE, SHF_STRINGS, SHF_TLS,
    SHF_WRITE, SHN_ABS, SHN_UNDEF, SHT_DYNAMIC, SHT_DYNSYM, SHT_GNU_VERNEED, SHT_GNU_VERSYM,
    SHT_HASH, SHT_NOBITS, SHT_NOTE, SHT_PROGBITS, SHT_RELA, SHT_RELR, SHT_STRTAB, SHT_SYMTAB,
    STB_GLOBAL, STB_GNU_UNIQUE, STB_LOCAL, STB_WEAK, STT_FUNC, STT_OBJECT, STT_SECTION, STT_TLS,
    STV_PROTECTED, VER_NDX_GLOBAL,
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
/// initial stack pointer and the image-base offset into the first two
/// argument registers and calls `__c5_entry`.
fn entry_adapter_len(machine: Machine) -> u64 {
    match machine {
        Machine::X86_64 => 17,
        Machine::Aarch64 => 24,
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
            aarch64::put(code, aarch64::enc_movz(Reg(29), 0, 0));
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
type DynstrTables = (Vec<u8>, Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>);

fn build_dynstr(
    imports: &super::ResolvedImports,
    export_names: &[&str],
    copy_relocs: &[super::CopyRelocReq],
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
    let mut entries: Vec<(u64, u64)> = alloc::vec![
        (DT_HASH, info.hash_vmaddr),
        (DT_STRTAB, info.strtab_vmaddr),
        (DT_SYMTAB, info.symtab_vmaddr),
        (DT_STRSZ, info.strtab_size),
        (DT_SYMENT, ELF64_SYM_SIZE),
    ];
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

/// Patch an `adrp Xd, page; ldr Xd, [Xd, #imm12]` pair so it loads the
/// value at `target_vmaddr` -- here the address of a libc symbol that the
/// loader has written into .got.
fn patch_adrp_ldr(
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    part: AddrPart,
    label: &str,
) -> Result<(), C5Error> {
    aarch64::patch::patch_slot(
        out,
        code.file_at(instr_offset_in_code),
        code.vmaddr_at(instr_offset_in_code) as i64,
        target_vmaddr as i64,
        aarch64::patch::SlotWidth::W64,
        part,
    )
    .map_err(|e| C5Error::internal(e.describe(&format!("ELF: {label}"))))
}

/// Per-machine dispatch for "load an absolute address into the
/// accumulator". aarch64 uses an `adrp + add` pair; x86_64 uses a single
/// `lea r13, [rip + disp32]`.
fn patch_addr_load(
    machine: Machine,
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    part: AddrPart,
    label: &str,
) -> Result<(), C5Error> {
    match machine {
        Machine::Aarch64 => {
            patch_adrp_add(out, code, instr_offset_in_code, target_vmaddr, part, label)
        }
        Machine::X86_64 => {
            let field = crate::badc_codegen::x86_disp32_field(instr_offset_in_code, part, label)?;
            patch_rip_disp32(out, code, field, target_vmaddr, label)
        }
    }
}

/// Per-machine dispatch for "call a libc function whose address lives in
/// the GOT". aarch64 emits adrp+ldr+blr -- patch the adrp+ldr immediates.
/// x86_64 emits `call qword [rip + disp32]` -- patch the disp32.
fn patch_got_call(
    machine: Machine,
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    part: AddrPart,
    label: &str,
) -> Result<(), C5Error> {
    match machine {
        Machine::Aarch64 => {
            patch_adrp_ldr(out, code, instr_offset_in_code, target_vmaddr, part, label)
        }
        Machine::X86_64 => {
            crate::badc_codegen::require_whole_addr(part, label)?;
            patch_call_qword_rip32(out, code, instr_offset_in_code, target_vmaddr, label)
        }
    }
}

/// Patch the disp32 field of `call qword [rip + disp32]` so the loaded
/// pointer is at `target_vmaddr`.
fn patch_call_qword_rip32(
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    label: &str,
) -> Result<(), C5Error> {
    let call_len = x86_64::CALL_QWORD_RIP32_LEN as u64;
    let instr_vmaddr = code.vmaddr_at(instr_offset_in_code);
    let after = instr_vmaddr + call_len;
    let delta = target_vmaddr as i64 - after as i64;
    if !(i32::MIN as i64..=i32::MAX as i64).contains(&delta) {
        return Err(super::image::out_of_reach("ELF", label, delta));
    }
    let disp32 = delta as i32;
    let disp_file_off = code.file_at(instr_offset_in_code + call_len - 4);
    out[disp_file_off..disp_file_off + 4].copy_from_slice(&disp32.to_le_bytes());
    Ok(())
}

/// Patch the rip-relative displacement at `field` so its operand names
/// `target_vmaddr`.
fn patch_rip_disp32(
    out: &mut [u8],
    code: CodePlacement,
    field: u64,
    target_vmaddr: u64,
    label: &str,
) -> Result<(), C5Error> {
    let after = code.vmaddr_at(field) + 4;
    let delta = target_vmaddr as i64 - after as i64;
    if !(i32::MIN as i64..=i32::MAX as i64).contains(&delta) {
        return Err(super::image::out_of_reach("ELF", label, delta));
    }
    let disp32 = delta as i32;
    let disp_file_off = code.file_at(field);
    out[disp_file_off..disp_file_off + 4].copy_from_slice(&disp32.to_le_bytes());
    Ok(())
}

/// Patch a data-import GOT reference so it loads the import's address from
/// its GOT slot at `slot_vmaddr`.
fn patch_got_data_load(
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    slot_vmaddr: u64,
    label: &str,
) -> Result<(), C5Error> {
    let opcode_off = code.file_at(instr_offset_in_code + 1);
    if out[opcode_off] != 0x8D && out[opcode_off] != 0x8B {
        return Err(C5Error::internal(format!(
            "ELF: {label} expected lea 0x8D or mov 0x8B at file+{opcode_off:#x}, found {:#04x}",
            out[opcode_off],
        )));
    }
    out[opcode_off] = 0x8B;
    patch_rip_disp32(out, code, instr_offset_in_code + 3, slot_vmaddr, label)
}

/// Patch the fields `part` names so the reference computes `target_vmaddr`.
fn patch_adrp_add(
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    part: AddrPart,
    label: &str,
) -> Result<(), C5Error> {
    aarch64::patch::patch_addr(
        out,
        code.file_at(instr_offset_in_code),
        code.vmaddr_at(instr_offset_in_code) as i64,
        target_vmaddr as i64,
        part,
    )
    .map_err(|e| C5Error::internal(e.describe(&format!("ELF: {label}"))))
}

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

    /// `.got` slots: one per import, then one per canonical import's stub.
    fn n_got_slots(&self) -> usize {
        self.n_imports + self.build.canonical_imports.len()
    }

    /// The `.got` word a thread-local entry starts at, past the import slots.
    fn tls_got_word(&self, entry: usize) -> usize {
        let before = self.build.tls_got[..entry].iter();
        self.n_got_slots() + before.map(|e| e.kind.words()).sum::<usize>()
    }

    fn n_tls_got_words(&self) -> usize {
        self.tls_got_word(self.build.tls_got.len()) - self.n_got_slots()
    }

    /// The TLS dynamic relocations filling the thread-local entries, and the
    /// words the link fills: a general-dynamic entry's offset into this
    /// module's block. A variable of this module takes symbol 0, which the
    /// loader resolves against the module itself.
    fn tls_got_relocs(&self) -> TlsGotFill {
        use crate::badc_codegen::{TlsGotKind as K, TlsGotTarget as T};
        let (dtpmod, dtpoff, tpoff, desc): (u32, u32, u32, u32) = match self.machine {
            Machine::X86_64 => (
                R_X86_64_DTPMOD64,
                R_X86_64_DTPOFF64,
                R_X86_64_TPOFF64,
                R_X86_64_TLSDESC,
            ),
            Machine::Aarch64 => (
                R_AARCH64_TLS_DTPMOD64,
                R_AARCH64_TLS_DTPREL64,
                R_AARCH64_TLS_TPREL64,
                R_AARCH64_TLSDESC,
            ),
        };
        let (mut relocs, mut words) = (Vec::new(), Vec::new());
        for (i, e) in self.build.tls_got.iter().enumerate() {
            let w = self.tls_got_word(i);
            let (sym, off) = match e.target {
                T::Local(off) => (0u64, off),
                T::Import(idx) => (idx as u64 + 1, 0),
            };
            let info = |rtype: u32| (sym << 32) | u64::from(rtype);
            match e.kind {
                K::Descriptor => relocs.push((w, info(desc), off as i64)),
                K::TpOffset => relocs.push((w, info(tpoff), off as i64)),
                K::Module => relocs.push((w, u64::from(dtpmod), 0)),
                K::ModuleOffset => {
                    relocs.push((w, info(dtpmod), 0));
                    match e.target {
                        T::Local(_) => words.push((w + 1, off)),
                        T::Import(_) => relocs.push((w + 1, info(dtpoff), 0)),
                    }
                }
            }
        }
        (relocs, words)
    }

    /// The `.got` slot index the site at `fx` reads: a canonical import's
    /// stub branches through its own slot.
    fn got_slot(&self, fx: &crate::badc_codegen::GotFixup) -> usize {
        let build = self.build;
        let stub = build
            .plt_trampoline_offsets
            .get(fx.import_index)
            .copied()
            .flatten();
        match build.canonical_imports.binary_search(&fx.import_index) {
            Ok(k) if stub == Some(fx.instr_offset) => self.n_imports + k,
            _ => fx.import_index,
        }
    }

    /// The defined `.dynsym` entries.
    fn collect_exports(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let mut exports: Vec<ElfExport> = build
            .dynamic_exports
            .iter()
            .map(|d| ElfExport {
                name: d.name.clone(),
                section: d.section,
                offset: d.offset,
                size: d.size,
                is_object: d.is_object,
                weak: d.weak,
            })
            .collect();
        let exported_names: alloc::collections::BTreeSet<String> =
            exports.iter().map(|e| e.name.clone()).collect();
        let text_bounds = text_boundaries(build);
        for exp in &build.exports {
            if exported_names.contains(exp.name.as_str()) {
                continue;
            }
            let native_off = build
                .pc_to_native
                .get(exp.ent_pc)
                .copied()
                .unwrap_or(usize::MAX);
            if native_off == usize::MAX {
                return Err(Self::internal(format!(
                    "ELF: exported function `{}` (bc PC {}) doesn't \
                 align with any native instruction",
                    exp.name, exp.ent_pc
                )));
            }
            exports.push(ElfExport {
                name: exp.name.clone(),
                section: super::DynamicExportSection::Text,
                offset: native_off as u64,
                size: text_body_len(&text_bounds, native_off as u64),
                is_object: false,
                weak: false,
            });
        }
        for &i in &build.preemptible_imports {
            let name = &build.imports.imports[i].real_symbol;
            let Some(at) = exports.iter().position(|e| e.name == *name) else {
                return Err(Self::internal(format!(
                    "ELF: preemptible import `{name}` is not among the exports"
                )));
            };
            self.defined_imports.push((i, exports.remove(at)));
        }
        self.exports = exports;
        Ok(())
    }

    /// `.dynstr`, the placeholder `.dynsym` (the byte count is what the
    /// layout needs; addresses and section indices are filled in at
    /// emission) and `.hash`, which covers every `.dynsym` entry in table
    /// order: imports, then exports, then the copy-relocation targets, or
    /// `dlsym` and the loader's COPY lookup miss the names past the
    /// imports.
    fn build_dynamic_tables(&mut self) {
        let build = self.build;
        // A freestanding executable takes the loader only for what it binds;
        // with no loader its exports have no reader, as in a static link.
        let exports_need_loader =
            !self.exports.is_empty() && build.exec_form != ExecForm::Freestanding;
        self.loader_tables = self.emit_dyn
            || self.n_imports > 0
            || !build.copy_relocs.is_empty()
            || exports_need_loader;
        if !self.loader_tables {
            return;
        }
        let export_names: Vec<&str> = self.exports.iter().map(|e| e.name.as_str()).collect();
        let (dynstr, name_offsets, lib_strtab_offsets, export_name_offsets, copy_name_offsets) =
            build_dynstr(&build.imports, &export_names, &build.copy_relocs);
        let import_kinds: Vec<ImportKind> = build.imports.imports.iter().map(|i| i.kind).collect();
        let copy_sizes: Vec<u64> = build.copy_relocs.iter().map(|cr| cr.size).collect();
        let copy_is_bss: Vec<bool> = build.copy_relocs.iter().map(|cr| cr.is_bss).collect();
        let copy_addrs_placeholder: Vec<u64> = vec![0; build.copy_relocs.len()];
        let exports_placeholder: Vec<DynsymExport> = export_name_offsets
            .iter()
            .map(|&name_off| DynsymExport {
                name_off,
                addr: 0,
                size: 0,
                st_info: 0,
                st_other: 0,
                shndx: 0,
            })
            .collect();
        let dynsym = build_dynsym(
            &name_offsets,
            &import_kinds,
            &[],
            &[],
            &exports_placeholder,
            &DynsymCopyTargets {
                name_offsets: &copy_name_offsets,
                addrs: &copy_addrs_placeholder,
                sizes: &copy_sizes,
                is_bss: &copy_is_bss,
                data_shndx: 0,
                bss_shndx: 0,
            },
        );
        let mut hash_name_offsets: Vec<u32> = Vec::with_capacity(
            name_offsets.len() + export_name_offsets.len() + copy_name_offsets.len(),
        );
        hash_name_offsets.extend_from_slice(&name_offsets);
        hash_name_offsets.extend_from_slice(&export_name_offsets);
        hash_name_offsets.extend_from_slice(&copy_name_offsets);
        let hash = build_hash(&hash_name_offsets, &dynstr);
        self.dynamic = DynTables {
            dynstr,
            name_offsets,
            lib_strtab_offsets,
            export_name_offsets,
            copy_name_offsets,
            import_kinds,
            copy_sizes,
            copy_is_bss,
            dynsym,
            hash,
            ..DynTables::default()
        };
    }

    /// GNU symbol-version requirements.
    fn build_version_tables(&mut self) {
        let build = self.build;
        let interpreted = self.interpreted();
        let import_version_reqs =
            resolve_import_version_reqs(&build.imports, &build.copy_relocs, self.machine);
        let mut import_versym: Vec<u16> = alloc::vec![VER_NDX_GLOBAL; import_version_reqs.len()];
        let mut verneed_groups: Vec<VerneedGroup> = Vec::new();
        let mut version_str_off: alloc::collections::BTreeMap<String, u32> =
            alloc::collections::BTreeMap::new();
        let mut next_ver_index: u16 = VER_NDX_FIRST;
        // A loader that cannot apply DT_RELR must refuse the image, which a
        // requirement on the C library's GLIBC_ABI_DT_RELR makes it do;
        // without the library among the needs, the fixups stay in RELA.
        let libc = build
            .imports
            .dylibs
            .iter()
            .position(|d| d.path == "libc.so.6");
        self.relr = build.elf.pack_relative_relocs
            && self.emit_dyn
            && libc.is_some()
            && self.n_relative_sites() > 0;
        let relr_req = self.relr.then(|| {
            let soname = &build.imports.dylibs[libc.unwrap_or(0)].path;
            (soname.clone(), String::from(GLIBC_ABI_DT_RELR))
        });
        let dynamic = &mut self.dynamic;
        let reqs = (import_version_reqs.iter().map(Option::as_ref))
            .chain(core::iter::once(relr_req.as_ref()));
        for (i, req) in reqs.enumerate() {
            let Some((soname, version)) = req else {
                continue;
            };
            let Some(dyl_idx) = build.imports.dylibs.iter().position(|d| &d.path == soname) else {
                continue;
            };
            let Some(&soname_off) = dynamic.lib_strtab_offsets.get(dyl_idx) else {
                continue;
            };
            let dynstr = &mut dynamic.dynstr;
            let ver_off = *version_str_off.entry(version.clone()).or_insert_with(|| {
                let off = dynstr.len() as u32;
                dynstr.extend_from_slice(version.as_bytes());
                dynstr.push(0);
                off
            });
            let group = match verneed_groups.iter_mut().find(|(s, _)| *s == soname_off) {
                Some(g) => g,
                None => {
                    verneed_groups.push((soname_off, Vec::new()));
                    verneed_groups.last_mut().unwrap()
                }
            };
            let idx = match group.1.iter().find(|(o, _, _)| *o == ver_off) {
                Some((_, _, idx)) => *idx,
                None => {
                    let idx = next_ver_index;
                    next_ver_index += 1;
                    group.1.push((ver_off, elf_hash(version.as_bytes()), idx));
                    idx
                }
            };
            if let Some(slot) = import_versym.get_mut(i) {
                *slot = idx;
            }
        }
        // Re-pad `.dynstr` so the sections laid out from its length stay
        // congruent with their claimed alignment.
        while !dynamic.dynstr.len().is_multiple_of(8) {
            dynamic.dynstr.push(0);
        }
        let has_versions = !verneed_groups.is_empty();
        dynamic.text_shndx = SectionPlan::prefix(
            self.loader_tables,
            interpreted,
            has_versions,
            build.elf.build_id != BuildId::None,
            self.relr,
        )
        .index_of(Sec::Text)
            + build.named_code_sections.len() as u16;
        if has_versions {
            let total_dynsym = 1
                + dynamic.name_offsets.len()
                + dynamic.export_name_offsets.len()
                + dynamic.copy_name_offsets.len();
            let mut versym: Vec<u8> = Vec::with_capacity(total_dynsym * 2);
            // `.dynsym` holds the imports, the exports, then the copies.
            let (imported, copied) = import_versym.split_at(self.n_imports);
            let exported = dynamic.export_name_offsets.len();
            let versions = (core::iter::once(&0).chain(imported))
                .chain(core::iter::repeat_n(&VER_NDX_GLOBAL, exported))
                .chain(copied);
            for v in versions {
                versym.extend_from_slice(&v.to_le_bytes());
            }
            let mut verneed: Vec<u8> = Vec::new();
            for (gi, (soname_off, auxes)) in verneed_groups.iter().enumerate() {
                let vn_next: u32 = if gi + 1 == verneed_groups.len() {
                    0
                } else {
                    (16 + auxes.len() * 16) as u32
                };
                verneed.extend_from_slice(&1u16.to_le_bytes()); // vn_version
                verneed.extend_from_slice(&(auxes.len() as u16).to_le_bytes()); // vn_cnt
                verneed.extend_from_slice(&soname_off.to_le_bytes()); // vn_file
                verneed.extend_from_slice(&16u32.to_le_bytes()); // vn_aux
                verneed.extend_from_slice(&vn_next.to_le_bytes()); // vn_next
                for (ai, (ver_off, hash, ver_index)) in auxes.iter().enumerate() {
                    let vna_next: u32 = if ai + 1 == auxes.len() { 0 } else { 16 };
                    verneed.extend_from_slice(&hash.to_le_bytes()); // vna_hash
                    verneed.extend_from_slice(&0u16.to_le_bytes()); // vna_flags
                    verneed.extend_from_slice(&ver_index.to_le_bytes()); // vna_other
                    verneed.extend_from_slice(&ver_off.to_le_bytes()); // vna_name
                    verneed.extend_from_slice(&vna_next.to_le_bytes()); // vna_next
                }
            }
            dynamic.gnu_version = versym;
            dynamic.gnu_version_r = verneed;
        }
        dynamic.import_versym = import_versym;
        dynamic.verneed_groups = verneed_groups;
        dynamic.has_versions = has_versions;
        if interpreted {
            let mut interp = interp_path(self.machine).as_bytes().to_vec();
            interp.push(0);
            while !interp.len().is_multiple_of(8) {
                interp.push(0);
            }
            dynamic.interp = interp;
        }
    }

    /// The segment layout. Under `DT_RELR` the packed size depends on the
    /// fixups' addresses and the addresses on the sizes before them, so the
    /// layout repeats until the words and the RELA remainder it assumed are
    /// the ones it yields; a shift of whole pages leaves both unchanged.
    fn lay_out(&mut self) -> Result<(), C5Error> {
        for _ in 0..4 {
            self.layout_text_segment();
            self.layout_data_segments()?;
            if !self.relr {
                return Ok(());
            }
            let sites = self.relative_sites()?;
            let mut addrs: Vec<u64> = sites.iter().map(|s| s.at).filter(|a| a % 8 == 0).collect();
            addrs.sort_unstable();
            let words = super::relr::encode_relr(&addrs, 8);
            let n_rela = sites.len() - addrs.len();
            let stable = words.len() == self.relr_words.len() && n_rela == self.n_rela_relative;
            self.relr_words = words;
            self.n_rela_relative = n_rela;
            if stable {
                return Ok(());
            }
        }
        Err(Self::internal(String::from(
            "ELF image: the DT_RELR layout did not settle",
        )))
    }

    /// How many load-time `R_*_RELATIVE` fixups the image needs.
    fn n_relative_sites(&self) -> usize {
        let build = self.build;
        if !self.emit_dyn {
            return 0;
        }
        build.data_relocs.len()
            + build.code_relocs.len()
            + build.label_relocs.len()
            + build.tls_data_relocs.len()
            + build.tls_code_relocs.len()
    }

    /// The load-time `R_*_RELATIVE` fixups at the current layout: every
    /// internal absolute pointer in static data and in the TLS template,
    /// the latter sited at the template so the per-thread copies are made
    /// from relocated bytes.
    fn relative_sites(&self) -> Result<Vec<RelativeSite>, C5Error> {
        let build = self.build;
        let mut sites = Vec::with_capacity(self.n_relative_sites());
        if !self.emit_dyn {
            return Ok(sites);
        }
        let data = |off: u64, addend: u64| RelativeSite {
            at: self.data_off_to_vaddr(off),
            addend,
            slot: RelativeSlot::Data(off),
        };
        for r in &build.data_relocs {
            let addend = self
                .data_off_to_vaddr(r.target_anchor)
                .wrapping_add(r.target_offset.wrapping_sub(r.target_anchor));
            sites.push(data(r.data_offset, addend));
        }
        for r in &build.code_relocs {
            let ent_pc = r.target_ent_pc as usize;
            let Some(native_off) = build.native_entry(ent_pc) else {
                return Err(C5Error::internal(format!(
                    "ELF: code reloc references missing ent_pc {ent_pc}"
                )));
            };
            let at = (self.text_vmaddr() + native_off as u64).wrapping_add_signed(r.addend);
            sites.push(data(r.data_offset, at));
        }
        for r in &build.label_relocs {
            sites.push(data(r.data_offset, self.text_vmaddr() + r.text_offset));
        }
        let tdata_vmaddr = self.va(self.seg.tdata_off);
        for (off, absolute) in self.tls_reloc_sites()? {
            sites.push(RelativeSite {
                at: tdata_vmaddr + off as u64,
                addend: absolute,
                slot: RelativeSlot::Tls(off as u64),
            });
        }
        Ok(sites)
    }

    /// Whether a fixup goes to `.relr.dyn`.
    fn in_relr(&self, site: &RelativeSite) -> bool {
        self.relr && site.at.is_multiple_of(8)
    }

    /// The r-x segment: header, program headers, `.interp`, `.dynsym`,
    /// `.dynstr`, `.hash`, the version sections when any import carries a
    /// requirement, `.rela.dyn`, then the code blob (`_start` stub,
    /// alignment pad, `build.text`) at the alignment its input sections
    /// claim.
    fn layout_text_segment(&mut self) {
        let build = self.build;
        let machine = self.machine;
        let placed = self.placed();
        let interpreted = self.interpreted();
        // A position-independent image turns each internal absolute pointer
        // in static data into an R_*_RELATIVE fixup so it tracks the load
        // base; under `DT_RELR` the aligned ones move to `.relr.dyn`.
        let n_relative = if self.relr {
            self.n_rela_relative
        } else {
            self.n_relative_sites()
        };
        let relr_size = self.relr_words.len() as u64 * 8;
        let n_got_slots = self.n_got_slots() as u64;
        let n_tls_relocs = self.tls_got_relocs().0.len() as u64;
        let dynamic = &self.dynamic;
        let seg = &mut self.seg;
        seg.has_tls = build.tls_len() > 0;
        seg.ro_len = build.data_ro_len.min(build.data.len()) as u64;
        seg.relro_total = build
            .data_relro_len
            .clamp(build.data_ro_len, build.data.len()) as u64;
        seg.relro_size = seg.relro_total - seg.ro_len;
        let relro = seg.ro_len..seg.relro_total;
        let loader_writes_relro = (build.data_relocs.iter().map(|r| r.data_offset))
            .chain(build.code_relocs.iter().map(|r| r.data_offset))
            .chain(build.label_relocs.iter().map(|r| r.data_offset))
            .chain(build.data_import_binds.iter().map(|b| b.data_offset))
            .any(|off| relro.contains(&off));
        seg.relro_ro = placed || (seg.relro_size > 0 && !loader_writes_relro);
        seg.jt_len = build.rodata.bytes.len() as u64;
        seg.jt_off = if seg.jt_len > 0 {
            round_up(seg.ro_len, 8)
        } else {
            seg.ro_len
        };
        seg.rodata_len = seg.jt_off + seg.jt_len;
        seg.eh_hdr_len = eh_frame_hdr_len(build);
        seg.eh_hdr_off = round_up(seg.rodata_len, 4);
        seg.ro_total = if seg.eh_hdr_len > 0 {
            seg.eh_hdr_off + seg.eh_hdr_len
        } else {
            seg.rodata_len
        };
        seg.has_rodata = seg.ro_total > 0 || (seg.relro_ro && seg.relro_size > 0);
        seg.n_program_headers = N_BASE_PROGRAM_HEADERS
            + if self.loader_tables {
                N_LOADER_PROGRAM_HEADERS
            } else {
                0
            }
            + if interpreted {
                N_INTERP_PROGRAM_HEADERS
            } else {
                0
            }
            + if seg.has_tls { 1 } else { 0 }
            + if seg.has_rodata && !placed { 1 } else { 0 }
            + u64::from(seg.eh_hdr_len > 0);
        let note_len = build.elf.build_id.note_len() as u64;
        seg.n_program_headers += u64::from(note_len > 0);
        seg.phoff = ELF_HEADER_SIZE;
        seg.phsize = seg.n_program_headers * PROGRAM_HEADER_SIZE;
        seg.note_off = seg.phoff + seg.phsize;
        seg.interp_off = if note_len > 0 {
            round_up(seg.note_off + note_len, 8)
        } else {
            seg.note_off
        };
        seg.dynsym_off = seg.interp_off + dynamic.interp.len() as u64;
        seg.dynstr_off = seg.dynsym_off + dynamic.dynsym.len() as u64;
        seg.hash_off = seg.dynstr_off + dynamic.dynstr.len() as u64;
        let after_hash = seg.hash_off + dynamic.hash.len() as u64;
        seg.gnu_version_off = after_hash;
        seg.gnu_version_r_off = if dynamic.has_versions {
            round_up(seg.gnu_version_off + dynamic.gnu_version.len() as u64, 8)
        } else {
            after_hash
        };
        seg.rela_off = if dynamic.has_versions {
            round_up(
                seg.gnu_version_r_off + dynamic.gnu_version_r.len() as u64,
                8,
            )
        } else {
            after_hash
        };
        let shared = build.output_kind == super::OutputKind::SharedLibrary;
        let unrelocated = (dynamic.import_kinds.iter())
            .filter(|&&k| !import_slot_relocated(k, shared))
            .count() as u64;
        seg.rela_size = (n_got_slots - unrelocated
            + n_tls_relocs
            + n_relative as u64
            + build.copy_relocs.len() as u64
            + build.data_import_binds.len() as u64
            + build.tls_data_import_binds.len() as u64)
            * ELF64_RELA_SIZE;
        seg.relr_off = seg.rela_off + seg.rela_size;
        seg.relr_size = relr_size;
        seg.code_off = round_up(seg.relr_off + seg.relr_size, self.text_align);
        let blob_len = self.stub_len.max(self.stub_at + self.stub_body) as usize + build.text.len();
        let mut code: Vec<u8> = Vec::with_capacity(blob_len);
        let trailing = self.stub_len == 0;
        if trailing {
            code.extend_from_slice(&build.text);
            if self.stub_body > 0 {
                pad_with_traps(machine, &mut code, self.stub_at as usize);
            }
        }
        match self.entry {
            Entry::Exports | Entry::Program => {}
            Entry::Adapter(entry_off) => emit_entry_adapter(
                machine,
                build.abi,
                &mut code,
                self.stub_len + entry_off,
                seg.code_off + self.stub_at,
            ),
            Entry::Stub { libc_exit } => {
                seg.exit_call_offset = emit_start_stub(
                    machine,
                    build.abi,
                    &mut code,
                    self.stub_len + build.entry_offset as u64,
                    libc_exit,
                );
            }
        }
        if !trailing {
            pad_with_traps(machine, &mut code, self.stub_len as usize);
            code.extend_from_slice(&build.text);
        }
        seg.segment1_filesize = seg.code_off + code.len() as u64;
        seg.code = code;
        seg.align = build.elf.max_page_size.unwrap_or(seg_align(machine));
    }

    /// The read-only image (`build.data[..data_ro_len]`, which holds no
    /// relocated slot, plus the switch tables at an 8-aligned tail), then
    /// the rw segment: `.dynamic`, `.got`, the relro region under
    /// `PT_GNU_RELRO`, `.data` at its base alignment, `.tdata`, and the
    /// zero-fill `.tbss` and `.bss` tail the loader reserves through
    /// `p_memsz > p_filesz`.
    ///
    /// A position-independent image gives the read-only bytes a load of
    /// their own, keeping them non-executable as well as non-writable. A
    /// placed one takes the two-segment form `ld` and the script engine
    /// produce: the read-only bytes join the read-execute load, and the
    /// read-write load's address rather than its file offset steps over
    /// its p_align, so the loads still land on separate pages and the file
    /// holds no page-sized hole -- 64K per boundary on aarch64. Its relro
    /// region joins the read-execute load too: every slot in it holds a
    /// link-time address and the loader writes none of them, so nothing
    /// needs `PT_GNU_RELRO` to re-protect it, which a static image lacks.
    /// A position-independent image's relro region joins its read-only load
    /// on the same condition. Each load's `p_align` covers its strictest
    /// content.
    fn layout_data_segments(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let placed = self.placed();
        let dynamic_size = if self.loader_tables {
            self.dynamic_section(false).len() as u64
        } else {
            0
        };
        let n_got_slots = self.n_got_slots() as u64;
        let n_tls_got_words = self.n_tls_got_words() as u64;
        let text_align = self.text_align;
        let seg = &mut self.seg;
        seg.data_align = crate::badc_codegen::layout::data_image_align(build.data_align) as u64;
        seg.tls_align = crate::badc_codegen::layout::tls_image_align(build.tls_align) as u64;
        let data_load_align = seg.align.max(seg.data_align.next_power_of_two());
        seg.rw_seg_align = data_load_align.max(seg.tls_align);
        seg.code_seg_align = seg.align.max(text_align);
        let widest = seg.rw_seg_align.max(seg.code_seg_align);
        if !seg.base.is_multiple_of(widest) {
            return Err(C5Error::hard(
                Code::LIMIT,
                format!(
                    "ELF: section alignment {widest} exceeds the {:#x} boundary the image is \
                     linked at",
                    seg.base
                ),
            ));
        }
        if placed {
            seg.rodata_off = if seg.ro_total > 0 {
                round_up(seg.segment1_filesize, seg.data_align)
            } else {
                seg.segment1_filesize
            };
            seg.rodata_end = seg.rodata_off + seg.ro_total;
            seg.relro_off = if seg.relro_size > 0 {
                round_up(seg.rodata_end, seg.data_align)
            } else {
                seg.rodata_end
            };
            if seg.ro_total + seg.relro_size > 0 {
                seg.code_seg_align = seg.code_seg_align.max(data_load_align);
            }
            seg.segment1_filesize = seg.relro_off + seg.relro_size;
            seg.segment2_off = round_up(seg.segment1_filesize, seg.data_align);
            seg.rw_bias = seg.rw_seg_align;
        } else {
            seg.ro_seg_align = data_load_align;
            let ro_load = seg.ro_total + if seg.relro_ro { seg.relro_size } else { 0 };
            seg.rodata_off = if ro_load > 0 {
                round_up(seg.segment1_filesize, seg.ro_seg_align)
            } else {
                round_up(seg.segment1_filesize, seg.align)
            };
            let mut ro_end = seg.rodata_off + seg.ro_total;
            if seg.relro_ro {
                seg.relro_off = round_up(ro_end, seg.data_align);
                ro_end = seg.relro_off + seg.relro_size;
            }
            seg.rodata_end = if ro_load > 0 {
                round_up(ro_end, seg.align)
            } else {
                seg.rodata_off
            };
            seg.segment2_off = seg.rodata_end;
        }
        seg.dynamic_off = seg.segment2_off;
        seg.dynamic_size = dynamic_size;
        seg.got_off = seg.dynamic_off + seg.dynamic_size;
        seg.got_size = (n_got_slots + n_tls_got_words) * 8;
        let got_end = seg.got_off + seg.got_size;
        // The rw load's relro part: `.dynamic`, `.got` and, in a
        // position-independent image, the relro region.
        let rw_relro_size = if seg.relro_ro { 0 } else { seg.relro_size };
        if !seg.relro_ro {
            seg.relro_off = if seg.relro_size > 0 {
                round_up(got_end, seg.data_align)
            } else {
                got_end
            };
        }
        let relro_end_align = if !self.loader_tables {
            seg.data_align
        } else if rw_relro_size > 0 {
            seg.align
        } else {
            RELRO_EMPTY_END_ALIGN
        };
        let rw_relro_start = if seg.relro_ro { got_end } else { seg.relro_off };
        seg.relro_end = round_up(rw_relro_start + rw_relro_size, relro_end_align);
        seg.data_off = round_up(seg.relro_end, seg.data_align);
        seg.data_size = build.data.len() as u64 - seg.relro_total;
        // The TLS template starts on the image's alignment, so the loader
        // places each thread's copy at the offset the code computed:
        // `tp - roundup(memsz, p_align)` below the thread pointer on
        // x86_64, `roundup(16, p_align)` above it on aarch64.
        seg.tdata_off = if seg.has_tls {
            round_up(seg.data_off + seg.data_size, seg.tls_align)
        } else {
            seg.data_off + seg.data_size
        };
        seg.tdata_size = build.tls_init_size as u64;
        seg.tbss_size = build.tls_len() as u64 - seg.tdata_size;
        seg.segment2_filesize = seg.tdata_off + seg.tdata_size - seg.segment2_off;
        seg.bss_align = crate::badc_codegen::layout::bss_image_align(build.data_align) as u64;
        seg.bss_off = seg.segment2_off + seg.segment2_filesize + seg.tbss_size;
        if build.bss_size > 0 {
            seg.bss_off = round_up(seg.bss_off, seg.bss_align);
        }
        seg.file_data_len = build.data.len() as u64;
        seg.segment2_memsize = seg.bss_off - seg.segment2_off + build.bss_size as u64;
        // The DWARF / section-header tail past here carries no PT_LOAD, so
        // it needs only the file alignment, not the 64K one that would pad
        // every aarch64 binary with a second hole.
        seg.segment2_end = round_up(seg.segment2_off + seg.segment2_filesize, FILE_TAIL_ALIGN);
        self.seg.bss_vmaddr = self.va(self.seg.bss_off);
        Ok(())
    }

    /// The data stream's regions at their runtime addresses: the read-only
    /// prefix, the relro region, `.data`, `.bss`.
    fn data_regions(&self) -> [DataRegion; 4] {
        let seg = &self.seg;
        let open = |start, base| DataRegion {
            start,
            base,
            len: u64::MAX,
        };
        [
            open(0, self.va(seg.rodata_off)),
            open(seg.ro_len, self.va(seg.relro_off)),
            open(seg.relro_total, self.va(seg.data_off)),
            open(seg.file_data_len, seg.bss_vmaddr),
        ]
    }

    fn data_off_to_vaddr(&self, off: u64) -> u64 {
        data_region_addr(&self.data_regions(), off)
    }

    /// Where the streams landed, for the link map.
    fn placement(&self) -> super::StreamPlacement {
        let seg = &self.seg;
        super::StreamPlacement {
            format: match (self.machine, self.build.elf_class) {
                (Machine::X86_64, crate::badc_backend::object::elf_class::ElfClass::Elf32) => {
                    "elf32-i386"
                }
                (Machine::X86_64, _) => "elf64-x86-64",
                (Machine::Aarch64, _) => "elf64-littleaarch64",
            },
            text: self.text_vmaddr(),
            stub: self.stub_range(),
            data: self.data_regions().to_vec(),
            bss: Some(seg.bss_vmaddr),
            tls: seg.has_tls.then(|| self.va(seg.tdata_off)),
        }
    }

    /// The section a data-stream byte falls in.
    fn data_slot(&self, off: u64) -> Sec {
        let seg = &self.seg;
        if off < seg.ro_len {
            Sec::RoData
        } else if off < seg.relro_total {
            Sec::RelRo
        } else if off < seg.file_data_len {
            Sec::Data
        } else {
            Sec::Bss
        }
    }

    /// The DWARF sections.
    fn build_dwarf(&mut self) -> Result<(), C5Error> {
        let (program, build) = (self.program, self.build);
        let text_vmaddr = self.text_vmaddr();
        let elf_target = match self.machine {
            Machine::Aarch64 => super::Target::LinuxAarch64,
            Machine::X86_64 => super::Target::LinuxX64,
        };
        let emit_dwarf = build.debug_info;
        let start_stub_range = self.stub_range();
        let dwarf = image::image_dwarf(
            program,
            build,
            elf_target,
            text_vmaddr,
            start_stub_range,
            Some(&|off| self.data_off_to_vaddr(off)),
        )?;
        let tail = &mut self.tail;
        tail.emit_dwarf = emit_dwarf;
        tail.start_stub_range = start_stub_range;
        tail.dwarf_off = self.seg.segment2_end;
        tail.dwarf_abbrev_off = tail.dwarf_off + dwarf.debug_info.len() as u64;
        tail.dwarf_line_off = tail.dwarf_abbrev_off + dwarf.debug_abbrev.len() as u64;
        tail.dwarf_str_off = tail.dwarf_line_off + dwarf.debug_line.len() as u64;
        tail.dwarf_frame_off = tail.dwarf_str_off + dwarf.debug_str.len() as u64;
        let mut at = tail.dwarf_frame_off + dwarf.debug_frame.len() as u64;
        tail.dwarf_other_offs = (dwarf.other.iter())
            .map(|(_, bytes)| {
                let off = at;
                at += bytes.len() as u64;
                off
            })
            .collect();
        tail.dwarf = dwarf;
        Ok(())
    }

    /// Which optional sections the image carries, where each named section
    /// lands (the family whose region holds its bytes; a bss name's offset
    /// is already relative to the zero-fill region), the plan that numbers
    /// every header, and the section symbols the `--emit-relocs` payloads
    /// reference.
    fn plan_section_table(&mut self) {
        let build = self.build;
        let interpreted = self.interpreted();
        let seg = &self.seg;
        let mut named_out: Vec<NamedOut> = build
            .named_sections
            .iter()
            .map(|n| {
                let (slot, off) = if n.bss {
                    (Sec::Bss, seg.bss_off + n.offset)
                } else if n.offset < seg.ro_len {
                    (Sec::RoData, seg.rodata_off + n.offset)
                } else if n.offset < seg.relro_total {
                    (Sec::RelRo, seg.relro_off + n.offset - seg.ro_len)
                } else {
                    (Sec::Data, seg.data_off + n.offset - seg.relro_total)
                };
                NamedOut {
                    name: &n.name,
                    slot,
                    addr: segment_vaddr(seg, off),
                    off,
                    size: n.size,
                    align: n.align.max(1),
                    bss: n.bss,
                    write: n.write,
                }
            })
            .collect();
        let code_off = seg.code_off + self.stub_len;
        named_out.extend((build.named_code_sections.iter()).map(|n| NamedOut {
            name: &n.name,
            slot: Sec::Text,
            addr: segment_vaddr(seg, code_off + n.offset),
            off: code_off + n.offset,
            size: n.size,
            align: n.align.max(1),
            bss: false,
            write: false,
        }));
        named_out.sort_by_key(|n| n.addr);
        self.tail.named_out = named_out;
        let families = [Sec::RoData, Sec::RelRo, Sec::Data, Sec::Bss];
        let [rodata, relro, data, bss] = families.map(|slot| self.family_header(slot));
        let [named_rodata, named_relro, named_data, named_bss] =
            families.map(|slot| self.named_in(slot).count());
        let named_text = self.named_in(Sec::Text).count();
        let text_head = self.text_head();
        let seg = &self.seg;
        let tail = &mut self.tail;
        tail.er_text = build
            .emitted_relocs
            .iter()
            .filter(|r| matches!(r.site, crate::badc_codegen::EmitStream::Text))
            .collect();
        tail.er_data = build
            .emitted_relocs
            .iter()
            .filter(|r| matches!(r.site, crate::badc_codegen::EmitStream::Data))
            .collect();
        let has_rela_text = !tail.er_text.is_empty();
        let has_rela_data = !tail.er_data.is_empty();
        tail.emit_symtab = !build.plt_trampoline_offsets.is_empty()
            || has_rela_text
            || has_rela_data
            || !build.image_symbols.is_empty();
        tail.has_relro = seg.relro_size > 0;
        tail.has_data = seg.data_size > 0;
        tail.has_tdata = seg.has_tls && seg.tdata_size > 0;
        tail.has_tbss = seg.has_tls && seg.tbss_size > 0;
        tail.has_bss = build.bss_size > 0;
        tail.plan = SectionPlan::new(SectionsPresent {
            dynamic: self.loader_tables,
            interp: interpreted,
            versions: self.dynamic.has_versions,
            build_id: build.elf.build_id != BuildId::None,
            relr: self.relr,
            rodata,
            eh_frame_hdr: seg.eh_hdr_len > 0,
            tdata: tail.has_tdata,
            relro,
            data,
            tbss: tail.has_tbss,
            bss,
            dwarf: if tail.emit_dwarf {
                5 + tail.dwarf.other.len()
            } else {
                0
            },
            rela_text: has_rela_text,
            rela_data: has_rela_data,
            plt_symtab: tail.emit_symtab,
            named_text,
            named_rodata,
            named_relro,
            named_data,
            named_bss,
        });
        tail.sec_syms = if has_rela_text || has_rela_data {
            let mut v = alloc::vec![(Sec::Text, segment_vaddr(seg, seg.code_off + text_head))];
            if seg.rodata_len > 0 {
                v.push((Sec::RoData, segment_vaddr(seg, seg.rodata_off)));
            }
            if tail.has_relro {
                v.push((Sec::RelRo, segment_vaddr(seg, seg.relro_off)));
            }
            if tail.has_data {
                v.push((Sec::Data, segment_vaddr(seg, seg.data_off)));
            }
            if tail.has_bss {
                v.push((Sec::Bss, seg.bss_vmaddr));
            }
            let names_got = build
                .emitted_relocs
                .iter()
                .any(|r| r.target == crate::badc_codegen::EmitTarget::GotBase);
            if self.loader_tables && names_got {
                v.push((Sec::Got, segment_vaddr(seg, seg.got_off)));
            }
            v
        } else {
            Vec::new()
        };
    }

    fn named_in(&self, slot: Sec) -> impl Iterator<Item = &NamedOut<'a>> {
        self.tail.named_out.iter().filter(move |n| n.slot == slot)
    }

    /// The family header stops where its first named section begins; the
    /// alignment padding behind the last one is a gap, as between any two
    /// sections.
    fn family_size(&self, slot: Sec, full: u64, base: u64) -> u64 {
        match self.named_in(slot).map(|n| n.addr).min() {
            Some(first) => first - base,
            None => full,
        }
    }

    /// A family's full extent and its region's address.
    fn family_extent(&self, slot: Sec) -> (u64, u64) {
        let seg = &self.seg;
        match slot {
            Sec::RoData => (seg.rodata_len, self.va(seg.rodata_off)),
            Sec::RelRo => (seg.relro_size, self.va(seg.relro_off)),
            Sec::Data => (seg.data_size, self.va(seg.data_off)),
            _ => (self.build.bss_size as u64, seg.bss_vmaddr),
        }
    }

    /// Whether the family takes a header: bytes precede its first named
    /// section.
    fn family_header(&self, slot: Sec) -> bool {
        let (full, base) = self.family_extent(slot);
        self.family_size(slot, full, base) > 0
    }

    /// Symbol index of a target stream's section symbol.
    fn sec_sym_idx(&self, sec: Sec) -> u64 {
        1 + self
            .tail
            .sec_syms
            .iter()
            .position(|&(s, _)| s == sec)
            .unwrap() as u64
    }

    /// Section and section-relative offset of a data-stream byte: read-only
    /// prefix, relro, `.data`, then the zero-fill region.
    fn map_data_off(&self, d: u64) -> (Sec, u64) {
        let seg = &self.seg;
        match self.data_slot(d) {
            Sec::RoData => (Sec::RoData, d),
            Sec::RelRo => (Sec::RelRo, d - seg.ro_len),
            Sec::Data => (Sec::Data, d - seg.relro_total),
            _ => (Sec::Bss, d - seg.file_data_len),
        }
    }

    /// An `--emit-relocs` table: each resolved relocation re-emitted
    /// against the section symbol of its target stream, with the addend
    /// rebased into that section.
    fn build_rela(&self, list: &[&crate::badc_codegen::EmittedFinalReloc]) -> Vec<u8> {
        use crate::badc_codegen::elf_reloc_types::{R_X86_64_GOTPC32, R_X86_64_GOTPC64};
        use crate::badc_codegen::{EmitStream, EmitTarget};
        let got_sym = self.tail.sec_syms.iter().position(|&(s, _)| s == Sec::Got);
        let got_vaddr = self.va(self.seg.got_off) as i64;
        let mut b = Vec::with_capacity(list.len() * ELF64_RELA_SIZE as usize);
        for r in list {
            let site_vaddr = match r.site {
                EmitStream::Text => self.text_vmaddr() + r.site_offset,
                EmitStream::Data => {
                    let (sec, off) = self.map_data_off(r.site_offset);
                    let base = self
                        .tail
                        .sec_syms
                        .iter()
                        .find(|&&(s, _)| s == sec)
                        .map(|&(_, v)| v)
                        .unwrap_or(0);
                    base + off
                }
            };
            let (sym, addend) = match r.target {
                EmitTarget::Stream(EmitStream::Text) => {
                    let text_head = self.text_head() as i64;
                    (
                        self.sec_sym_idx(Sec::Text),
                        self.stub_len as i64 + r.addend - text_head,
                    )
                }
                EmitTarget::Stream(EmitStream::Data) => {
                    let (sec, off) = self.map_data_off(r.addend as u64);
                    (self.sec_sym_idx(sec), off as i64)
                }
                EmitTarget::GotBase => match got_sym {
                    Some(i) => (1 + i as u64, r.addend),
                    // With no section at the base, the GOTPC forms add it
                    // themselves and any other form takes its address.
                    None if matches!(r.rtype, R_X86_64_GOTPC32 | R_X86_64_GOTPC64)
                        && self.machine == Machine::X86_64 =>
                    {
                        (0, r.addend)
                    }
                    None => (0, got_vaddr + r.addend),
                },
                EmitTarget::Absolute => (0, r.addend),
            };
            b.extend_from_slice(&site_vaddr.to_le_bytes());
            b.extend_from_slice(&((sym << 32) | r.rtype as u64).to_le_bytes());
            b.extend_from_slice(&addend.to_le_bytes());
        }
        b
    }

    /// The `--emit-relocs` tables and the static `.symtab` + `.strtab`: one
    /// local `STT_FUNC` per PLT trampoline (so a debugger's `b malloc`
    /// resolves to the trampoline) and per defined function, the section
    /// symbols the relocation tables reference right after the sentinel,
    /// `_GLOBAL_OFFSET_TABLE_`, and the entry stub as
    /// `_start`, the name crt1's entry has, unless the program defines one.
    fn build_static_symtab(&mut self) {
        let build = self.build;
        let rela_text = self.build_rela(&self.tail.er_text);
        let rela_data = self.build_rela(&self.tail.er_data);
        let trampoline_size: u64 = match self.machine {
            Machine::Aarch64 => 12, // adrp + ldr + br
            Machine::X86_64 => 6,   // jmp qword ptr [rip+disp32]
        };
        let text_vmaddr = self.text_vmaddr();
        let text_shndx = self.dynamic.text_shndx;
        let image_rows = self.image_symbol_rows();
        let entry_stub = (self.stub_body > 0 && !image_rows.iter().any(|(n, _)| *n == "_start"))
            .then(|| (self.va(self.seg.code_off) + self.stub_at, self.stub_body));
        let tail = &mut self.tail;
        let (mut symtab, mut strtab) = if !build.plt_trampoline_offsets.is_empty() {
            build_plt_symtab(build, text_vmaddr, trampoline_size, text_shndx)
        } else if tail.emit_symtab {
            let mut st = Vec::with_capacity(ELF64_SYM_SIZE as usize);
            write_struct(
                &mut st,
                &Elf64Sym {
                    st_name: 0,
                    st_info: 0,
                    st_other: 0,
                    st_shndx: 0,
                    st_value: 0,
                    st_size: 0,
                },
            );
            (st, alloc::vec![0u8])
        } else {
            (Vec::new(), alloc::vec![0u8])
        };
        if tail.emit_symtab && !tail.sec_syms.is_empty() {
            let mut prefix: Vec<u8> =
                Vec::with_capacity(tail.sec_syms.len() * ELF64_SYM_SIZE as usize);
            for &(sec, vaddr) in &tail.sec_syms {
                write_struct(
                    &mut prefix,
                    &Elf64Sym {
                        st_name: 0,
                        st_info: STT_SECTION,
                        st_other: 0,
                        st_shndx: tail.plan.family_index(sec),
                        st_value: vaddr,
                        st_size: 0,
                    },
                );
            }
            let at = ELF64_SYM_SIZE as usize;
            symtab.splice(at..at, prefix);
        }
        if !symtab.is_empty() && self.seg.got_size > 0 {
            let st_name = strtab.len() as u32;
            strtab.extend_from_slice(b"_GLOBAL_OFFSET_TABLE_\0");
            write_struct(
                &mut symtab,
                &Elf64Sym {
                    st_name,
                    st_info: STT_OBJECT,
                    st_other: 0,
                    st_shndx: tail.plan.index_of(Sec::Got),
                    st_value: segment_vaddr(&self.seg, self.seg.got_off),
                    st_size: 0,
                },
            );
        }
        let mut locals = symtab.len() as u64 / ELF64_SYM_SIZE;
        if !symtab.is_empty() {
            for (name, mut sym) in image_rows {
                sym.st_name = strtab.len() as u32;
                strtab.extend_from_slice(name.as_bytes());
                strtab.push(0);
                locals += u64::from(sym.st_info >> 4 == STB_LOCAL);
                write_struct(&mut symtab, &sym);
            }
            if let Some((st_value, st_size)) = entry_stub {
                let st_name = strtab.len() as u32;
                strtab.extend_from_slice(b"_start\0");
                write_struct(
                    &mut symtab,
                    &Elf64Sym {
                        st_name,
                        st_info: (STB_GLOBAL << 4) | STT_FUNC,
                        st_other: 0,
                        st_shndx: text_shndx,
                        st_value,
                        st_size,
                    },
                );
            }
        }
        tail.symtab_locals = locals as u32;
        tail.rela_text = rela_text;
        tail.rela_data = rela_data;
        tail.symtab = symtab;
        tail.strtab = strtab;
    }

    /// The linked image's symbols as `.symtab` entries awaiting their names,
    /// locals first: an address in the image, or a thread-local's offset in
    /// the TLS segment. A function the input gave no size spans to the next
    /// body, as the unlinked table sizes it.
    fn image_symbol_rows(&self) -> Vec<(&'a str, Elf64Sym)> {
        use crate::badc_codegen::SymbolPlace;
        let build = self.build;
        let boundaries = text_boundaries(build);
        let plan = &self.tail.plan;
        let data_place = |off: u64| {
            let addr = self.data_off_to_vaddr(off);
            (addr, self.data_addr_shndx(addr, off))
        };
        build
            .image_symbols
            .iter()
            .map(|s| {
                let (st_value, st_shndx) = match s.place {
                    SymbolPlace::Text(o) => (self.text_vmaddr() + o, self.text_shndx_at(o)),
                    SymbolPlace::Data(o) => data_place(o),
                    SymbolPlace::Bss(o) => data_place(build.data.len() as u64 + o),
                    SymbolPlace::Tls(o) if (o as usize) < build.tls_init_size => {
                        (o, plan.index_of(Sec::Tdata))
                    }
                    SymbolPlace::Tls(o) => (o, plan.index_of(Sec::Tbss)),
                    SymbolPlace::Abs(v) => (v, SHN_ABS),
                };
                let st_size = match s.place {
                    SymbolPlace::Text(o) if s.size == 0 && s.info & 0xf == STT_FUNC => {
                        text_body_len(&boundaries, o)
                    }
                    _ => s.size,
                };
                let sym = Elf64Sym {
                    st_name: 0,
                    st_info: s.info,
                    st_other: s.other,
                    st_shndx,
                    st_value,
                    st_size,
                };
                (s.name.as_str(), sym)
            })
            .collect()
    }

    /// File offsets of everything past the DWARF, and `.shstrtab`.
    fn layout_tail(&mut self) {
        let (build, relr) = (self.build, self.relr);
        let eh_frame_hdr = self.seg.eh_hdr_len > 0;
        let tail = &mut self.tail;
        let post_dwarf_off = match (tail.dwarf_other_offs.last(), tail.dwarf.other.last()) {
            (Some(&off), Some((_, bytes))) => off + bytes.len() as u64,
            _ => tail.dwarf_frame_off + tail.dwarf.debug_frame.len() as u64,
        };
        let has_rela = !tail.rela_text.is_empty() || !tail.rela_data.is_empty();
        let post_rela_off = if has_rela {
            tail.rela_text_off = round_up(post_dwarf_off, 8);
            tail.rela_data_off = tail.rela_text_off + tail.rela_text.len() as u64;
            tail.rela_data_off + tail.rela_data.len() as u64
        } else {
            tail.rela_text_off = post_dwarf_off;
            tail.rela_data_off = post_dwarf_off;
            post_dwarf_off
        };
        // The producer fingerprint in the `.ident` form, past the loaded
        // image so `.text` stays instruction-pure.
        tail.comment = super::provenance_comment();
        tail.comment_off = post_rela_off;
        let post_comment_off = tail.comment_off + tail.comment.len() as u64;
        if tail.emit_symtab {
            tail.symtab_off = round_up(post_comment_off, 8);
            tail.strtab_off = tail.symtab_off + tail.symtab.len() as u64;
            tail.shstrtab_off = tail.strtab_off + tail.strtab.len() as u64;
        } else {
            tail.symtab_off = post_comment_off;
            tail.strtab_off = post_comment_off;
            tail.shstrtab_off = post_comment_off;
        }
        let mut names: Vec<&'a str> = Vec::with_capacity(19);
        names.extend_from_slice(&[
            "",
            ".interp",
            ".dynsym",
            ".dynstr",
            ".hash",
            ".gnu.version",
            ".gnu.version_r",
            ".rela.dyn",
            ".text",
            ".rodata",
            ".tdata",
            ".dynamic",
            ".got",
            ".data.rel.ro",
            ".data",
            ".tbss",
            ".bss",
            ".comment",
        ]);
        if build.elf.build_id != BuildId::None {
            names.push(".note.gnu.build-id");
        }
        if relr {
            names.push(".relr.dyn");
        }
        if eh_frame_hdr {
            names.push(".eh_frame_hdr");
        }
        for n in &tail.named_out {
            names.push(n.name);
        }
        if tail.emit_dwarf {
            names.extend_from_slice(&[
                ".debug_info",
                ".debug_abbrev",
                ".debug_line",
                ".debug_str",
                ".debug_frame",
            ]);
            // `image_dwarf` keeps the merged sections' order and names.
            if let Some(md) = &build.merged_dwarf {
                names.extend(md.other.iter().map(|s| s.name.as_str()));
            }
        }
        if !tail.rela_text.is_empty() {
            names.push(".rela.text");
        }
        if !tail.rela_data.is_empty() {
            names.push(".rela.data");
        }
        tail.symtab_name_idx = if tail.emit_symtab {
            names.push(".symtab");
            names.push(".strtab");
            Some(names.len() - 2)
        } else {
            None
        };
        tail.shstrtab_name_idx = names.len();
        names.push(".shstrtab");
        let mut shstrtab: Vec<u8> = Vec::new();
        let mut offsets: Vec<u32> = Vec::with_capacity(names.len());
        for s in &names {
            offsets.push(shstrtab.len() as u32);
            shstrtab.extend_from_slice(s.as_bytes());
            shstrtab.push(0);
        }
        tail.shdr_off = round_up(tail.shstrtab_off + shstrtab.len() as u64, 8);
        tail.total_filesize = tail.shdr_off + tail.plan.len() as u64 * ELF64_SHDR_SIZE;
        tail.shstrtab_names = names;
        tail.shstrtab = shstrtab;
        tail.shstrtab_offsets = offsets;
    }

    /// A section name's `.shstrtab` offset, by catalog position.
    fn name_off(&self, name: &str) -> u32 {
        let i = self
            .tail
            .shstrtab_names
            .iter()
            .position(|&s| s == name)
            .expect("section name in catalog");
        self.tail.shstrtab_offsets[i]
    }

    /// Header index for a data-stream byte: the named section holding it,
    /// else the family whose region it falls in.
    fn data_addr_shndx(&self, addr: u64, off: u64) -> u16 {
        let slot = self.data_slot(off);
        let plan = &self.tail.plan;
        if plan.count(slot) == 0 {
            return plan.holder_of(slot);
        }
        let base = plan.index_of(slot);
        match self
            .named_in(slot)
            .position(|n| addr >= n.addr && addr < n.addr + n.size)
        {
            Some(k) => base + u16::from(self.family_header(slot)) + k as u16,
            None => base,
        }
    }

    fn pad_to(&mut self, off: u64) {
        while (self.out.len() as u64) < off {
            self.out.push(0);
        }
    }

    /// The ELF header and the program headers: `PT_PHDR`, `PT_INTERP`, the
    /// r-x load, the read-only load when the data image has a read-only
    /// prefix, the rw load, `PT_DYNAMIC`, `PT_TLS` when the program has
    /// `_Thread_local` globals, `PT_GNU_STACK` and `PT_GNU_RELRO` over
    /// `.dynamic`, `.got` and the relro region. The loader's headers are
    /// absent from an image without the loader tables, and `PT_PHDR` and
    /// `PT_INTERP` from a shared object.
    fn emit_file_headers(&mut self) {
        let seg = &self.seg;
        let tail = &self.tail;
        let mut out: Vec<u8> = Vec::with_capacity(tail.total_filesize as usize);
        let mut e_ident = [0u8; EI_NIDENT];
        e_ident[0..4].copy_from_slice(&ELFMAG);
        e_ident[4] = ELFCLASS64;
        e_ident[5] = ELFDATA2LSB;
        e_ident[6] = EV_CURRENT;
        // `STB_GNU_UNIQUE` is a GNU extension, so its image is ELFOSABI_GNU.
        e_ident[7] = match self.build.unique_symbols.is_empty() {
            true => ELFOSABI_SYSV,
            false => ELFOSABI_GNU,
        };
        write_struct(
            &mut out,
            &Elf64Ehdr {
                e_ident,
                e_type: if self.emit_dyn { ET_DYN } else { ET_EXEC },
                e_machine: e_machine(self.machine),
                e_version: u32::from(EV_CURRENT),
                e_entry: match self.entry {
                    Entry::Exports => 0,
                    Entry::Adapter(_) | Entry::Stub { .. } => self.va(seg.code_off) + self.stub_at,
                    Entry::Program => self.text_vmaddr() + self.build.entry_offset as u64,
                },
                e_phoff: seg.phoff,
                e_shoff: tail.shdr_off,
                e_flags: 0,
                e_ehsize: ELF_HEADER_SIZE as u16,
                e_phentsize: PROGRAM_HEADER_SIZE as u16,
                e_phnum: seg.n_program_headers as u16,
                e_shentsize: ELF64_SHDR_SIZE as u16,
                e_shnum: tail.plan.len() as u16,
                e_shstrndx: tail.plan.index_of(Sec::Shstrtab),
            },
        );
        debug_assert_eq!(out.len() as u64, ELF_HEADER_SIZE);
        if self.interpreted() {
            write_phdr(
                &mut out,
                PT_PHDR,
                PF_R,
                seg.phoff,
                self.va(seg.phoff),
                seg.phsize,
                seg.phsize,
                8,
            );
            let interp_len = interp_path(self.machine).len() as u64 + 1;
            write_phdr(
                &mut out,
                PT_INTERP,
                PF_R,
                seg.interp_off,
                self.va(seg.interp_off),
                interp_len,
                interp_len,
                1,
            );
        }
        write_phdr(
            &mut out,
            PT_LOAD,
            PF_R | PF_X,
            0,
            seg.base,
            seg.segment1_filesize,
            seg.segment1_filesize,
            seg.code_seg_align,
        );
        if seg.has_rodata && !self.placed() {
            let relro_end = if seg.relro_ro {
                seg.relro_off + seg.relro_size
            } else {
                0
            };
            let size = (seg.rodata_off + seg.ro_total).max(relro_end) - seg.rodata_off;
            write_phdr(
                &mut out,
                PT_LOAD,
                PF_R,
                seg.rodata_off,
                self.va(seg.rodata_off),
                size,
                size,
                seg.ro_seg_align,
            );
        }
        write_phdr(
            &mut out,
            PT_LOAD,
            PF_R | PF_W,
            seg.segment2_off,
            self.va(seg.segment2_off),
            seg.segment2_filesize,
            seg.segment2_memsize,
            seg.rw_seg_align,
        );
        if self.loader_tables {
            write_phdr(
                &mut out,
                PT_DYNAMIC,
                PF_R | PF_W,
                seg.dynamic_off,
                self.va(seg.dynamic_off),
                seg.dynamic_size,
                seg.dynamic_size,
                8,
            );
        }
        if seg.has_tls {
            write_phdr(
                &mut out,
                PT_TLS,
                PF_R,
                seg.tdata_off,
                self.va(seg.tdata_off),
                seg.tdata_size,
                seg.tdata_size + seg.tbss_size,
                seg.tls_align,
            );
        }
        let note_len = self.build.elf.build_id.note_len() as u64;
        if note_len > 0 {
            write_phdr(
                &mut out,
                PT_NOTE,
                PF_R,
                seg.note_off,
                self.va(seg.note_off),
                note_len,
                note_len,
                4,
            );
        }
        if seg.eh_hdr_len > 0 {
            let off = seg.rodata_off + seg.eh_hdr_off;
            write_phdr(
                &mut out,
                PT_GNU_EH_FRAME,
                PF_R,
                off,
                self.va(off),
                seg.eh_hdr_len,
                seg.eh_hdr_len,
                4,
            );
        }
        let stack_x = if self.build.elf.exec_stack { PF_X } else { 0 };
        write_phdr(
            &mut out,
            PT_GNU_STACK,
            PF_R | PF_W | stack_x,
            0,
            0,
            0,
            self.build.elf.stack_size,
            16,
        );
        if self.loader_tables {
            write_phdr(
                &mut out,
                PT_GNU_RELRO,
                PF_R,
                seg.segment2_off,
                self.va(seg.segment2_off),
                seg.relro_end - seg.segment2_off,
                seg.relro_end - seg.segment2_off,
                1,
            );
        }
        debug_assert_eq!(out.len() as u64, seg.phoff + seg.phsize);
        self.out = out;
    }

    /// `.note.gnu.build-id`, its digest zero until [`Self::fill_build_id`].
    fn emit_build_id_note(&mut self) {
        let style = self.build.elf.build_id;
        if style == BuildId::None {
            return;
        }
        self.out.resize(self.seg.note_off as usize, 0);
        self.out.extend_from_slice(&style.note());
    }

    /// The digest of the whole image, its own field still zero, as the
    /// build-id note's descriptor.
    fn fill_build_id(&mut self) {
        let digest = self.build.elf.build_id.digest(&self.out);
        let at = (self.seg.note_off + 16) as usize;
        self.out[at..at + digest.len()].copy_from_slice(&digest);
    }

    /// `e`'s `.dynsym` entry, under the name at `name_off`, against the final layout.
    fn dynsym_export(&self, e: &ElfExport, name_off: u32) -> DynsymExport {
        let (addr, shndx) = match e.section {
            super::DynamicExportSection::Text => {
                (self.text_vmaddr() + e.offset, self.text_shndx_at(e.offset))
            }
            super::DynamicExportSection::Data => {
                let addr = self.data_off_to_vaddr(e.offset);
                (addr, self.data_addr_shndx(addr, e.offset))
            }
            super::DynamicExportSection::Tls => {
                let plan = &self.tail.plan;
                let sec = if (e.offset as usize) < self.build.tls_init_size {
                    Sec::Tdata
                } else {
                    Sec::Tbss
                };
                (e.offset, plan.index_of(sec))
            }
        };
        let binding = match () {
            _ if self.build.unique_symbols.contains(&e.name) => STB_GNU_UNIQUE,
            _ if e.weak => STB_WEAK,
            _ => STB_GLOBAL,
        };
        let st_type = match e.section {
            super::DynamicExportSection::Tls => STT_TLS,
            _ if e.is_object => STT_OBJECT,
            _ => STT_FUNC,
        };
        let protected = self.build.protected_exports.contains(&e.name);
        DynsymExport {
            name_off,
            addr,
            size: e.size,
            st_info: (binding << 4) | st_type,
            st_other: if protected { STV_PROTECTED } else { 0 },
            shndx,
        }
    }

    /// `.interp`, the final `.dynsym` (each export's `st_value` is its
    /// runtime address now that the layout is fixed, the placeholder having
    /// had the same byte count), `.dynstr`, `.hash`, the version sections,
    /// and `.rela.dyn`: `GLOB_DAT` for the imports, one `R_*_RELATIVE` per
    /// internal absolute pointer in static data and in the TLS template
    /// (the slot keeps its baked link-time value; the loader overwrites it
    /// with `load_bias + r_addend`), and the `COPY` relocations that bind
    /// each data import's host object to the local slot so the program and
    /// libc share one storage cell.
    fn emit_dynamic_sections(&mut self) -> Result<(), C5Error> {
        if !self.loader_tables {
            self.pad_to(self.seg.code_off);
            return Ok(());
        }
        let build = self.build;
        let machine = self.machine;
        let (seg, dynamic, tail) = (&self.seg, &self.dynamic, &self.tail);
        let (data_shndx, bss_shndx) = (tail.plan.index_of(Sec::Data), tail.plan.index_of(Sec::Bss));
        let final_exports: Vec<DynsymExport> = (self.exports.iter())
            .zip(dynamic.export_name_offsets.iter())
            .map(|(e, &name_off)| self.dynsym_export(e, name_off))
            .collect();
        let import_defs: Vec<(usize, DynsymExport)> = (self.defined_imports.iter())
            .map(|(i, e)| (*i, self.dynsym_export(e, dynamic.name_offsets[*i])))
            .collect();
        let copy_addrs: Vec<u64> = build
            .copy_relocs
            .iter()
            .map(|cr| {
                if cr.is_bss {
                    seg.bss_vmaddr + cr.local_offset
                } else {
                    self.data_off_to_vaddr(cr.local_offset)
                }
            })
            .collect();
        let mut import_values = alloc::vec![0; self.n_imports];
        for &i in &build.canonical_imports {
            let Some(stub) = build.plt_trampoline_offsets.get(i).copied().flatten() else {
                return Err(Self::internal(format!(
                    "ELF image: canonical import {i} has no call stub"
                )));
            };
            import_values[i] = self.text_vmaddr() + stub as u64;
        }
        let final_dynsym = build_dynsym(
            &dynamic.name_offsets,
            &dynamic.import_kinds,
            &import_values,
            &import_defs,
            &final_exports,
            &DynsymCopyTargets {
                name_offsets: &dynamic.copy_name_offsets,
                addrs: &copy_addrs,
                sizes: &dynamic.copy_sizes,
                is_bss: &dynamic.copy_is_bss,
                data_shndx,
                bss_shndx,
            },
        );
        debug_assert_eq!(final_dynsym.len(), dynamic.dynsym.len());
        let shared = build.output_kind == super::OutputKind::SharedLibrary;
        let mut rela = build_rela_dyn(self.va(seg.got_off), &dynamic.import_kinds, machine, shared);
        let r_type = r_relative(machine);
        for site in self.relative_sites()? {
            if !self.in_relr(&site) {
                write_struct(
                    &mut rela,
                    &Elf64Rela {
                        r_offset: site.at,
                        r_info: r_type,
                        r_addend: site.addend as i64,
                    },
                );
            }
        }
        let r_copy: u64 = match machine {
            Machine::Aarch64 => R_AARCH64_COPY.into(),
            Machine::X86_64 => R_X86_64_COPY.into(),
        };
        let copy_dynsym_base = (1 + self.n_imports + self.exports.len()) as u64;
        for (i, &addr) in copy_addrs.iter().enumerate() {
            let sym_idx = copy_dynsym_base + i as u64;
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: addr,
                    r_info: (sym_idx << 32) | r_copy,
                    r_addend: 0,
                },
            );
        }
        // A canonical stub's own slot, which the loader binds past the executable.
        let (r_abs, r_jump_slot) = r_symbolic(machine);
        let got_vmaddr = self.va(seg.got_off);
        for (k, &i) in build.canonical_imports.iter().enumerate() {
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: got_vmaddr + ((self.n_imports + k) as u64) * 8,
                    r_info: ((i as u64 + 1) << 32) | r_jump_slot,
                    r_addend: 0,
                },
            );
        }
        for b in &build.data_import_binds {
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: self.data_off_to_vaddr(b.data_offset),
                    r_info: ((b.import as u64 + 1) << 32) | r_abs,
                    r_addend: b.addend,
                },
            );
        }
        let tdata_vmaddr = self.va(self.seg.tdata_off);
        for b in &build.tls_data_import_binds {
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: tdata_vmaddr + b.data_offset,
                    r_info: ((b.import as u64 + 1) << 32) | r_abs,
                    r_addend: b.addend,
                },
            );
        }
        for (word, r_info, r_addend) in self.tls_got_relocs().0 {
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: got_vmaddr + word as u64 * 8,
                    r_info,
                    r_addend,
                },
            );
        }
        debug_assert_eq!(rela.len() as u64, seg.rela_size);
        let out = &mut self.out;
        out.resize(seg.interp_off as usize, 0);
        out.extend_from_slice(&dynamic.interp);
        debug_assert_eq!(out.len() as u64, seg.dynsym_off);
        out.extend_from_slice(&final_dynsym);
        debug_assert_eq!(out.len() as u64, seg.dynstr_off);
        out.extend_from_slice(&dynamic.dynstr);
        debug_assert_eq!(out.len() as u64, seg.hash_off);
        out.extend_from_slice(&dynamic.hash);
        if dynamic.has_versions {
            debug_assert_eq!(out.len() as u64, seg.gnu_version_off);
            out.extend_from_slice(&dynamic.gnu_version);
            out.resize(seg.gnu_version_r_off as usize, 0);
            out.extend_from_slice(&dynamic.gnu_version_r);
            out.resize(seg.rela_off as usize, 0);
        }
        debug_assert_eq!(out.len() as u64, seg.rela_off);
        out.extend_from_slice(&rela);
        debug_assert_eq!(out.len() as u64, seg.relr_off);
        for w in &self.relr_words {
            out.extend_from_slice(&w.to_le_bytes());
        }
        self.pad_to(self.seg.code_off);
        debug_assert_eq!(self.out.len() as u64, self.seg.code_off);
        Ok(())
    }

    /// Address-constant initializers of `_Thread_local` objects, as
    /// `(offset within the TLS template, link-time absolute target)`.
    fn tls_reloc_sites(&self) -> Result<Vec<(usize, u64)>, C5Error> {
        image::tls_reloc_sites(
            "ELF",
            self.build,
            &|off| self.data_off_to_vaddr(off),
            self.text_vmaddr(),
            None,
        )
    }

    /// The code blob, then the read-only load: the data image's read-only
    /// prefix verbatim (no slot in it is relocated) and the switch-table
    /// blob, each table slot baked as `target - table_base`, which slides
    /// with the image and needs no `.rela.dyn` entry.
    fn emit_code_and_rodata(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let seg = &self.seg;
        let jt_vmaddr = self.va(seg.rodata_off) + seg.jt_off;
        let text_vmaddr = self.text_vmaddr();
        let out = &mut self.out;
        out.extend_from_slice(&seg.code);
        debug_assert_eq!(out.len() as u64, seg.code_off + seg.code.len() as u64);
        out.resize(seg.rodata_off as usize, 0);
        out.extend_from_slice(&build.data[..seg.ro_len as usize]);
        if seg.jt_len > 0 {
            if !build.rodata.abs64.is_empty() {
                return Err(Self::internal(String::from(
                    "ELF image: absolute table slots reached a final-image build",
                )));
            }
            out.resize((seg.rodata_off + seg.jt_off) as usize, 0);
            out.extend_from_slice(&build.rodata.bytes);
            let jt_start = (seg.rodata_off + seg.jt_off) as usize;
            image::patch_jump_table(
                "ELF",
                "table",
                &mut out[jt_start..],
                text_vmaddr,
                jt_vmaddr,
                &build.rodata.rel32,
            )?;
        }
        // `.eh_frame_hdr`, which `fill_eh_frame_hdr` writes once
        // `.eh_frame` is relocated, and a read-only relro region's bytes,
        // which `emit_rw_segment` bakes.
        out.resize(seg.segment2_off as usize, 0);
        Ok(())
    }

    /// `.eh_frame_hdr`: the FDE table, sorted by the address each FDE
    /// covers, over the relocated `.eh_frame`.
    fn fill_eh_frame_hdr(&mut self) -> Result<(), C5Error> {
        let seg = &self.seg;
        if seg.eh_hdr_len == 0 {
            return Ok(());
        }
        let Some(eh) = self
            .tail
            .named_out
            .iter()
            .find(|n| n.name == eh_frame::EH_FRAME)
        else {
            return Err(Self::internal(String::from(
                "ELF image: `.eh_frame_hdr` without its `.eh_frame`",
            )));
        };
        let at = (seg.rodata_off + seg.eh_hdr_off) as usize;
        let body = &self.out[eh.off as usize..(eh.off + eh.size) as usize];
        let table = eh_frame::scan(body, eh.addr)
            .and_then(|fdes| eh_frame::build(self.va(at as u64), eh.addr, &fdes))
            .map_err(|e| C5Error::hard(Code::MALFORMED_INPUT, e))?;
        if table.len() as u64 > seg.eh_hdr_len {
            return Err(Self::internal(format!(
                "ELF image: `.eh_frame_hdr` holds {} bytes, {} were reserved",
                table.len(),
                seg.eh_hdr_len
            )));
        }
        self.out[at..at + table.len()].copy_from_slice(&table);
        Ok(())
    }

    /// `.dynamic`. Layout sizes the section by the same call with
    /// `addressed` false, before the tables have addresses, so the tags it
    /// counts are the ones written.
    fn dynamic_section(&self, addressed: bool) -> Vec<u8> {
        let (build, seg) = (self.build, &self.seg);
        let va = |off| if addressed { self.va(off) } else { 0 };
        let data_va = |off| {
            if addressed {
                self.data_off_to_vaddr(off)
            } else {
                0
            }
        };
        build_dynamic(
            &self.dynamic.lib_strtab_offsets,
            DynamicInfo {
                hash_vmaddr: va(seg.hash_off),
                strtab_vmaddr: va(seg.dynstr_off),
                symtab_vmaddr: va(seg.dynsym_off),
                rela_vmaddr: va(seg.rela_off),
                rela_size: seg.rela_size,
                strtab_size: self.dynamic.dynstr.len() as u64,
                versions: self.dynamic.has_versions.then(|| VersionInfo {
                    versym_vmaddr: va(seg.gnu_version_off),
                    verneed_vmaddr: va(seg.gnu_version_r_off),
                    verneed_num: self.dynamic.verneed_groups.len() as u64,
                }),
                init_array: build
                    .init_fini_arrays
                    .init
                    .map(|(off, len)| (data_va(off), len)),
                fini_array: build
                    .init_fini_arrays
                    .fini
                    .map(|(off, len)| (data_va(off), len)),
                executable: build.output_kind != super::OutputKind::SharedLibrary,
                pie: self.emit_dyn && build.output_kind != super::OutputKind::SharedLibrary,
                symbolic: build.elf.symbolic,
                static_tls: build.static_tls,
                relr: self.relr.then(|| (va(seg.relr_off), seg.relr_size)),
            },
        )
    }

    /// The rw segment: `.dynamic`, the zero-filled `.got` the loader fills
    /// through `.rela.dyn`, then the data image with every pointer
    /// initializer resolved to its link-time address (the matching
    /// `R_*_RELATIVE` entry slides it at load time) and every object-linked
    /// pc-relative slot holding `target - slot` at its width, split at the
    /// relro boundary; then the TLS template with its address constants
    /// resolved the same way.
    fn emit_rw_segment(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let seg = &self.seg;
        let dynamic = if !self.loader_tables {
            Vec::new()
        } else {
            self.dynamic_section(true)
        };
        debug_assert_eq!(dynamic.len() as u64, seg.dynamic_size);
        let ro_len = seg.ro_len;
        let mut data = image::bake_data_relocs(
            "ELF",
            ".data",
            build,
            ro_len,
            self.text_vmaddr(),
            None,
            &|off| self.data_off_to_vaddr(off),
        )?;
        let mut tdata = image::bake_tls_template(
            "ELF",
            ".tdata",
            &build.tls_data[..build.tls_init_size],
            &self.tls_reloc_sites()?,
        )?;
        // A slot `.relr.dyn` covers keeps its value, which DT_RELR adds to.
        if build.elf.no_apply_dynamic_relocs {
            for site in self.relative_sites()? {
                let (bytes, at) = match site.slot {
                    RelativeSlot::Data(off) => (&mut data, off - ro_len),
                    RelativeSlot::Tls(off) => (&mut tdata, off),
                };
                if !self.in_relr(&site) {
                    bytes[at as usize..at as usize + 8].fill(0);
                }
            }
        }
        let out = &mut self.out;
        let relro = &data[..seg.relro_size as usize];
        if seg.relro_ro {
            let at = seg.relro_off as usize;
            out[at..at + relro.len()].copy_from_slice(relro);
        }
        out.extend_from_slice(&dynamic);
        let mut got = vec![0u8; seg.got_size as usize];
        for (word, value) in self.tls_got_relocs().1 {
            got[word * 8..word * 8 + 8].copy_from_slice(&value.to_le_bytes());
        }
        let out = &mut self.out;
        out.extend_from_slice(&got);
        if !seg.relro_ro {
            out.resize(seg.relro_off as usize, 0);
            debug_assert_eq!(out.len() as u64, seg.relro_off);
            out.extend_from_slice(relro);
        }
        out.resize(seg.data_off as usize, 0);
        debug_assert_eq!(out.len() as u64, seg.data_off);
        out.extend_from_slice(&data[seg.relro_size as usize..]);
        out.resize(seg.tdata_off as usize, 0);
        debug_assert_eq!(out.len() as u64, seg.tdata_off);
        out.extend_from_slice(&tdata);
        out.resize(seg.segment2_end as usize, 0);
        debug_assert_eq!(out.len() as u64, self.tail.dwarf_off);
        Ok(())
    }

    /// The DWARF sections, the `--emit-relocs` tables, `.comment`, the
    /// static symbol table and `.shstrtab`, padded to the section header
    /// table.
    fn emit_tail(&mut self) {
        let tail = &self.tail;
        let out = &mut self.out;
        out.extend_from_slice(&tail.dwarf.debug_info);
        out.extend_from_slice(&tail.dwarf.debug_abbrev);
        out.extend_from_slice(&tail.dwarf.debug_line);
        out.extend_from_slice(&tail.dwarf.debug_str);
        out.extend_from_slice(&tail.dwarf.debug_frame);
        for (_, bytes) in &tail.dwarf.other {
            out.extend_from_slice(bytes);
        }
        if !tail.rela_text.is_empty() || !tail.rela_data.is_empty() {
            out.resize(tail.rela_text_off as usize, 0);
            out.extend_from_slice(&tail.rela_text);
            debug_assert_eq!(out.len() as u64, tail.rela_data_off);
            out.extend_from_slice(&tail.rela_data);
        }
        debug_assert_eq!(out.len() as u64, tail.comment_off);
        out.extend_from_slice(&tail.comment);
        if tail.emit_symtab {
            out.resize(tail.symtab_off as usize, 0);
            debug_assert_eq!(out.len() as u64, tail.symtab_off);
            out.extend_from_slice(&tail.symtab);
            debug_assert_eq!(out.len() as u64, tail.strtab_off);
            out.extend_from_slice(&tail.strtab);
        }
        debug_assert_eq!(out.len() as u64, tail.shstrtab_off);
        out.extend_from_slice(&tail.shstrtab);
        out.resize(tail.shdr_off as usize, 0);
        debug_assert_eq!(out.len() as u64, tail.shdr_off);
    }

    /// Append one section header, checking it lands where the plan says.
    fn shdr(&mut self, kind: Sec, shdr: Elf64Shdr) {
        assert_eq!(
            self.tail.plan.at(self.shdr_cursor),
            kind,
            "section header {} emitted out of plan order",
            self.shdr_cursor
        );
        self.shdr_cursor += 1;
        write_struct(&mut self.out, &shdr);
    }

    /// The headers of `slot`'s named sections.
    fn named_shdrs(&mut self, slot: Sec) {
        // A relro region on a read-only load.
        let read_only = slot == Sec::RelRo && self.seg.relro_ro;
        let named: Vec<Elf64Shdr> = self
            .named_in(slot)
            .map(|n| Elf64Shdr {
                sh_name: self.name_off(n.name),
                sh_type: if n.bss { SHT_NOBITS } else { SHT_PROGBITS },
                sh_flags: SHF_ALLOC
                    | if n.write && !read_only { SHF_WRITE } else { 0 }
                    | if slot == Sec::Text { SHF_EXECINSTR } else { 0 },
                sh_addr: n.addr,
                sh_offset: n.off,
                sh_size: n.size,
                sh_link: 0,
                sh_info: 0,
                sh_addralign: n.align,
                sh_entsize: 0,
            })
            .collect();
        for shdr in named {
            self.shdr(slot, shdr);
        }
    }

    /// The null sentinel and the dynamic-linking sections up to
    /// `.rela.dyn`.
    fn emit_dynamic_headers(&mut self) {
        let dynsym_shdr_idx = self.tail.plan.index_of(Sec::Dynsym) as u32;
        let dynstr_shdr_idx = self.tail.plan.index_of(Sec::Dynstr) as u32;
        let interp_len = interp_path(self.machine).len() as u64 + 1;
        let null = (
            Sec::Null,
            Elf64Shdr {
                sh_name: self.name_off(""),
                sh_type: SHT_NULL,
                ..Default::default()
            },
        );
        self.shdr(null.0, null.1);
        if self.build.elf.build_id != BuildId::None {
            let note = Elf64Shdr {
                sh_name: self.name_off(".note.gnu.build-id"),
                sh_type: SHT_NOTE,
                sh_flags: SHF_ALLOC,
                sh_addr: self.va(self.seg.note_off),
                sh_offset: self.seg.note_off,
                sh_size: self.build.elf.build_id.note_len() as u64,
                sh_addralign: 4,
                ..Default::default()
            };
            self.shdr(Sec::BuildId, note);
        }
        if !self.loader_tables {
            return;
        }
        let seg = &self.seg;
        let dynamic = &self.dynamic;
        let mut headers: Vec<(Sec, Elf64Shdr)> = Vec::new();
        if self.interpreted() {
            headers.push((
                Sec::Interp,
                Elf64Shdr {
                    sh_name: self.name_off(".interp"),
                    sh_type: SHT_PROGBITS,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.interp_off),
                    sh_offset: seg.interp_off,
                    sh_size: interp_len,
                    sh_addralign: 1,
                    ..Default::default()
                },
            ));
        }
        headers.extend([
            (
                Sec::Dynsym,
                Elf64Shdr {
                    sh_name: self.name_off(".dynsym"),
                    sh_type: SHT_DYNSYM,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.dynsym_off),
                    sh_offset: seg.dynsym_off,
                    sh_size: dynamic.dynsym.len() as u64,
                    sh_link: dynstr_shdr_idx,
                    sh_info: 1,
                    sh_addralign: 8,
                    sh_entsize: ELF64_SYM_SIZE,
                },
            ),
            (
                Sec::Dynstr,
                Elf64Shdr {
                    sh_name: self.name_off(".dynstr"),
                    sh_type: SHT_STRTAB,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.dynstr_off),
                    sh_offset: seg.dynstr_off,
                    sh_size: dynamic.dynstr.len() as u64,
                    sh_addralign: 1,
                    ..Default::default()
                },
            ),
            (
                Sec::Hash,
                Elf64Shdr {
                    sh_name: self.name_off(".hash"),
                    sh_type: SHT_HASH,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.hash_off),
                    sh_offset: seg.hash_off,
                    sh_size: dynamic.hash.len() as u64,
                    sh_link: dynsym_shdr_idx,
                    sh_addralign: 8,
                    sh_entsize: 4,
                    ..Default::default()
                },
            ),
        ]);
        if dynamic.has_versions {
            headers.push((
                Sec::GnuVersion,
                Elf64Shdr {
                    sh_name: self.name_off(".gnu.version"),
                    sh_type: SHT_GNU_VERSYM,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.gnu_version_off),
                    sh_offset: seg.gnu_version_off,
                    sh_size: dynamic.gnu_version.len() as u64,
                    sh_link: dynsym_shdr_idx,
                    sh_addralign: 2,
                    sh_entsize: 2,
                    ..Default::default()
                },
            ));
            headers.push((
                Sec::GnuVersionR,
                Elf64Shdr {
                    sh_name: self.name_off(".gnu.version_r"),
                    sh_type: SHT_GNU_VERNEED,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.gnu_version_r_off),
                    sh_offset: seg.gnu_version_r_off,
                    sh_size: dynamic.gnu_version_r.len() as u64,
                    sh_link: dynstr_shdr_idx,
                    sh_info: dynamic.verneed_groups.len() as u32,
                    sh_addralign: 8,
                    ..Default::default()
                },
            ));
        }
        headers.push((
            Sec::RelaDyn,
            Elf64Shdr {
                sh_name: self.name_off(".rela.dyn"),
                sh_type: SHT_RELA,
                sh_flags: SHF_ALLOC,
                sh_addr: self.va(seg.rela_off),
                sh_offset: seg.rela_off,
                sh_size: seg.rela_size,
                sh_link: dynsym_shdr_idx,
                sh_addralign: 8,
                sh_entsize: ELF64_RELA_SIZE,
                ..Default::default()
            },
        ));
        if self.relr {
            headers.push((
                Sec::RelrDyn,
                Elf64Shdr {
                    sh_name: self.name_off(".relr.dyn"),
                    sh_type: SHT_RELR,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.relr_off),
                    sh_offset: seg.relr_off,
                    sh_size: seg.relr_size,
                    sh_addralign: 8,
                    sh_entsize: 8,
                    ..Default::default()
                },
            ));
        }
        for (kind, shdr) in headers {
            self.shdr(kind, shdr);
        }
    }

    /// The loaded sections in address order: the named code sections,
    /// `.text`, `.rodata`, `.tdata`, `.dynamic`, `.got`, `.data.rel.ro`
    /// (`SHF_WRITE` like ld's: writable until the loader re-protects it),
    /// `.data`, `.tbss` and `.bss` (`SHT_NOBITS`; the rw load's `p_memsz`
    /// tail reserves the bytes, the header lets `size` attribute them), each
    /// data family followed by its named sections.
    fn emit_segment_headers(&mut self) {
        let build = self.build;
        let seg = &self.seg;
        let tail = &self.tail;
        let dynstr_shdr_idx = tail.plan.index_of(Sec::Dynstr) as u32;
        let alloc_shdr =
            |name: &str, sh_type: u32, sh_flags: u64, off: u64, size: u64, align: u64| Elf64Shdr {
                sh_name: self.name_off(name),
                sh_type,
                sh_flags,
                sh_addr: segment_vaddr(seg, off),
                sh_offset: off,
                sh_size: size,
                sh_link: 0,
                sh_info: 0,
                sh_addralign: align,
                sh_entsize: 0,
            };
        // A family's header covers its bytes ahead of its first named
        // section; a family its named sections fill takes none.
        let family = |slot: Sec| {
            let (full, base) = self.family_extent(slot);
            (self.family_header(slot)).then(|| self.family_size(slot, full, base))
        };
        let text_head = self.text_head();
        let mut headers: Vec<(Sec, Option<Elf64Shdr>)> = alloc::vec![(
            Sec::Text,
            Some(alloc_shdr(
                ".text",
                SHT_PROGBITS,
                SHF_ALLOC | SHF_EXECINSTR,
                seg.code_off + text_head,
                seg.code.len() as u64 - text_head,
                self.text_align,
            )),
        )];
        headers.push((
            Sec::RoData,
            family(Sec::RoData).map(|size| {
                alloc_shdr(
                    ".rodata",
                    SHT_PROGBITS,
                    SHF_ALLOC,
                    seg.rodata_off,
                    size,
                    build.data_align.max(8) as u64,
                )
            }),
        ));
        if seg.eh_hdr_len > 0 {
            headers.push((
                Sec::EhFrameHdr,
                Some(alloc_shdr(
                    ".eh_frame_hdr",
                    SHT_PROGBITS,
                    SHF_ALLOC,
                    seg.rodata_off + seg.eh_hdr_off,
                    seg.eh_hdr_len,
                    4,
                )),
            ));
        }
        if tail.has_tdata {
            headers.push((
                Sec::Tdata,
                Some(alloc_shdr(
                    ".tdata",
                    SHT_PROGBITS,
                    SHF_ALLOC | SHF_WRITE | SHF_TLS,
                    seg.tdata_off,
                    seg.tdata_size,
                    seg.tls_align,
                )),
            ));
        }
        if self.loader_tables {
            headers.push((
                Sec::Dynamic,
                Some(Elf64Shdr {
                    sh_link: dynstr_shdr_idx,
                    sh_entsize: ELF64_DYN_SIZE,
                    ..alloc_shdr(
                        ".dynamic",
                        SHT_DYNAMIC,
                        SHF_ALLOC | SHF_WRITE,
                        seg.dynamic_off,
                        seg.dynamic_size,
                        8,
                    )
                }),
            ));
            headers.push((
                Sec::Got,
                Some(Elf64Shdr {
                    sh_entsize: 8,
                    ..alloc_shdr(
                        ".got",
                        SHT_PROGBITS,
                        SHF_ALLOC | SHF_WRITE,
                        seg.got_off,
                        seg.got_size,
                        8,
                    )
                }),
            ));
        }
        headers.push((
            Sec::RelRo,
            family(Sec::RelRo).map(|size| {
                alloc_shdr(
                    ".data.rel.ro",
                    SHT_PROGBITS,
                    if seg.relro_ro {
                        SHF_ALLOC
                    } else {
                        SHF_ALLOC | SHF_WRITE
                    },
                    seg.relro_off,
                    size,
                    seg.data_align,
                )
            }),
        ));
        headers.push((
            Sec::Data,
            family(Sec::Data).map(|size| {
                alloc_shdr(
                    ".data",
                    SHT_PROGBITS,
                    SHF_ALLOC | SHF_WRITE,
                    seg.data_off,
                    size,
                    seg.data_align,
                )
            }),
        ));
        if tail.has_tbss {
            headers.push((
                Sec::Tbss,
                Some(alloc_shdr(
                    ".tbss",
                    SHT_NOBITS,
                    SHF_ALLOC | SHF_WRITE | SHF_TLS,
                    seg.tdata_off + seg.tdata_size,
                    seg.tbss_size,
                    seg.tls_align,
                )),
            ));
        }
        headers.push((
            Sec::Bss,
            family(Sec::Bss).map(|size| {
                alloc_shdr(
                    ".bss",
                    SHT_NOBITS,
                    SHF_ALLOC | SHF_WRITE,
                    seg.bss_off,
                    size,
                    seg.bss_align,
                )
            }),
        ));
        for (kind, shdr) in headers {
            if kind == Sec::Text {
                self.named_shdrs(kind);
            }
            if let Some(shdr) = shdr {
                self.shdr(kind, shdr);
            }
            if matches!(kind, Sec::RoData | Sec::RelRo | Sec::Data | Sec::Bss) {
                self.named_shdrs(kind);
            }
        }
    }

    /// The non-loaded tail: the five `.debug_*` sections under `-g`
    /// (`.debug_frame` carries the CFI an unwinder reads through optimized
    /// frames), the `--emit-relocs` tables against the static symtab's
    /// section symbols, `.comment`, the static symbol table (`sh_info` one
    /// past the last LOCAL, which is every entry), and `.shstrtab` last.
    fn emit_tail_headers(&mut self) {
        let tail = &self.tail;
        let unloaded =
            |name: u32, sh_type: u32, sh_flags: u64, off: u64, size: u64, align: u64| Elf64Shdr {
                sh_name: name,
                sh_type,
                sh_flags,
                sh_addr: 0,
                sh_offset: off,
                sh_size: size,
                sh_link: 0,
                sh_info: 0,
                sh_addralign: align,
                sh_entsize: 0,
            };
        let mut headers: Vec<(Sec, Elf64Shdr)> = Vec::new();
        if tail.emit_dwarf {
            let d = &tail.dwarf;
            for (name, off, bytes) in [
                (".debug_info", tail.dwarf_off, &d.debug_info),
                (".debug_abbrev", tail.dwarf_abbrev_off, &d.debug_abbrev),
                (".debug_line", tail.dwarf_line_off, &d.debug_line),
                (".debug_str", tail.dwarf_str_off, &d.debug_str),
                (".debug_frame", tail.dwarf_frame_off, &d.debug_frame),
            ]
            .into_iter()
            .chain(
                (d.other.iter())
                    .zip(&tail.dwarf_other_offs)
                    .map(|((name, bytes), &off)| (name.as_str(), off, bytes)),
            ) {
                headers.push((
                    Sec::Debug,
                    unloaded(
                        self.name_off(name),
                        SHT_PROGBITS,
                        0,
                        off,
                        bytes.len() as u64,
                        1,
                    ),
                ));
            }
        }
        let symtab_shdr_idx = tail.plan.index_of(Sec::Symtab) as u32;
        for (kind, name, off, bytes, target) in [
            (
                Sec::RelaText,
                ".rela.text",
                tail.rela_text_off,
                &tail.rela_text,
                Sec::Text,
            ),
            (
                Sec::RelaData,
                ".rela.data",
                tail.rela_data_off,
                &tail.rela_data,
                Sec::Data,
            ),
        ] {
            if bytes.is_empty() {
                continue;
            }
            headers.push((
                kind,
                Elf64Shdr {
                    sh_link: symtab_shdr_idx,
                    sh_info: tail.plan.family_index(target) as u32,
                    sh_entsize: ELF64_RELA_SIZE,
                    ..unloaded(
                        self.name_off(name),
                        SHT_RELA,
                        SHF_INFO_LINK,
                        off,
                        bytes.len() as u64,
                        8,
                    )
                },
            ));
        }
        headers.push((
            Sec::Comment,
            Elf64Shdr {
                sh_entsize: 1,
                ..unloaded(
                    self.name_off(".comment"),
                    SHT_PROGBITS,
                    SHF_MERGE | SHF_STRINGS,
                    tail.comment_off,
                    tail.comment.len() as u64,
                    1,
                )
            },
        ));
        if let Some(name_idx) = tail.symtab_name_idx {
            headers.push((
                Sec::Symtab,
                Elf64Shdr {
                    sh_link: tail.plan.index_of(Sec::Strtab) as u32,
                    sh_info: tail.symtab_locals,
                    sh_entsize: ELF64_SYM_SIZE,
                    ..unloaded(
                        tail.shstrtab_offsets[name_idx],
                        SHT_SYMTAB,
                        0,
                        tail.symtab_off,
                        tail.symtab.len() as u64,
                        8,
                    )
                },
            ));
            headers.push((
                Sec::Strtab,
                unloaded(
                    tail.shstrtab_offsets[name_idx + 1],
                    SHT_STRTAB,
                    0,
                    tail.strtab_off,
                    tail.strtab.len() as u64,
                    1,
                ),
            ));
        }
        headers.push((
            Sec::Shstrtab,
            unloaded(
                tail.shstrtab_offsets[tail.shstrtab_name_idx],
                SHT_STRTAB,
                0,
                tail.shstrtab_off,
                tail.shstrtab.len() as u64,
                1,
            ),
        ));
        for (kind, shdr) in headers {
            self.shdr(kind, shdr);
        }
        assert_eq!(
            self.shdr_cursor,
            self.tail.plan.len(),
            "section table length differs from the plan"
        );
        debug_assert_eq!(self.out.len() as u64, self.tail.total_filesize);
    }

    /// The code blob holds `build.text` at `stub_len`, so every fixup's
    /// `instr_offset` shifts by it.
    fn patch_fixups(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let machine = self.machine;
        let stub_len = self.stub_len;
        let code = CodePlacement {
            file_off: self.seg.code_off,
            vmaddr: self.va(self.seg.code_off),
        };
        let got_vmaddr = self.va(self.seg.got_off);
        let jt_vmaddr = self.va(self.seg.rodata_off) + self.seg.jt_off;
        let text_vmaddr = self.text_vmaddr();
        if let Some(exit_off) = self.seg.exit_call_offset {
            let exit_idx = build
                .imports
                .imports
                .iter()
                .position(|i| i.local_name == "exit")
                .ok_or_else(|| {
                    Self::internal(String::from(
                        "ELF image: the `_start` stub took the libc-exit tail but `exit` is \
                         not in the import set",
                    ))
                })?;
            patch_got_call(
                machine,
                &mut self.out,
                code,
                exit_off as u64,
                got_vmaddr + (exit_idx as u64) * 8,
                AddrPart::Whole,
                "_start exit fixup",
            )?;
        }
        for fx in &build.got_fixups {
            let instr_off = stub_len + fx.instr_offset as u64;
            let slot_vmaddr = got_vmaddr + (self.got_slot(fx) as u64) * 8;
            if fx.is_data_load && machine == Machine::X86_64 {
                crate::badc_codegen::require_whole_addr(fx.part, "GOT data-load fixup")?;
                patch_got_data_load(
                    &mut self.out,
                    code,
                    instr_off,
                    slot_vmaddr,
                    "GOT data-load fixup",
                )?;
            } else {
                patch_got_call(
                    machine,
                    &mut self.out,
                    code,
                    instr_off,
                    slot_vmaddr,
                    fx.part,
                    "GOT fixup",
                )?;
            }
        }
        for fx in &build.tls_got_fields {
            let site = stub_len + fx.site_text_offset;
            let entry_vmaddr = got_vmaddr + self.tls_got_word(fx.entry) as u64 * 8;
            let at = code.file_at(site);
            let pc = code.vmaddr_at(site) as i64;
            let patched = match fx.form {
                crate::badc_codegen::TlsGotForm::Pc32 => {
                    let value = entry_vmaddr as i64 + fx.addend - pc;
                    match (i32::try_from(value), self.out.get_mut(at..at + 4)) {
                        (Ok(disp), Some(field)) => {
                            field.copy_from_slice(&disp.to_le_bytes());
                            Ok(())
                        }
                        _ => Err(format!("cannot take {value}")),
                    }
                }
                crate::badc_codegen::TlsGotForm::A64Page => {
                    crate::badc_codegen::aarch64::patch::patch_adrp(
                        &mut self.out,
                        at,
                        pc,
                        entry_vmaddr as i64,
                    )
                    .map_err(|e| e.describe("thread-local GOT page"))
                }
                crate::badc_codegen::TlsGotForm::A64Lo12 => {
                    crate::badc_codegen::aarch64::patch::patch_lo12(
                        &mut self.out,
                        at,
                        entry_vmaddr as i64,
                    )
                    .map_err(|e| e.describe("thread-local GOT offset"))
                }
            };
            if let Err(why) = patched {
                return Err(Self::internal(format!(
                    "ELF: thread-local GOT field at file+{at:#x}: {why}"
                )));
            }
        }
        for fx in &build.got_pcrel_fixups {
            let site = stub_len + fx.site_text_offset;
            let slot_vmaddr = got_vmaddr + (fx.import_index as u64) * 8;
            let value = slot_vmaddr as i64 + fx.addend - code.vmaddr_at(site) as i64;
            let at = code.file_at(site);
            let (Ok(disp), Some(field)) = (i32::try_from(value), self.out.get_mut(at..at + 4))
            else {
                return Err(Self::internal(format!(
                    "ELF: GOT slot field at file+{at:#x} cannot take {value}"
                )));
            };
            field.copy_from_slice(&disp.to_le_bytes());
        }
        for fx in &build.data_fixups {
            let target = self
                .data_off_to_vaddr(fx.data_offset)
                .wrapping_add_signed(fx.addend);
            patch_addr_load(
                machine,
                &mut self.out,
                code,
                stub_len + fx.instr_offset as u64,
                target,
                fx.part,
                "data fixup",
            )?;
        }
        for fx in &build.base_fixups {
            let base = match fx.base {
                crate::badc_codegen::ImageAddr::ImportSlot(i) => got_vmaddr + (i as u64) * 8,
                crate::badc_codegen::ImageAddr::GotBase => got_vmaddr,
                _ => {
                    return Err(C5Error::hard(
                        Code::OBJECT_FORMAT,
                        "`__ImageBase` names a PE construct; an ELF image has none",
                    ));
                }
            };
            patch_addr_load(
                machine,
                &mut self.out,
                code,
                stub_len + fx.instr_offset as u64,
                base.wrapping_add(fx.offset as u64),
                fx.part,
                "GOT base fixup",
            )?;
        }
        for fx in &build.func_fixups {
            patch_addr_load(
                machine,
                &mut self.out,
                code,
                stub_len + fx.instr_offset as u64,
                (text_vmaddr + fx.target_native_offset as u64).wrapping_add_signed(fx.addend),
                fx.part,
                "func fixup",
            )?;
        }
        for f in &build.image_rel_fields {
            use crate::badc_codegen::ImageAddr;
            if f.to == ImageAddr::ImageBase || f.from == ImageAddr::ImageBase {
                return Err(C5Error::hard(
                    Code::OBJECT_FORMAT,
                    "`__ImageBase` names a PE construct; an ELF image has none",
                ));
            }
            let site = stub_len + f.site_text_offset;
            let addr = |a: ImageAddr| match a {
                ImageAddr::Site => code.vmaddr_at(site),
                ImageAddr::GotBase => got_vmaddr,
                ImageAddr::ImageBase => 0,
                ImageAddr::Text(off) => text_vmaddr + off,
                ImageAddr::Data(off) => self.data_off_to_vaddr(off),
                ImageAddr::ImportSlot(i) => got_vmaddr + (i as u64) * 8,
                ImageAddr::Absolute(v) => v,
            };
            let value = (addr(f.to) as i64)
                .wrapping_add(f.addend)
                .wrapping_sub(addr(f.from) as i64);
            let at = code.file_at(site);
            let bytes = value.to_le_bytes();
            let width = f.width as usize;
            let fits = width == 8 || i32::try_from(value).is_ok();
            let Some(field) = self.out.get_mut(at..at + width).filter(|_| fits) else {
                return Err(Self::internal(format!(
                    "ELF: GOT-relative field at file+{at:#x} cannot take {value:#x}"
                )));
            };
            field.copy_from_slice(&bytes[..width]);
        }
        for r in &build.text_pcrel_relocs {
            let site_vmaddr = text_vmaddr + r.site_text_offset;
            let target = self
                .data_off_to_vaddr(r.target_anchor)
                .wrapping_add(r.target_data_offset.wrapping_sub(r.target_anchor));
            let value = target as i64 - site_vmaddr as i64;
            let file_off = code.file_at(stub_len + r.site_text_offset);
            let width = r.width as usize;
            if file_off + width > self.out.len() {
                return Err(Self::internal(format!(
                    "ELF: text pcrel field {file_off:#x} past end of image ({})",
                    self.out.len()
                )));
            }
            if width == 8 {
                self.out[file_off..file_off + 8].copy_from_slice(&value.to_le_bytes());
                continue;
            }
            let Ok(v) = i32::try_from(value) else {
                return Err(super::image::out_of_reach(
                    "ELF",
                    &format!("text pcrel field {file_off:#x}"),
                    value,
                ));
            };
            self.out[file_off..file_off + 4].copy_from_slice(&v.to_le_bytes());
        }
        if self.emit_dyn && !build.text_abs_relocs.is_empty() {
            return Err(Self::internal(String::from(
                "ELF: an absolute text field cannot be written into a position-independent image",
            )));
        }
        for r in &build.text_abs_relocs {
            let value = if r.target_in_text {
                text_vmaddr + r.target_offset
            } else {
                self.data_off_to_vaddr(r.target_anchor)
                    .wrapping_add(r.target_offset.wrapping_sub(r.target_anchor))
            } as i64;
            let site = (code.file_off + stub_len + r.site_text_offset) as usize;
            let truncated = |field: &str| {
                C5Error::hard(
                    Code::RELOCATION,
                    format!(
                        "relocation truncated to fit: .text+{:#x} needs the absolute address \
                         {value:#x}, which {field} does not hold",
                        r.site_text_offset
                    ),
                )
            };
            if machine == Machine::Aarch64
                && let Some((group, signed, check)) =
                    super::elf_reloc_types::aarch64_movw_field(r.rtype)
            {
                use crate::badc_codegen::aarch64::patch;
                if let Some(bits) = check
                    && !patch::movw_fits(value, bits, signed)
                {
                    return Err(truncated("the MOVW group"));
                }
                let word = u32::from_le_bytes(self.out[site..site + 4].try_into().unwrap());
                let word = patch::movw_word(word, group, signed, value);
                self.out[site..site + 4].copy_from_slice(&word.to_le_bytes());
                continue;
            }
            let field = match machine {
                Machine::Aarch64 => super::elf_reloc_types::aarch64_abs_field(r.rtype),
                Machine::X86_64 => super::elf_reloc_types::x86_64_abs_field(r.rtype),
            };
            let Some((width, check)) = field else {
                return Err(Self::internal(format!(
                    "ELF: text absolute field {:#x} carries relocation type {} with no field width",
                    r.site_text_offset, r.rtype
                )));
            };
            if !check.admits(value, width) {
                return Err(truncated(&format!("a {width}-byte field")));
            }
            let width = width as usize;
            self.out[site..site + width].copy_from_slice(&value.to_le_bytes()[..width]);
        }
        for fx in &build.rodata.addr_fixups {
            patch_addr_load(
                machine,
                &mut self.out,
                code,
                stub_len + fx.code_offset as u64,
                jt_vmaddr + fx.rodata_offset,
                fx.part,
                "table fixup",
            )?;
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn write_phdr(
    out: &mut Vec<u8>,
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_filesz: u64,
    p_memsz: u64,
    p_align: u64,
) {
    write_struct(
        out,
        &Elf64Phdr {
            p_type,
            p_flags,
            p_offset,
            p_vaddr,
            p_paddr: p_vaddr,
            p_filesz,
            p_memsz,
            p_align,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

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
                main_executable: false,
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
