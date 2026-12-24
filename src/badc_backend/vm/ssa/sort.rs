//! `qsort` and `bsearch` (C99 7.20.5) and msvcrt's `qsort_s` and
//! `bsearch_s`, calling the program's comparison function back. A call runs
//! as a [`Sort`] that asks for one comparison at a time, so the engine runs
//! the comparison function as a frame on its own stack.

use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;

use crate::badc_codegen::error::C5Error;

use super::{Libc, Memory};

pub(super) const NAMES: &[&str] = &["qsort", "bsearch", "qsort_s", "bsearch_s"];

/// The operands of one call of the comparison function: the context the
/// `_s` forms pass first, then the two elements.
#[derive(Clone, Copy)]
pub(super) struct Operands {
    vals: [i64; 3],
    len: usize,
}

impl Operands {
    pub(super) fn as_slice(&self) -> &[i64] {
        &self.vals[..self.len]
    }
}

/// What a sorting or searching call needs next.
pub(super) enum Step {
    /// The result of the comparison function `f` with `operands`.
    Compare { f: i64, operands: Operands },
    /// The call's result.
    Done(i64),
}

/// A sorting or searching call in progress.
pub(super) struct Sort {
    f: i64,
    context: Option<i64>,
    size: usize,
    tasks: Vec<Task>,
    /// The element the last median of three chose.
    picked: usize,
    /// The call's result once no task is left.
    result: i64,
}

/// A part of the algorithm: each resumes with the result of the comparison
/// it asked for.
enum Task {
    /// Insertion sort of `n` elements at `a`: element `m` moves down from `l`.
    Insertion {
        a: usize,
        n: usize,
        m: usize,
        l: usize,
    },
    /// The median of the elements at `x`, `y` and `z`; `first` is the order
    /// of `x` and `y` once asked.
    Median {
        at: [usize; 3],
        first: i32,
        asked: u8,
    },
    Quick(Box<Quick>),
    /// Merge sort of `n` elements at `base`; `sorted` counts the halves done.
    MergeSort {
        base: usize,
        n: usize,
        sorted: u8,
    },
    /// The merge of the sorted runs at `b1` and `b2` into `merged`.
    Merge {
        base: usize,
        b1: usize,
        b2: usize,
        left: usize,
        right: usize,
        merged: Vec<u8>,
    },
    Search(Search),
}

/// One pass of the Bentley-McIlroy quicksort over `n` elements at `a`, with
/// its cursors.
struct Quick {
    a: usize,
    n: usize,
    stage: Stage,
    d: usize,
    pl: usize,
    pm: usize,
    pn: usize,
    pa: usize,
    pb: usize,
    pc: usize,
    pd: usize,
    swapped: bool,
}

#[derive(Clone, Copy)]
enum Stage {
    Start,
    /// Choosing the low, middle or high median of the ninther.
    Ninther(u8),
    Pivot,
    /// Moving `pb` up past the elements not above the pivot.
    Up,
    /// Moving `pc` down past the elements not below the pivot.
    Down,
    Cross,
    Finish,
}

/// A binary search for `key` among `n` elements at `base`, probing as the
/// target's C library does, which decides which of several equal elements
/// it finds.
struct Search {
    key: usize,
    base: usize,
    libc: Libc,
    lo: usize,
    /// glibc's upper bound, Apple's limit, msvcrt's count.
    span: usize,
    probe: usize,
    /// msvcrt's comparison of the last element left.
    last: bool,
}

/// What a task does next.
enum Next {
    Ask(usize, usize),
    Push(Task),
    Pop,
    /// The task was replaced; run it.
    Again,
}

fn swap(mem: &mut Memory, a: usize, b: usize, n: usize) -> Result<(), C5Error> {
    if a == b || n == 0 {
        return Ok(());
    }
    let (x, y) = (mem.read_checked(a, n)?, mem.read_checked(b, n)?);
    mem.write_checked(a, &y)?;
    mem.write_checked(b, &x)
}

fn arg(name: &str, args: &[i64], i: usize) -> Result<i64, C5Error> {
    (args.get(i).copied())
        .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing argument {}", i + 1)))
}

