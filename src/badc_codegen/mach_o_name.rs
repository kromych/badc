//! Mach-O spells the C identifier `f` as the symbol `_f`; badc's names carry
//! the C spelling. A Mach-O symbol without the underscore (an asm label
//! `"x"`, a label `x:`) leads with [`RAW`]. The Mach-O writer and readers and
//! assembly's output convert; ELF and PE names are the symbols as written.

use alloc::borrow::Cow;

/// Leads the name of a Mach-O symbol written without the C underscore.
pub const RAW: char = '\u{1}';

/// How Mach-O spells the symbol `name`.
pub fn spelling(name: &str) -> Cow<'_, str> {
    match name.strip_prefix(RAW) {
        Some(raw) => Cow::Borrowed(raw),
        None => Cow::Owned(alloc::format!("_{name}")),
    }
}

/// badc's name for the Mach-O symbol `sym`.
pub fn name(sym: &str) -> Cow<'_, str> {
    match sym.strip_prefix('_') {
        Some(c_name) => Cow::Borrowed(c_name),
        None if sym.is_empty() => Cow::Borrowed(sym),
        None => Cow::Owned(alloc::format!("{RAW}{sym}")),
    }
}

/// `text` without the marker, which leaves a raw name as the file spells it.
pub fn shown(text: &str) -> Cow<'_, str> {
    match text.contains(RAW) {
        true => Cow::Owned(text.replace(RAW, "")),
        false => Cow::Borrowed(text),
    }
}

/// The ELF section badc's objects spell the Apple section `seg,sect` as: one
/// the Mach-O writer lays out itself. Another pair keeps `seg,sect` as its
/// name.
pub fn standard_section(seg: &str, sect: &str) -> Option<&'static str> {
    match (seg, sect) {
        ("__TEXT", "__text") => Some(".text"),
        ("__TEXT", "__const") => Some(".rodata"),
        ("__DATA" | "__DATA_CONST", "__const") => Some(".data.rel.ro"),
        ("__DATA", "__data") => Some(".data"),
        ("__DATA", "__bss" | "__common") => Some(".bss"),
        ("__DATA" | "__DATA_CONST", "__mod_init_func") => Some(".init_array"),
        _ => None,
    }
}

/// A segment or section name: 1 to 16 bytes, which the load command holds.
fn section_field(f: &str) -> bool {
    (1..=16).contains(&f.len()) && !f.contains(',')
}

/// The segment and section of a section named `seg,sect`.
pub fn section_pair(name: &str) -> Option<(&str, &str)> {
    let (seg, sect) = name.split_once(',')?;
    (section_field(seg) && section_field(sect)).then_some((seg, sect))
}

/// The `section_64` types by their assembler names, as `<mach-o/loader.h>`
/// numbers them; a type with no name is not written in a specifier.
const SECTION_TYPES: [&str; 0x16] = [
    "regular",
    "zerofill",
    "cstring_literals",
    "4byte_literals",
    "8byte_literals",
    "literal_pointers",
    "non_lazy_symbol_pointers",
    "lazy_symbol_pointers",
    "symbol_stubs",
    "mod_init_funcs",
    "mod_term_funcs",
    "coalesced",
    "",
    "interposing",
    "16byte_literals",
    "",
    "",
    "thread_local_regular",
    "thread_local_zerofill",
    "thread_local_variables",
    "thread_local_variable_pointers",
    "thread_local_init_function_pointers",
];

pub(crate) const S_REGULAR: u32 = 0x0;
pub(crate) const S_ZEROFILL: u32 = 0x1;
pub(crate) const S_CSTRING_LITERALS: u32 = 0x2;
pub(crate) const S_4BYTE_LITERALS: u32 = 0x3;
pub(crate) const S_8BYTE_LITERALS: u32 = 0x4;
const S_SYMBOL_STUBS: u32 = 0x8;
const S_MOD_INIT_FUNC_POINTERS: u32 = 0x9;
const S_COALESCED: u32 = 0xB;
pub(crate) const S_16BYTE_LITERALS: u32 = 0xE;
pub(crate) const SECTION_TYPE: u32 = 0xFF;
pub(crate) const S_ATTR_PURE_INSTRUCTIONS: u32 = 0x8000_0000;

