#!/usr/bin/env python3
"""The interface of badc's Rust library, compared with that of std.

  impls    a function for each impl in the documentation of std whose body needs that impl
           as it is stated, and functions that lack one of the bounds of the impl
  traits   whether each documented type has each documented trait, as a table of constants that
           both compilers evaluate
  params   the same for a list of types and the traits that have one of them as a parameter
  fields   the public fields of the structs in the sources of the library here that the
           documentation does not have: with one, a program can break what the type promises
  unstable the items of std that need a feature: badc has to refuse their names without it
  signatures
           for each function a wrapper with its documented signature, and wrappers that promise
           less than the function needs or more than it gives: without one of the bounds, with a
           longer lifetime in the result, or without `unsafe`
  variance whether a lifetime in each parameter of each type can be made shorter or longer, and
           whether it can end before the value is dropped

Nothing is run, so `--target` compares the library of any target for which the reference has std.
The documentation is the component `rust-docs` of a toolchain, by default of the active one
(`--docs`). What the reference (`--rustc`) does not know, such as unstable items and those of
other systems, is left out. `--badc-home` names the library of a badc that is not installed.
Run it when the library or the version that it follows changes. The run and all its
processes have the limits of `capped.py` for memory and time.
"""
from __future__ import annotations

import argparse
import dataclasses
import html
import os
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable, Iterator
from pathlib import Path

import capped
from rust_fuzz import errors_at

