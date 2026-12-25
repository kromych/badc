//! The memory of the interpreter.

use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::hash::HashMap;

use crate::rust::hir::{ExternFnId, FnId, GlobalId, HirReloc, VtableId};

/// The size of an address.
pub(super) const WORD: usize = 8;

/// What an address belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Base {
    /// The allocation with this number.
    Memory(usize),
    Global(GlobalId),
    Fn(FnId),
    ExternFn(ExternFnId),
    Vtable(VtableId),
}

/// An offset from what the address belongs to, or a number if that is nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// A value as it is in memory: its bytes, and what the addresses among them belong to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Image {
    bytes: Vec<u8>,
    /// By the place of the address, in increasing order.
    bases: Vec<(usize, Base)>,
}

impl Image {
    pub fn zero(len: usize) -> Self {
        Self::bytes(alloc::vec![0; len])
    }

    pub fn bytes(bytes: Vec<u8>) -> Self {
        let bases = Vec::new();
        Self { bytes, bases }
    }

    /// The low `len` bytes of a number.
    pub fn number(value: u128, len: usize) -> Self {
        let mut bytes = value.to_le_bytes().to_vec();
        bytes.resize(len, 0);
        Self::bytes(bytes)
    }

    pub fn address(address: Address) -> Self {
        let mut image = Self::number(u128::from(address.offset), WORD);
        image.bases.extend(address.base.map(|base| (0, base)));
        image
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn bases(&self) -> &[(usize, Base)] {
        &self.bases
    }

    /// The number that the image is, unless it has an address or more than 16 bytes.
    pub fn as_number(&self) -> Option<u128> {
        if !self.bases.is_empty() || self.bytes.len() > 16 {
            return None;
        }
        let mut bytes = [0; 16];
        bytes[..self.bytes.len()].copy_from_slice(&self.bytes);
        Some(u128::from_le_bytes(bytes))
    }

    /// The address at the place `at`, where the image has at least a word.
    pub fn address_at(&self, at: usize) -> Address {
        let mut bytes = [0; WORD];
        bytes.copy_from_slice(&self.bytes[at..at + WORD]);
        let found = self.bases.binary_search_by_key(&at, |(place, _)| *place);
        Address {
            base: found.ok().map(|i| self.bases[i].1),
            offset: u64::from_le_bytes(bytes),
        }
    }

    /// The addresses that have a byte between `start` and `end`, as a range of `bases`.
    fn bases_in(&self, start: usize, end: usize) -> core::ops::Range<usize> {
        let first = self
            .bases
            .partition_point(|(place, _)| place + WORD <= start);
        let after = self.bases.partition_point(|(place, _)| *place < end);
        first..after.max(first)
    }

    pub fn part(&self, at: usize, len: usize) -> Self {
        let inside = |place: usize| place >= at && place + WORD <= at + len;
        let bases = &self.bases[self.bases_in(at, at + len)];
        // The first and the last one can be cut.
        let bases = bases.iter().filter(|(place, _)| inside(*place));
        Self {
            bytes: self.bytes[at..at + len].to_vec(),
            bases: bases.map(|(place, base)| (place - at, *base)).collect(),
        }
    }

    pub fn put(&mut self, at: usize, part: &Image) {
        let end = at + part.len();
        self.bytes[at..end].copy_from_slice(&part.bytes);
        let new = part.bases.iter().map(|(place, base)| (place + at, *base));
        self.bases.splice(self.bases_in(at, end), new);
    }

    /// The image with another length: cut, or with zeros at the end.
    pub fn resized(&self, len: usize) -> Self {
        let mut image = self.part(0, self.len().min(len));
        image.bytes.resize(len, 0);
        image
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
pub(super) struct Memory {
    allocations: Vec<Allocation>,
    /// The allocations that nothing refers to any more.
    free: Vec<usize>,
    /// The allocations of the data that relocations share, which keeps it alive.
    imported: HashMap<*const Vec<u8>, (usize, Rc<Vec<u8>>)>,
    /// The size of all allocations.
    size: usize,
}

type Data = (Rc<Vec<u8>>, Rc<Vec<HirReloc>>);

impl Memory {
    pub fn add(&mut self, image: Image, align: u64, is_mutable: bool) -> usize {
        self.size += image.len();
        let new = Allocation {
            image,
            align,
            is_mutable,
        };
        if let Some(index) = self.free.pop() {
            self.allocations[index] = new;
            return index;
        }
        self.allocations.push(new);
        self.allocations.len() - 1
    }

    pub fn release(&mut self, index: usize) {
        self.size -= self.allocations[index].image.len();
        self.allocations[index].image = Image::default();
        self.free.push(index);
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn get(&self, index: usize) -> &Allocation {
        &self.allocations[index]
    }

    pub fn get_mut(&mut self, index: usize) -> &mut Allocation {
        &mut self.allocations[index]
    }

    /// The image of data with relocations.
    pub fn import(&mut self, bytes: &[u8], relocs: &[HirReloc]) -> Image {
        let mut image = Image::bytes(bytes.to_vec());
        for reloc in relocs {
            let (at, address) = match reloc {
                HirReloc::Global {
                    offset,
                    target,
                    addend,
                } => {
                    let address = Address::of(Base::Global(*target));
                    (*offset, address.plus(*addend as u64))
                }
                HirReloc::Bytes {
                    offset,
                    bytes,
                    align,
                    addend,
                    mutable,
                    sub_relocs,
                } => {
                    let key = Rc::as_ptr(bytes);
                    let index = match self.imported.get(&key) {
                        Some((index, _)) => *index,
                        None => {
                            let inner = self.import(bytes, sub_relocs);
                            let index = self.add(inner, *align as u64, *mutable);
                            self.imported.insert(key, (index, Rc::clone(bytes)));
                            index
                        }
                    };
                    let address = Address::of(Base::Memory(index));
                    (*offset, address.plus(*addend as u64))
                }
                HirReloc::Fn { offset, target } => (*offset, Address::of(Base::Fn(*target))),
                HirReloc::ExternFn { offset, target } => {
                    (*offset, Address::of(Base::ExternFn(*target)))
                }
                HirReloc::Vtable { offset, target } => {
                    (*offset, Address::of(Base::Vtable(*target)))
                }
            };
            if at + WORD <= image.len() {
                image.put(at, &Image::address(address));
            }
        }
        image
    }

    /// The data and the relocations of an image. Allocations keep their identity: `done` has
    /// those that are exported.
    pub fn export(
        &self,
        image: &Image,
        done: &mut HashMap<usize, Data>,
    ) -> (Vec<u8>, Vec<HirReloc>) {
        let mut bytes = image.bytes.clone();
        let mut relocs = Vec::with_capacity(image.bases.len());
        for &(offset, base) in &image.bases {
            let addend = image.address_at(offset).offset as i64;
            bytes[offset..offset + WORD].fill(0);
            relocs.push(match base {
                Base::Memory(index) => {
                    let allocation = &self.allocations[index];
                    let (bytes, sub_relocs) = match done.get(&index) {
                        Some(data) => data.clone(),
                        None => {
                            // An allocation that refers to itself has no end.
                            done.insert(index, Data::default());
                            let (bytes, relocs) = self.export(&allocation.image, done);
                            let data = (Rc::new(bytes), Rc::new(relocs));
                            done.insert(index, data.clone());
                            data
                        }
                    };
                    HirReloc::Bytes {
                        offset,
                        bytes,
                        align: allocation.align.max(1) as usize,
                        addend,
                        mutable: allocation.is_mutable,
                        sub_relocs,
                    }
                }
                Base::Global(target) => HirReloc::Global {
                    offset,
                    target,
                    addend,
                },
                Base::Fn(target) => HirReloc::Fn { offset, target },
                Base::ExternFn(target) => HirReloc::ExternFn { offset, target },
                Base::Vtable(target) => HirReloc::Vtable { offset, target },
            });
        }
        (bytes, relocs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_moves_with_its_bytes() {
        let global = Address::of(Base::Global(GlobalId(3))).plus(4);
        let mut image = Image::zero(24);
        image.put(8, &Image::address(global));
        assert_eq!((image.address_at(8), image.as_number()), (global, None));
        assert_eq!(image.part(4, 16).address_at(4), global);
        // A part of an address is none.
        assert!(image.part(12, 12).bases().is_empty());
        image.put(12, &Image::number(1, 4));
        assert!(image.bases().is_empty());
        assert_eq!(image.part(8, 8).as_number(), Some(4 | 1 << 32));
    }

    #[test]
    fn a_store_replaces_the_addresses_that_it_touches() {
        let global = |n| Address::of(Base::Global(GlobalId(n)));
        let mut image = Image::zero(8 * WORD);
        for n in [5, 0, 7, 2, 1, 6, 3, 4] {
            image.put(n * WORD, &Image::address(global(n as u32)));
        }
        let places = |image: &Image| image.bases().iter().map(|b| b.0 / WORD).collect::<Vec<_>>();
        assert_eq!(places(&image), [0, 1, 2, 3, 4, 5, 6, 7]);
        // The middle of the second one to the middle of the fourth.
        let mut two = Image::zero(2 * WORD);
        two.put(4, &Image::address(global(9)));
        image.put(WORD + 4, &two);
        let bases: Vec<_> = image.bases().iter().map(|b| b.0).collect();
        assert_eq!(bases, [0, 2 * WORD, 4 * WORD, 5 * WORD, 6 * WORD, 7 * WORD]);
        assert_eq!(image.address_at(2 * WORD), global(9));
        assert_eq!(image.part(2 * WORD + 1, 3 * WORD).bases().len(), 1);
    }

    #[test]
    fn shared_data_stays_shared() {
        let data = Rc::new(alloc::vec![1u8, 2, 3]);
        let reloc = |offset, addend| HirReloc::Bytes {
            offset,
            bytes: Rc::clone(&data),
            align: 1,
            addend,
            mutable: false,
            sub_relocs: Rc::default(),
        };
        let mut memory = Memory::default();
        let image = memory.import(&[0; 16], &[reloc(0, 0), reloc(8, 2)]);
        let (first, second) = (image.address_at(0), image.address_at(8));
        assert_eq!((first.base, first.plus(2)), (second.base, second));
        let (bytes, relocs) = memory.export(&image, &mut HashMap::default());
        assert_eq!(bytes, [0; 16]);
        let [
            HirReloc::Bytes { bytes: a, .. },
            HirReloc::Bytes {
                bytes: b, addend, ..
            },
        ] = &relocs[..]
        else {
            panic!("two relocations");
        };
        assert!(Rc::ptr_eq(a, b) && *addend == 2 && a[..] == [1, 2, 3]);
    }

    #[test]
    fn released_memory_is_used_again() {
        let mut memory = Memory::default();
        let first = memory.add(Image::zero(8), 8, false);
        let second = memory.add(Image::zero(4), 4, false);
        assert_eq!((first != second, memory.size()), (true, 12));
        memory.release(first);
        assert_eq!(
            (memory.add(Image::zero(2), 1, true), memory.size()),
            (first, 6)
        );
        assert!(memory.get(first).is_mutable);
    }
}