/// The section attributes by their assembler names; `none` sets none.
const SECTION_ATTRIBUTES: [(&str, u32); 8] = [
    ("pure_instructions", S_ATTR_PURE_INSTRUCTIONS),
    ("no_toc", 0x4000_0000),
    ("strip_static_syms", 0x2000_0000),
    ("no_dead_strip", 0x1000_0000),
    ("live_support", 0x0800_0000),
    ("self_modifying_code", 0x0400_0000),
    ("debug", 0x0200_0000),
    ("none", 0),
];

/// A section specifier `segname,sectname[,type[,attributes[,stub size]]]`
/// as ld64's assembler and clang read one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MachOSection<'a> {
    pub seg: &'a str,
    pub sect: &'a str,
    /// The `section_64` flags: the type and the attributes.
    pub flags: u32,
    pub stub_size: u32,
}

impl<'a> MachOSection<'a> {
    pub fn parse(spec: &'a str) -> Result<Self, &'static str> {
        Self::from_fields(spec.split(','))
    }

    /// The specifier whose comma-separated fields `fields` yields.
    pub(crate) fn from_fields(
        mut fields: impl Iterator<Item = &'a str>,
    ) -> Result<Self, &'static str> {
        let mut next = || fields.next().map_or("", str::trim);
        let (seg, sect, ty, attrs, stub) = (next(), next(), next(), next(), next());
        if sect.is_empty() {
            return Err("requires a segment and section separated by a comma");
        }
        if !section_field(seg) {
            return Err("requires a segment whose length is between 1 and 16 characters");
        }
        if !section_field(sect) {
            return Err("requires a section whose length is between 1 and 16 characters");
        }
        let mut spec = Self {
            seg,
            sect,
            flags: S_REGULAR,
            stub_size: 0,
        };
        if ty.is_empty() {
            return Ok(spec);
        }
        let known = SECTION_TYPES.iter().position(|&t| !t.is_empty() && t == ty);
        spec.flags = known.ok_or("uses an unknown section type")? as u32;
        for attr in attrs.split('+').map(str::trim).filter(|a| !a.is_empty()) {
            let bit = SECTION_ATTRIBUTES.iter().find(|a| a.0 == attr);
            spec.flags |= bit.ok_or("has invalid attribute")?.1;
        }
        match (spec.kind() == S_SYMBOL_STUBS, stub.is_empty()) {
            (true, true) => Err("of type 'symbol_stubs' requires a size specifier"),
            (false, false) => Err(
                "cannot have a stub size specified because it does not have type 'symbol_stubs'",
            ),
            (true, false) => {
                spec.stub_size = parse_size(stub).ok_or("has a malformed stub size")?;
                Ok(spec)
            }
            (false, true) => Ok(spec),
        }
    }

    pub(crate) fn kind(&self) -> u32 {
        self.flags & SECTION_TYPE
    }

    /// The ELF section badc's objects carry this section as.
    pub(crate) fn elf_name(&self) -> alloc::string::String {
        let sect = match self.kind() {
            S_MOD_INIT_FUNC_POINTERS => "__mod_init_func",
            _ => self.sect,
        };
        match standard_section(self.seg, sect) {
            Some(name) => name.into(),
            None => alloc::format!("{},{}", self.seg, self.sect),
        }
    }

    pub fn literal_size(&self) -> Option<u8> {
        literal_size(self.kind())
    }

    /// How badc's ELF objects carry the section for a function (`code`) or
    /// an object; the segment decides the access, as ld64 places it.
    pub fn elf_form(&self, code: bool) -> Result<ElfForm, alloc::string::String> {
        if !self.kind_is_modeled() {
            let ty = self.kind_name();
            return Err(alloc::format!(
                "section `{self}` has type `{ty}`, which badc's images do not model"
            ));
        }
        let code = code || self.flags & S_ATTR_PURE_INSTRUCTIONS != 0;
        let zerofill = self.kind() == S_ZEROFILL;
        let seg = self.seg;
        let (access, nobits) = match (seg, standard_section(seg, self.sect)) {
            (_, Some(".text")) => ("ax", false),
            (_, Some(".rodata")) => ("a", false),
            (_, Some(".bss")) => ("aw", true),
            (_, Some(_)) => ("aw", false),
            ("__DATA", None) => ("aw", zerofill),
            ("__TEXT" | "__DATA_CONST", None) if zerofill => {
                return Err(alloc::format!(
                    "zero-fill section `{self}` is in segment `{seg}`, where badc's images \
                     do not model one"
                ));
            }
            ("__TEXT", None) if code => ("ax", false),
            ("__TEXT", None) => ("a", false),
            ("__DATA_CONST", None) => ("aw", false),
            _ => {
                return Err(alloc::format!(
                    "section `{self}` is in segment `{seg}`, which badc's images do not model"
                ));
            }
        };
        let mut flags = alloc::string::String::from(access);
        let entsize = self.literal_size().unwrap_or(0);
        flags.push_str(match entsize {
            0 => "",
            1 => "MS",
            _ => "M",
        });
        Ok(ElfForm {
            name: self.elf_name(),
            flags,
            nobits,
            entsize,
        })
    }

