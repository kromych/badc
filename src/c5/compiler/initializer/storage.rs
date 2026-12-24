//! Allocation, relocation, and emission of static and automatic initializer data.

use alloc::format;
use alloc::vec::Vec;

use super::{
    C5Error, Code, Compiler, DataStore, F128, InitElemReloc, PendingLabelReloc, Token, Ty,
    add_ptr_level, is_bool_ty, is_pointer_ty, is_struct_value_ty, note_init_bookkeeping,
    strip_unsigned,
};

impl Compiler {
    /// C11 6.2.8 placement alignment of an object with static storage
    /// duration, `bytes` long, of `ty` (the element type of an `array`):
    /// the alignment the declaration settled on, else the type's own. The
    /// x86-64 psABI 3.1.2 aligns an array variable of 16 bytes or more on
    /// 16. `decl_align` already carries any lowering a variable-level
    /// `aligned(N)` applied, so the type's alignment does not override it.
    pub(in crate::c5::compiler) fn data_placement_align(
        &self,
        ty: i64,
        decl_align: usize,
        bytes: i64,
        array: bool,
    ) -> usize {
        let own = if decl_align > 0 {
            decl_align
        } else {
            self.align_of_type(ty)
        };
        let abi = if array && bytes >= 16 && self.target.is_x86_64() {
            16
        } else {
            1
        };
        own.max(abi).max(1)
    }

    /// Reserve `bytes` zeroed bytes in `store`, first padding it so the
    /// object starts on an `align`-byte boundary. Returns the offset of its
    /// first byte. Callers pass [`Self::data_placement_align`] for an
    /// object's own storage, or the transfer width for a template a later
    /// block copy reads.
    pub(in crate::c5::compiler) fn reserve_data_bytes(
        &mut self,
        store: DataStore,
        align: usize,
        bytes: usize,
    ) -> i64 {
        match store {
            DataStore::Static => {
                if align > 8 {
                    self.data_align = self.data_align.max(align);
                }
                if align > 1 {
                    self.align_data_to(align);
                }
                let off = self.data.len();
                self.data.resize(off + bytes, 0);
                off as i64
            }
            DataStore::ThreadLocal => {
                self.tls_align = self.tls_align.max(align);
                let off = self.tls_data.len().next_multiple_of(align.max(1));
                self.tls_data.resize(off + bytes, 0);
                off as i64
            }
        }
    }

    /// Refuse a definition whose `bytes` of static storage would take the
    /// unit's past [`crate::c5::compiler::CompileOptions::static_storage_limit`]; checked
    /// before the storage is reserved.
    pub(in crate::c5::compiler) fn check_static_storage(&self, bytes: i64) -> Result<(), C5Error> {
        let Some(limit) = self.static_storage_limit else {
            return Ok(());
        };
        let used =
            self.data.len() + self.tls_data.len() + self.zero_region.len + self.tls_zero_region.len;
        if used.saturating_add(bytes.max(0) as usize) > limit {
            let msg = format!("the unit's static storage would pass its limit of {limit} bytes");
            return Err(self.compile_err(Code::LIMIT, msg));
        }
        Ok(())
    }

    /// Whether the static object `idx` being declared, of type `ty`, takes
    /// the zero region: no initializer follows or came with an earlier
    /// declaration (C17 6.9.2p1), and neither `const` (read-only pages hold
    /// its bytes) nor a named section (which carves its bytes from `.data`)
    /// keeps it in the image.
    pub(in crate::c5::compiler) fn takes_zero_region(&self, idx: usize, ty: i64) -> bool {
        self.lex.tk != Token::Assign
            && !self.symbols[idx].has_initializer
            && !self.declared_object_is_const(ty)
            && self.symbols[idx].section_name.is_none()
    }

    /// Reserve `bytes` of static storage no initializer names, on `align`,
    /// in the zero region: its bytes stay out of `.data`, which the unit's
    /// image places them past.
    pub(in crate::c5::compiler) fn reserve_zero_bytes(
        &mut self,
        align: usize,
        bytes: usize,
    ) -> i64 {
        // Each object is at most `MAX_OBJECT_BYTES`; a region of 2^15 of
        // them is past what an image holds, and its offsets stay in `i64`.
        if self.zero_region.len > (crate::badc_codegen::types::MAX_OBJECT_BYTES as usize) << 15 {
            self.size_past.set(true);
            return crate::badc_codegen::layout::ZERO_REGION_BASE;
        }
        self.zero_region.reserve(align, bytes)
    }

