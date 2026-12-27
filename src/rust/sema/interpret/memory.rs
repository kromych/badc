//! The memory of the interpreter.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::ops::{Index, IndexMut};

use crate::hash::HashMap;

use crate::rust::hir::{ExternFnId, FnId, GlobalId, HirAddress, HirData, HirObject, VtableId};

/// The size of an address.
pub(super) const WORD: usize = 8;

/// The size of the largest number.
pub(super) const NUMBER_BYTES: usize = 16;

/// An allocation. Its number belongs to no other one, also after its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct AllocationId {
    slot: u32,
    /// How many allocations had the slot before.
    version: u32,
}

/// What an address belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Base {
    Memory(AllocationId),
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
    /// What is more than numbers, in increasing order. No run continues in the next one.
    runs: Vec<Run>,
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
            runs: run.between(0, len).into_iter().collect(),
        }
    }

    pub fn bytes(bytes: Vec<u8>) -> Self {
        let runs = Vec::new();
        Self { bytes, runs }
    }

    /// The low `len` bytes of a number.
    pub fn number(value: u128, len: usize) -> Self {
        let mut bytes = value.to_le_bytes().to_vec();
        bytes.resize(len, 0);
        Self::bytes(bytes)
    }

    pub fn address(address: Address) -> Self {
        let mut image = Self::number(u128::from(address.offset), WORD);
        image.runs.extend(address.base.map(|base| Run {
            start: 0,
            end: WORD,
            kind: RunKind::Address(base, 0),
        }));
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
    pub fn plain(&self, at: usize, len: usize) -> Result<&[u8], Unreadable> {
        let first = self.runs.partition_point(|r| r.end <= at);
        let found = self.runs.get(first).filter(|r| r.start < at + len);
        match found.map(|r| r.kind) {
            None => Ok(&self.bytes[at..at + len]),
            Some(RunKind::Unset) => Err(Unreadable::Unset),
            Some(RunKind::Address(..)) if len < WORD => Err(Unreadable::Parts),
            Some(RunKind::Address(..)) => {
                self.address_at(at)?;
                Err(Unreadable::Address)
            }
        }
    }

    /// The number that is in the bytes from `at` to `at + len`.
    pub fn number_at(&self, at: usize, len: usize) -> Result<u128, Unreadable> {
        let plain = self.plain(at, len)?;
        let mut bytes = [0; NUMBER_BYTES];
        bytes[..len].copy_from_slice(plain);
        Ok(u128::from_le_bytes(bytes))
    }

    /// The number that the image is.
    pub fn as_number(&self) -> Result<u128, Unreadable> {
        self.number_at(0, self.len())
    }

    /// The address at the place `at`.
    pub fn address_at(&self, at: usize) -> Result<Address, Unreadable> {
        let word = self.bytes.get(at..at + WORD).ok_or(Unreadable::Parts)?;
        let mut bytes = [0; WORD];
        bytes.copy_from_slice(word);
        let first = self.runs.partition_point(|r| r.end <= at);
        let base = match self.runs.get(first).filter(|r| r.start < at + WORD) {
            None => None,
            Some(run) => match run.kind {
                RunKind::Address(base, 0) if (run.start, run.end) == (at, at + WORD) => Some(base),
                RunKind::Address(..) => return Err(Unreadable::Parts),
                RunKind::Unset => return Err(Unreadable::Unset),
            },
        };
        let offset = u64::from_le_bytes(bytes);
        Ok(Address { base, offset })
    }

    pub fn part(&self, at: usize, len: usize) -> Self {
        let first = self.runs.partition_point(|r| r.end <= at);
        let runs = self.runs[first..].iter();
        let runs = runs.map_while(|r| r.between(at, at + len));
        Self {
            bytes: self.bytes[at..at + len].to_vec(),
            runs: runs.map(|r| r.at(r.start - at)).collect(),
        }
    }

    pub fn put(&mut self, at: usize, part: &Image) {
        let end = at + part.len();
        self.bytes[at..end].copy_from_slice(&part.bytes);
        if self.runs.is_empty() && part.runs.is_empty() {
            return;
        }
        // Also those that end or start at the borders, which can go on in the part.
        let first = self.runs.partition_point(|r| r.end < at);
        let after = self.runs.partition_point(|r| r.start <= end).max(first);
        let old = &self.runs[first..after];
        let before = old.first().and_then(|r| r.between(0, at));
        let behind = old.last().and_then(|r| r.between(end, usize::MAX));
        let new = part.runs.iter().map(|r| r.at(r.start + at));
        let mut runs: Vec<Run> = Vec::with_capacity(part.runs.len() + 2);
        for run in before.into_iter().chain(new).chain(behind) {
            match runs.last_mut() {
                Some(last) if last.continues_in(run) => last.end = run.end,
                _ => runs.push(run),
            }
        }
        self.runs.splice(first..after, runs);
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
        let mut bytes = Self::bytes(self.bytes.repeat(count));
        let runs = |i: usize| {
            self.runs
                .iter()
                .map(move |r| r.at(r.start + i * self.len()))
        };
        let all = match self.runs.is_empty() {
            true => 0..0,
            false => 0..count,
        };
        for run in all.flat_map(runs) {
            match bytes.runs.last_mut() {
                Some(last) if last.continues_in(run) => last.end = run.end,
                _ => bytes.runs.push(run),
            }
        }
        bytes
    }
}