SECONDS = 600
# What takes the place of the parameters of a type in the table.
ARGUMENTS = {
    "I": "std::vec::IntoIter<u8>", "F": "fn()", "P": "fn(&u8) -> bool", "W": "Vec<u8>",
    "R": "std::io::Empty", "Ptr": "&'static u8",
}
PLAIN = ["u8", "i32", "f64", "bool", "char", "()", "usize", "u128", "String", "std::cell::Cell<u8>"]
AROUND = [
    "&'static {}", "&'static mut {}", "*const {}", "*mut {}", "Box<{}>", "std::rc::Rc<{}>",
    "std::sync::Arc<{}>", "[{}; 2]", "({}, u8)", "Option<{}>", "[{}]", "std::pin::Pin<Box<{}>>",
]
OTHERS = [
    "str", "[u8]", "dyn std::any::Any", "dyn std::fmt::Debug + Send + Sync", "fn(u8) -> u8",
    'unsafe extern "C" fn(u8)', "&'static str", "Box<dyn Fn()>", "Box<dyn std::error::Error>",
    "&'static dyn std::alloc::Allocator", "Vec<u8, std::alloc::System>",
    "Vec<std::cell::Cell<u8>, &'static std::alloc::Global>", "Box<u8, std::alloc::System>",
    "Box<[u8], std::alloc::System>", "Box<str, &'static dyn std::alloc::Allocator>",
    "Box<dyn Fn(), std::alloc::System>", "std::vec::IntoIter<u8, std::alloc::System>",
]
INTEGERS = ["u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "usize", "isize", "u128", "i128"]
NUMBERS = [
    *INTEGERS, "f32", "f64", "std::num::NonZero<u8>", "std::num::Wrapping<u32>",
    "std::num::Saturating<u32>", "&'static u8", "&'static u32", "&'static f64",
    "std::time::Duration", "std::time::Instant", "std::time::SystemTime",
]
UNSIZED = ["str", "[u8]", "std::ffi::OsStr", "std::path::Path", "std::ffi::CStr"]
POINTERS = ["&'static {}", "Box<{}>", "std::rc::Rc<{}>", "std::sync::Arc<{}>", "std::borrow::Cow<'static, {}>"]
VALUES = [
    "bool", "char", "()", "String", "std::ffi::OsString", "std::path::PathBuf", "std::ffi::CString",
    "Vec<u8>", "[u8; 4]", "&'static [u8; 4]", "&'static mut [u8]", "&'static char", "&'static String",
    "std::collections::VecDeque<u8>", "std::collections::BinaryHeap<u8>",
    "std::collections::BTreeSet<u8>", "std::collections::HashSet<u8>",
    "std::collections::LinkedList<u8>", "std::collections::BTreeMap<u8, u8>",
    "std::collections::HashMap<u8, u8>", "(u8, u8)", "[(u8, u8); 2]", "std::net::Ipv4Addr",
    "std::net::Ipv6Addr", "std::net::IpAddr", "std::net::SocketAddr", "std::net::SocketAddrV4",
    "(std::net::IpAddr, u16)", "[u16; 8]", "[u8; 16]", "Option<u8>", "Box<u8>", "std::cell::Cell<u8>",
    "std::cell::RefCell<u8>", "std::sync::Mutex<u8>", "std::sync::OnceLock<u8>",
    "std::sync::atomic::AtomicU32", "std::task::Poll<u8>", "std::ops::Range<usize>",
    "std::ops::RangeFull", "std::ops::RangeFrom<usize>", "std::io::Error", "std::io::ErrorKind",
    "std::fs::File", "std::process::Stdio", "std::process::ExitCode", "std::num::ParseIntError",
    "std::num::TryFromIntError", "std::convert::Infallible", "Box<dyn std::error::Error + Send + Sync>",
    "std::path::Component<'static>", "std::ptr::NonNull<u8>", "*const u8", "*mut u8", "std::task::Waker",
    "Vec<u8, std::alloc::System>", "Vec<u8, &'static std::alloc::Global>", "Box<u8, std::alloc::System>",
    "Box<[u8], std::alloc::System>", "Box<[u8; 4], std::alloc::System>", "Box<str, std::alloc::System>",
]
CONVERSIONS = [
    "std::convert::From", "std::convert::TryFrom", "std::iter::FromIterator", "std::iter::Extend",
    "std::iter::Sum", "std::iter::Product",
]
RELATIONS = [
    "std::cmp::PartialEq", "std::cmp::PartialOrd", "std::convert::AsRef", "std::convert::AsMut",
    "std::borrow::Borrow", "std::borrow::BorrowMut", "std::ops::Index", "std::ops::IndexMut",
]
# Whether a type or its parts have a destructor is not a part of its interface.
NO_INTERFACE = "std::ops::Drop"
# What std has on some systems only.
OF_SYSTEMS = {("std::sync::OnceState", "std::marker::Send")}
# Types that let more be done with a lifetime here than how std makes them does, which is sound.
MORE_GENERAL = {"std::env::SplitPaths", "std::str::SplitWhitespace", "std::thread::JoinHandle"}
# The reference's names of the targets.
CARGO_TARGETS = {
    "linux-x64": "x86_64-unknown-linux-gnu", "linux-aarch64": "aarch64-unknown-linux-gnu",
    "macos-aarch64": "aarch64-apple-darwin", "windows-x64": "x86_64-pc-windows-msvc",
    "windows-arm64": "aarch64-pc-windows-msvc", "wasm32": "wasm32-unknown-unknown",
}
OPERATORS = ["Add", "Sub", "Mul", "Div", "Rem", "BitAnd", "BitOr", "BitXor", "Shl", "Shr"]


def split(text: str, separator: str = ",") -> list[str]:
    """The parts of `text` between the separators that no bracket contains."""
    parts, start, depth = [], 0, 0
    for i, c in enumerate(text):
        if c in "<([{":
            depth += 1
        elif c in ")]}" or c == ">" and text[i - 1] != "-":
            depth -= 1
        elif depth == 0 and text.startswith(separator, i):
            parts.append(text[start:i])
            start = i + len(separator)
    return [part.strip() for part in [*parts, text[start:]] if part.strip()]


def bracketed(text: str) -> list[str]:
    """The parts of the list in `<` and `>` at the start of `text`."""
    depth = 0
    for i, c in enumerate(text):
        depth += (c == "<") - (c == ">" and text[i - 1] != "-")
        if depth == 0:
            return split(text[1:i])
    raise ValueError(text)


def name_of(parameter: str) -> str:
    return re.split(r"[:=]", parameter.removeprefix("const "))[0].strip()


def without_allocators(lists: list[list[str]]) -> tuple[list[list[str]], Callable[[str], str]]:
    """The lists of parameters and bounds without those of allocators, and what removes these from
    the arguments of types, which have the global allocator then."""
    declared = r":.*\b\w*Allocator(?:Clone|Nightly)?\b"
    names = {name_of(x) for list_ in lists for x in list_ if re.search(declared, x)}

    def remove(text: str) -> str:
        for name in names:
            text = re.sub(rf"<{name}>", "", re.sub(rf", {name}\b(?=[,>])", "", text))
        return text

    return [[remove(x) for x in list_ if name_of(x) not in names] for list_ in lists], remove


def plain(markup: str) -> str:
    """The text of a declaration, with the names of the items as paths."""
    linked = r'(?:\w+::)*<a class="(?:struct|enum|trait|union|type|constant|fn)"[^>]*title="[a-z]+ ([\w:]+)"[^>]*>[^<]*</a>'
    markup = re.sub(r'<a href="#" class="tooltip".*?</a>', "", markup).replace('<div class="where">', " ")
    markup = re.sub(linked, r"\1", markup)
    return " ".join(html.unescape(re.sub(r"<[^>]*>", "", markup)).split())


def pages(docs: Path, *kinds: str):
    """The pages of the items of std: their modules, kinds, names, and texts."""
    for page in sorted((docs / "std").rglob("*.html")):
        kind, _, name = page.name.removesuffix(".html").partition(".")
        if kind in (kinds or ("struct", "enum", "union", "trait", "primitive")):
            module = "::".join(page.parent.relative_to(docs).parts)
            yield module, kind, name, page.read_text(encoding="utf-8")


def declaration(page: str) -> str:
    found = re.search(r'<pre class="rust item-decl"><code>(.*?)</code></pre>', page, re.S)
    return plain(found[1]) if found else ""


def bounds_of(declared: str) -> tuple[str, list[str]]:
    """What the bounds in `T: A + B` are for, and the bounds."""
    of, *bounds = split(declared, ": ")
    if of.startswith("const ") or not bounds:
        return declared, []
    return of, split(": ".join(bounds), " + ")


def with_less(generics: list[str], where: list[str]) -> Iterator[tuple[str, list[str], list[str]]]:
    """The parameters and the predicates without one of their bounds, after the text of this bound."""
    may_be_unsized = {of for of, bounds in map(bounds_of, [*generics, *where]) if any("?" in x for x in bounds)}
    for list_ in (generics, where):
        for i, (declared, bounds) in enumerate(map(bounds_of, list_)):
            for bound in (x for x in bounds if "?" not in x):
                rest = [x for x in bounds if x != bound]
                less = [f"{declared}: {' + '.join(rest)}"] if rest else [declared] if list_ is generics else []
                lists = [[*x[:i], *less, *x[i + 1 :]] if x is list_ else x for x in (generics, where)]
                yield f"{declared}: {bound}", *lists
    for i, (declared, bounds) in enumerate(map(bounds_of, generics)):
        if not declared.startswith(("'", "const ")) and declared not in may_be_unsized:
            less = f"{declared}: {' + '.join([*bounds, '?Sized'])}"
            yield f"{declared}: Sized", [*generics[:i], less, *generics[i + 1 :]], where


@dataclasses.dataclass
class Impl:
    header: str
    generics: list[str]
    trait: str
    type: str
    where: list[str]

    @staticmethod
    def parse(header: str) -> list[Impl]:
        """Reads `impl<..> Trait for Type where ..`. An impl of a type itself is none, and neither is
        one that only the compiler can state. Most types have the global allocator in a stable
        program, so an impl for all allocators is one for this as well."""
        if any(text in header for text in ("{", "\u2026", "std::simd", "F: FnPtr")):
            return []
        text = re.sub(r"^(unsafe )?impl", "impl", header).replace("impl const ", "impl ").replace("[const] ", "")
        text = re.sub(r"core::core_arch::(\w+)::(?:\w+::)*", r"std::arch::\1::", text)
        text, *where = split(text.replace("impl<", "impl <", 1), " where ")
        head, *of = split(text.removeprefix("impl"), " for ")
        if not of or head.startswith("!") or " !" in head:
            return []
        generics = bracketed(head) if head.startswith("<") else []
        trait = split(head, " ")[-1]
        self = Impl(header, generics, trait, " for ".join(of), split(where[0]) if where else [])
        lists, remove = without_allocators([self.generics, self.where])
        plain_ = Impl(f"{header} (global allocator)", lists[0], remove(trait), remove(self.type), lists[1])
        return [x.with_named_lifetimes() for x in ([self, plain_] if lists[0] != generics else [self])]

    def map(self, change) -> Impl:
        lists = ([change(x) for x in self.generics], [change(x) for x in self.where])
        return Impl(self.header, lists[0], change(self.trait), change(self.type), lists[1])

    def with_named_lifetimes(self) -> Impl:
        text = " ".join([self.trait, self.type, *self.where, *self.generics])
        if re.search(r"&(?!')|'_", text):
            self = self.map(lambda x: re.sub(r"&(?!')", "&'z ", x).replace("'_", "'z"))
            self.generics.insert(0, "'z")
        # The header implies that the types outlive the references to them.
        lifetimes = [name_of(x) for x in self.generics if x.startswith("'")]
        types = [name_of(x) for x in self.generics if not x.startswith(("'", "const "))]
        self.where += [f"{t}: {l}" for t in types for l in lifetimes]
        return self

    def check(self, is_sized: bool) -> str:
        """A function that needs the impl, on one line."""
        lifetimes = [x for x in self.generics if x.startswith("'")]
        others = [x.split(" = ")[0] for x in self.generics if not x.startswith("'")]
        of = "X" if is_sized else "X: ?Sized"
        needs = ", ".join([*self.where, f"X: {self.trait}"])
        has = f" where {', '.join(self.where)}" if self.where else ""
        arguments = ", ".join([self.type, *map(name_of, others)])
        return (
            f"fn is<{', '.join([*lifetimes, of, *others])}>() where {needs} {{}} "
            f"pub fn f<{', '.join([*lifetimes, *others])}>(){has} {{ is::<{arguments}>() }}"
        )


    def variants(self, is_sized: bool) -> Iterator[tuple[str, str]]:
        """What sets each function apart that lacks a bound of the impl, and its text."""
        for bound, generics, where in with_less(self.generics, self.where):
            has_size = is_sized and bound != f"{self.type}: Sized"
            yield f"without `{bound}`", dataclasses.replace(self, generics=generics, where=where).check(has_size)


def documented_impls(docs: Path) -> list[Impl]:
    headers = set()
    for *_, text in pages(docs):
        for section in re.findall(r'<section id="impl-[^"]*" class="impl">(.*?)</section>', text, re.S):
            found = re.search(r'<h3 class="code-header">(.*?)</h3>', section, re.S)
            if found:
                headers.add(plain(found[1]))
    return [found for header in sorted(headers) for found in Impl.parse(header) if found.trait != NO_INTERFACE]


def documented_types(docs: Path) -> tuple[list[str], list[str]]:
    """The types with arguments for their parameters, and the traits without parameters."""
    types, traits = set(), set()
    for module, kind, name, text in pages(docs, "struct", "enum", "union", "trait"):
        found = re.search(rf"\b{kind} {name}(<.*)?", declaration(text))
        parameters = bracketed(found[1]) if found and found[1] else []
        if kind == "trait":
            if not parameters and f"{module}::{name}" != NO_INTERFACE:
                traits.add(f"{module}::{name}")
            continue
        arguments = []
        for parameter in parameters:
            if parameter.startswith("'"):
                arguments.append("'static")
            elif parameter.startswith("const "):
                arguments.append("3" if "usize" in parameter else "true")
            elif "Allocator" not in parameter and " = " not in parameter:
                arguments.append(ARGUMENTS.get(name_of(parameter), "u8"))
        types.add(f"{module}::{name}" + (f"<{', '.join(arguments)}>" if arguments else ""))
    return [*PLAIN, *OTHERS, *(a.format(t) for t in PLAIN for a in AROUND), *sorted(types)], sorted(traits)


def with_parameters() -> tuple[list[str], list[str]]:
    sized = [*NUMBERS, *VALUES, *(p.format(t) for t in UNSIZED for p in POINTERS)]
    types = [*sized, *UNSIZED]
    traits = [f"{t}<{a}>" for t in CONVERSIONS for a in sized] + [f"{t}<{a}>" for t in RELATIONS for a in types]
    operands = [*NUMBERS, "bool", "String", "&'static str", "std::collections::BTreeSet<u8>"]
    names = [*OPERATORS, *(f"{name}Assign" for name in OPERATORS)]
    return types, traits + [f"std::ops::{name}<{a}>" for name in names for a in operands]


class Compilers:
    def __init__(self, args: argparse.Namespace, work: Path):
        self.badc, self.home, self.rustc, self.work = args.badc, args.badc_home, args.rustc.split(), work
        self.target = args.target

    def run(self, command: list[str]) -> subprocess.CompletedProcess:
        environment = os.environ | ({"BADC_HOME": self.home} if self.home else {})
        return subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=SECONDS,
                              env=environment)

    def reference(self, source: Path) -> subprocess.CompletedProcess:
        target = ["--target", CARGO_TARGETS[self.target]] if self.target else []
        metadata = ["--emit=metadata", "-o", str(source.with_suffix(".rmeta"))]
        return self.run([*self.rustc, "--edition", "2024", "-A", "warnings", *target, *metadata, str(source)])

    def ours(self, source: Path) -> subprocess.CompletedProcess:
        target = [f"--target={self.target}"] if self.target else []
        return self.run([self.badc, "--edition", "2024", *target, "-fsyntax-only", str(source)])


