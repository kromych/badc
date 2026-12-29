//! ELF constants of the gABI and the x86-64 and AArch64 supplements, shared
//! by the ELF readers and writers.

/// `EI_OSABI` for an image that relies on the GNU extensions.
pub const ELFOSABI_GNU: u8 = 3;

pub const EV_CURRENT: u8 = 1;

pub const ET_DYN: u16 = 3;
pub const ET_EXEC: u16 = 2;
pub const ET_REL: u16 = 1;

pub const EM_386: u16 = 3;
pub const EM_AARCH64: u16 = 183;
pub const EM_X86_64: u16 = 62;

pub const SHN_ABS: u16 = 0xfff1;
pub const SHN_COMMON: u16 = 0xfff2;
pub const SHN_LORESERVE: u16 = 0xff00;
pub const SHN_UNDEF: u16 = 0;
/// The section index that defers to the `SHT_SYMTAB_SHNDX` table, and in
/// `e_shstrndx` to section 0's `sh_link`.
pub const SHN_XINDEX: u16 = 0xffff;

/// `SHT_DYNAMIC` -- the dynamic-linking directive array.
pub const SHT_DYNAMIC: u32 = 6;
/// `SHT_DYNSYM` -- the loader-visible dynamic symbol table.
pub const SHT_DYNSYM: u32 = 11;
pub const SHT_FINI_ARRAY: u32 = 15;
pub const SHT_GNU_VERDEF: u32 = 0x6fff_fffd;
pub const SHT_GNU_VERNEED: u32 = 0x6fff_fffe;
pub const SHT_GNU_VERSYM: u32 = 0x6fff_ffff;
pub const SHT_GROUP: u32 = 17;
pub const SHT_HASH: u32 = 5;
pub const SHT_INIT_ARRAY: u32 = 14;
/// `.deplibs`, which only a link that searches default libraries reads.
pub const SHT_LLVM_DEPENDENT_LIBRARIES: u32 = 0x6fff4c04;
pub const SHT_NOBITS: u32 = 8;
pub const SHT_NOTE: u32 = 7;
pub const SHT_PREINIT_ARRAY: u32 = 16;
pub const SHT_PROGBITS: u32 = 1;
pub const SHT_REL: u32 = 9;
pub const SHT_RELA: u32 = 4;
pub const SHT_RELR: u32 = 19;
pub const SHT_STRTAB: u32 = 3;
/// Section types (gABI 4.1 `sh_type`) a relocatable object's reader consumes.
pub const SHT_SYMTAB: u32 = 2;
pub const SHT_SYMTAB_SHNDX: u32 = 18;
pub const SHT_X86_64_UNWIND: u32 = 0x7000_0001;

pub const SHF_ALLOC: u64 = 0x2;
pub const SHF_EXECINSTR: u64 = 0x4;
pub const SHF_GNU_RETAIN: u64 = 0x0020_0000;
pub const SHF_GROUP: u64 = 0x200;
pub const SHF_INFO_LINK: u64 = 0x40;
pub const SHF_LINK_ORDER: u64 = 0x80;
pub const SHF_MERGE: u64 = 0x10;
pub const SHF_STRINGS: u64 = 0x20;
pub const SHF_TLS: u64 = 0x400;
pub const SHF_WRITE: u64 = 0x1;

pub const GRP_COMDAT: u32 = 1;

pub const STB_GLOBAL: u8 = 1;
pub const STB_GNU_UNIQUE: u8 = 10;
/// The `st_info` binding and type of an image symbol (ELF gABI 4.19).
pub const STB_LOCAL: u8 = 0;
pub const STB_WEAK: u8 = 2;

pub const STT_FILE: u8 = 4;
pub const STT_FUNC: u8 = 2;
pub const STT_GNU_IFUNC: u8 = 10;
/// `st_info & 0xf` symbol types the linker distinguishes.
pub const STT_NOTYPE: u8 = 0;
pub const STT_OBJECT: u8 = 1;
pub const STT_SECTION: u8 = 3;
pub const STT_TLS: u8 = 6;

/// `st_other & 0x3` -- the only visibility that reaches the dynamic
/// symbol table.
pub const STV_DEFAULT: u8 = 0;
pub const STV_HIDDEN: u8 = 2;
pub const STV_INTERNAL: u8 = 1;
pub const STV_PROTECTED: u8 = 3;

pub const PT_DYNAMIC: u32 = 2;
pub const PT_GNU_EH_FRAME: u32 = 0x6474e550;
pub const PT_GNU_RELRO: u32 = 0x6474_E552;
pub const PT_GNU_STACK: u32 = 0x6474e551;
pub const PT_INTERP: u32 = 3;
pub const PT_LOAD: u32 = 1;
pub const PT_NOTE: u32 = 4;
pub const PT_PHDR: u32 = 6;
pub const PT_TLS: u32 = 7;

pub const PF_R: u32 = 4;
pub const PF_W: u32 = 2;
pub const PF_X: u32 = 1;

pub const DT_SONAME: u64 = 14;
pub const DT_BIND_NOW: u64 = 24;
pub const DT_DEBUG: u64 = 21;
pub const DT_FINI_ARRAY: u64 = 26;
pub const DT_FINI_ARRAYSZ: u64 = 28;
pub const DT_FLAGS: u64 = 30;
pub const DT_FLAGS_1: u64 = 0x6fff_fffb;
pub const DT_HASH: u64 = 4;
pub const DT_INIT_ARRAY: u64 = 25;
pub const DT_INIT_ARRAYSZ: u64 = 27;
pub const DT_JMPREL: u64 = 23;
pub const DT_NEEDED: u64 = 1;
pub const DT_NULL: u64 = 0;
pub const DT_PLTGOT: u64 = 3;
pub const DT_PLTREL: u64 = 20;
pub const DT_PLTRELSZ: u64 = 2;
pub const DT_RELA: u64 = 7;
pub const DT_RELAENT: u64 = 9;
pub const DT_RELASZ: u64 = 8;
pub const DT_RELR: u64 = 36;
pub const DT_RELRENT: u64 = 37;
pub const DT_RELRSZ: u64 = 35;
pub const DT_RUNPATH: u64 = 29;
pub const DT_STRSZ: u64 = 10;
pub const DT_STRTAB: u64 = 5;
pub const DT_SYMBOLIC: u64 = 16;
pub const DT_SYMENT: u64 = 11;
pub const DT_SYMTAB: u64 = 6;
pub const DT_VERSYM: u64 = 0x6fff_fff0;

pub const NT_GNU_PROPERTY_TYPE_0: u32 = 5;

pub const VER_NDX_GLOBAL: u16 = 1;
/// The `.gnu.version` flag of a definition at a non-default version,
/// `name@VER`.
pub const VERSYM_HIDDEN: u16 = 0x8000;
/// Version index of a symbol with no version, and of the base node.
pub const VER_NDX_LOCAL: u16 = 0;

pub const ELF64_DYN_SIZE: u64 = 16;