    /// Reserve `bytes` zeroed bytes in `.data` for a template a block copy
    /// reads into a frame slot. The copy transfers in units up to 8 bytes,
    /// so the template starts on the same boundary.
    pub(in crate::c5::compiler) fn stage_template_bytes(&mut self, bytes: usize) -> usize {
        self.reserve_data_bytes(DataStore::Static, 8, bytes) as usize
    }

    /// Reserve `bytes` zeroed bytes in `.data` for an unnamed object of
    /// `ty` -- a compound literal (C99 6.5.2.5p5) -- on the type's boundary.
    pub(in crate::c5::compiler) fn reserve_literal_bytes(&mut self, ty: i64, bytes: usize) -> i64 {
        let align = self.align_of_type(ty).max(1);
        self.note_static_align(align, self.lex.line);
        self.reserve_data_bytes(DataStore::Static, align, bytes)
    }

    /// Move the image an initializer staged in `.data` for the
    /// `_Thread_local` object `id_idx` into fresh thread-local storage on
    /// `align`. C11 6.7.9 gives an object with thread storage duration the
    /// initializers of one with static duration, and the initializer walk
    /// writes `.data`; the object's reservation there is its staging area.
    pub(in crate::c5::compiler) fn move_to_thread_local_storage(
        &mut self,
        id_idx: usize,
        align: usize,
    ) -> Result<(), C5Error> {
        let stage = self.symbols[id_idx].val as usize;
        let bytes = self.symbols[id_idx].reserved_data_bytes as usize;
        let tls_off = self.reserve_data_bytes(DataStore::ThreadLocal, align, bytes);
        self.move_staged_image(stage, bytes, tls_off as usize)?;
        self.symbols[id_idx].val = tls_off;
        Ok(())
    }