def modules(functions: list[str]) -> str:
    """The function number `n` is on the line `n + 2`."""
    lines = [f"mod m{i} {{ {text} }}" for i, text in enumerate(functions)]
    return "\n".join(["#![allow(warnings)]", *lines, "fn main() {}", ""])


def check_impls(compilers: Compilers, docs: Path) -> list[str]:
    impls = documented_impls(docs)
    source, is_sized = compilers.work / "impls.rs", [True] * len(impls)
    kept = list(range(len(impls)))
    while True:
        source.write_text(modules([impls[i].check(is_sized[i]) for i in kept]))
        result = compilers.reference(source)
        if not result.returncode:
            break
        dropped = set()
        for line, message in errors_at(result.stderr, source).items():
            i = kept[line - 2]
            if "size for values" in message and is_sized[i]:
                is_sized[i] = False
            else:
                dropped.add(i)
        if not dropped and all(is_sized):
            sys.exit(f"rust_library.py: {result.stderr[:600]}")
        kept = [i for i in kept if i not in dropped]
    print(f"impls: {len(impls)} in the documentation, {len(kept)} with the reference")
    tests = [(impls[i].header, impls[i].check(is_sized[i])) for i in kept]
    tests += [(f"{impls[i].header} {about}", text) for i in kept for about, text in impls[i].variants(is_sized[i])]
    return compared(compilers, "impls", tests)


