//! The memory of the interpreter.

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::ops::{Index, IndexMut};

use crate::hash::HashMap;

use crate::rust::hir::{ExternFnId, FnId, GlobalId, HirAddress, HirData, HirObject, VtableId};
use crate::rust::span::Span;
use crate::rust::types::Word;

/// The size of the largest number.
pub(super) const NUMBER_BYTES: usize = 16;

/// An allocation. Its number belongs to no other one, also after its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct AllocationId {
    slot: u32,
    /// How many allocations had the slot before.
    version: u32,
}

/// The number of an object in [`Objects`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct ObjectId(u32);

/// What an address belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Base {
    Memory(AllocationId),
    /// A finished value, which nothing changes.
    Object(ObjectId),
    Global(GlobalId),
    Fn(FnId),
    ExternFn(ExternFnId),
    Vtable(VtableId),
}

/// An offset from what the address belongs to, or a number if that is nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Address {
    pub base: Option<Base>,
    pub offset: u64,
}

impl Address {
    pub fn of(base: Base) -> Self {
        Self {
            base: Some(base),
            offset: 0,
        }
    }

    pub fn plus(self, bytes: u64) -> Self {
        Self {
            offset: self.offset.wrapping_add(bytes),
            ..self
        }
    }
}

/// Successive bytes of an image that are more than numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    start: usize,
    end: usize,
    kind: RunKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunKind {
    /// They have no value.
    Unset,
    /// They are bytes of an address, from the one with this number on.
    Address(Base, usize),
}

impl Run {
    /// The part of the run that is in the range.
    fn between(self, start: usize, end: usize) -> Option<Self> {
        let (from, to) = (self.start.max(start), self.end.min(end));
        let kind = match self.kind {
            RunKind::Address(base, first) => RunKind::Address(base, first + (from - self.start)),
            RunKind::Unset => RunKind::Unset,
        };
        (from < to).then_some(Self {
            start: from,
            end: to,
            kind,
        })
    }

    fn at(self, start: usize) -> Self {
        let end = start + (self.end - self.start);
        Self { start, end, ..self }
    }

    /// Whether `next` goes on where this run ends.
    fn continues_in(self, next: Self) -> bool {
        self.end == next.start
            && match (self.kind, next.kind) {
                (RunKind::Unset, RunKind::Unset) => true,
                (RunKind::Address(a, first), RunKind::Address(b, second)) => {
                    a == b && first + (self.end - self.start) == second
                }
                _ => false,
            }
    }
}

/// Runs in increasing order, of which none continues in the next one. They are in two parts, and
/// the last change was between these: changes in order do not move the runs behind.
#[derive(Debug, Clone, Default)]
struct Runs {
    before: Vec<Run>,
    /// The last one comes first.
    behind: Vec<Run>,
}

impl Runs {
    fn new(runs: Vec<Run>) -> Self {
        Self {
            before: runs,
            behind: Vec::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.before.is_empty() && self.behind.is_empty()
    }

    /// How many runs at the beginning have the property. None after them has it.
    fn count(&self, has: impl Fn(&Run) -> bool) -> usize {
        match self.before.last() {
            Some(last) if !has(last) => self.before.partition_point(has),
            _ => {
                let others = self.behind.partition_point(|run| !has(run));
                self.before.len() + self.behind.len() - others
            }
        }
    }

    /// The first run that ends after `at`.
    fn first_after(&self, at: usize) -> Option<&Run> {
        match self.is_empty() {
            true => None,
            false => self.after(self.count(|r| r.end <= at)).next(),
        }
    }

    /// The runs from the number `first` on.
    fn after(&self, first: usize) -> impl Iterator<Item = &Run> {
        let count = self.before.len();
        let before = self.before[first.min(count)..].iter();
        before.chain(self.behind.iter().rev().skip(first.saturating_sub(count)))
    }

    /// Puts `new` in the place of the runs with the numbers in `old`.
    fn replace(&mut self, old: core::ops::Range<usize>, new: Vec<Run>) {
        match old.end.checked_sub(self.before.len()) {
            Some(more) => {
                let rest = self.behind.len() - more;
                self.before.extend(self.behind.drain(rest..).rev());
            }
            None => self.behind.extend(self.before.drain(old.end..).rev()),
        }
        self.before.truncate(old.start);
        self.before.extend(new);
    }
}

impl PartialEq for Runs {
    fn eq(&self, other: &Self) -> bool {
        self.after(0).eq(other.after(0))
    }
}
impl Eq for Runs {}

/// Joins runs in increasing order with those that they continue in.
fn joined(runs: impl IntoIterator<Item = Run>) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for run in runs {
        match out.last_mut() {
            Some(last) if last.continues_in(run) => last.end = run.end,
            _ => out.push(run),
        }
    }
    out
}