#[derive(Debug, Clone)]
pub(super) struct Allocation {
    pub image: Image,
    pub align: u64,
    /// Whether the program can change the memory if it is a part of the constant.
    pub is_mutable: bool,
    /// The object of the program that this is. Nothing changes it here.
    pub object: Option<Rc<HirObject>>,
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
    /// The allocations of objects, by their address.
    objects: HashMap<*const HirObject, AllocationId>,
    /// The size of all allocations.
    size: usize,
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
type Exported = HashMap<AllocationId, Option<Rc<HirObject>>>;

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
            object: None,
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

    /// The memory of an object, which is the same for all its addresses.
    pub fn object(&mut self, object: &Rc<HirObject>) -> AllocationId {
        let key = Rc::as_ptr(object);
        if let Some(&id) = self.objects.get(&key) {
            return id;
        }
        let image = self.import(&object.data);
        let id = self.add(image, object.align as u64, object.is_mutable);
        self[id].object = Some(Rc::clone(object));
        self.objects.insert(key, id);
        id
    }

    pub fn import(&mut self, data: &HirData) -> Image {
        let mut image = Image::bytes(data.bytes.clone());
        for (at, address) in &data.addresses {
            let (base, addend) = match address {
                HirAddress::Global { id, addend } => (Base::Global(*id), *addend),
                HirAddress::Object { object, addend } => {
                    (Base::Memory(self.object(object)), *addend)
                }
                HirAddress::Fn(id) => (Base::Fn(*id), 0),
                HirAddress::ExternFn(id) => (Base::ExternFn(*id), 0),
                HirAddress::Vtable(id) => (Base::Vtable(*id), 0),
            };
            image.put(*at, &Image::address(Address::of(base).plus(addend as u64)));
        }
        for &(start, end) in &data.unset {
            image.put(start, &Image::unset(end - start));
        }
        image
    }

    pub fn export(&self, image: &Image) -> Result<HirData, NotFinal> {
        self.export_with(image, &mut Exported::default())
    }