def table(types: list[str], traits: list[str]) -> str:
    """A program with a constant for each type, whose evaluation fails with a digit for each trait.
    An inherent constant that needs the trait comes before one of a trait that every type has."""
    probes = [
        f"mod t{i} {{ pub struct P<T: ?Sized>(std::marker::PhantomData<T>); "
        f"pub trait No {{ const HAS: u8 = b'0'; }} impl<T: ?Sized> No for P<T> {{}} "
        f"impl<T: ?Sized + {trait}> P<T> {{ pub const HAS: u8 = b'1'; }} }}"
        for i, trait in enumerate(traits)
    ]
    rows = [
        f"const _: () = {{ const ROW: &[u8] = &["
        f"{', '.join(f'{{ use t{i}::*; <P<{of}>>::HAS }}' for i in range(len(traits)))}]; "
        'if let Ok(row) = std::str::from_utf8(ROW) { panic!("{}", row) } };'
        for of in types
    ]
    return "\n".join(["#![allow(warnings)]", *probes, *rows, "fn main() {}", ""])


def evaluated(compile: Callable, source: Path, types: list[str], traits: list[str]) -> tuple[dict, dict]:
    """The digits for the types, and the messages for the types and traits that have other errors."""
    source.write_text(table(types, traits))
    result, digits, errors = compile(source), {}, {}
    names = dict(enumerate([*traits, *types], start=2))
    for line, message in errors_at(result.stderr, source, 1 << 16).items():
        found = re.search(r"evaluation panicked: ([01]+)$", message)
        (digits if found else errors)[names[line]] = found[1] if found else message
    if not errors and len(digits) != len(types):
        sys.exit(f"rust_library.py: {result.stderr[:600]}")
    return digits, errors


def check_table(compilers: Compilers, name: str, types: list[str], traits: list[str]) -> list[str]:
    source, found, types = compilers.work / f"{name}.rs", [], list(dict.fromkeys(types))
    while True:
        want, errors = evaluated(compilers.reference, source, types, traits)
        if not errors:
            have, errors = evaluated(compilers.ours, source, types, traits)
            found += [f"{of}: {message}" for of, message in errors.items()]
        if not errors:
            break
        types, traits = ([name for name in names if name not in errors] for names in (types, traits))
    for of in types:
        for trait, a, b in zip(traits, want[of], have[of]):
            if a != b and (of, trait) not in OF_SYSTEMS:
                found.append(f"{of}: {trait}, only with {'badc' if b == '1' else 'the reference'}")
    print(f"{name}: {len(types)} types and {len(traits)} traits, {len(found)} differences")
    return found


def closing(text: str, start: int) -> int:
    """The place after the bracket that closes the one at `start`."""
    depth = 0
    for i in range(start, len(text)):
        depth += text[i] in "<([{"
        depth -= text[i] in ")]}" or text[i] == ">" and text[i - 1] != "-"
        if depth == 0:
            return i + 1
    raise ValueError(text[start : start + 40])


def public_fields(source: str) -> dict[str, set[str]]:
    """The fields of each `pub struct` that other crates can use. Names with `__` are out of reach."""
    source = re.sub(r"//[^\n]*", "", source)
    found: dict[str, set[str]] = {}
    for m in re.finditer(r"\bpub struct (\w+)", source):
        start = m.end()
        if source[start] == "<":
            start = closing(source, start)
        start += re.match(r"[^;{(]*", source[start:]).end()
        if source[start] == ";":
            continue
        body = re.sub(r"#\[[^\]]*\]", "", source[start + 1 : closing(source, start) - 1])
        for i, part in enumerate(p.strip() for p in split(body)):
            name = re.match(r"pub (\w+)\s*:(?!:)", part)
            if part.startswith("pub ") and (name is None or not name[1].startswith("__")):
                found.setdefault(m[1], set()).add(name[1] if name else str(i))
    return found


def check_fields(docs: Path, library: Path) -> list[str]:
    documented: dict[str, set[str]] = {}
    for _, kind, name, text in pages(docs):
        if kind == "struct":
            documented.setdefault(name, set()).update(re.findall(r'id="structfield\.(\w+)"', text))
    differences = []
    for source in sorted(library.glob("*_prelude/**/*.rs")):
        for struct, fields in public_fields(source.read_text(encoding="utf-8")).items():
            for field in sorted(fields - documented.get(struct, fields)):
                differences.append(f"fields: `{field}` of `{struct}` is public in {source.name}")
    print(f"fields: {len(documented)} structs, {len(differences)} differences")
    return differences


def outside_functions(text: str, change: Callable[[str], str]) -> str:
    """Applies `change` to what is outside of the types of functions, whose lifetimes are their own."""
    found = re.search(r"\b(?:Fn|FnMut|FnOnce|fn)\(", text)
    if not found:
        return change(text)
    end = closing(text, found.end() - 1)
    end += re.match(r"(?: -> [^,+>)]*)?", text[end:]).end()
    return change(text[: found.start()]) + text[found.start() : end] + outside_functions(text[end:], change)