    /// Whether badc's images hold the type; the others are tables ld64 or dyld reads.
    pub(crate) fn kind_is_modeled(&self) -> bool {
        let kinds = [S_REGULAR, S_ZEROFILL, S_COALESCED, S_MOD_INIT_FUNC_POINTERS];
        kinds.contains(&self.kind()) || self.literal_size().is_some()
    }

    /// The type's assembler name.
    pub fn kind_name(&self) -> &'static str {
        SECTION_TYPES
            .get(self.kind() as usize)
            .copied()
            .unwrap_or("")
    }
}

/// The specifier with its fields trimmed and its defaults left out.
impl core::fmt::Display for MachOSection<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{},{}", self.seg, self.sect)?;
        let attrs = self.flags & !SECTION_TYPE;
        if self.flags == S_REGULAR && self.stub_size == 0 {
            return Ok(());
        }
        write!(f, ",{}", self.kind_name())?;
        let names = SECTION_ATTRIBUTES
            .iter()
            .filter(|a| a.1 != 0 && attrs & a.1 != 0);
        let mut sep = ",";
        for (name, _) in names {
            write!(f, "{sep}{name}")?;
            sep = "+";
        }
        match self.stub_size {
            0 => Ok(()),
            n if attrs == 0 => write!(f, ",none,{n}"),
            n => write!(f, ",{n}"),
        }
    }
}

/// The constant size of the literal section type `kind`: 1 for strings.
pub fn literal_size(kind: u32) -> Option<u8> {
    match kind {
        S_CSTRING_LITERALS => Some(1),
        S_4BYTE_LITERALS => Some(4),
        S_8BYTE_LITERALS => Some(8),
        S_16BYTE_LITERALS => Some(16),
        _ => None,
    }
}

/// The literal section type whose constants are `size` bytes.
pub fn literal_type(size: u8) -> u32 {
    [
        S_CSTRING_LITERALS,
        S_4BYTE_LITERALS,
        S_8BYTE_LITERALS,
        S_16BYTE_LITERALS,
    ]
    .into_iter()
    .find(|&t| literal_size(t) == Some(size))
    .unwrap_or(S_REGULAR)
}

/// A Mach-O section as badc's ELF objects carry it ([`MachOSection::elf_form`]).
pub struct ElfForm {
    pub name: alloc::string::String,
    pub flags: alloc::string::String,
    pub nobits: bool,
    pub entsize: u8,
}

/// A stub size as `StringRef::getAsInteger` with radix 0 reads one.
fn parse_size(text: &str) -> Option<u32> {
    let prefixed = |p: &str| {
        text.get(..2)
            .filter(|t| t.eq_ignore_ascii_case(p))
            .map(|_| &text[2..])
    };
    let (digits, radix) = match (prefixed("0x"), prefixed("0b"), text.strip_prefix("0o")) {
        (Some(d), ..) => (d, 16),
        (_, Some(d), _) => (d, 2),
        (.., Some(d)) => (d, 8),
        _ if text.len() > 1 && text.starts_with('0') => (&text[1..], 8),
        _ => (text, 10),
    };
    let digits = digits
        .bytes()
        .all(|b| b.is_ascii_alphanumeric())
        .then_some(digits)?;
    u32::from_str_radix(digits, radix).ok()
}

