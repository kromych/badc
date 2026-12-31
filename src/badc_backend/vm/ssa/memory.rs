//! Guest allocation, frame storage and checked memory access.

use super::{
    AccessKind, Allocation, C5Error, CODE_ADDR_TAG_32, ENOMEM, FpEnv, LEAST_STACK_BYTES, Libc,
    LoadKind, Memory, STDIO_ERRNO, STDIO_FILE_BYTES, STDIO_SLOTS, SVE_DEFAULT_VL_BYTES, ToString,
    Vec, decode_import_addr, format, host_index_u64, load_from_memory, past_code_window, stream,
    system, tag_import_addr, win32_process,
};
#[cfg(test)]
use super::{MEMORY_LIMIT, reserve_stdio};

impl Memory {
    const WASM_PAGE: usize = 65536;

    /// The memory of a run over a data image of `image_len` bytes: `data`,
    /// then zeros, holding the stdio block's [`super::STDIO_BYTES`] at `stdio`. The
    /// stack follows the image, then the heap, which grows on demand. `limit` bounds
    /// the whole memory. The stack has `most_stack` bytes, or half of what the image
    /// leaves of a low limit, but at least [`LEAST_STACK_BYTES`], which must fit. The
    /// heap reserves up to 256 KiB up front.
    pub(in super::super) fn try_new(
        data: &[u8],
        image_len: usize,
        stdio: usize,
        target: crate::badc_codegen::target::Target,
        limit: u64,
        most_stack: usize,
    ) -> Result<Self, C5Error> {
        const HEAP_BYTES: u64 = 256 * 1024;
        let limit = if target.ptr_width_bytes() == 4 {
            limit.min(CODE_ADDR_TAG_32 as u64)
        } else {
            limit
        };
        let limit = if target.is_wasm() {
            limit / Self::WASM_PAGE as u64 * Self::WASM_PAGE as u64
        } else {
            limit
        };
        let data_end = image_len.max(data.len());
        let half = host_index_u64(limit.saturating_sub(data_end as u64) / 2);
        let stack_bytes = half.clamp(LEAST_STACK_BYTES, most_stack);
        let heap_base = (data_end.checked_add(stack_bytes))
            .and_then(|n| n.checked_next_multiple_of(Self::MAX_ALIGN))
            .filter(|&n| n as u64 <= limit)
            .ok_or_else(|| {
                C5Error::Runtime(format!(
                    "vm_ssa: the program's {data_end} bytes of static storage and its \
                     {stack_bytes}-byte stack exceed the memory limit of {limit} bytes"
                ))
            })?;
        let total = heap_base + host_index_u64(HEAP_BYTES.min(limit - heap_base as u64));
        let total = if target.is_wasm() {
            total.next_multiple_of(Self::WASM_PAGE)
        } else {
            total
        };
        let mut bytes = crate::badc_codegen::zeroed_bytes(total).ok_or_else(|| {
            C5Error::Runtime(format!(
                "vm_ssa: unable to allocate {total} bytes of VM memory"
            ))
        })?;
        bytes[..data.len()].copy_from_slice(data);
        let mut mem = Self {
            bytes,
            data_start: crate::badc_codegen::layout::DATA_GUARD,
            limit,
            sve_vl_bytes: SVE_DEFAULT_VL_BYTES,
            sve_args: Vec::new(),
            sve_ret: Vec::new(),
            data_end,
            stack_top: data_end,
            heap_base,
            heap_top: heap_base,
            wasm_ranges: Vec::new(),
            stack_base: data_end,
            stack_limit: heap_base,
            allocations: Vec::new(),
            free_blocks: alloc::collections::BTreeMap::new(),
            next_alloc_id: 1,
            track_pointers: false,
            check_align: false,
            stdio: 0,
            target,
            fp: FpEnv::new(target),
            strtok_next: 0,
            streams: alloc::collections::BTreeMap::new(),
            locale: 0,
            path_handles: alloc::collections::BTreeMap::new(),
            binary_fds: alloc::collections::BTreeSet::new(),
            fd_lookahead: alloc::collections::BTreeMap::new(),
            procs: Vec::new(),
            rand: system::Rand::new(Libc::of(target)),
            at_exit: Vec::new(),
            thread: 0,
            messages: alloc::collections::BTreeMap::new(),
            signals: alloc::collections::BTreeMap::new(),
            process: win32_process::State::default(),
            ctfe_readonly_data: false,
            ctfe_mutable_ranges: Vec::new(),
            ctfe_ret_is_addr: false,
            ctfe_addr_slots: alloc::collections::BTreeSet::new(),
        };
        let base = stdio;
        let pw = target.ptr_width_bytes();
        for i in 0..3 {
            let file = (base + i * STDIO_FILE_BYTES) as u64;
            let slot = base + STDIO_SLOTS + i * 8;
            mem.bytes[slot..slot + pw].copy_from_slice(&file.to_le_bytes()[..pw]);
            let text = mem.text_mode(i as i64);
            (mem.streams).insert(
                host_index_u64(file),
                stream::Stream::new(i as i64, i > 0, text),
            );
        }
        mem.stdio = base;
        Ok(mem)
    }