impl Sort {
    /// The sorting or searching call `name` with `args`; `None` for any
    /// other name.
    pub(super) fn start(name: &str, args: &[i64], mem: &Memory) -> Option<Result<Self, C5Error>> {
        if !NAMES.contains(&name) {
            return None;
        }
        Some((|| {
            let a = |i| arg(name, args, i);
            let sort = name.starts_with("qsort");
            let first = usize::from(!sort);
            let (base, n, size) = (
                super::host_index(a(first)?),
                super::host_index(a(first + 1)?),
                super::host_index(a(first + 2)?),
            );
            let f = a(first + 3)?;
            let context = if name.ends_with("_s") {
                Some(a(first + 4)?)
            } else {
                None
            };
            let mut call = Self {
                f,
                context,
                size,
                tasks: Vec::new(),
                picked: 0,
                result: 0,
            };
            if size == 0 {
                return Ok(call);
            }
            if n.checked_mul(size)
                .and_then(|b| base.checked_add(b))
                .is_none()
            {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: {name}: {n} elements of {size} bytes at 0x{base:x} \
                     pass the end of the address space"
                )));
            }
            let libc = Libc::of(mem.target);
            call.tasks.push(match (sort, libc) {
                (true, Libc::Apple) => Task::Quick(Quick::new(base, n)),
                // TODO: msvcrt's quicksort, whose comparisons and order of
                // equal elements differ from glibc's merge sort.
                (true, _) => Task::MergeSort { base, n, sorted: 0 },
                (false, _) => Task::Search(Search {
                    key: super::host_index(a(0)?),
                    base,
                    libc,
                    lo: 0,
                    span: n,
                    probe: 0,
                    last: false,
                }),
            });
            Ok(call)
        })())
    }

    /// Resume with `answer`, the result of the comparison last asked for,
    /// until the next comparison or the end.
    pub(super) fn step(
        &mut self,
        mem: &mut Memory,
        mut answer: Option<i64>,
    ) -> Result<Step, C5Error> {
        let es = self.size;
        loop {
            let Some(task) = self.tasks.last_mut() else {
                return Ok(Step::Done(self.result));
            };
            // The comparison function's `int` result.
            let r = answer.take().map(|r| r as i32);
            let next = match task {
                Task::Insertion { a, n, m, l } => insertion(mem, *a, *n, m, l, es, r)?,
                Task::Median { at, first, asked } => match median(at, first, asked, r) {
                    Ok(next) => next,
                    Err(pick) => {
                        self.picked = pick;
                        Next::Pop
                    }
                },
                Task::Quick(q) => match q.resume(mem, es, self.picked, r)? {
                    Some(next) => next,
                    None => {
                        let (a, n) = (q.a, q.n);
                        *task = Task::Insertion {
                            a,
                            n,
                            m: 1,
                            l: a + es,
                        };
                        Next::Again
                    }
                },
                Task::MergeSort { base, n, sorted } => {
                    let (base, n, half) = (*base, *n, *n / 2);
                    if n <= 1 {
                        Next::Pop
                    } else {
                        *sorted += 1;
                        match *sorted {
                            1 => Next::Push(Task::MergeSort {
                                base,
                                n: half,
                                sorted: 0,
                            }),
                            2 => Next::Push(Task::MergeSort {
                                base: base + half * es,
                                n: n - half,
                                sorted: 0,
                            }),
                            _ => {
                                *task = Task::Merge {
                                    base,
                                    b1: base,
                                    b2: base + half * es,
                                    left: half,
                                    right: n - half,
                                    merged: Vec::with_capacity(n * es),
                                };
                                Next::Again
                            }
                        }
                    }
                }
                Task::Merge {
                    base,
                    b1,
                    b2,
                    left,
                    right,
                    merged,
                } => {
                    if let Some(r) = r {
                        let from = if r <= 0 {
                            *left -= 1;
                            *b1 += es;
                            *b1 - es
                        } else {
                            *right -= 1;
                            *b2 += es;
                            *b2 - es
                        };
                        merged.extend_from_slice(&mem.read_checked(from, es)?);
                    }
                    if *left > 0 && *right > 0 {
                        Next::Ask(*b1, *b2)
                    } else {
                        merged.extend_from_slice(&mem.read_checked(*b1, *left * es)?);
                        mem.write_checked(*base, merged)?;
                        Next::Pop
                    }
                }
                Task::Search(s) => match s.resume(es, r) {
                    Ok((a, b)) => Next::Ask(a, b),
                    Err(found) => {
                        self.result = found as i64;
                        Next::Pop
                    }
                },
            };
            match next {
                Next::Ask(a, b) => {
                    let (a, b) = (a as i64, b as i64);
                    let operands = match self.context {
                        Some(ctx) => Operands {
                            vals: [ctx, a, b],
                            len: 3,
                        },
                        None => Operands {
                            vals: [a, b, 0],
                            len: 2,
                        },
                    };
                    return Ok(Step::Compare {
                        f: self.f,
                        operands,
                    });
                }
                Next::Push(t) => self.tasks.push(t),
                Next::Pop => {
                    self.tasks.pop();
                }
                Next::Again => {}
            }
        }
    }
}