    /// Move `bytes` staged at `.data` offset `stage` into the thread-local
    /// template at `tls_off`, with the relocations recorded inside them,
    /// and clear the staging area, which goes back when nothing follows it.
    pub(in crate::c5::compiler) fn move_staged_image(
        &mut self,
        stage: usize,
        bytes: usize,
        tls_off: usize,
    ) -> Result<(), C5Error> {
        let span = stage as u64..(stage + bytes) as u64;
        if self
            .pending_label_relocs
            .iter()
            .any(|r| span.contains(&r.data_offset))
        {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                "a label address in a `_Thread_local` initializer is not supported",
            ));
        }
        self.tls_data[tls_off..tls_off + bytes].copy_from_slice(&self.data[stage..stage + bytes]);
        let to_tls = |off: u64| off - span.start + tls_off as u64;
        let staged = |r: &crate::badc_codegen::program::DataReloc| span.contains(&r.data_offset);
        let (moved, kept) = core::mem::take(&mut self.data_relocs)
            .into_iter()
            .partition(staged);
        self.data_relocs = kept;
        for mut r in moved {
            r.data_offset = to_tls(r.data_offset);
            self.tls_data_relocs.push(r);
        }
        let staged = |r: &crate::badc_codegen::program::CodeReloc| span.contains(&r.data_offset);
        for (mut r, sym) in take_where(&mut self.code_relocs, &mut self.code_reloc_sym_idx, staged)
        {
            r.data_offset = to_tls(r.data_offset);
            self.tls_code_relocs.push(r);
            self.tls_code_reloc_sym_idx.push(sym);
        }
        let (moved, kept) = core::mem::take(&mut self.extern_data_relocs)
            .into_iter()
            .partition::<Vec<_>, _>(|r| span.contains(&r.data_offset));
        self.extern_data_relocs = kept;
        for mut r in moved {
            r.data_offset = to_tls(r.data_offset);
            self.tls_extern_data_relocs.push(r);
        }
        self.forget_init_relocs_in(stage, stage + bytes);
        self.tls_init_size = self.tls_init_size.max(tls_off + bytes);
        self.data[stage..stage + bytes].fill(0);
        if self.data.len() == stage + bytes {
            self.truncate_data(stage);
        }
        Ok(())
    }

    /// Reserve `bytes` of thread-local storage no initializer names, on
    /// `align`, in the thread-local zero region the template does not hold.
    pub(in crate::c5::compiler) fn reserve_thread_local_zero_bytes(
        &mut self,
        align: usize,
        bytes: usize,
    ) -> i64 {
        self.tls_align = self.tls_align.max(align);
        self.tls_zero_region.reserve(align, bytes)
    }

    /// Move the thread-local zero region past the template, on the block
    /// alignment, and name its size: the symbols and the identifiers in
    /// the parsed functions take its objects' final offsets.
    pub(in crate::c5::compiler) fn place_thread_local_zero_region(&mut self) -> usize {
        let region = core::mem::take(&mut self.tls_zero_region);
        if region.len == 0 {
            return 0;
        }
        let len = self.tls_data.len();
        let align = crate::badc_codegen::layout::tls_image_align(self.tls_align).max(region.align);
        let base = len.next_multiple_of(align) as i64;
        let place = |v: &mut i64| {
            if crate::badc_codegen::layout::in_zero_region(*v) {
                *v = *v - crate::badc_codegen::layout::ZERO_REGION_BASE + base;
            }
        };
        for s in &mut self.symbols {
            if s.is_thread_local {
                place(&mut s.val);
            }
        }
        for f in &mut self.finished_functions {
            f.ast.remap_tls_offsets(&mut |v| place(v));
        }
        base as usize + region.len - len
    }

    /// Order the thread-local template: the objects whose bytes or
    /// relocations initialize them first, as `.tdata`, then the all-zero
    /// ones, which join the `.tbss` zero fill whatever their declaration
    /// order or initializer. An object's extent runs to the next object's
    /// start and moves to the placement alignment it was reserved on.
    /// `.tdata` holds the whole extent of each initialized object, as the
    /// link places every unit's `.tdata` ahead of every `.tbss`, and ends
    /// on the block alignment, where the relocatable writer and the reader
    /// both start `.tbss`. Every template byte is reserved for an object,
    /// the first at 0, so none precedes the first object.
    pub(in crate::c5::compiler) fn lay_out_thread_locals(&mut self) {
        let len = self.tls_data.len();
        // Each object's start and the alignment it was reserved on.
        let mut objects: alloc::collections::BTreeMap<usize, usize> = Default::default();
        for s in &self.symbols {
            if s.class == Token::Glo as i64 && s.is_thread_local && s.defined_here {
                let want = (s.data_align.max(0) as usize).max(self.align_of_type(s.type_));
                let array = s.array_size > 0;
                let align = self.data_placement_align(s.type_, want, s.reserved_data_bytes, array);
                let at = objects.entry(s.val as usize).or_insert(1);
                *at = (*at).max(align);
            }
        }
        objects.retain(|&v, _| v <= len);
        let starts: Vec<(usize, usize)> = objects.into_iter().collect();
        let Some(&(first, _)) = starts.first() else {
            debug_assert_eq!(
                self.tls_init_size, 0,
                "initialized thread-local bytes, no object"
            );
            return;
        };
        let mut patched = alloc::vec![false; len];
        let slots = (self.tls_data_relocs.iter().map(|r| r.data_offset))
            .chain(self.tls_code_relocs.iter().map(|r| r.data_offset))
            .chain(self.tls_extern_data_relocs.iter().map(|r| r.data_offset));
        let pw = self.target.ptr_width_bytes();
        for at in slots {
            for b in patched.iter_mut().skip(at as usize).take(pw) {
                *b = true;
            }
        }
        let data = &self.tls_data;
        let significant = |i: usize| data[i] != 0 || patched[i];
        debug_assert!(
            !(0..first).any(significant),
            "an initialized thread-local byte ahead of the first object"
        );
        let align = crate::badc_codegen::layout::tls_image_align(self.tls_align);
        // (old start, old end, new start), initialized objects first.
        let mut moves: Vec<(usize, usize, usize)> = Vec::with_capacity(starts.len());
        let mut image: Vec<u8> = Vec::with_capacity(len);
        let mut init_end = 0usize;
        for initialized in [true, false] {
            if !initialized {
                init_end = init_end.next_multiple_of(align);
                image.resize(image.len().max(init_end), 0);
            }
            for (k, &(old, object_align)) in starts.iter().enumerate() {
                let end = starts.get(k + 1).map_or(len, |s| s.0);
                let last = (old..end).rev().find(|&i| significant(i));
                if last.is_some() != initialized {
                    continue;
                }
                let new = image.len().next_multiple_of(object_align.max(1));
                image.resize(new, 0);
                image.extend_from_slice(&data[old..end]);
                if initialized {
                    init_end = new + end - old;
                }
                moves.push((old, end, new));
            }
        }
        let remap = |off: u64| {
            let off = off as usize;
            let owner = moves.iter().find(|m| off >= m.0 && off < m.1.max(m.0 + 1));
            owner.map_or(off, |m| m.2 + off - m.0) as u64
        };
        for s in &mut self.symbols {
            if s.class == Token::Glo as i64 && s.is_thread_local && s.defined_here {
                s.val = remap(s.val as u64) as i64;
            }
        }
        for r in &mut self.tls_data_relocs {
            r.data_offset = remap(r.data_offset);
        }
        for r in &mut self.tls_code_relocs {
            r.data_offset = remap(r.data_offset);
        }
        for r in &mut self.tls_extern_data_relocs {
            r.data_offset = remap(r.data_offset);
        }
        for f in &mut self.finished_functions {
            f.ast
                .remap_tls_offsets(&mut |v| *v = remap(*v as u64) as i64);
        }
        self.tls_init_size = init_end.min(image.len());
        self.tls_data = image;
    }

    /// Push the relocation entry that an initializer element needs
    /// at byte offset `here` within `self.data`.
    ///   * `None`        -- plain integer constant, no entry.
    ///   * `Data`        -- data-segment offset, push a DataReloc
    ///                      so the per-format writer can patch the
    ///                      slot to the runtime address.
    ///   * `Code(sym)`   -- function ent_pc, push a CodeReloc
    ///                      and stash the symbol index for the
    ///                      post-body fixup pass.
    ///   * `Label(id)`   -- `&&label`, stage a pending label reloc the
    ///                      function's walk resolves to a basic block.
    /// Whether an object of type `ty` holds an address constant: a
    /// pointer, or an integer as wide as one, the `(intptr_t)&x` form. A
    /// narrower integer would need a truncating relocation, and a floating
    /// object takes no address (C99 6.5.4p4).
    pub(in crate::c5::compiler) fn holds_address(&self, ty: i64) -> bool {
        let floating = crate::badc_codegen::types::is_floating_scalar(ty)
            || crate::badc_codegen::types::is_long_double_ty(ty);
        is_pointer_ty(ty)
            || (!floating
                && !is_bool_ty(ty)
                && self.size_of_type(ty) >= self.size_of_type(add_ptr_level(Ty::Char as i64)))
    }

    /// The relocation an initializer value takes in an object of type
    /// `ty`: its own where the object holds an address, none for `_Bool`,
    /// to which an address converts as 1 (C99 6.3.1.2), and an error
    /// otherwise.
    pub(in crate::c5::compiler) fn init_reloc_for(
        &self,
        reloc: InitElemReloc,
        ty: i64,
    ) -> Result<InitElemReloc, C5Error> {
        if matches!(reloc, InitElemReloc::None | InitElemReloc::FloatBits) || self.holds_address(ty)
        {
            return Ok(reloc);
        }
        if is_bool_ty(ty) {
            return Ok(InitElemReloc::None);
        }
        Err(self.compile_err(
            Code::CONSTANT_EXPRESSION,
            format!(
                "an address constant does not fit an object of type `{}`",
                crate::badc_codegen::types::format_type(ty, &self.structs)
            ),
        ))
    }

    fn push_init_reloc(
        &mut self,
        here: usize,
        value: i64,
        reloc: InitElemReloc,
    ) -> Result<(), C5Error> {
        match reloc {
            InitElemReloc::None | InitElemReloc::FloatBits => {}
            InitElemReloc::Data(src_sym) => {
                if let Some(sym_idx) = src_sym {
                    self.reject_load_time_addr_const(sym_idx)?;
                }
                // A block-scope static's address anchors to its emission
                // record (see `emit_addr_reloc`).
                let src_sym =
                    src_sym.map(|i| self.symbols[i].entity_record.map_or(i, |r| r as usize));
                self.note_init_reloc(here);
                // A target defined in another unit (`extern T x;` with no
                // definition here) resolves by name at link time, not
                // against this unit's `.data`. The scalar `T *p = &x;`
                // path routes through `extern_data_relocs`; a `&x` inside
                // a brace-list / struct initializer reaches here and must
                // do the same, otherwise the reloc lands on the extern's
                // permissive local fallback slot instead of the defining
                // unit's object.
                if let Some(sym_idx) = src_sym
                    && self.names_extern_object(sym_idx)
                {
                    let name: alloc::string::String = self.symbols[sym_idx].link_name().into();
                    let addend = value - self.symbols[sym_idx].val;
                    self.symbols[sym_idx].binding.was_referenced = true;
                    self.extern_data_relocs
                        .push(crate::badc_codegen::program::ExternDataReloc {
                            data_offset: here as u64,
                            symbol_name: name,
                            addend,
                        });
                    return Ok(());
                }
                let anchor = match src_sym {
                    Some(sym_idx) => self.symbols[sym_idx].val,
                    None => value,
                };
                self.data_relocs
                    .push(crate::badc_codegen::program::DataReloc {
                        data_offset: here as u64,
                        target_offset: value as u64,
                        target_anchor: anchor as u64,
                        target_sym: src_sym.map(|i| i as u32),
                    });
            }
            InitElemReloc::Code(sym_idx) => {
                self.note_init_reloc(here);
                self.push_code_reloc(false, here as u64, sym_idx, value);
            }
            InitElemReloc::Label(label) => {
                self.note_init_reloc(here);
                self.pending_label_relocs.push(PendingLabelReloc {
                    data_offset: here as u64,
                    label,
                });
            }
        }
        Ok(())
    }

    /// Record that a relocation now covers the data slot at `off`.
    pub(in crate::c5::compiler) fn note_init_reloc(&mut self, off: usize) {
        self.init_reloc_slots.insert(off as u64);
    }

    /// True when a recorded initializer relocation lies in `[lo, hi)`.
    pub(super) fn init_reloc_in(&self, lo: usize, hi: usize) -> bool {
        self.init_reloc_slots
            .range(lo as u64..hi as u64)
            .next()
            .is_some()
    }

    /// Relocation records staged so far: what a walk over all of them examines.
    pub(in crate::c5::compiler) fn init_reloc_records(&self) -> usize {
        self.code_relocs.len()
            + self.data_relocs.len()
            + self.extern_data_relocs.len()
            + self.pending_label_relocs.len()
    }

    /// Release the slots in `[lo, hi)`.
    fn forget_init_relocs_in(&mut self, lo: usize, hi: usize) {
        let doomed: alloc::vec::Vec<u64> = self
            .init_reloc_slots
            .range(lo as u64..hi as u64)
            .copied()
            .collect();
        for off in doomed {
            self.init_reloc_slots.remove(&off);
        }
    }

    /// Drop any initializer relocation already recorded in the byte range
    /// `[lo, hi)`. A later designator for the same subobject (`[N].p = q`
    /// after a range fill already wrote `[N].p`) overwrites the bytes; the
    /// stale relocation must go too, or both apply and corrupt the slot.
    pub(super) fn clear_init_relocs_in(&mut self, lo: usize, hi: usize) {
        note_init_bookkeeping(self.init_reloc_records(), 0, 0);
        self.forget_init_relocs_in(lo, hi);
        let (lo, hi) = (lo as u64, hi as u64);
        let hit = |off: u64| off >= lo && off < hi;
        if self.code_relocs.iter().any(|r| hit(r.data_offset)) {
            let keep: alloc::vec::Vec<bool> = self
                .code_relocs
                .iter()
                .map(|r| !hit(r.data_offset))
                .collect();
            let mut it = keep.iter();
            self.code_relocs.retain(|_| *it.next().unwrap());
            let mut it = keep.iter();
            self.code_reloc_sym_idx.retain(|_| *it.next().unwrap());
        }
        self.data_relocs.retain(|r| !hit(r.data_offset));
        if self.extern_data_relocs.iter().any(|r| hit(r.data_offset)) {
            self.extern_data_relocs.retain(|r| !hit(r.data_offset));
        }
        if self.pending_label_relocs.iter().any(|r| hit(r.data_offset)) {
            self.pending_label_relocs.retain(|r| !hit(r.data_offset));
        }
    }

    /// The bit pattern an initializer element's `(value, reloc)` lands
    /// as for an element of `elem_ty`. A floating destination takes the
    /// pattern at the element's own width, so an integer constant
    /// converts (`static float a[] = { 1 }` is the bits of `1.0f`) and
    /// an f64 pattern narrows for a `float`. Non-floating element types
    /// and relocation-bearing values pass through. Callers write
    /// `size_of_type(elem_ty)` low bytes of the result.
    pub(in crate::c5::compiler) fn to_storage_bits(
        &self,
        value: i128,
        reloc: InitElemReloc,
        elem_ty: i64,
    ) -> i128 {
        let stripped = strip_unsigned(elem_ty);
        if stripped != Ty::Float as i64 && stripped != Ty::Double as i64 {
            // C99 6.3.1.2: a scalar converted to `_Bool` is 0 when it
            // compares equal to 0 and 1 otherwise -- not its low bit,
            // and for a floating source not its truncation either
            // (`(_Bool)0.5` is 1). A relocation carries an object
            // address, which is never null.
            if is_bool_ty(elem_ty) && !is_pointer_ty(elem_ty) {
                let nonzero = match reloc {
                    InitElemReloc::FloatBits => !F128::from_bits(value as u128).is_zero(),
                    InitElemReloc::None => value != 0,
                    _ => true,
                };
                return i128::from(nonzero);
            }
            // A floating constant initializing an integer element
            // converts to the integer value (C99 6.3.1.4, truncation
            // toward zero); without this the raw IEEE-754 bit pattern
            // would land in the slot (e.g. `int a[] = {1.5}` -> 0).
            if matches!(reloc, InitElemReloc::FloatBits) {
                return crate::c5::compiler::const_expr::float_to_i128(F128::from_bits(
                    value as u128,
                ));
            }
            return value;
        }
        // The value rounds once to the element's format (C99 6.3.1.4p2,
        // 6.3.1.5p1); the caller writes `size_of_type` bytes of its image.
        let fmt = crate::c5::compiler::const_expr::float_format(elem_ty, self.ld_format());
        let v = match reloc {
            InitElemReloc::FloatBits => F128::from_bits(value as u128),
            InitElemReloc::None => F128::from_i128(value, fmt),
            // A relocation lands in a pointer-typed slot; the type mix
            // is rejected upstream.
            _ => return value,
        };
        v.image(fmt) as i128
    }

    /// Write `n_bytes` little-endian bytes of `value` into
    /// `self.data` at byte offset `here`. Caller has already
    /// grown `self.data` to at least `here + n_bytes`.
    fn write_init_bytes(&mut self, here: usize, value: i128, n_bytes: usize) {
        // C99 6.7.8p19: a later initializer for a subobject overrides the
        // earlier one. The bytes are about to be replaced, so the relocation
        // an overridden initializer recorded for them is stale and goes too.
        if self.init_reloc_in(here, here + n_bytes) {
            self.clear_init_relocs_in(here, here + n_bytes);
        }
        // `value` carries at most 16 significant bytes; zero a wider
        // destination's tail rather than wrapping the shift count.
        for i in 0..n_bytes {
            self.data[here + i] = if i < 16 { (value >> (i * 8)) as u8 } else { 0 };
        }
    }

    /// Write `field_size` little-endian bytes of an initializer element
    /// of `elem_ty` at byte offset `here`, then the relocation the value
    /// needs. The value takes its storage bit pattern for `elem_ty`
    /// first, so a `float` element lands as the 4-byte pattern rather
    /// than the low half of the f64 one (C99 6.7.9).
    pub(in crate::c5::compiler) fn write_init_value(
        &mut self,
        here: usize,
        field_size: usize,
        value: i128,
        reloc: InitElemReloc,
        elem_ty: i64,
    ) -> Result<(), C5Error> {
        if self.constexpr_init > 0 {
            match reloc {
                InitElemReloc::Data(_) | InitElemReloc::Code(_) | InitElemReloc::Label(_) => {
                    return Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        "`constexpr` pointer initializer must be a null pointer constant",
                    ));
                }
                InitElemReloc::FloatBits => {
                    let val = F128::from_bits(value as u128);
                    let cv = crate::c5::compiler::const_expr::ConstVal::float(
                        val,
                        elem_ty,
                        self.ld_format(),
                    );
                    self.check_constexpr_representable(&cv, elem_ty)?;
                }
                InitElemReloc::None => {
                    let cv = crate::c5::compiler::const_expr::ConstVal::Int {
                        val: value,
                        ty: elem_ty,
                        enumeration: None,
                    };
                    self.check_constexpr_representable(&cv, elem_ty)?;
                }
            }
        }
        let kept = self.init_reloc_for(reloc, elem_ty)?;
        let bits = self.to_storage_bits(value, reloc, elem_ty);
        self.write_init_bytes(here, bits, field_size);
        self.push_init_reloc(here, value as i64, kept)
    }

    /// Write packed initializer bytes for a global array at
    /// `var_offset`. Each element takes `elem_size` little-endian bytes;
    /// an element holding a data offset records a DataReloc.
    /// A zero-element array definition still reserves one slot when it
    /// sits at the end of the data segment: the object model identifies
    /// objects by start offset (static DCE intervals, the named-section
    /// carve), so no two objects may share one. An object placed in
    /// storage a tentative declaration already reserved keeps that
    /// storage and needs nothing here.
    pub(in crate::c5::compiler) fn reserve_zero_length_array_slot(&mut self, id_idx: usize) {
        if !self.symbols[id_idx].is_zero_len_array
            || self.symbols[id_idx].val != self.data.len() as i64
        {
            return;
        }
        self.symbols[id_idx].reserved_data_bytes = 8;
        for _ in 0..8 {
            self.data.push(0);
        }
    }

    pub(in crate::c5::compiler) fn write_array_init_into_data(
        &mut self,
        var_offset: i64,
        elem_ty: i64,
        elements: &[(i128, InitElemReloc)],
    ) -> Result<(), C5Error> {
        let elem_size = self.size_of_type(elem_ty);
        let mut byte_off = var_offset as usize;
        for &(v, reloc) in elements {
            self.write_init_value(byte_off, elem_size, v, reloc, elem_ty)?;
            byte_off += elem_size;
        }
        Ok(())
    }

    /// True when the bytes staged at `[off, off + len)` are the zero
    /// image a local initializer fills directly instead of copying: all
    /// zero, and under no relocation (whose value lands in the slot after
    /// staging).
    fn staged_template_is_zero(&self, off: usize, len: usize) -> bool {
        let span = off as u64..(off + len) as u64;
        let relocated = |o: &u64| span.contains(o);
        self.data
            .get(off..off + len)
            .is_some_and(|s| s.iter().all(|&b| b == 0))
            && !self.data_relocs.iter().any(|r| relocated(&r.data_offset))
            && !self.code_relocs.iter().any(|r| relocated(&r.data_offset))
            && !self
                .extern_data_relocs
                .iter()
                .any(|r| relocated(&r.data_offset))
            && !self
                .pending_label_relocs
                .iter()
                .any(|r| relocated(&r.data_offset))
    }

    /// Initialize the local at `local_val` from the `total_bytes`
    /// staged at `src_data_addr` (a position in self.data), either as
    /// a Mcpy from those bytes or, when they are the zero image, as a
    /// fill that needs no data object at all.
    pub(in crate::c5::compiler) fn emit_local_array_init(
        &mut self,
        local_val: i64,
        src_data_addr: usize,
        total_bytes: usize,
    ) {
        use crate::c5::ast::LocalInitPrelude;
        if total_bytes == 0 {
            return;
        }
        self.emit_lea(local_val);
        self.ast_psh();
        // A zero image carries no information, and the object holding it
        // is never written, so a writable section is the wrong home for
        // it: a link script that discards `.data` / `.bss` -- every
        // platform's vDSO -- rejects a `.text` relocation into one. The
        // fill also writes each unit once where the copy loads and stores it.
        if self.staged_template_is_zero(src_data_addr, total_bytes) {
            // Drop the staged bytes while they are still the tail of the
            // image; otherwise they stay as an object nothing names,
            // which static DCE removes.
            if src_data_addr + total_bytes == self.data.len() {
                self.data.truncate(src_data_addr);
            } else {
                self.data_object_starts.push(src_data_addr as i64);
            }
            self.mark_emit_other();
            self.pending_local_aggregate_ast = Some(LocalInitPrelude::Fill {
                byte: 0,
                size_bytes: total_bytes as i64,
            });
            return;
        }
        // The staged template is an anonymous data object (the Mcpy
        // source); record its boundary like a literal's so static DCE
        // neither glues it to a neighbor nor drops part of it, and its
        // range so the const-data load fold may read its bytes (nothing
        // names a template, so its image never changes).
        self.data_object_starts.push(src_data_addr as i64);
        self.const_data_ranges
            .push((src_data_addr as i64, (src_data_addr + total_bytes) as i64));
        self.emit_data_imm(src_data_addr as i64);
        self.mark_emit_other();
        // Dual-emit: record the Mcpy source descriptor so the
        // surrounding decl-site caller can build
        // `Decl::Local { init: Aggregate { src_data_off,
        // size_bytes } }`.
        self.pending_local_aggregate_ast = Some(LocalInitPrelude::Template {
            src_data_off: src_data_addr as i64,
            size_bytes: total_bytes as i64,
        });
    }

    /// Emit the store sequence for a local-variable initializer:
    ///   `Lea local_val ; Psh ; <init expr> ; Si | Sc | Mcpy`
    /// On entry `tk` is positioned just past the `=`; on exit it
    /// is at the comma or semicolon following the initializer.
    pub(in crate::c5::compiler) fn emit_local_init_store(
        &mut self,
        local_val: i64,
        ty: i64,
        target_fn: Option<(crate::badc_codegen::symbol::FnType, i64)>,
    ) -> Result<(), C5Error> {
        let init_at = self.site();
        self.emit_lea(local_val);
        self.ast_psh();
        // C99 6.7.8p11: a scalar initializer is a single expression,
        // optionally enclosed in braces (`int x = { 42 };`, `char *p =
        // { "s" };`). Strip a single brace wrapper here so the scalar
        // path matches the file-scope handler in `parse_global_initializer`.
        let braced = self.lex.tk == '{';
        if braced {
            self.next()?; // consume `{`
        }
        self.expr(Token::Assign as i64)?;
        if braced {
            // A trailing `,` before `}` is allowed in C99.
            self.accept(',')?;
            if self.lex.tk != '}' {
                self.drop_excess_initializers("scalar")?;
            }
            self.next()?; // consume `}`
        }
        // C99 6.7.8p11: a scalar object's initializer converts as if by
        // assignment; function pointers are compared by their types.
        self.check_initializer_expr_to((ty, &target_fn), 0, init_at)?;
        // C99 6.5.16.1p2: the RHS of an assignment is converted
        // to the unqualified LHS type. For a float / double
        // destination with an integer-typed initializer (a
        // common case: `float r = data[i];` where `data[i]` is
        // `unsigned char`), the bit pattern in `a` is an int
        // that has to be lifted to an IEEE-754 f64 before the
        // store lands. Mirror logic for the reverse direction
        // (int destination, float source).
        self.convert_assign_rhs(ty);
        // Dual-emit: capture the init expression's ExprId for
        // `Decl::Local { init: Some(...) }`. Capture after the
        // convert so a `Cast { child, to_ty }` wrapper from
        // `convert_assign_rhs` (when the implicit conversion
        // fires) flows through to the walker. The Si below
        // already runs through `ast_apply_assign`, but the
        // lvalue is `emit_lea`-shaped (no AST counterpart), so
        // the assign drops. The caller pushes a `Decl::Local`
        // wrapping `init_ast` so the walker can issue the
        // canonical `store_local` directly.
        self.pending_local_init_ast = self.ast_acc;
        if is_struct_value_ty(ty) {
            self.mark_emit_other();
        } else if strip_unsigned(ty) == Ty::Char as i64 {
            self.ast_assign();
        } else if strip_unsigned(ty) == Ty::Float as i64 {
            // A `float` local narrows the f64 accumulator and stores 4
            // bytes. The frame slot is a whole 8-byte word, so its upper
            // half keeps whatever it held; `LoadKind::F32` reads the low
            // 4 and widens them back.
            self.ast_assign();
        } else {
            // Local int / long / pointer: the slot is a full c5
            // stack word (8 bytes), so a single `Si` writes the
            // whole slot. The narrower-width `Sw` would only
            // write the low 4 bytes and leave the high half as
            // whatever was in the slot, which would surface on
            // a later 8-byte Li -- but no caller of this helper
            // re-reads via Li, so the wide store is fine and the
            // existing optimizer recognizes Si patterns.
            self.ast_assign();
        }
        Ok(())
    }
}

/// Remove the entries of `items` that `pick` selects, with their
/// counterparts in the parallel list `tags`, in order.
fn take_where<T>(
    items: &mut Vec<T>,
    tags: &mut Vec<usize>,
    pick: impl Fn(&T) -> bool,
) -> Vec<(T, usize)> {
    debug_assert_eq!(items.len(), tags.len());
    let mut taken = Vec::new();
    let mut kept = (Vec::with_capacity(items.len()), Vec::new());
    for (item, tag) in core::mem::take(items)
        .into_iter()
        .zip(core::mem::take(tags))
    {
        if pick(&item) {
            taken.push((item, tag));
        } else {
            kept.0.push(item);
            kept.1.push(tag);
        }
    }
    (*items, *tags) = kept;
    taken
}