def clauses(text: str) -> list[str]:
    """The predicates of a where clause. The documentation has `T<'a>: for<'a> B<'a>`."""
    return [re.sub(r"^(.*'a.*): (for<'a> )", r"\2\1: ", clause) for clause in split(text) if clause]


@dataclasses.dataclass
class Around:
    """The impl or the trait that has a method."""
    generics: list[str]
    where: list[str]
    type: str
    trait: str = ""

    @staticmethod
    def of_impl(header: str) -> Around | None:
        text = re.sub(r"^(unsafe )?impl( const)?", "", header).strip()
        generics = bracketed(text) if text.startswith("<") else []
        of, *where = split(text[closing(text, 0) :] if generics else text, " where ")
        if " for " in header.split(" where ")[0] and split(of, " for ")[1:]:
            return None
        return Around(generics, clauses(where[0]) if where else [], of.strip())

    @staticmethod
    def of_trait(path: str, declared: str) -> Around:
        found = re.search(rf"\btrait {path.split('::')[-1]}(<.*)?", declared)
        generics = [split(x, " = ")[0] for x in bracketed(found[1])] if found and found[1] else []
        trait = path + (f"<{', '.join(map(name_of, generics))}>" if generics else "")
        return Around([*generics, f"S_: {trait} + ?Sized"], [], "S_", trait)


@dataclasses.dataclass
class Function:
    path: str
    name: str
    is_const: bool
    is_unsafe: bool
    generics: list[str]
    where: list[str]
    parameters: list[str]
    result: str
    around: Around | None
    note: str = ""

    @staticmethod
    def parse(path: str, header: str, around: Around | None = None) -> list[Function]:
        """Reads the header. A function for all allocators is one for the global allocator as well."""
        head = re.match(r'(?:pub )?(const )?(unsafe )?(?:extern "[^"]*" )?fn (\w+)', header)
        if not head or "\u2026" in header:
            return []
        rest = header[head.end() :]
        generics = bracketed(rest) if rest.startswith("<") else []
        rest = rest[closing(rest, 0) :] if generics else rest
        end = closing(rest, 0)
        result, _, where = f" {rest[end:].strip()}".partition(" where ")
        parameters = []
        for parameter in split(rest[1 : end - 1]):
            own = re.match(r"(&(?:'\w+ )?(?:mut )?)?(?:mut )?self(?:: (.*))?$", parameter)
            parameters.append(own[2] or f"{own[1] or ''}Self" if own else parameter.split(": ", 1)[-1])
        found = Function(path, head[3], bool(head[1]), bool(head[2]), generics, clauses(where), parameters,
                         result.strip().removeprefix("->").strip(), around)
        of = around or Around([], [], "")
        lists, remove = without_allocators([generics, found.where, of.generics, of.where])
        if lists[0] == generics and lists[2] == of.generics:
            return [found]
        around = around and Around(lists[2], lists[3], remove(of.type), of.trait)
        plain_ = dataclasses.replace(found, generics=lists[0], where=lists[1], around=around,
                                     parameters=[remove(x) for x in parameters], result=remove(found.result),
                                     note=" of the global allocator")
        return [found, plain_]

    def map(self, change: Callable[[str], str]) -> Function:
        lists = [[change(x) for x in list_] for list_ in (self.generics, self.where, self.parameters)]
        around = self.around and Around(
            [change(x) for x in self.around.generics], [change(x) for x in self.around.where],
            change(self.around.type), self.around.trait)
        return dataclasses.replace(self, generics=lists[0], where=lists[1], parameters=lists[2],
                                   result=change(self.result), around=around)

    def with_named_lifetimes(self) -> tuple[Function, list[str]]:
        """The function with names for the lifetimes that are left out."""
        names: list[str] = []

        def name(_: re.Match) -> str:
            names.append(f"'l{len(names)}")
            return names[-1]

        def named(text: str) -> str:
            return re.sub(r"'_\b|(?<=&)(?!')", lambda m: name(m) + " " * (not m[0]), text)

        parameters = [outside_functions(x, named) for x in self.parameters]
        first = re.search(r"'\w+", parameters[0]) if self.around and self.parameters else None
        own = first if first and "Self" in self.parameters[0] else None
        all_ = set(re.findall(r"'(?!static\b)\w+", " ".join(parameters)))
        of_result = own[0] if own else all_.pop() if len(all_) == 1 else ""
        result = re.sub(r"'_\b|(?<=&)(?!')", lambda m: of_result + " " * (not m[0]), self.result)
        return dataclasses.replace(self, parameters=parameters, result=result), names

    def variants(self) -> Iterator[tuple[str, str]]:
        """What sets each wrapper apart, and its text."""
        of = self.around.type if self.around else ""
        at = f"{of}::" if self.around and self.around.trait else f"<{of}>::"
        named, lifetimes = self.with_named_lifetimes()
        named = named.map(lambda x: re.sub(r"\bSelf\b", of, re.sub(r"\bSelf::(?=[A-Z])", at, x)) if of else x)
        around = named.around or Around([], [], "")
        generics = [split(x, " = ")[0] for x in [*lifetimes, *around.generics, *named.generics]]
        if any(re.search(r"(?<!&)(?<!mut )(?<!'\w )\bSelf\b(?!::)", x) for x in [*self.parameters, self.result]):
            generics = [x.removesuffix(" + ?Sized") for x in generics]
        where, result = [*around.where, *named.where], named.result
        plain_ = (generics, where, result)
        yield "as documented", self.wrapper(named, *plain_)
        if self.is_const:
            yield "in a constant", self.wrapper(named, *plain_, start="const ")
        if self.is_unsafe:
            yield "without `unsafe`", self.wrapper(named, *plain_, is_safe=True)
        for lifetime in sorted(set(re.findall(r"'(?!static\b)\w+", result))):
            longer = re.sub(rf"{lifetime}\b", "'static", result)
            yield f"with `{lifetime}` static in the result", self.wrapper(named, generics, where, longer)
        for bound, *lists in with_less(generics, where):
            if bound != f"S_: {around.trait}":
                yield f"without `{bound}`", self.wrapper(named, *lists, result)

    def wrapper(self, named: Function, generics: list[str], where: list[str], result: str,
                start: str = "", is_safe: bool = False) -> str:
        around = self.around
        path = f"<{around.type}{f' as {around.trait}' if around.trait else ''}>::{self.name}" if around else self.path
        own = [name_of(x) for x in self.generics if not x.startswith("'")]
        if own and not any("impl " in x for x in self.parameters):
            path += f"::<{', '.join(own)}>"
        call = f"{path}({', '.join(f'a{i}' for i in range(len(self.parameters)))})"
        if self.is_unsafe and not is_safe:
            start, call = f"{start}unsafe ", f"unsafe {{ {call} }}"
        declared = sorted(generics, key=lambda x: not x.startswith("'"))
        parameters = ", ".join(f"a{i}: {x}" for i, x in enumerate(named.parameters))
        head = f"pub {start}fn f<{', '.join(declared)}>({parameters}){f' -> {result}' if result else ''}"
        return f"{head}{f' where {chr(44).join(where)}' if where else ''} {{ {call} }}"


