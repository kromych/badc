//! The sections that list functions to run at the start and at the end of a
//! program.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::mach_o_name::MachOSection;
use super::program::Program;
use super::symbol::{Symbol, SymbolClass};

/// The startup table a constructor-table section's entries join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitTable {
    /// `.init_array[.NNNNN]` / `.ctors`: lower priority first, `None` last.
    Init(Option<u32>),
    /// `.fini_array[.NNNNN]` / `.dtors`, run in reverse.
    Fini(Option<u32>),
    /// The C runtime's `.CRT$X<t><suffix>`, holding `<t><suffix>`: every
    /// unit's entries are ordered by it, as link.exe orders a grouped
    /// section's contributions, and each table runs forward.
    Crt(String),
}

/// The table of an `.init_array` / `.fini_array` section, its
/// `.NNNNN` priority variants, the C runtime's tables and Mach-O's sections
/// of initializers. `None` for any other name, including the `.rela.*`
/// companions. A non-numeric or out-of-range suffix is treated as the bare
/// (unprioritized) form.
pub fn init_table(name: &str) -> Option<InitTable> {
    if let Some(table) = crt_init_table(name).or_else(|| mach_o_init_table(name)) {
        return Some(table);
    }
    let (table, rest): (fn(Option<u32>) -> InitTable, _) =
        if let Some(r) = name.strip_prefix(".init_array") {
            (InitTable::Init, r)
        } else {
            (InitTable::Fini, name.strip_prefix(".fini_array")?)
        };
    if rest.is_empty() {
        return Some(table(None));
    }
    let digits = rest.strip_prefix('.')?;
    match digits.parse::<u32>() {
        Ok(p) if p <= 65535 => Some(table(Some(p))),
        _ => Some(table(None)),
    }
}

/// The C runtime's tables the image calls: its C initializers
/// (`.CRT$XI*`), constructors (`.CRT$XC*`), pre-terminators (`.CRT$XP*`),
/// terminators (`.CRT$XT*`) and TLS callbacks (`.CRT$XL*`).
pub fn crt_init_table(name: &str) -> Option<InitTable> {
    let rest = name.strip_prefix(".CRT$X")?;
    matches!(rest.as_bytes().first()?, b'I' | b'C' | b'P' | b'T' | b'L')
        .then(|| InitTable::Crt(rest.to_string()))
}

/// The table of a Mach-O section of initializers.
fn mach_o_init_table(name: &str) -> Option<InitTable> {
    let is_init = MachOSection::parse(name).is_ok_and(|spec| spec.elf_name() == ".init_array");
    is_init.then_some(InitTable::Init(None))
}

/// A place for the address of a function, in an object that a unit puts into
/// one of these sections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSlot {
    pub table: InitTable,
    /// The place in [`Program::data`].
    pub offset: usize,
}

impl Program {
    /// The unit's slots, in the order in which a section has them: that of
    /// the declarations.
    pub fn table_slots(&self) -> Vec<TableSlot> {
        let width = self.target.ptr_width_bytes();
        let is_object = |s: &&Symbol| {
            let is_here = s.defined_here && !s.is_alias && !s.is_thread_local;
            is_here && s.class == SymbolClass::Glo as i64
        };
        let mut slots = Vec::new();
        for s in self.symbols.iter().filter(is_object) {
            let Some(table) = s.section_name.as_deref().and_then(init_table) else {
                continue;
            };
            let start = s.val as usize;
            let offsets = (start..start + s.data_byte_size.max(0) as usize).step_by(width);
            slots.extend(offsets.map(|offset| TableSlot {
                table: table.clone(),
                offset,
            }));
        }
        slots
    }

    /// Whether the unit lists functions that run at the end.
    pub fn has_destructors(&self) -> bool {
        let in_data = || self.table_slots().into_iter().map(|slot| slot.table);
        self.init_funcs.iter().any(|f| f.is_destructor)
            || in_data().any(|table| matches!(table, InitTable::Fini(_)))
    }
}

/// The entries of all units in the order in which an image has them.
pub struct InitOrder<T> {
    /// Run forward at the start.
    pub init: Vec<T>,
    /// Run backward at the end.
    pub fini: Vec<T>,
    pub tls_callbacks: Vec<T>,
}

/// Orders `entries`, which are in link order. GNU tables run prioritized
/// ascending, then unprioritized; the C runtime's run ahead of them at the
/// start and after them at the end, ordered by section name.
pub fn init_order<T>(entries: impl IntoIterator<Item = (InitTable, T)>) -> InitOrder<T> {
    let (mut init, mut fini, mut crt) = (Vec::new(), Vec::new(), Vec::new());
    for (table, entry) in entries {
        match table {
            InitTable::Init(priority) => init.push((priority, entry)),
            InitTable::Fini(priority) => fini.push((priority, entry)),
            InitTable::Crt(name) => crt.push((name, entry)),
        }
    }
    let rank = |&(priority, _): &(Option<u32>, T)| (priority.is_none(), priority);
    init.sort_by_key(rank);
    fini.sort_by_key(rank);
    crt.sort_by(|a, b| a.0.cmp(&b.0));
    let mut table = |t: u8| -> Vec<T> {
        let is_in = |e: &mut (String, T)| e.0.as_bytes().first() == Some(&t);
        crt.extract_if(.., is_in).map(|e| e.1).collect()
    };
    let (mut starting, mut ending) = (table(b'I'), table(b'P'));
    starting.extend(table(b'C'));
    starting.extend(init.into_iter().map(|e| e.1));
    ending.extend(table(b'T'));
    ending.reverse();
    ending.extend(fini.into_iter().map(|e| e.1));
    InitOrder {
        init: starting,
        fini: ending,
        tls_callbacks: table(b'L'),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_have_the_order_of_a_link() {
        let names = [
            ".init_array",
            ".CRT$XCU",
            ".init_array.00200",
            ".fini_array",
            ".CRT$XIA",
            "__DATA,__mod_init_func",
            ".init_array.5",
            ".CRT$XTA",
            ".CRT$XCA",
            ".CRT$XPZ",
            ".fini_array.7",
            ".CRT$XLB",
            "__DATA,__own,mod_init_funcs",
        ];
        let order = init_order(names.map(|name| (init_table(name).unwrap(), name)));
        let init = [
            ".CRT$XIA",
            ".CRT$XCA",
            ".CRT$XCU",
            ".init_array.5",
            ".init_array.00200",
            ".init_array",
            "__DATA,__mod_init_func",
            "__DATA,__own,mod_init_funcs",
        ];
        assert_eq!(order.init, init);
        let fini = [".CRT$XTA", ".CRT$XPZ", ".fini_array.7", ".fini_array"];
        assert_eq!(order.fini, fini);
        assert_eq!(order.tls_callbacks, [".CRT$XLB"]);
        for name in [
            ".data",
            "__DATA,__const",
            "__DATA,__mod_term_func,mod_term_funcs",
        ] {
            assert_eq!(init_table(name), None, "{name}");
        }
    }
}
