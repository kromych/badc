//! The registers for operands of inline assembly, as in the tables of the Reference
//! (`asm.register-operands` and `asm.register-names`).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::badc_codegen::Target;
use crate::rust::ast::AsmReg;

/// The classes of x86-64 and AArch64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Reg,
    /// The general registers of x86 whose second byte has a name.
    RegAbcd,
    /// The low bytes of the general registers of x86.
    RegByte,
    Xmm,
    Ymm,
    Zmm,
    /// The masks of x86.
    Kreg,
    Vreg,
    VregLow16,
    /// The class with this name, whose registers have no operands: code can only overwrite them.
    Clobbers(&'static str),
}

/// What a register holds: a value of so many bytes. Addresses are integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    Int(u64),
    Float(u64),
    Vector(u64),
}

/// What an operand asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Register {
    pub class: Class,
    /// The one of the class that it names.
    pub number: Option<u8>,
}

use Held::{Float, Int, Vector};

/// The types that a class holds, by the feature that they need.
type Types = &'static [(Option<&'static str>, &'static [Held])];

const CLOBBERS: [&str; 5] = ["kreg0", "mmx_reg", "tmm_reg", "x87_reg", "preg"];

impl Class {
    fn name(self) -> &'static str {
        match self {
            Self::Reg => "reg",
            Self::RegAbcd => "reg_abcd",
            Self::RegByte => "reg_byte",
            Self::Xmm => "xmm_reg",
            Self::Ymm => "ymm_reg",
            Self::Zmm => "zmm_reg",
            Self::Kreg => "kreg",
            Self::Vreg => "vreg",
            Self::VregLow16 => "vreg_low16",
            Self::Clobbers(name) => name,
        }
    }

    fn named(name: &str, is_arm: bool) -> Option<Self> {
        let clobbers = CLOBBERS.iter().find(|c| **c == name);
        let all = match is_arm {
            true => &[Self::Reg, Self::Vreg, Self::VregLow16][..],
            false => &[
                Self::Reg,
                Self::RegAbcd,
                Self::RegByte,
                Self::Xmm,
                Self::Ymm,
                Self::Zmm,
                Self::Kreg,
            ],
        };
        let found = all.iter().find(|c| c.name() == name).copied();
        found.or_else(|| {
            let name = clobbers.filter(|c| (**c == "preg") == is_arm)?;
            Some(Self::Clobbers(name))
        })
    }

    fn types(self, is_arm: bool) -> Types {
        match self {
            Self::Reg if is_arm => &[(
                None,
                &[Int(1), Int(2), Int(4), Int(8), Float(2), Float(4), Float(8)],
            )],
            Self::Reg | Self::RegAbcd => &[(
                None,
                &[Int(2), Int(4), Int(8), Float(2), Float(4), Float(8)],
            )],
            Self::RegByte => &[(None, &[Int(1)])],
            Self::Xmm => &[(
                Some("sse"),
                &[
                    Int(4),
                    Int(8),
                    Int(16),
                    Float(2),
                    Float(4),
                    Float(8),
                    Float(16),
                    Vector(16),
                ],
            )],
            Self::Ymm => &[(
                Some("avx"),
                &[
                    Int(4),
                    Int(8),
                    Int(16),
                    Float(2),
                    Float(4),
                    Float(8),
                    Float(16),
                    Vector(16),
                    Vector(32),
                ],
            )],
            Self::Zmm => &[(
                Some("avx512f"),
                &[
                    Int(4),
                    Int(8),
                    Int(16),
                    Float(2),
                    Float(4),
                    Float(8),
                    Float(16),
                    Vector(16),
                    Vector(32),
                    Vector(64),
                ],
            )],
            Self::Kreg => &[
                (Some("avx512f"), &[Int(1), Int(2)]),
                (Some("avx512bw"), &[Int(4), Int(8)]),
            ],
            Self::Vreg | Self::VregLow16 => &[(
                Some("neon"),
                &[
                    Int(1),
                    Int(2),
                    Int(4),
                    Int(8),
                    Float(2),
                    Float(4),
                    Float(8),
                    Float(16),
                    Vector(8),
                    Vector(16),
                ],
            )],
            Self::Clobbers(_) => &[],
        }
    }

    /// Why no operand has a register of the class in code for which `has` tells the features.
    pub fn unusable(self, target: Target, has: impl Fn(&str) -> bool) -> Option<String> {
        let name = self.name();
        if let Self::Clobbers(_) = self {
            let message = "can only be used as a clobber, not as an input or output";
            return Some(format!("register class `{name}` {message}"));
        }
        let types = self.types(target.is_aarch64()).iter();
        let mut features: Vec<&str> = types.clone().filter_map(|(f, _)| *f).collect();
        if types.clone().any(|(f, _)| f.is_none_or(&has)) {
            return None;
        }
        features.sort_unstable();
        let needs = match features[..] {
            [feature] => format!("the `{feature}` target feature"),
            _ => format!(
                "at least one of the following target features: {}",
                features.join(", ")
            ),
        };
        Some(format!("register class `{name}` requires {needs}"))
    }

    /// Why a register of the class does not hold a value of the type `ty`.
    pub fn refuses(
        self,
        held: Held,
        ty: &str,
        target: Target,
        has: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let mut types = self.types(target.is_aarch64()).iter();
        match types.find(|(_, types)| types.contains(&held)) {
            None => Some(format!(
                "type `{ty}` cannot be used with this register class"
            )),
            Some((Some(feature), _)) if !has(feature) => {
                Some(format!("`{feature}` target feature is not enabled"))
            }
            Some(_) => None,
        }
    }

    /// The modifier in the assembly of C for one that a placeholder has here.
    pub fn modifier(self, modifier: Option<char>, target: Target) -> Option<&'static str> {
        let is_arm = target.is_aarch64();
        Some(match (self, modifier) {
            (Self::Reg, None | Some('x')) if is_arm => "x",
            (Self::Reg, Some('w')) if is_arm => "w",
            (Self::Reg, _) if is_arm => return None,
            (Self::Reg | Self::RegAbcd, None | Some('r')) => "q",
            (Self::Reg | Self::RegAbcd, Some('e')) => "k",
            (Self::Reg | Self::RegAbcd, Some('x')) => "w",
            (Self::Reg | Self::RegAbcd, Some('l')) | (Self::RegByte, None) => "b",
            (Self::RegAbcd, Some('h')) => "h",
            (Self::Xmm, None) | (Self::Xmm | Self::Ymm | Self::Zmm, Some('x')) => "x",
            (Self::Ymm, None) | (Self::Xmm | Self::Ymm | Self::Zmm, Some('y')) => "t",
            (Self::Zmm, None) | (Self::Xmm | Self::Ymm | Self::Zmm, Some('z')) => "g",
            (Self::Kreg, None) => "",
            (Self::Vreg | Self::VregLow16, None | Some('v')) => "",
            (Self::Vreg | Self::VregLow16, Some('b')) => "b",
            (Self::Vreg | Self::VregLow16, Some('h')) => "h",
            (Self::Vreg | Self::VregLow16, Some('s')) => "s",
            (Self::Vreg | Self::VregLow16, Some('d')) => "d",
            (Self::Vreg | Self::VregLow16, Some('q')) => "q",
            _ => return None,
        })
    }

    /// The registers of classes in the same bank with the same number are one.
    fn bank(self) -> &'static str {
        match self {
            Self::Reg | Self::RegAbcd | Self::RegByte => "general",
            Self::Xmm | Self::Ymm | Self::Zmm | Self::Vreg | Self::VregLow16 => "vector",
            Self::Kreg | Self::Clobbers("kreg0") => "mask",
            Self::Clobbers(name) => name,
        }
    }
}