/// Why bytes are not the number or the address that an operation needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unreadable {
    Unset,
    /// They are an address.
    Address,
    /// They have only a part of an address, or parts of several.
    Parts,
}

impl Unreadable {
    pub fn message(self) -> &'static str {
        match self {
            Self::Unset => {
                "memory is uninitialized, and this operation requires initialized memory"
            }
            Self::Address => "unable to turn pointer into integer",
            Self::Parts => "unable to read parts of a pointer from memory",
        }
    }
}

/// A value as it is in memory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Image {
    bytes: Vec<u8>,
    /// What is more than numbers.
    runs: Runs,
}

impl Image {
    pub fn zero(len: usize) -> Self {
        Self::bytes(alloc::vec![0; len])
    }

    /// Memory without a value.
    pub fn unset(len: usize) -> Self {
        let run = Run {
            start: 0,
            end: len,
            kind: RunKind::Unset,
        };
        Self {
            bytes: alloc::vec![0; len],
            runs: Runs::new(run.between(0, len).into_iter().collect()),
        }
    }

    pub fn bytes(bytes: Vec<u8>) -> Self {
        let runs = Runs::default();
        Self { bytes, runs }
    }

    /// The low `len` bytes of a number.
    pub fn number(value: u128, len: usize) -> Self {
        let mut bytes = value.to_le_bytes().to_vec();
        bytes.resize(len, 0);
        Self::bytes(bytes)
    }