    /// Pointer byte width of the guest target (4 on wasm32, 8 elsewhere).
    pub(in super::super) fn ptr_width(&self) -> usize {
        self.target.ptr_width_bytes()
    }

    /// Read a guest-width pointer from `addr`, checking bounds and pointer rules.
    pub(in super::super) fn read_ptr(&self, addr: usize) -> Result<i64, C5Error> {
        let pw = self.ptr_width();
        self.check_data_access(addr, pw, AccessKind::Read)?;
        let kind = if pw == 4 {
            LoadKind::U32
        } else {
            LoadKind::I64
        };
        load_from_memory(self, addr, kind)
    }

    /// Write a guest-width pointer `val` to `addr`, checking bounds.
    pub(in super::super) fn write_ptr(&mut self, addr: usize, val: i64) -> Result<(), C5Error> {
        let pw = self.ptr_width();
        self.write_checked(addr, &(val as u64).to_le_bytes()[..pw])
    }

    /// Memory over `data` with a stdio block appended.
    #[cfg(test)]
    pub(super) fn with_stdio(data: &[u8], target: crate::badc_codegen::target::Target) -> Self {
        let mut data = data.to_vec();
        let stdio = reserve_stdio(&mut data);
        let stack = LEAST_STACK_BYTES;
        Self::try_new(&data, data.len(), stdio, target, MEMORY_LIMIT, stack).expect("test memory")
    }

    /// The stdio block.
    pub(super) fn stdio(&self) -> usize {
        self.stdio
    }

    /// The `FILE *` standard stream `i` (0, 1, 2) names: a program may
    /// assign another stream to it.
    pub(super) fn std_stream(&self, i: usize) -> i64 {
        let at = self.stdio + STDIO_SLOTS + i * 8;
        if self.ptr_width() == 4 {
            u32::from_le_bytes(self.bytes[at..at + 4].try_into().unwrap()) as i64
        } else {
            i64::from_le_bytes(self.bytes[at..at + 8].try_into().unwrap())
        }
    }

    /// Store `ENOMEM` in `errno`, as a failed allocation function does.
    pub(super) fn set_enomem(&mut self) {
        self.set_errno(ENOMEM);
    }