impl Register {
    /// Whether both name one register, or parts of one.
    pub fn overlaps(self, other: Self) -> bool {
        self.number.is_some()
            && self.number == other.number
            && self.class.bank() == other.class.bank()
    }
}

/// The class or the register that `reg` names, or why there is none for operands.
pub(super) fn find(target: Target, reg: &AsmReg) -> Result<Register, String> {
    let is_arm = target.is_aarch64();
    let (class, number) = match reg {
        AsmReg::Class(name) => match Class::named(name, is_arm) {
            Some(class) => (class, None),
            None => {
                return Err(format!(
                    "invalid register class `{name}`: unknown register class"
                ));
            }
        },
        AsmReg::Named(name) => {
            let found = match is_arm {
                true => on_aarch64(name, target),
                false => on_x86(name),
            };
            let (class, number) = found.map_err(|why| match why {
                Why::Invalid(why) => format!("invalid register `{name}`: {why}"),
                Why::Reserved(why) => format!("cannot use register `{name}`: {why}"),
            })?;
            (class, Some(number))
        }
    };
    Ok(Register { class, number })
}

enum Why {
    Invalid(&'static str),
    Reserved(&'static str),
}

const UNKNOWN: Why = Why::Invalid("unknown register");
const STACK: Why = Why::Invalid("the stack pointer cannot be used as an operand for inline asm");
const FRAME: Why = Why::Invalid("the frame pointer cannot be used as an operand for inline asm");

/// The number after one of the prefixes, up to `last`.
fn numbered(name: &str, prefixes: &[&str], last: u8) -> Option<u8> {
    let digits = prefixes.iter().find_map(|p| name.strip_prefix(p))?;
    let n: u8 = digits.parse().ok()?;
    (n <= last && n.to_string() == digits).then_some(n)
}

fn on_aarch64(name: &str, target: Target) -> Result<(Class, u8), Why> {
    match name {
        "sp" | "wsp" => return Err(STACK),
        "fp" => return Err(FRAME),
        "lr" => return Ok((Class::Reg, 30)),
        "ffr" => return Ok((Class::Clobbers("ffr"), 0)),
        "xzr" | "wzr" => {
            let why = "the zero register cannot be used as an operand for inline asm";
            return Err(Why::Invalid(why));
        }
        _ => {}
    }
    if let Some(n) = numbered(name, &["x", "w"], 30) {
        return match n {
            18 if target.is_pe() || target == Target::MacOSAarch64 => {
                Err(Why::Reserved("x18 is a reserved register on this target"))
            }
            19 => Err(Why::Invalid("x19 is reserved for the compiler")),
            29 => Err(FRAME),
            n => Ok((Class::Reg, n)),
        };
    }
    if let Some(n) = numbered(name, &["v", "b", "h", "s", "d", "q", "z"], 31) {
        return Ok((Class::Vreg, n));
    }
    let predicate = numbered(name, &["p"], 15).ok_or(UNKNOWN)?;
    Ok((Class::Clobbers("preg"), predicate))
}

fn on_x86(name: &str) -> Result<(Class, u8), Why> {
    /// The names of the first eight registers by number, and those of their low bytes.
    const NAMES: [([&str; 3], &str); 8] = [
        (["rax", "eax", "ax"], "al"),
        (["rcx", "ecx", "cx"], "cl"),
        (["rdx", "edx", "dx"], "dl"),
        (["rbx", "ebx", "bx"], "bl"),
        (["rsp", "esp", "sp"], "spl"),
        (["rbp", "ebp", "bp"], "bpl"),
        (["rsi", "esi", "si"], "sil"),
        (["rdi", "edi", "di"], "dil"),
    ];
    for (n, (names, byte)) in (0..).zip(NAMES) {
        let class = match name {
            _ if name == byte => Class::RegByte,
            _ if names.contains(&name) => Class::Reg,
            _ => continue,
        };
        return match n {
            3 => Err(Why::Reserved("rbx is reserved for the compiler")),
            4 => Err(STACK),
            5 => Err(FRAME),
            _ => Ok((class, n)),
        };
    }
    match name {
        "ah" | "bh" | "ch" | "dh" => {
            let why = "high byte registers cannot be used as an operand on x86_64";
            return Err(Why::Reserved(why));
        }
        "ip" | "eip" | "rip" => {
            let why = "the instruction pointer cannot be used as an operand for inline asm";
            return Err(Why::Invalid(why));
        }
        "st" => return Ok((Class::Clobbers("x87_reg"), 0)),
        _ => {}
    }
    let (wide, class) = match name.strip_suffix('b') {
        Some(name) => (name, Class::RegByte),
        None => (name.strip_suffix(['w', 'd']).unwrap_or(name), Class::Reg),
    };
    if let Some(n @ 8..) = numbered(wide, &["r"], 15) {
        return Ok((class, n));
    }
    let vectors = [
        ("xmm", Class::Xmm),
        ("ymm", Class::Ymm),
        ("zmm", Class::Zmm),
    ];
    for (prefix, class) in vectors {
        match numbered(name, &[prefix], 31) {
            Some(n @ 16..) => return Ok((Class::Zmm, n)),
            Some(n) => return Ok((class, n)),
            None => {}
        }
    }
    if let Some(n) = numbered(name, &["k"], 7) {
        let class = if n == 0 {
            Class::Clobbers("kreg0")
        } else {
            Class::Kreg
        };
        return Ok((class, n));
    }
    let of_stack = name.strip_prefix("st(").and_then(|n| n.strip_suffix(')'));
    let clobbers = [
        ("x87_reg", of_stack.and_then(|n| numbered(n, &[""], 7))),
        ("mmx_reg", numbered(name, &["mm"], 7)),
        ("tmm_reg", numbered(name, &["tmm"], 7)),
    ];
    let mut found = clobbers
        .into_iter()
        .filter_map(|(class, n)| Some((class, n?)));
    let (class, n) = found.next().ok_or(UNKNOWN)?;
    Ok((Class::Clobbers(class), n))
}