METHODS = re.compile(
    r'<h2 id="([^"]*)"|<section id="impl-[^"]*" class="impl">.*?<h3 class="code-header">(.*?)</h3>'
    r'|<section id="(?:ty)?method\.([^"]*)" class="method">.*?<h4 class="code-header">(.*?)</h4>', re.S)


def documented_functions(docs: Path) -> list[Function]:
    found: list[Function] = []
    for module, kind, name, text in pages(docs, "fn", "struct", "enum", "union", "trait", "primitive"):
        path = f"{module}::{name}"
        if {"arch", "simd", "intrinsics"} & set(module.split("::")):
            continue
        if kind == "fn":
            found += Function.parse(path, declaration(text))
            continue
        around = Around.of_trait(path, declaration(text)) if kind == "trait" else None
        for section, impl, method, header in METHODS.findall(text):
            if section.startswith(("deref-methods", "implementors", "foreign-impls")):
                around = None
            elif impl:
                around = Around.of_impl(plain(impl)) if kind != "trait" else None
            elif method and around:
                found += Function.parse(f"{path}::{method}", plain(header), around)
    return found


def compared(compilers: Compilers, name: str, tests: list[tuple[str, str]]) -> list[str]:
    """The tests on which the compilers do not agree. Each is what it is about and a function."""
    source = compilers.work / f"{name}.rs"
    source.write_text(modules([text for _, text in tests]))
    wanted, found = (errors_at(run(source).stderr, source) for run in (compilers.reference, compilers.ours))
    print(f"{name}: {len(tests)} tests, {len(wanted)} rejected by the reference, {len(found)} by badc")
    differences = []
    for i, (about, text) in enumerate(tests, 2):
        if (i in wanted) != (i in found):
            who, why = ("the reference", wanted[i]) if i in wanted else ("badc", found[i])
            differences.append(f"{about}, only {who}: {why}\n    {text}")
    return differences


def without_errors(compilers: Compilers, tests: list[str], is_expected: Callable[[str], bool] = lambda _: False) -> set[int]:
    """Those of the functions that the reference accepts, or rejects as expected. Some errors hide others."""
    source, kept = compilers.work / "kept.rs", list(range(len(tests)))
    while True:
        source.write_text(modules([tests[i] for i in kept]))
        result = compilers.reference(source)
        errors = errors_at(result.stderr, source)
        wrong = {line for line, why in errors.items() if not is_expected(why)}
        if result.returncode and not errors:
            sys.exit(f"rust_library.py: {result.stderr[:600]}")
        if not wrong:
            return set(kept)
        kept = [i for line, i in enumerate(kept, 2) if line not in wrong]


def check_signatures(compilers: Compilers, docs: Path) -> list[str]:
    functions = documented_functions(docs)
    variants = [list(function.variants()) for function in functions]
    kept = without_errors(compilers, [wrappers[0][1] for wrappers in variants])
    print(f"signatures: {len(functions)} functions, {len(kept)} with the reference")
    tests = [(f"{functions[i].path}{functions[i].note} {about}", text)
             for i in sorted(kept) for about, text in variants[i]]
    return compared(compilers, "signatures", tests)


# What takes the place of a parameter with a lifetime in the check of variance, and of the others.
BORROWING = [
    "&{} u8", "fn(&{} u8)", "std::vec::IntoIter<&{} u8>", "fn() -> &{} u8", "std::io::Cursor<&{} [u8]>",
    "Vec<&{} u8>", "fn(&u8) -> &{} u8", "&{} str",
]
BORROWING_ALLOCATORS = ["&{} std::alloc::Global", "Box<&{} std::alloc::Global>", "&{} dyn std::alloc::Allocator"]
OTHER_ARGUMENTS = ["u8", "std::vec::IntoIter<u8>", "fn(&'static u8) -> bool"]


def uses_of_lifetimes(path: str, all_: list[str], allocators: set[str]) -> Iterator[tuple[str, str]]:
    """Whether the lifetime `'a` in each parameter can get shorter, get longer, and end before a drop.
    The parameters `allocators` are the last ones."""
    for i, parameter in enumerate(all_):
        if parameter.startswith("const "):
            continue
        is_allocator = name_of(parameter) in allocators
        parameters = all_ if is_allocator else [x for x in all_ if name_of(x) not in allocators]
        has_others = any(not x.startswith(("'", "const ")) for x in parameters[:i] + parameters[i + 1 :])
        borrowed = ["{}"] if parameter.startswith("'") else BORROWING_ALLOCATORS if is_allocator else BORROWING
        for borrowing in borrowed:
            for other in OTHER_ARGUMENTS[: None if has_others else 1]:

                def of(lifetime: str, around: str = "'s") -> str:
                    arguments = [
                        borrowing.format(lifetime) if i == k else around if x.startswith("'")
                        else "3" if x.startswith("const ") else other for k, x in enumerate(parameters)]
                    return f"{path}<{', '.join(arguments)}>"

                about = f"{path}: {name_of(parameter)} = {borrowing.format(chr(39) + 'a')}"
                yield f"{about}, shorter", f"pub fn f<'s, 'a: 's>(x: {of(chr(39) + 'static')}) -> {of(chr(39) + 'a')} {{ x }}"
                yield f"{about}, longer", f"pub fn f<'s, 'a: 's>(x: {of(chr(39) + 'a')}) -> {of(chr(39) + 'static')} {{ x }}"
                make = f"make: for<'a> fn(&'a u8) -> {of(chr(39) + 'a', chr(39) + 'a')}"
                yield f"{about}, dropped after it", f"pub fn f({make}) {{ let c; let x = 1u8; c = make(&x); }}"