/// The section `seg,sect` whose start (`true`) or end ld64's
/// `section$start$seg$sect` / `section$end$seg$sect` names, given badc's name
/// of the symbol. The segment ends at the first `$`.
pub fn section_bound(name: &str) -> Option<(&str, &str, bool)> {
    let raw = name.strip_prefix(RAW)?;
    let (rest, start) = match raw.strip_prefix("section$start$") {
        Some(rest) => (rest, true),
        None => (raw.strip_prefix("section$end$")?, false),
    };
    let (seg, sect) = rest.split_once('$')?;
    (section_field(seg) && section_field(sect)).then_some((seg, sect, start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_round_trips_through_its_mach_o_spelling() {
        for (sym, internal) in [
            ("_f", "f"),
            ("__f", "_f"),
            ("other", "\u{1}other"),
            ("", ""),
        ] {
            assert_eq!(name(sym), internal);
            if !sym.is_empty() {
                assert_eq!(spelling(internal), sym);
            }
        }
        assert_eq!(shown("undefined `\u{1}other`"), "undefined `other`");
    }

    #[test]
    fn a_section_bound_names_its_segment_and_section() {
        for (sym, bound) in [
            (
                "\u{1}section$start$__DATA$__x",
                Some(("__DATA", "__x", true)),
            ),
            (
                "\u{1}section$end$__TEXT$a$b",
                Some(("__TEXT", "a$b", false)),
            ),
            ("section$start$__DATA$__x", None),
            ("\u{1}section$start$__DATA", None),
            ("\u{1}section$start$__DATA$__seventeen_bytes", None),
        ] {
            assert_eq!(section_bound(sym), bound, "{sym:?}");
        }
        assert_eq!(section_pair("__DATA,__x"), Some(("__DATA", "__x")));
        assert_eq!(section_pair(".data"), None);
        assert_eq!(section_pair("a,b,c"), None);
    }

    /// A specifier reads and is refused as ld64's assembler and clang read it.
    #[test]
    fn a_section_specifier_reads_as_ld64_reads_it() {
        for (spec, shown, flags) in [
            ("__DATA,__x", "__DATA,__x", S_REGULAR),
            (" __DATA , __x , regular , none ", "__DATA,__x", S_REGULAR),
            (
                "__TEXT,__s,cstring_literals",
                "__TEXT,__s,cstring_literals",
                2,
            ),
            (
                "__DATA,__x,regular,no_dead_strip+live_support",
                "__DATA,__x,regular,no_dead_strip+live_support",
                0x1800_0000,
            ),
            (
                "__TEXT,__st,symbol_stubs,none,0x10",
                "__TEXT,__st,symbol_stubs,none,16",
                8,
            ),
            ("__DATA,__x,,", "__DATA,__x", S_REGULAR),
            (
                "__TEXT,__st,symbol_stubs,,0B101",
                "__TEXT,__st,symbol_stubs,none,5",
                8,
            ),
            (
                "__TEXT,__st,symbol_stubs,,012",
                "__TEXT,__st,symbol_stubs,none,10",
                8,
            ),
        ] {
            let s = MachOSection::parse(spec).expect(spec);
            assert_eq!(
                (alloc::format!("{s}").as_str(), s.flags),
                (shown, flags),
                "{spec}"
            );
        }
        for (spec, why) in [
            ("__DATA", "requires a segment and section"),
            (",__x", "requires a segment whose length"),
            (
                "__DATA,__0123456789abcdefg",
                "requires a section whose length",
            ),
            ("__DATA,__x,bogus", "unknown section type"),
            ("__DATA,__x,regular,bogus", "invalid attribute"),
            ("__DATA,__x,symbol_stubs", "requires a size specifier"),
            ("__DATA,__x,regular,none,4", "cannot have a stub size"),
            ("__TEXT,__st,symbol_stubs,none,4z", "malformed stub size"),
            ("__TEXT,__st,symbol_stubs,none,+4", "malformed stub size"),
        ] {
            let err = MachOSection::parse(spec).expect_err(spec);
            assert!(err.contains(why), "{spec}: {err}");
        }
        let cstring = MachOSection::parse("__TEXT,__oslogstring,cstring_literals").unwrap();
        assert_eq!(
            (cstring.elf_name().as_str(), cstring.literal_size()),
            ("__TEXT,__oslogstring", Some(1))
        );
        assert_eq!(
            MachOSection::parse("__TEXT,__const").unwrap().elf_name(),
            ".rodata"
        );
    }
}