    pub fn address(address: Address, word: Word) -> Self {
        let mut image = Self::number(u128::from(address.offset), word.size());
        let run = address.base.map(|base| Run {
            start: 0,
            end: word.size(),
            kind: RunKind::Address(base, 0),
        });
        image.runs = Runs::new(run.into_iter().collect());
        image
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether the bytes are numbers and nothing more.
    pub fn is_plain(&self) -> bool {
        self.runs.is_empty()
    }

    /// The bytes from `at` to `at + len` if they are numbers.
    pub fn plain(&self, at: usize, len: usize, word: Word) -> Result<&[u8], Unreadable> {
        let found = self.runs.first_after(at).filter(|r| r.start < at + len);
        match found.map(|r| r.kind) {
            None => Ok(&self.bytes[at..at + len]),
            Some(RunKind::Unset) => Err(Unreadable::Unset),
            Some(RunKind::Address(..)) if len < word.size() => Err(Unreadable::Parts),
            Some(RunKind::Address(..)) => {
                self.address_at(at, word)?;
                Err(Unreadable::Address)
            }
        }
    }

    /// The number that is in the bytes from `at` to `at + len`.
    pub fn number_at(&self, at: usize, len: usize, word: Word) -> Result<u128, Unreadable> {
        let plain = self.plain(at, len, word)?;
        let mut bytes = [0; NUMBER_BYTES];
        bytes[..len].copy_from_slice(plain);
        Ok(u128::from_le_bytes(bytes))
    }

    /// The number that the image is.
    pub fn as_number(&self, word: Word) -> Result<u128, Unreadable> {
        self.number_at(0, self.len(), word)
    }

    /// The address at the place `at`.
    pub fn address_at(&self, at: usize, word: Word) -> Result<Address, Unreadable> {
        let end = at + word.size();
        let own = self.bytes.get(at..end).ok_or(Unreadable::Parts)?;
        let mut bytes = [0; 8];
        bytes[..own.len()].copy_from_slice(own);
        let found = self.runs.first_after(at);
        let base = match found.filter(|r| r.start < end) {
            None => None,
            Some(run) => match run.kind {
                RunKind::Address(base, 0) if (run.start, run.end) == (at, end) => Some(base),
                RunKind::Address(..) => return Err(Unreadable::Parts),
                RunKind::Unset => return Err(Unreadable::Unset),
            },
        };
        let offset = u64::from_le_bytes(bytes);
        Ok(Address { base, offset })
    }

    pub fn part(&self, at: usize, len: usize) -> Self {
        let bytes = self.bytes[at..at + len].to_vec();
        if self.runs.is_empty() {
            return Self::bytes(bytes);
        }
        let first = self.runs.count(|r| r.end <= at);
        let runs = self.runs.after(first);
        let runs = runs.map_while(|r| r.between(at, at + len));
        Self {
            bytes,
            runs: Runs::new(runs.map(|r| r.at(r.start - at)).collect()),
        }
    }

    pub fn put(&mut self, at: usize, part: &Image) {
        let end = at + part.len();
        self.bytes[at..end].copy_from_slice(&part.bytes);
        if self.runs.is_empty() && part.runs.is_empty() {
            return;
        }
        // Also those that end or start at the borders, which can go on in the part.
        let first = self.runs.count(|r| r.end < at);
        let after = self.runs.count(|r| r.start <= end).max(first);
        let old = || self.runs.after(first).take(after - first);
        let before = old().next().and_then(|r| r.between(0, at));
        let behind = old().last().and_then(|r| r.between(end, usize::MAX));
        let new = part.runs.after(0).map(|r| r.at(r.start + at));
        let new = joined(before.into_iter().chain(new).chain(behind));
        self.runs.replace(first..after, new);
    }

    /// The image with another length: cut, or with bytes at the end that have no value.
    pub fn resized(&self, len: usize) -> Self {
        if len <= self.len() {
            return self.part(0, len);
        }
        let mut image = Self::unset(len);
        image.put(0, self);
        image
    }

    /// The image `count` times in a row.
    pub fn repeated(&self, count: usize) -> Self {
        let copies = match self.runs.is_empty() {
            true => 0..0,
            false => 0..count,
        };
        let runs = |i: usize| {
            let own = self.runs.after(0);
            own.map(move |r| r.at(r.start + i * self.len()))
        };
        Self {
            bytes: self.bytes.repeat(count),
            runs: Runs::new(joined(copies.flat_map(runs))),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Allocation {
    pub image: Image,
    pub align: u64,
    /// Whether the program can change the memory if it is a part of the constant.
    pub is_mutable: bool,
}

#[derive(Default)]
struct Slot {
    allocation: Option<Allocation>,
    version: u32,
}

#[derive(Default)]
pub(super) struct Memory {
    slots: Vec<Slot>,
    /// The slots without an allocation.
    free: Vec<u32>,
    /// The size of all allocations.
    size: usize,
}

struct Object {
    image: Image,
    of: Arc<HirObject>,
}

/// The finished values that constants use. All evaluations share them.
#[derive(Default)]
pub(crate) struct Objects {
    list: Vec<Object>,
    ids: HashMap<*const HirObject, ObjectId>,
    /// The first values of statics.
    pub(super) globals: HashMap<GlobalId, ObjectId>,
    /// The places of calls.
    pub(super) locations: HashMap<Span, ObjectId>,
}

impl Objects {
    /// The number of the object, which is the same for all its addresses.
    pub(super) fn add(&mut self, object: &Arc<HirObject>, word: Word) -> ObjectId {
        let key = Arc::as_ptr(object);
        if let Some(&id) = self.ids.get(&key) {
            return id;
        }
        let image = self.import(&object.data, word);
        let id = ObjectId(self.list.len() as u32);
        let of = Arc::clone(object);
        self.list.push(Object { image, of });
        self.ids.insert(key, id);
        id
    }

    /// The image of the data, with addresses of the objects that it refers to.
    pub(super) fn import(&mut self, data: &HirData, word: Word) -> Image {
        let mut image = Image::bytes(data.bytes.clone());
        if data.addresses.is_empty() && data.unset.is_empty() {
            return image;
        }
        let mut runs = Vec::with_capacity(data.addresses.len() + data.unset.len());
        for (at, address) in &data.addresses {
            let (base, addend) = match address {
                HirAddress::Global { id, addend } => (Base::Global(*id), *addend),
                HirAddress::Object { object, addend } => {
                    (Base::Object(self.add(object, word)), *addend)
                }
                HirAddress::Fn(id) => (Base::Fn(*id), 0),
                HirAddress::ExternFn(id) => (Base::ExternFn(*id), 0),
                HirAddress::Vtable(id) => (Base::Vtable(*id), 0),
            };
            let (start, end) = (*at, *at + word.size());
            let offset = (addend as u64).to_le_bytes();
            image.bytes[start..end].copy_from_slice(&offset[..word.size()]);
            let kind = RunKind::Address(base, 0);
            runs.push(Run { start, end, kind });
        }
        let kind = RunKind::Unset;
        let gaps = data
            .unset
            .iter()
            .map(|&(start, end)| Run { start, end, kind });
        runs.extend(gaps);
        runs.sort_unstable_by_key(|run| run.start);
        image.runs = Runs::new(joined(runs));
        image
    }

    pub(super) fn image(&self, id: ObjectId) -> &Image {
        &self.list[id.0 as usize].image
    }

    pub(super) fn get(&self, id: ObjectId) -> &Arc<HirObject> {
        &self.list[id.0 as usize].of
    }
}

/// Why a value cannot be the final one of a constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NotFinal {
    /// It has the address of memory that has ended.
    Dangling,
    /// It has only a part of an address.
    Parts,
    /// It has an address of itself.
    Endless,
}

/// The objects that allocations became; none while their data is collected.
type Exported = HashMap<AllocationId, Option<Arc<HirObject>>>;

impl Memory {
    pub fn add(&mut self, image: Image, align: u64, is_mutable: bool) -> AllocationId {
        self.size += image.len();
        let slot = self.free.pop().unwrap_or_else(|| {
            self.slots.push(Slot::default());
            self.slots.len() as u32 - 1
        });
        let own = &mut self.slots[slot as usize];
        own.allocation = Some(Allocation {
            image,
            align,
            is_mutable,
        });
        let version = own.version;
        AllocationId { slot, version }
    }

    /// Ends the allocation, if it has not ended.
    pub fn release(&mut self, id: AllocationId) {
        if self.get(id).is_none() {
            return;
        }
        let slot = &mut self.slots[id.slot as usize];
        if let Some(ended) = slot.allocation.take() {
            self.size -= ended.image.len();
        }
        slot.version += 1;
        self.free.push(id.slot);
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// The allocation, unless it has ended.
    pub fn get(&self, id: AllocationId) -> Option<&Allocation> {
        let slot = &self.slots[id.slot as usize];
        slot.allocation
            .as_ref()
            .filter(|_| slot.version == id.version)
    }

    pub fn get_mut(&mut self, id: AllocationId) -> Option<&mut Allocation> {
        let slot = &mut self.slots[id.slot as usize];
        let is_own = slot.version == id.version;
        slot.allocation.as_mut().filter(|_| is_own)
    }

    /// The data that an image is, which can have addresses of `objects`.
    pub fn export(
        &self,
        image: &Image,
        objects: &Objects,
        word: Word,
    ) -> Result<HirData, NotFinal> {
        self.export_with(image, (objects, word), &mut Exported::default())
    }

    /// The data that an image is. One allocation is one object in it.
    fn export_with(
        &self,
        image: &Image,
        (objects, word): (&Objects, Word),
        done: &mut Exported,
    ) -> Result<HirData, NotFinal> {
        let mut data = HirData {
            bytes: image.bytes.clone(),
            ..HirData::default()
        };
        for run in image.runs.after(0) {
            data.bytes[run.start..run.end].fill(0);
            let RunKind::Address(base, _) = run.kind else {
                data.unset.push((run.start, run.end));
                continue;
            };
            let address = image.address_at(run.start, word);
            let address = address.map_err(|_| NotFinal::Parts)?;
            let addend = word.signed().wrap(address.offset.into()) as i64;
            let address = match base {
                Base::Memory(id) => HirAddress::Object {
                    object: self.export_allocation(id, (objects, word), done)?,
                    addend,
                },
                Base::Object(id) => HirAddress::Object {
                    object: Arc::clone(objects.get(id)),
                    addend,
                },
                Base::Global(id) => HirAddress::Global { id, addend },
                Base::Fn(id) => HirAddress::Fn(id),
                Base::ExternFn(id) => HirAddress::ExternFn(id),
                Base::Vtable(id) => HirAddress::Vtable(id),
            };
            data.addresses.push((run.start, address));
        }
        Ok(data)
    }

    fn export_allocation(
        &self,
        id: AllocationId,
        objects: (&Objects, Word),
        done: &mut Exported,
    ) -> Result<Arc<HirObject>, NotFinal> {
        let allocation = self.get(id).ok_or(NotFinal::Dangling)?;
        match done.get(&id) {
            Some(Some(object)) => return Ok(Arc::clone(object)),
            Some(None) => return Err(NotFinal::Endless),
            None => {}
        }
        done.insert(id, None);
        let object = Arc::new(HirObject {
            data: self.export_with(&allocation.image, objects, done)?,
            align: allocation.align.max(1) as usize,
            is_mutable: allocation.is_mutable,
        });
        done.insert(id, Some(Arc::clone(&object)));
        Ok(object)
    }
}

/// An allocation that has not ended.
impl Index<AllocationId> for Memory {
    type Output = Allocation;

    fn index(&self, id: AllocationId) -> &Allocation {
        self.get(id).expect("the allocation has not ended")
    }
}

impl IndexMut<AllocationId> for Memory {
    fn index_mut(&mut self, id: AllocationId) -> &mut Allocation {
        self.get_mut(id).expect("the allocation has not ended")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EIGHT: Word = Word::Eight;
    const WORD: usize = 8;

    fn global(n: u32) -> Address {
        Address::of(Base::Global(GlobalId(n)))
    }

    #[test]
    fn an_address_moves_with_its_bytes() {
        let address = global(3).plus(4);
        let mut image = Image::zero(24);
        image.put(8, &Image::address(address, EIGHT));
        assert_eq!(image.address_at(8, EIGHT), Ok(address));
        assert_eq!(image.part(8, 8).as_number(EIGHT), Err(Unreadable::Address));
        assert_eq!(image.part(4, 16).address_at(4, EIGHT), Ok(address));
        assert_eq!(image.part(12, 12).as_number(EIGHT), Err(Unreadable::Parts));
        // A number in the middle leaves parts of it.
        image.put(12, &Image::number(1, 4));
        assert_eq!(image.address_at(8, EIGHT), Err(Unreadable::Parts));
        assert_eq!(image.plain(12, 4, EIGHT), Ok(&[1, 0, 0, 0][..]));
    }

    #[test]
    fn the_parts_of_an_address_make_it_again() {
        let address = global(3).plus(0x1_0004);
        let whole = Image::address(address, EIGHT);
        let mut copy = Image::unset(WORD);
        for i in [3, 0, 7, 5, 1, 2, 6, 4] {
            assert!(copy.address_at(0, EIGHT).is_err());
            copy.put(i, &whole.part(i, 1));
        }
        assert_eq!((copy.address_at(0, EIGHT), &copy), (Ok(address), &whole));
        // Not in another order.
        copy.put(1, &whole.part(2, 1));
        assert_eq!(copy.address_at(0, EIGHT), Err(Unreadable::Parts));
    }

    #[test]
    fn an_address_has_the_size_of_the_target() {
        let address = global(1).plus(2);
        let mut image = Image::address(address, Word::Four).resized(8);
        image.put(4, &Image::number(7, 4));
        assert_eq!(image.address_at(0, Word::Four), Ok(address));
        assert_eq!(image.number_at(4, 4, Word::Four), Ok(7));
        assert_eq!(image.as_number(Word::Four), Err(Unreadable::Address));
        assert_eq!(
            image.part(0, 2).as_number(Word::Four),
            Err(Unreadable::Parts)
        );
        // What is before an object has a negative distance from it.
        let before = Image::address(global(1).plus(u64::MAX), Word::Four);
        let data = Memory::default().export(&before, &Objects::default(), Word::Four);
        let (_, found) = &data.unwrap().addresses[0];
        assert!(matches!(found, HirAddress::Global { addend: -1, .. }));
    }

    #[test]
    fn bytes_without_a_value_stay_so() {
        let mut image = Image::unset(8);
        image.put(2, &Image::number(5, 2));
        assert_eq!(image.plain(2, 2, EIGHT), Ok(&[5, 0][..]));
        for (at, len) in [(0, 1), (1, 2), (3, 2), (0, 8)] {
            assert_eq!(image.plain(at, len, EIGHT), Err(Unreadable::Unset));
        }
        image.put(0, &Image::zero(2));
        assert_eq!(image.part(0, 4), Image::number(5 << 16, 4));
        assert_eq!(image.part(4, 4), Image::unset(4));
        let three = Image::number(1, 1).resized(2).repeated(3);
        assert_eq!(three.runs.after(0).count(), 3);
        assert_eq!(Image::unset(4).repeated(5), Image::unset(20));
    }

    /// Stores in any order leave the same as stores to each byte.
    #[test]
    fn stores_at_random_places() {
        const LEN: usize = 96;
        let mut random = 1u32;
        let mut below = |n: usize| {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (random >> 8) as usize % n
        };
        let mut image = Image::unset(LEN);
        let mut bytes: Vec<Image> = (0..LEN).map(|_| Image::unset(1)).collect();
        for _ in 0..4000 {
            let part = match below(4) {
                0 => Image::unset(1 + below(20)),
                1 => Image::address(global(below(3) as u32), EIGHT),
                2 => Image::number(below(200) as u128, 1 + below(9)),
                _ => {
                    let from = below(LEN - 30);
                    image.part(from, 1 + below(30))
                }
            };
            let at = below(LEN - part.len());
            image.put(at, &part);
            for i in 0..part.len() {
                bytes[at + i] = part.part(i, 1);
            }
            let from = below(LEN - 8);
            let mut whole = Image::zero(8);
            for i in 0..8 {
                assert_eq!(image.part(from + i, 1), bytes[from + i]);
                whole.put(i, &bytes[from + i]);
            }
            assert_eq!(image.part(from, 8), whole);
        }
    }

    #[test]
    fn a_store_replaces_the_addresses_that_it_touches() {
        let mut image = Image::zero(8 * WORD);
        for n in [5, 0, 7, 2, 1, 6, 3, 4] {
            image.put(n * WORD, &Image::address(global(n as u32), EIGHT));
        }
        let whole = |image: &Image| {
            (0..8)
                .map(|i| image.address_at(i * WORD, EIGHT).is_ok())
                .collect()
        };
        let all: Vec<bool> = whole(&image);
        assert_eq!(all, [true; 8]);
        // The middle of the second one to the middle of the fourth.
        let mut two = Image::zero(2 * WORD);
        two.put(4, &Image::address(global(9), EIGHT));
        image.put(WORD + 4, &two);
        let left: Vec<bool> = whole(&image);
        assert_eq!(left, [true, false, true, false, true, true, true, true]);
        assert_eq!(image.address_at(2 * WORD, EIGHT), Ok(global(9)));
    }

    #[test]
    fn an_object_stays_one() {
        let bytes = HirAddress::bytes(alloc::vec![1, 2, 3]);
        let HirAddress::Object { object, .. } = &bytes else {
            panic!("bytes are an object");
        };
        let at = |addend| HirAddress::Object {
            object: Arc::clone(object),
            addend,
        };
        let data = HirData {
            addresses: alloc::vec![(0, at(0)), (8, at(2))],
            unset: alloc::vec![(16, 20)],
            ..HirData::zero(24)
        };
        let (memory, mut objects) = (Memory::default(), Objects::default());
        let image = objects.import(&data, EIGHT);
        let (first, second) = (
            image.address_at(0, EIGHT).unwrap(),
            image.address_at(8, EIGHT).unwrap(),
        );
        assert_eq!((first.base, first.plus(2)), (second.base, second));
        let exported = memory.export(&image, &objects, EIGHT).unwrap();
        assert_eq!((&exported, &exported.unset), (&data, &data.unset));
        for (_, address) in &exported.addresses {
            assert!(
                matches!(address, HirAddress::Object { object: o, .. } if Arc::ptr_eq(o, object))
            );
        }
    }

    #[test]
    fn an_allocation_that_has_ended_is_no_other_one() {
        let mut memory = Memory::default();
        let none = Objects::default();
        let first = memory.add(Image::zero(8), 8, false);
        let second = memory.add(Image::zero(4), 4, false);
        assert_eq!((first != second, memory.size()), (true, 12));
        let pointer = Image::address(Address::of(Base::Memory(first)), EIGHT);
        memory.release(first);
        memory.release(first);
        let third = memory.add(Image::zero(2), 1, true);
        assert_eq!((third.slot, memory.size()), (first.slot, 6));
        assert!(memory.get(first).is_none() && memory[third].is_mutable);
        assert_eq!(
            memory.export(&pointer, &none, EIGHT),
            Err(NotFinal::Dangling)
        );
        let itself = Image::address(Address::of(Base::Memory(second)), EIGHT);
        memory[second].image = itself.clone();
        assert_eq!(memory.export(&itself, &none, EIGHT), Err(NotFinal::Endless));
        let cut = memory.export(&itself.part(0, 4).resized(8), &none, EIGHT);
        assert_eq!(cut, Err(NotFinal::Parts));
    }
}