def check_variance(compilers: Compilers, docs: Path) -> list[str]:
    tests = []
    for module, kind, name, text in pages(docs, "struct", "enum", "union"):
        declared = declaration(text)
        found = re.search(rf"\b{kind} {name}(<.*)?", declared)
        allocators = set(re.findall(r"(\w+)(?: = std::alloc::Global|: std::alloc::Allocator)", declared))
        parameters = [split(x, " = ")[0] for x in bracketed(found[1])] if found and found[1] else []
        tests += uses_of_lifetimes(f"{module}::{name}", parameters, allocators)
    kept = without_errors(compilers, [text for _, text in tests], lambda why: "live long enough" in why)
    # The first of the arguments that a parameter can have is enough to show a difference.
    seen, differences = set(), []
    for difference in compared(compilers, "variance", [tests[i] for i in sorted(kept)]):
        about, only = difference.split("\n")[0].split(", only ")
        key = re.sub(r" = .*?, (\w+).*", r" \1", about)
        is_general = only.startswith("the reference") and about.split(": ")[0] in MORE_GENERAL
        if key not in seen and not is_general:
            differences.append(difference)
        seen.add(key)
    return differences


def documented_items(docs: Path) -> list[str]:
    """The paths of the items of std that a path can name. Vector functions, which are many, and
    macros have marks of another kind."""
    kinds = {"struct", "enum", "union", "trait", "traitalias", "fn", "constant", "static", "type"}
    paths = set()
    for page in (docs / "std").rglob("*.html"):
        kind, _, name = page.name.removesuffix(".html").partition(".")
        module = page.parent.relative_to(docs).parts
        if (kind in kinds or kind == "index") and "arch" not in module:
            paths.add("::".join([*module, name]).removesuffix("::"))
    return sorted(paths - {"std"})


def check_unstable(compilers: Compilers, docs: Path) -> list[str]:
    source = compilers.work / "unstable.rs"

    def imports(paths: list[str]) -> None:
        source.write_text("".join([*(f"use {path} as _;\n" for path in paths), "fn main() {}\n"]))

    items = documented_items(docs)
    imports(items)
    refused = errors_at(compilers.reference(source).stderr, source)
    unstable = [items[n - 1] for n, why in sorted(refused.items()) if "unstable library feature" in why]
    imports(unstable)
    known = errors_at(compilers.ours(source).stderr, source)
    # A module with functions that need no feature: badc takes its name, and checks those in it.
    accepted = [path for n, path in enumerate(unstable, 1) if n not in known and path != "std::intrinsics"]
    print(f"unstable: {len(items)} items, {len(unstable)} need a feature, {len(accepted)} not with badc")
    return [f"unstable: {path}" for path in accepted]