    /// The data that an image is. One allocation is one object in it.
    fn export_with(&self, image: &Image, done: &mut Exported) -> Result<HirData, NotFinal> {
        let mut data = HirData {
            bytes: image.bytes.clone(),
            ..HirData::default()
        };
        for run in &image.runs {
            data.bytes[run.start..run.end].fill(0);
            let RunKind::Address(base, _) = run.kind else {
                data.unset.push((run.start, run.end));
                continue;
            };
            let address = image.address_at(run.start).map_err(|_| NotFinal::Parts)?;
            let addend = address.offset as i64;
            let address = match base {
                Base::Memory(id) => HirAddress::Object {
                    object: self.export_allocation(id, done)?,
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
        done: &mut Exported,
    ) -> Result<Rc<HirObject>, NotFinal> {
        let allocation = self.get(id).ok_or(NotFinal::Dangling)?;
        if let Some(object) = &allocation.object {
            return Ok(Rc::clone(object));
        }
        match done.get(&id) {
            Some(Some(object)) => return Ok(Rc::clone(object)),
            Some(None) => return Err(NotFinal::Endless),
            None => {}
        }
        done.insert(id, None);
        let object = Rc::new(HirObject {
            data: self.export_with(&allocation.image, done)?,
            align: allocation.align.max(1) as usize,
            is_mutable: allocation.is_mutable,
        });
        done.insert(id, Some(Rc::clone(&object)));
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

    fn global(n: u32) -> Address {
        Address::of(Base::Global(GlobalId(n)))
    }

    #[test]
    fn an_address_moves_with_its_bytes() {
        let address = global(3).plus(4);
        let mut image = Image::zero(24);
        image.put(8, &Image::address(address));
        assert_eq!(image.address_at(8), Ok(address));
        assert_eq!(image.part(8, 8).as_number(), Err(Unreadable::Address));
        assert_eq!(image.part(4, 16).address_at(4), Ok(address));
        assert_eq!(image.part(12, 12).as_number(), Err(Unreadable::Parts));
        // A number in the middle leaves parts of it.
        image.put(12, &Image::number(1, 4));
        assert_eq!(image.address_at(8), Err(Unreadable::Parts));
        assert_eq!(image.plain(12, 4), Ok(&[1, 0, 0, 0][..]));
    }

    #[test]
    fn the_parts_of_an_address_make_it_again() {
        let address = global(3).plus(0x1_0004);
        let whole = Image::address(address);
        let mut copy = Image::unset(WORD);
        for i in [3, 0, 7, 5, 1, 2, 6, 4] {
            assert!(copy.address_at(0).is_err());
            copy.put(i, &whole.part(i, 1));
        }
        assert_eq!((copy.address_at(0), &copy), (Ok(address), &whole));
        // Not in another order.
        copy.put(1, &whole.part(2, 1));
        assert_eq!(copy.address_at(0), Err(Unreadable::Parts));
    }

    #[test]
    fn bytes_without_a_value_stay_so() {
        let mut image = Image::unset(8);
        image.put(2, &Image::number(5, 2));
        assert_eq!(image.plain(2, 2), Ok(&[5, 0][..]));
        for (at, len) in [(0, 1), (1, 2), (3, 2), (0, 8)] {
            assert_eq!(image.plain(at, len), Err(Unreadable::Unset));
        }
        image.put(0, &Image::zero(2));
        assert_eq!(image.part(0, 4), Image::number(5 << 16, 4));
        assert_eq!(image.part(4, 4), Image::unset(4));
        assert_eq!(Image::number(1, 1).resized(2).repeated(3).runs.len(), 3);
        assert_eq!(Image::unset(4).repeated(5), Image::unset(20));
    }

    #[test]
    fn a_store_replaces_the_addresses_that_it_touches() {
        let mut image = Image::zero(8 * WORD);
        for n in [5, 0, 7, 2, 1, 6, 3, 4] {
            image.put(n * WORD, &Image::address(global(n as u32)));
        }
        let whole = |image: &Image| (0..8).map(|i| image.address_at(i * WORD).is_ok()).collect();
        let all: Vec<bool> = whole(&image);
        assert_eq!(all, [true; 8]);
        // The middle of the second one to the middle of the fourth.
        let mut two = Image::zero(2 * WORD);
        two.put(4, &Image::address(global(9)));
        image.put(WORD + 4, &two);
        let left: Vec<bool> = whole(&image);
        assert_eq!(left, [true, false, true, false, true, true, true, true]);
        assert_eq!(image.address_at(2 * WORD), Ok(global(9)));
    }

    #[test]
    fn an_object_stays_one() {
        let bytes = HirAddress::bytes(alloc::vec![1, 2, 3]);
        let HirAddress::Object { object, .. } = &bytes else {
            panic!("bytes are an object");
        };
        let at = |addend| HirAddress::Object {
            object: Rc::clone(object),
            addend,
        };
        let data = HirData {
            addresses: alloc::vec![(0, at(0)), (8, at(2))],
            unset: alloc::vec![(16, 20)],
            ..HirData::zero(24)
        };
        let mut memory = Memory::default();
        let image = memory.import(&data);
        let (first, second) = (image.address_at(0).unwrap(), image.address_at(8).unwrap());
        assert_eq!((first.base, first.plus(2)), (second.base, second));
        let exported = memory.export(&image).unwrap();
        assert_eq!((&exported, &exported.unset), (&data, &data.unset));
        for (_, address) in &exported.addresses {
            assert!(
                matches!(address, HirAddress::Object { object: o, .. } if Rc::ptr_eq(o, object))
            );
        }
    }

    #[test]
    fn an_allocation_that_has_ended_is_no_other_one() {
        let mut memory = Memory::default();
        let first = memory.add(Image::zero(8), 8, false);
        let second = memory.add(Image::zero(4), 4, false);
        assert_eq!((first != second, memory.size()), (true, 12));
        let pointer = Image::address(Address::of(Base::Memory(first)));
        memory.release(first);
        memory.release(first);
        let third = memory.add(Image::zero(2), 1, true);
        assert_eq!((third.slot, memory.size()), (first.slot, 6));
        assert!(memory.get(first).is_none() && memory[third].is_mutable);
        assert_eq!(memory.export(&pointer), Err(NotFinal::Dangling));
        let itself = Image::address(Address::of(Base::Memory(second)));
        memory[second].image = itself.clone();
        assert_eq!(memory.export(&itself), Err(NotFinal::Endless));
        let cut = memory.export(&itself.part(0, 4).resized(8));
        assert_eq!(cut, Err(NotFinal::Parts));
    }
}