/// Insertion sort: each element `m` moves down while the one below orders
/// after it.
fn insertion(
    mem: &mut Memory,
    a: usize,
    n: usize,
    m: &mut usize,
    l: &mut usize,
    es: usize,
    r: Option<i32>,
) -> Result<Next, C5Error> {
    if let Some(r) = r {
        if r > 0 {
            swap(mem, *l, *l - es, es)?;
            *l -= es;
        } else {
            *m += 1;
            *l = a + *m * es;
        }
    }
    loop {
        if *m >= n {
            return Ok(Next::Pop);
        }
        if *l > a {
            return Ok(Next::Ask(*l - es, *l));
        }
        *m += 1;
        *l = a + *m * es;
    }
}

/// The median of three: the next comparison, or the element chosen.
fn median(at: &[usize; 3], first: &mut i32, asked: &mut u8, r: Option<i32>) -> Result<Next, usize> {
    let [x, y, z] = *at;
    match (*asked, r) {
        (0, _) => {
            *asked = 1;
            Ok(Next::Ask(x, y))
        }
        (1, Some(r)) => {
            *first = r;
            *asked = 2;
            Ok(Next::Ask(y, z))
        }
        (2, Some(r)) if (*first < 0 && r < 0) || (*first >= 0 && r > 0) => Err(y),
        (2, _) => {
            *asked = 3;
            Ok(Next::Ask(x, z))
        }
        (_, r) => Err(match (*first < 0, r.is_some_and(|r| r < 0)) {
            (true, true) | (false, false) => z,
            (true, false) | (false, true) => x,
        }),
    }
}

impl Quick {
    fn new(a: usize, n: usize) -> Box<Self> {
        Box::new(Self {
            a,
            n,
            stage: Stage::Start,
            d: 0,
            pl: 0,
            pm: 0,
            pn: 0,
            pa: 0,
            pb: 0,
            pc: 0,
            pd: 0,
            swapped: false,
        })
    }

    fn median(at: [usize; 3]) -> Next {
        Next::Push(Task::Median {
            at,
            first: 0,
            asked: 0,
        })
    }