def self_test() -> None:
    assert split("a<b, c>, fn() -> d, (e, f)") == ["a<b, c>", "fn() -> d", "(e, f)"]
    markup = '<a class="trait" href="x" title="trait std::os::fd::AsFd">AsFd</a> for &amp;T<div class="where">where\n T: X</div>'
    assert plain(markup) == "std::os::fd::AsFd for &T where T: X", plain(markup)
    markup = 'impl From&lt;std::vec::<a class="struct" href="x" title="struct std::vec::Drain">Drain</a>&gt;'
    assert plain(markup) == "impl From<std::vec::Drain>", plain(markup)
    found = [(x.generics, x.type) for x in Impl.parse("impl<T: Fd + ?Sized, A: Allocator> Fd for Box<T, A>")]
    assert found == [(["T: Fd + ?Sized", "A: Allocator"], "Box<T, A>"), (["T: Fd + ?Sized"], "Box<T>")], found
    assert bracketed("<A, F: Fn() -> B>(F)") == ["A", "F: Fn() -> B"]
    assert not Impl.parse("impl<T> Box<T>") and not Impl.parse("impl<T> !Send for *const T")
    [found] = Impl.parse("impl<T, F: Fn(T) -> T> Own<F> for &T where T: Copy,")
    assert found.check(True) == (
        "fn is<'z, X, T, F: Fn(T) -> T>() where T: Copy, T: 'z, F: 'z, X: Own<F> {} "
        "pub fn f<'z, T, F: Fn(T) -> T>() where T: Copy, T: 'z, F: 'z { is::<&'z T, T, F>() }"
    ), found.check(True)
    [found] = Impl.parse("impl<T: Copy + X, U: ?Sized> Own<U> for T where U: Y")
    assert list(found.variants(True)) == [
        ("without `T: Copy`", "fn is<X, T: X, U: ?Sized>() where U: Y, X: Own<U> {} "
                              "pub fn f<T: X, U: ?Sized>() where U: Y { is::<T, T, U>() }"),
        ("without `T: X`", "fn is<X, T: Copy, U: ?Sized>() where U: Y, X: Own<U> {} "
                           "pub fn f<T: Copy, U: ?Sized>() where U: Y { is::<T, T, U>() }"),
        ("without `U: Y`", "fn is<X, T: Copy + X, U: ?Sized>() where X: Own<U> {} "
                           "pub fn f<T: Copy + X, U: ?Sized>() { is::<T, T, U>() }"),
        ("without `T: Sized`", "fn is<X: ?Sized, T: Copy + X + ?Sized, U: ?Sized>() where U: Y, X: Own<U> {} "
                               "pub fn f<T: Copy + X + ?Sized, U: ?Sized>() where U: Y { is::<T, T, U>() }"),
    ], list(found.variants(True))
    source = "pub struct P<T: Fn(u8) -> u8> { a: u8, #[x] pub b: Vec<(T, T)>, pub(crate) c: T, pub __d: T }"
    assert public_fields(source + "pub struct Q(u8, pub ::a::B); pub struct R;") == {"P": {"b"}, "Q": {"1"}}
    around = Around.of_impl("impl<T: Clone, A: Allocator> Own<T, A>")
    of_all, found = Function.parse("m::Own::f", "pub const unsafe fn f(&mut self, x: impl Fn(&T)) -> &Self", around)
    assert next(of_all.variants())[1] == (
        "pub unsafe fn f<'l0, T: Clone, A: Allocator>(a0: &'l0 mut Own<T, A>, a1: impl Fn(&T)) -> &'l0 Own<T, A> "
        "{ unsafe { <Own<T, A>>::f(a0, a1) } }"), next(of_all.variants())
    assert list(found.variants()) == [
        ("as documented", "pub unsafe fn f<'l0, T: Clone>(a0: &'l0 mut Own<T>, a1: impl Fn(&T)) -> &'l0 Own<T> "
                          "{ unsafe { <Own<T>>::f(a0, a1) } }"),
        ("in a constant", "pub const unsafe fn f<'l0, T: Clone>(a0: &'l0 mut Own<T>, a1: impl Fn(&T)) -> &'l0 Own<T> "
                          "{ unsafe { <Own<T>>::f(a0, a1) } }"),
        ("without `unsafe`", "pub fn f<'l0, T: Clone>(a0: &'l0 mut Own<T>, a1: impl Fn(&T)) -> &'l0 Own<T> "
                             "{ <Own<T>>::f(a0, a1) }"),
        ("with `'l0` static in the result", "pub unsafe fn f<'l0, T: Clone>(a0: &'l0 mut Own<T>, a1: impl Fn(&T)) "
                                            "-> &'static Own<T> { unsafe { <Own<T>>::f(a0, a1) } }"),
        ("without `T: Clone`", "pub unsafe fn f<'l0, T>(a0: &'l0 mut Own<T>, a1: impl Fn(&T)) -> &'l0 Own<T> "
                               "{ unsafe { <Own<T>>::f(a0, a1) } }"),
        ("without `T: Sized`", "pub unsafe fn f<'l0, T: Clone + ?Sized>(a0: &'l0 mut Own<T>, a1: impl Fn(&T)) "
                               "-> &'l0 Own<T> { unsafe { <Own<T>>::f(a0, a1) } }"),
    ], list(found.variants())
    [found] = Function.parse("m::Tr::g", "fn g<B>(self) -> Self::Item where B: Copy",
                             Around.of_trait("m::Tr", "pub trait Tr"))
    assert next(found.variants())[1] == (
        "pub fn f<S_: m::Tr, B>(a0: S_) -> S_::Item where B: Copy { <S_ as m::Tr>::g::<B>(a0) }"
    ), next(found.variants())
    uses = list(uses_of_lifetimes("m::P", ["T", "A"], {"A"}))
    assert uses[-3][1].startswith("pub fn f<'s, 'a: 's>(x: m::P<fn(&'static u8) -> bool, &'static dyn"), uses[-3]
    assert not any("Allocator" in text for about, text in uses if ": T = " in about), uses
    uses = list(uses_of_lifetimes("m::P", ["'x", "const N: usize"], set()))
    assert len(uses) == 3 and uses[0] == (
        "m::P: 'x = 'a, shorter", "pub fn f<'s, 'a: 's>(x: m::P<'static, 3>) -> m::P<'a, 3> { x }"), uses
    program = table(["u8", "str"], ["Copy"])
    assert program.count("::HAS") == 2 and program.splitlines()[3].count("P<str>") == 1, program
    print("rust_library.py self-test ok")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("parts", nargs="*", metavar="PART", help="one of those above (default: all)")
    parser.add_argument("--badc", default="badr", help="the compiler, with the Rust frontend")
    parser.add_argument("--badc-home", default="", help="the folder with its library")
    parser.add_argument("--rustc", default=os.environ.get("BADC_RUST_REFERENCE", "rustc"))
    parser.add_argument("--docs", help="the folder `html` of the documentation")
    parser.add_argument("--target", choices=CARGO_TARGETS, help="badc's name of the target (default: this machine)")
    parser.add_argument("--gib", type=float, default=capped.MAX_GIB, help="the limit for memory")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if not args.inside:
        return capped.run([sys.executable, __file__, "--inside", *sys.argv[1:]], args.gib, 3600)
    all_parts = ["impls", "traits", "params", "fields", "unstable", "signatures", "variance"]
    parts = args.parts or all_parts
    if set(parts) - set(all_parts):
        parser.error(f"the parts are {', '.join(all_parts)}")
    if not args.docs:
        root = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True, check=True)
        args.docs = str(Path(root.stdout.strip()) / "share/doc/rust/html")
    docs = Path(args.docs)
    if not (docs / "std").is_dir():
        sys.exit(f"rust_library.py: no documentation in {docs}: `rustup component add rust-docs`, or --docs")
    differences = []
    with tempfile.TemporaryDirectory(prefix="rust_library") as folder:
        compilers = Compilers(args, Path(folder))
        if "impls" in parts:
            differences += check_impls(compilers, docs)
        if "traits" in parts:
            differences += check_table(compilers, "traits", *documented_types(docs))
        if "params" in parts:
            differences += check_table(compilers, "params", *with_parameters())
        if "fields" in parts:
            library = Path(__file__).resolve().parent.parent / "src/rust/sema"
            differences += check_fields(docs, library)
        if "unstable" in parts:
            differences += check_unstable(compilers, docs)
        if "signatures" in parts:
            differences += check_signatures(compilers, docs)
        if "variance" in parts:
            differences += check_variance(compilers, docs)
    for difference in differences:
        print(difference)
    return int(bool(differences))


if __name__ == "__main__":
    sys.exit(main())