    pub(super) fn set_errno(&mut self, value: i32) {
        let at = self.stdio + STDIO_ERRNO;
        self.bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    pub(in super::super) fn with_track_pointers(mut self, on: bool) -> Self {
        self.track_pointers = on;
        self
    }

    /// The last allocation at or below `addr`; the bump heap keeps the
    /// registry ordered by start.
    fn allocation_below(&self, addr: usize) -> Option<usize> {
        let above = self.allocations.partition_point(|a| a.start <= addr);
        above.checked_sub(1)
    }

    /// The allocation `malloc` returned `p` for.
    pub(super) fn allocation_at(&self, p: usize) -> Option<usize> {
        self.allocation_below(p)
            .filter(|&i| self.allocations[i].start == p)
    }

    fn record_allocation(&mut self, start: usize, len: usize, cap: usize) {
        debug_assert!(self.allocations.last().is_none_or(|a| a.start < start));
        let id = self.next_alloc_id;
        self.next_alloc_id += 1;
        self.allocations.push(Allocation {
            start,
            len,
            cap,
            freed: false,
            id,
        });
    }

    /// Mark allocation `at` freed; an untracked run keeps its block for
    /// reuse.
    pub(super) fn release(&mut self, at: usize) {
        let a = &mut self.allocations[at];
        a.freed = true;
        if !self.track_pointers {
            self.free_blocks.entry(a.cap).or_default().push(at);
        }
    }

    /// `void free(void *p)`: the block is reused by a later allocation,
    /// except under `track_pointers`, which keeps it to report an access
    /// after the free, a second free and an unknown pointer.
    pub(super) fn free(&mut self, p: usize) -> Result<(), C5Error> {
        if p == 0 {
            return Ok(());
        }
        let found = self.allocation_at(p);
        if !self.track_pointers {
            if let Some(at) = found.filter(|&at| !self.allocations[at].freed) {
                self.release(at);
            }
            return Ok(());
        }
        match found.map(|at| &mut self.allocations[at]) {
            Some(alloc) if alloc.freed => Err(C5Error::Runtime(format!(
                "double free: allocation #{} at 0x{p:x} freed twice",
                alloc.id
            ))),
            Some(alloc) => {
                alloc.freed = true;
                Ok(())
            }
            None => Err(C5Error::Runtime(format!(
                "free of unknown pointer 0x{p:x} (not returned by malloc)"
            ))),
        }
    }

    /// The smallest freed block of at least `size` bytes, taken back for an
    /// allocation of `n` bytes: its start, zeroed through `size`.
    fn reuse(&mut self, size: usize, n: usize) -> Option<usize> {
        let cap = *self.free_blocks.range(size..).next()?.0;
        let list = self.free_blocks.get_mut(&cap)?;
        let at = list.pop()?;
        if list.is_empty() {
            self.free_blocks.remove(&cap);
        }
        let id = self.next_alloc_id;
        self.next_alloc_id += 1;
        let a = &mut self.allocations[at];
        (a.len, a.freed, a.id) = (n, false, id);
        let start = a.start;
        self.bytes[start..start + size].fill(0);
        Some(start)
    }

    /// Check the address of a load or a store of `width` bytes that records the alignment
    /// `align`, where zero stands for that of its object: of 16 bytes for the 10 of an x87
    /// value.
    pub(super) fn check_access_align(
        &self,
        addr: usize,
        width: usize,
        align: u8,
        kind: AccessKind,
    ) -> Result<(), C5Error> {
        let unit = match align {
            0 => width.next_power_of_two(),
            _ => usize::from(align),
        };
        self.check_align_of(addr, width, unit.min(16), kind)
    }

    /// Check the address of a block of `size` bytes with the alignment `align`, which a
    /// copy reaches in units of at most 8 bytes.
    pub(super) fn check_block_align(
        &self,
        addr: usize,
        size: usize,
        align: u32,
        kind: AccessKind,
    ) -> Result<(), C5Error> {
        if size == 0 {
            return Ok(());
        }
        let unit = (align.max(1) as usize).min(1 << size.ilog2()).min(8);
        self.check_align_of(addr, size, unit, kind)
    }

    fn check_align_of(
        &self,
        addr: usize,
        size: usize,
        unit: usize,
        kind: AccessKind,
    ) -> Result<(), C5Error> {
        if !self.check_align || addr.is_multiple_of(unit) {
            return Ok(());
        }
        Err(C5Error::Runtime(format!(
            "misaligned access: {} of {size} bytes at 0x{addr:x}, which is not a multiple of {unit}",
            kind.label()
        )))
    }

    /// Validate a `[addr, addr+len)` access. C99 doesn't pin
    /// dangling-pointer behavior, but mistaken accesses get
    /// surfaced here when `track_pointers` is on. Reads / writes
    /// into a freed allocation, past an allocation's end, or
    /// against a never-allocated heap byte each surface as a
    /// runtime error. Static data, stack frames, and zero-length
    /// reads are exempt.
    pub(super) fn check_data_access(
        &self,
        addr: usize,
        len: usize,
        kind: AccessKind,
    ) -> Result<(), C5Error> {
        if !self.track_pointers || len == 0 {
            return Ok(());
        }
        if addr < self.data_end {
            return Ok(());
        }
        if (self.data_end..self.heap_base).contains(&addr) {
            return Ok(());
        }
        if self
            .wasm_ranges
            .iter()
            .any(|r| r.contains(&addr) && len <= r.end - addr)
        {
            return Ok(());
        }
        if let Some(at) = self.allocation_below(addr) {
            let alloc = &self.allocations[at];
            if addr < alloc.start + alloc.len {
                if alloc.freed {
                    return Err(C5Error::Runtime(format!(
                        "use-after-free: {} access at 0x{addr:x} inside freed allocation #{} (start=0x{:x}, len={})",
                        kind.label(),
                        alloc.id,
                        alloc.start,
                        alloc.len
                    )));
                }
                if addr
                    .checked_add(len)
                    .is_none_or(|end| end > alloc.start + alloc.len)
                {
                    return Err(C5Error::Runtime(format!(
                        "out-of-bounds: {}-byte {} access at 0x{addr:x} runs past allocation #{} end=0x{:x}",
                        len,
                        kind.label(),
                        alloc.id,
                        alloc.start + alloc.len
                    )));
                }
                return Ok(());
            }
        }
        Err(C5Error::Runtime(format!(
            "out-of-bounds: {} access at 0x{addr:x} ({len} bytes) is not inside any live allocation",
            kind.label(),
        )))
    }

    /// Copy a byte slice into the heap, append a NUL byte, and
    /// return the base address of the resulting C string. Used by
    /// `getenv` / `dlerror`, which need to hand back a pointer
    /// into VM-addressable memory rather than into the host's
    /// process address space. Returns 0 if the heap is exhausted.
    pub(super) fn install_cstring(&mut self, src: &[u8]) -> usize {
        let base = self.heap_alloc(src.len() as u64 + 1);
        if base == 0 {
            return 0;
        }
        self.bytes[base..base + src.len()].copy_from_slice(src);
        self.bytes[base + src.len()] = 0;
        base
    }

    /// Whether `fd` is in the Microsoft CRT's text mode.
    pub(in super::super) fn text_mode(&self, fd: i64) -> bool {
        self.target.is_windows() && !self.binary_fds.contains(&fd)
    }

    pub(in super::super) fn closed(&mut self, fd: i64) {
        self.binary_fds.remove(&fd);
        self.fd_lookahead.remove(&fd);
    }

    /// Put the open descriptor `fd` and its streams in text or binary mode.
    pub(in super::super) fn set_text_mode(&mut self, fd: i64, text: bool) {
        if fd < 0 {
            return;
        }
        if text {
            self.binary_fds.remove(&fd);
        } else {
            self.binary_fds.insert(fd);
        }
        let text = self.text_mode(fd);
        for s in self.streams.values_mut().filter(|s| s.fd == fd) {
            s.text = text;
        }
    }

    /// The address of the library function `name`, which `&name` also gives
    /// but in a PE image's data and code without dllimport.
    pub(in super::super) fn proc_address(&mut self, name: &str) -> i64 {
        let i = (self.procs.iter().position(|p| p == name)).unwrap_or_else(|| {
            self.procs.push(name.into());
            self.procs.len() - 1
        });
        tag_import_addr(self.target, i as i64)
    }

    /// The library function the address `raw` names.
    pub(in super::super) fn proc_name(&self, raw: i64) -> Option<&str> {
        let i = usize::try_from(decode_import_addr(self.target, raw)?).ok()?;
        self.procs.get(i).map(|p| p.as_str())
    }

    /// The greatest fundamental alignment of the targets, `max_align_t`'s
    /// (C17 7.19p2), which every allocation's address is a multiple of
    /// (C17 7.22.3p1).
    const MAX_ALIGN: usize = 16;

    /// Reserve bytes from `start` to the end of linear memory for the
    /// module's own allocator. Consecutive growth extends one region.
    pub(super) fn claim_wasm_heap(&mut self, start: usize) {
        self.heap_top = self.bytes.len();
        if self.track_pointers && start < self.heap_top {
            match self.wasm_ranges.last_mut() {
                Some(last) if last.end == start => last.end = self.heap_top,
                _ => self.wasm_ranges.push(start..self.heap_top),
            }
        }
    }

    pub(super) fn wasm_pages(&self) -> usize {
        self.bytes.len() / Self::WASM_PAGE
    }

    /// Return the previous page count on success. A failed memory.grow
    /// leaves both the byte length and the allocator cursor unchanged.
    pub(super) fn wasm_grow(&mut self, delta: u64) -> Option<usize> {
        let pages = self.wasm_pages();
        if delta != 0 {
            let before = self.bytes.len();
            let more = usize::try_from(delta).ok()?.checked_mul(Self::WASM_PAGE)?;
            self.extend_memory(before.checked_add(more)?)?;
            self.claim_wasm_heap(before);
        }
        Some(pages)
    }

    fn extend_memory(&mut self, end: usize) -> Option<()> {
        let end = if self.target.is_wasm() {
            end.checked_next_multiple_of(Self::WASM_PAGE)?
        } else {
            end
        };
        if end as u64 > self.limit {
            return None;
        }
        let more = end - self.bytes.len();
        if self.bytes.try_reserve(more).is_err() {
            self.bytes.try_reserve_exact(more).ok()?;
        }
        self.bytes.resize(end, 0);
        Some(())
    }

    /// Bump-pointer `malloc`: the base of `n` fresh bytes, or 0 when the
    /// memory cannot grow to hold them. A zero-size request takes
    /// [`Self::MAX_ALIGN`] bytes, so each pointer returned is distinct
    /// (C99 7.20.3p1).
    pub(in super::super) fn heap_alloc(&mut self, n: u64) -> usize {
        self.heap_alloc_aligned(n, Self::MAX_ALIGN as u64)
    }

    /// [`Self::heap_alloc`] at a multiple of `align`; 0 for one that is no
    /// power of two.
    pub(super) fn heap_alloc_aligned(&mut self, n: u64, align: u64) -> usize {
        let align = align.max(Self::MAX_ALIGN as u64);
        if !align.is_power_of_two() {
            return 0;
        }
        let Some(size) = (n.max(1))
            .checked_next_multiple_of(Self::MAX_ALIGN as u64)
            .filter(|&size| size <= self.limit)
            .map(host_index_u64)
        else {
            return 0;
        };
        if align <= Self::MAX_ALIGN as u64
            && let Some(start) = self.reuse(size, host_index_u64(n))
        {
            return start;
        }
        let align_usize = host_index_u64(align);
        let Some(mut base) = self.heap_top.checked_next_multiple_of(align_usize) else {
            return 0;
        };
        let past = past_code_window(base, size);
        if past != base {
            let Some(aligned) = past.checked_next_multiple_of(align_usize) else {
                return 0;
            };
            base = aligned;
        }
        let next = (base as u64)
            .checked_add(size as u64)
            .filter(|&end| end <= self.limit)
            .and_then(|end| usize::try_from(end).ok());
        let Some(next) = next else {
            return 0;
        };
        if next > self.bytes.len() && self.extend_memory(next).is_none() {
            return 0;
        }
        // Zero the new region so a `malloc` caller doesn't read
        // a previous allocation's leftovers (C99 doesn't promise
        // zeroed memory but it's friendlier than uninitialised).
        self.bytes[base..next].fill(0);
        self.heap_top = next;
        self.record_allocation(base, host_index_u64(n), size);
        base
    }

    /// `n` bytes at `addr` set to `val`, checked as [`Self::write_bytes`]
    /// checks a store.
    pub(super) fn fill_bytes(&mut self, addr: usize, val: u8, n: usize) -> Result<(), C5Error> {
        self.null_access("store", addr, n)?;
        if addr.checked_add(n).is_none_or(|end| end > self.bytes.len()) {
            return Err(C5Error::Runtime(format!(
                "vm_ssa: store: addr 0x{addr:x}, {n} bytes past memory len {}",
                self.bytes.len(),
            )));
        }
        self.bytes[addr..addr + n].fill(val);
        Ok(())
    }

    /// Size of the per-frame record: the link to the caller's record and
    /// the return address, in the native frame record's order.
    pub(super) const FRAME_RECORD_BYTES: usize = 16;

    /// Reserve a frame of `frame_bytes` on a 16-byte boundary, so every
    /// 8-byte slot gives the guest an aligned address as a native frame
    /// does; the gap is reclaimed with the enclosing frame.
    pub(super) fn alloc_frame(&mut self, frame_bytes: usize) -> Result<usize, C5Error> {
        let base = (self.stack_top + 15) & !15;
        let next = base.checked_add(frame_bytes).ok_or_else(|| {
            C5Error::Runtime(format!(
                "vm_ssa: stack overflow allocating {frame_bytes} bytes from {base}",
            ))
        })?;
        // Frames must stay inside [stack_base, heap_base); a frame
        // written past heap_base would zero live heap allocations.
        if next > self.stack_limit {
            return Err(C5Error::Runtime(format!(
                "vm_ssa: stack overflow: frame of {frame_bytes} bytes exceeds the \
                 {}-byte stack region",
                self.stack_limit - self.stack_base,
            )));
        }
        // Zero the new frame's bytes so undefined reads observe
        // the C standard's static-storage initial value.
        for b in &mut self.bytes[base..next] {
            *b = 0;
        }
        self.stack_top = next;
        Ok(base)
    }

    /// Reserve `bytes` of frame storage whose base offset into `bytes` is a
    /// multiple of `align` (a power of two). The interpreter's addresses are
    /// byte offsets, so an aligned base gives the guest an aligned pointer.
    /// The gap to the aligned base plus the region is reclaimed with the
    /// enclosing frame by `release_frame`. Backs over-aligned automatic
    /// objects (C11 6.7.5).
    pub(super) fn alloc_aligned_frame(
        &mut self,
        align: usize,
        bytes: usize,
    ) -> Result<usize, C5Error> {
        let base = (self.stack_top + align - 1) & !(align - 1);
        let next = base.checked_add(bytes).ok_or_else(|| {
            C5Error::Runtime(format!(
                "vm_ssa: stack overflow allocating {bytes} aligned bytes from {}",
                self.stack_top,
            ))
        })?;
        if next > self.stack_limit {
            return Err(C5Error::Runtime(format!(
                "vm_ssa: stack overflow: aligned frame region of {bytes} bytes exceeds \
                 the {}-byte stack region",
                self.stack_limit - self.stack_base,
            )));
        }
        for b in &mut self.bytes[self.stack_top..next] {
            *b = 0;
        }
        self.stack_top = next;
        Ok(base)
    }

    pub(in super::super) fn release_frame(&mut self, base: usize) {
        self.stack_top = base;
    }

    /// Non-trapping memory read for debugger inspection.
    pub(in super::super) fn peek_bytes(&self, addr: usize, n: usize) -> Option<&[u8]> {
        if n == 0 {
            return Some(&[]);
        }
        if addr < self.data_start {
            return None;
        }
        let range = self.span(addr, n)?;
        Some(&self.bytes[range])
    }

    /// Zero-length operations touch no bytes, even at a null address.
    pub(super) fn null_access(&self, what: &str, addr: usize, n: usize) -> Result<(), C5Error> {
        if n == 0 || addr >= self.data_start {
            return Ok(());
        }
        Err(C5Error::Runtime(format!(
            "null pointer dereference: {what} of {n} bytes at 0x{addr:x}"
        )))
    }

    /// `addr..addr + n` when the memory holds all of it; an end past the
    /// host's width is not one it holds.
    pub(super) fn span(&self, addr: usize, n: usize) -> Option<core::ops::Range<usize>> {
        (addr.checked_add(n))
            .filter(|&end| end <= self.bytes.len())
            .map(|end| addr..end)
    }

    pub(super) fn read_bytes(&self, addr: usize, n: usize) -> Result<&[u8], C5Error> {
        self.null_access("load", addr, n)?;
        let Some(range) = self.span(addr, n) else {
            return Err(C5Error::Runtime(format!(
                "vm_ssa: load: addr 0x{addr:x}, {n} bytes past memory len {}",
                self.bytes.len(),
            )));
        };
        if !self.ctfe_mutable_ranges.is_empty() && addr < self.data_end {
            let end = range.end;
            if self
                .ctfe_mutable_ranges
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
            {
                return Err(C5Error::Runtime(
                    "CTFE: cannot read non-const global or static object".to_string(),
                ));
            }
        }
        Ok(&self.bytes[range])
    }

    pub(super) fn write_bytes(&mut self, addr: usize, src: &[u8]) -> Result<(), C5Error> {
        self.null_access("store", addr, src.len())?;
        if self.ctfe_readonly_data && addr < self.data_end {
            return Err(C5Error::Runtime(
                "CTFE: cannot modify global or static storage".to_string(),
            ));
        }
        // C99 doesn't mandate that the data segment be read-only;
        // global / static / BSS objects are writable. String
        // literals are UB-protected at the language level, not by
        // the runtime. Only out-of-bounds writes trip a runtime
        // error here.
        let Some(range) = self.span(addr, src.len()) else {
            return Err(C5Error::Runtime(format!(
                "vm_ssa: store: addr 0x{addr:x}, {} bytes past memory len {}",
                src.len(),
                self.bytes.len(),
            )));
        };
        self.bytes[range].copy_from_slice(src);
        Ok(())
    }

    pub(in super::super) fn read_bytes_checked(
        &self,
        addr: usize,
        len: usize,
    ) -> Result<&[u8], C5Error> {
        if len == 0 {
            return Ok(&[]);
        }
        self.null_access("load", addr, len)?;
        self.check_data_access(addr, len, AccessKind::Read)?;
        self.read_bytes(addr, len)
    }

    pub(in super::super) fn write_bytes_checked(
        &mut self,
        addr: usize,
        src: &[u8],
    ) -> Result<(), C5Error> {
        if src.is_empty() {
            return Ok(());
        }
        self.null_access("store", addr, src.len())?;
        self.check_data_access(addr, src.len(), AccessKind::Write)?;
        self.write_bytes(addr, src)
    }

    pub(in super::super) fn read_cstring_bounded(
        &self,
        addr: usize,
        max_len: usize,
    ) -> Result<Vec<u8>, C5Error> {
        self.null_access("load", addr, 1)?;
        self.check_data_access(addr, 1, AccessKind::Read)?;
        let limit = self
            .bytes
            .len()
            .min(addr.saturating_add(max_len).saturating_add(1));
        let mut i = addr;
        while i < limit && self.bytes[i] != 0 {
            i += 1;
        }
        if i >= limit || i >= self.bytes.len() {
            return Err(C5Error::Runtime(format!(
                "vm_ssa: read_cstring: missing NUL terminator within {max_len} bytes past addr 0x{addr:x}",
            )));
        }
        let span = (i - addr) + 1;
        self.check_data_access(addr, span, AccessKind::Read)?;
        Ok(self.bytes[addr..i].to_vec())
    }

    pub(super) fn copy_within(&mut self, dst: usize, src: usize, n: usize) -> Result<(), C5Error> {
        self.null_access("copy from", src, n)?;
        self.null_access("copy to", dst, n)?;
        if self.ctfe_readonly_data && dst < self.data_end {
            return Err(C5Error::Runtime(
                "CTFE: cannot modify global or static storage".to_string(),
            ));
        }
        let (Some(from), Some(_)) = (self.span(src, n), self.span(dst, n)) else {
            return Err(C5Error::Runtime(format!(
                "vm_ssa: Mcpy: src=0x{src:x} / dst=0x{dst:x}, {n} bytes past memory len {}",
                self.bytes.len(),
            )));
        };
        if !self.ctfe_mutable_ranges.is_empty() && src < self.data_end {
            let end = from.end;
            if self
                .ctfe_mutable_ranges
                .iter()
                .any(|&(lo, hi)| src < hi && end > lo)
            {
                return Err(C5Error::Runtime(
                    "CTFE: cannot read non-const global or static object".to_string(),
                ));
            }
        }
        // A struct assignment to a writable global / static (`g = f()`)
        // copies into the data segment, which holds writable objects. The
        // data segment is not runtime-protected: scalar `store` writes
        // there too (see its note), and writing a string literal is UB at
        // the language level. Only the out-of-bounds check above applies.
        self.bytes.copy_within(from, dst);
        Ok(())
    }
}