    /// The Bentley-McIlroy quicksort of the FreeBSD libc Apple's carries:
    /// insertion sort through 7 elements and after a partition that moved
    /// nothing, the pivot a median of three, of nine past 40 elements, the
    /// elements equal to it gathered at both ends and swapped to the middle.
    /// Measured natively, it makes Apple's comparisons and order up to 60
    /// elements and over larger arrays of few distinct keys. `None` turns
    /// the pass into an insertion sort.
    // TODO: past 40 mostly distinct elements Apple's libc can compare in
    // another sequence and leave equal elements in another order.
    fn resume(
        &mut self,
        mem: &mut Memory,
        es: usize,
        picked: usize,
        mut r: Option<i32>,
    ) -> Result<Option<Next>, C5Error> {
        loop {
            let (a, n) = (self.a, self.n);
            match self.stage {
                Stage::Start => {
                    if n < 8 {
                        return Ok(None);
                    }
                    (self.pl, self.pm, self.pn) = (a, a + (n / 2) * es, a + (n - 1) * es);
                    if n > 40 {
                        self.d = (n / 8) * es;
                        self.stage = Stage::Ninther(0);
                        let (pl, d) = (self.pl, self.d);
                        return Ok(Some(Self::median([pl, pl + d, pl + 2 * d])));
                    }
                    self.stage = Stage::Pivot;
                    return Ok(Some(Self::median([self.pl, self.pm, self.pn])));
                }
                Stage::Ninther(i) => {
                    let d = self.d;
                    let next = match i {
                        0 => {
                            self.pl = picked;
                            [self.pm - d, self.pm, self.pm + d]
                        }
                        1 => {
                            self.pm = picked;
                            [self.pn - 2 * d, self.pn - d, self.pn]
                        }
                        _ => {
                            self.pn = picked;
                            [self.pl, self.pm, self.pn]
                        }
                    };
                    self.stage = if i < 2 {
                        Stage::Ninther(i + 1)
                    } else {
                        Stage::Pivot
                    };
                    return Ok(Some(Self::median(next)));
                }
                Stage::Pivot => {
                    swap(mem, a, picked, es)?;
                    (self.pa, self.pb) = (a + es, a + es);
                    (self.pc, self.pd) = (a + (n - 1) * es, a + (n - 1) * es);
                    self.swapped = false;
                    self.stage = Stage::Up;
                }
                Stage::Up => {
                    if let Some(c) = r.take() {
                        if c > 0 {
                            self.stage = Stage::Down;
                            continue;
                        }
                        if c == 0 {
                            self.swapped = true;
                            swap(mem, self.pa, self.pb, es)?;
                            self.pa += es;
                        }
                        self.pb += es;
                    }
                    if self.pb <= self.pc {
                        return Ok(Some(Next::Ask(self.pb, a)));
                    }
                    self.stage = Stage::Down;
                }
                Stage::Down => {
                    if let Some(c) = r.take() {
                        if c < 0 {
                            self.stage = Stage::Cross;
                            continue;
                        }
                        if c == 0 {
                            self.swapped = true;
                            swap(mem, self.pc, self.pd, es)?;
                            self.pd -= es;
                        }
                        self.pc -= es;
                    }
                    if self.pb <= self.pc {
                        return Ok(Some(Next::Ask(self.pc, a)));
                    }
                    self.stage = Stage::Cross;
                }
                Stage::Cross => {
                    if self.pb > self.pc {
                        self.stage = Stage::Finish;
                        continue;
                    }
                    swap(mem, self.pb, self.pc, es)?;
                    self.swapped = true;
                    self.pb += es;
                    self.pc -= es;
                    self.stage = Stage::Up;
                }
                Stage::Finish => {
                    if !self.swapped {
                        return Ok(None);
                    }
                    let (pa, pb, pc, pd) = (self.pa, self.pb, self.pc, self.pd);
                    let pn = a + n * es;
                    let d = (pa - a).min(pb - pa);
                    swap(mem, a, pb - d, d)?;
                    let d = (pd - pc).min(pn - pd - es);
                    swap(mem, pb, pn - d, d)?;
                    // The left part sorts first, then the right part.
                    let (left, right) = (pb - pa, pd - pc);
                    let (left, right) = (
                        (left > es).then(|| Quick::new(a, left / es)),
                        (right > es).then(|| Quick::new(pn - right, right / es)),
                    );
                    return Ok(Some(match (left, right) {
                        (Some(left), Some(right)) => {
                            *self = *right;
                            Next::Push(Task::Quick(left))
                        }
                        (Some(part), None) | (None, Some(part)) => {
                            *self = *part;
                            Next::Again
                        }
                        (None, None) => Next::Pop,
                    }));
                }
            }
        }
    }
}

impl Search {
    /// The next pair to compare, or the element found (0 for none).
    fn resume(&mut self, es: usize, r: Option<i32>) -> Result<(usize, usize), usize> {
        let at = |i: usize| self.base + i * es;
        if let Some(r) = r {
            let found = at(self.probe);
            match self.libc {
                Libc::Glibc => match r {
                    r if r < 0 => self.span = self.probe,
                    r if r > 0 => self.lo = self.probe + 1,
                    _ => return Err(found),
                },
                Libc::Apple => {
                    if r == 0 {
                        return Err(found);
                    }
                    if r > 0 {
                        self.lo = self.probe + 1;
                        self.span -= 1;
                    }
                    self.span /= 2;
                }
                Libc::Ucrt if self.last => return Err(if r == 0 { found } else { 0 }),
                // msvcrt halves around the middle element of the odd count,
                // or the one before the middle of an even count.
                Libc::Ucrt => {
                    let half = self.span / 2;
                    match r {
                        0 => return Err(found),
                        r if r < 0 => self.span = self.probe - self.lo,
                        _ => {
                            self.lo = self.probe + 1;
                            self.span = half;
                        }
                    }
                }
            }
        }
        self.probe = match self.libc {
            Libc::Glibc if self.lo < self.span => (self.lo + self.span) / 2,
            Libc::Apple if self.span != 0 => self.lo + self.span / 2,
            Libc::Ucrt if self.span > 0 => {
                let half = self.span / 2;
                self.last = half == 0;
                match (half, self.span & 1) {
                    (0, _) => self.lo,
                    (_, 1) => self.lo + half,
                    _ => self.lo + half - 1,
                }
            }
            _ => return Err(0),
        };
        Ok((self.key, at(self.probe)))
    }
}
