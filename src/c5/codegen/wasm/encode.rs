//! WebAssembly 2.0 binary encoding primitives (`no_std + alloc`).
//!
//! Provides LEB128 encoders (compact and 5-byte relocatable padded forms),
//! value/block types, memory immediates, section framing, and a bytecode
//! instruction encoder covering the Wasm 2.0 baseline (core, sign-extension,
//! bulk-memory, and nontrapping float-to-int).

use alloc::vec::Vec;

/// WebAssembly value type byte encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub(crate) enum ValType {
    I32 = 0x7F,
    I64 = 0x7E,
    F32 = 0x7D,
    F64 = 0x7C,
    V128 = 0x7B,
    FuncRef = 0x70,
}

impl ValType {
    pub(crate) const fn byte(self) -> u8 {
        self as u8
    }

    pub(crate) const fn from_byte(b: u8) -> Option<Self> {
        match b {
            0x7F => Some(ValType::I32),
            0x7E => Some(ValType::I64),
            0x7D => Some(ValType::F32),
            0x7C => Some(ValType::F64),
            0x7B => Some(ValType::V128),
            0x70 => Some(ValType::FuncRef),
            _ => None,
        }
    }

    pub(crate) const fn wat_name(self) -> &'static str {
        match self {
            ValType::I32 => "i32",
            ValType::I64 => "i64",
            ValType::F32 => "f32",
            ValType::F64 => "f64",
            ValType::V128 => "v128",
            ValType::FuncRef => "funcref",
        }
    }
}

/// WebAssembly structured control block type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockType {
    Empty,
    Val(ValType),
    #[allow(dead_code)]
    TypeIdx(u32),
}

/// Memory instruction immediate (`align = log2(bytes)`, unsigned byte offset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MemArg {
    pub align: u32,
    pub offset: u32,
}

impl MemArg {
    pub(crate) const fn new(align: u32, offset: u32) -> Self {
        Self { align, offset }
    }

    /// Build a `MemArg` clamping `align_bytes` to the instruction's natural
    /// alignment `nat_bytes` (Wasm validation requires `2^align <= width`).
    pub(crate) fn aligned(align_bytes: u32, nat_bytes: u32, offset: u32) -> Self {
        let eff = if align_bytes == 0 {
            nat_bytes
        } else {
            align_bytes.min(nat_bytes)
        };
        let log2 = eff.max(1).trailing_zeros();
        Self {
            align: log2,
            offset,
        }
    }
}

/// Standard Wasm binary section IDs.
pub(crate) mod section {
    pub(crate) const CUSTOM: u8 = 0;
    pub(crate) const TYPE: u8 = 1;
    pub(crate) const IMPORT: u8 = 2;
    pub(crate) const FUNCTION: u8 = 3;
    pub(crate) const TABLE: u8 = 4;
    pub(crate) const MEMORY: u8 = 5;
    pub(crate) const GLOBAL: u8 = 6;
    pub(crate) const EXPORT: u8 = 7;
    pub(crate) const ELEMENT: u8 = 9;
    pub(crate) const CODE: u8 = 10;
    pub(crate) const DATA: u8 = 11;
    pub(crate) const DATA_COUNT: u8 = 12;
    pub(crate) const TAG: u8 = 13;
}

/// Standard Wasm export/import descriptor kinds.
pub(crate) mod desc {
    pub(crate) const FUNC: u8 = 0x00;
    pub(crate) const TABLE: u8 = 0x01;
    pub(crate) const MEMORY: u8 = 0x02;
    pub(crate) const GLOBAL: u8 = 0x03;
    pub(crate) const TAG: u8 = 0x04;
}

/// Append unsigned LEB128 encoding of `val`.
pub(crate) fn write_u32_leb(out: &mut Vec<u8>, mut val: u32) {
    loop {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
}

/// Append fixed 5-byte unsigned LEB128 encoding (for relocatable `.o` slots).
pub(crate) fn write_u32_leb_padded5(out: &mut Vec<u8>, mut val: u32) {
    for i in 0..5 {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if i < 4 {
            byte |= 0x80;
        }
        out.push(byte);
    }
}

/// Overwrite a 5-byte padded unsigned LEB128 slot in place during linking.
#[cfg_attr(not(feature = "linker"), allow(dead_code))]
pub(crate) fn patch_u32_leb_padded5(buf: &mut [u8], off: usize, mut val: u32) {
    for i in 0..5 {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if i < 4 {
            byte |= 0x80;
        }
        buf[off + i] = byte;
    }
}

/// Append signed LEB128 encoding of `val` (`i32`).
pub(crate) fn write_i32_leb(out: &mut Vec<u8>, mut val: i32) {
    loop {
        let byte = (val & 0x7F) as u8;
        val >>= 7;
        let done = (val == 0 && (byte & 0x40) == 0) || (val == -1 && (byte & 0x40) != 0);
        out.push(if done { byte } else { byte | 0x80 });
        if done {
            break;
        }
    }
}

/// Append fixed 5-byte signed LEB128 encoding (for relocatable `.o` slots).
pub(crate) fn write_i32_leb_padded5(out: &mut Vec<u8>, mut val: i32) {
    for i in 0..5 {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if i < 4 {
            byte |= 0x80;
        }
        out.push(byte);
    }
}

/// Overwrite a 5-byte padded signed LEB128 slot in place during linking.
#[cfg_attr(not(feature = "linker"), allow(dead_code))]
pub(crate) fn patch_i32_leb_padded5(buf: &mut [u8], off: usize, mut val: i32) {
    for i in 0..5 {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if i < 4 {
            byte |= 0x80;
        }
        buf[off + i] = byte;
    }
}

/// Append unsigned LEB128 encoding of `val` (`u64`).
pub(crate) fn write_u64_leb(out: &mut Vec<u8>, mut val: u64) {
    loop {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
}

/// Overwrite a 10-byte padded unsigned LEB128 slot in place during linking (`wasm64`).
#[cfg_attr(not(feature = "linker"), allow(dead_code))]
pub(crate) fn patch_u64_leb_padded10(buf: &mut [u8], off: usize, mut val: u64) {
    for i in 0..10 {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if i < 9 {
            byte |= 0x80;
        }
        buf[off + i] = byte;
    }
}

/// Append signed LEB128 encoding of `val` (`i64`).
pub(crate) fn write_i64_leb(out: &mut Vec<u8>, mut val: i64) {
    loop {
        let byte = (val & 0x7F) as u8;
        val >>= 7;
        let done = (val == 0 && (byte & 0x40) == 0) || (val == -1 && (byte & 0x40) != 0);
        out.push(if done { byte } else { byte | 0x80 });
        if done {
            break;
        }
    }
}

/// Append fixed 10-byte signed LEB128 encoding (for relocatable `wasm64` `.o` slots).
pub(crate) fn write_i64_leb_padded10(out: &mut Vec<u8>, mut val: i64) {
    for i in 0..10 {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if i < 9 {
            byte |= 0x80;
        }
        out.push(byte);
    }
}

/// Overwrite a 10-byte padded signed LEB128 slot in place during linking (`wasm64`).
#[cfg_attr(not(feature = "linker"), allow(dead_code))]
pub(crate) fn patch_i64_leb_padded10(buf: &mut [u8], off: usize, mut val: i64) {
    for i in 0..10 {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if i < 9 {
            byte |= 0x80;
        }
        buf[off + i] = byte;
    }
}

/// Append a length-prefixed UTF-8 Wasm name.
pub(crate) fn write_name(out: &mut Vec<u8>, name: &str) {
    write_u32_leb(out, name.len() as u32);
    out.extend_from_slice(name.as_bytes());
}

/// Append a complete Wasm section (`id || byte_len || payload`).
pub(crate) fn write_section(out: &mut Vec<u8>, id: u8, payload: &[u8]) {
    out.push(id);
    write_u32_leb(out, payload.len() as u32);
    out.extend_from_slice(payload);
}

/// Append a custom section (`0 || len || name || data`).
pub(crate) fn write_custom_section(out: &mut Vec<u8>, name: &str, data: &[u8]) {
    let mut payload = Vec::with_capacity(name.len() + 8 + data.len());
    write_name(&mut payload, name);
    payload.extend_from_slice(data);
    write_section(out, section::CUSTOM, &payload);
}

/// Wasm 2.0 instruction bytecode stream builder.
#[derive(Debug, Default)]
pub(crate) struct WasmEncoder {
    buf: Vec<u8>,
    /// Tracks a trailing `local.set idx` (`(opcode_off, end_off, idx)`) so an
    /// immediately following `local.get idx` folds into `local.tee idx`.
    last_local_set: Option<(usize, usize, u32)>,
}

impl WasmEncoder {
    pub(crate) fn new() -> Self {
        Self {
            buf: Vec::new(),
            last_local_set: None,
        }
    }

    pub(crate) fn clear_peephole(&mut self) {
        self.last_local_set = None;
    }

    pub(crate) fn len(&self) -> usize {
        self.buf.len()
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    fn write_block_type(&mut self, bt: BlockType) {
        match bt {
            BlockType::Empty => self.buf.push(0x40),
            BlockType::Val(v) => self.buf.push(v.byte()),
            BlockType::TypeIdx(idx) => write_i32_leb(&mut self.buf, idx as i32),
        }
    }

    fn write_memarg(&mut self, m: MemArg) {
        write_u32_leb(&mut self.buf, m.align);
        write_u32_leb(&mut self.buf, m.offset);
    }

    // ---- Control flow ----

    pub(crate) fn unreachable(&mut self) {
        self.buf.push(0x00);
    }

    #[allow(dead_code)]
    pub(crate) fn nop(&mut self) {
        self.buf.push(0x01);
    }

    pub(crate) fn block(&mut self, bt: BlockType) {
        self.buf.push(0x02);
        self.write_block_type(bt);
    }

    /// Emit `block (type idx)` with a 5-byte padded positive `s33` type index
    /// for `R_WASM_TYPE_INDEX_LEB` relocation, returning its byte offset.
    pub(crate) fn block_type_padded5(&mut self, type_idx: u32) -> u32 {
        self.buf.push(0x02);
        let off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, type_idx);
        off
    }

    pub(crate) fn loop_(&mut self, bt: BlockType) {
        self.buf.push(0x03);
        self.write_block_type(bt);
    }

    pub(crate) fn if_(&mut self, bt: BlockType) {
        self.buf.push(0x04);
        self.write_block_type(bt);
    }

    pub(crate) fn else_(&mut self) {
        self.buf.push(0x05);
    }

    pub(crate) fn end(&mut self) {
        self.buf.push(0x0B);
    }

    pub(crate) fn br(&mut self, depth: u32) {
        self.buf.push(0x0C);
        write_u32_leb(&mut self.buf, depth);
    }

    pub(crate) fn br_if(&mut self, depth: u32) {
        self.buf.push(0x0D);
        write_u32_leb(&mut self.buf, depth);
    }

    pub(crate) fn br_table(&mut self, targets: &[u32], default: u32) {
        self.buf.push(0x0E);
        write_u32_leb(&mut self.buf, targets.len() as u32);
        for &t in targets {
            write_u32_leb(&mut self.buf, t);
        }
        write_u32_leb(&mut self.buf, default);
    }

    pub(crate) fn return_(&mut self) {
        self.buf.push(0x0F);
    }

    pub(crate) fn call(&mut self, func_idx: u32) {
        self.buf.push(0x10);
        write_u32_leb(&mut self.buf, func_idx);
    }

    /// Emit `call` with a 5-byte padded u32 LEB immediate; returns operand byte offset.
    pub(crate) fn call_padded5(&mut self, func_idx: u32) -> u32 {
        self.buf.push(0x10);
        let off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, func_idx);
        off
    }

    pub(crate) fn call_indirect(&mut self, type_idx: u32, table_idx: u32) {
        self.buf.push(0x11);
        write_u32_leb(&mut self.buf, type_idx);
        write_u32_leb(&mut self.buf, table_idx);
    }

    /// Emit `call_indirect` with two 5-byte padded u32 LEB immediates; returns
    /// `(type_operand_offset, table_operand_offset)`.
    pub(crate) fn call_indirect_padded5(&mut self, type_idx: u32, table_idx: u32) -> (u32, u32) {
        self.buf.push(0x11);
        let ty_off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, type_idx);
        let tbl_off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, table_idx);
        (ty_off, tbl_off)
    }

    pub(crate) fn return_call(&mut self, func_idx: u32) {
        self.buf.push(0x12);
        write_u32_leb(&mut self.buf, func_idx);
    }

    pub(crate) fn return_call_padded5(&mut self, func_idx: u32) -> u32 {
        self.buf.push(0x12);
        let off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, func_idx);
        off
    }

    pub(crate) fn return_call_indirect(&mut self, type_idx: u32, table_idx: u32) {
        self.buf.push(0x13);
        write_u32_leb(&mut self.buf, type_idx);
        write_u32_leb(&mut self.buf, table_idx);
    }

    pub(crate) fn return_call_indirect_padded5(
        &mut self,
        type_idx: u32,
        table_idx: u32,
    ) -> (u32, u32) {
        self.buf.push(0x13);
        let ty_off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, type_idx);
        let tbl_off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, table_idx);
        (ty_off, tbl_off)
    }

    // ---- Parametric ----

    pub(crate) fn drop_(&mut self) {
        self.buf.push(0x1A);
    }

    pub(crate) fn select(&mut self) {
        self.buf.push(0x1B);
    }

    // ---- Variable access ----

    pub(crate) fn local_get(&mut self, idx: u32) {
        if let Some((start, end, prev)) = self.last_local_set.take()
            && end == self.buf.len()
            && prev == idx
        {
            self.buf[start] = 0x22; // local.tee
            return;
        }
        self.buf.push(0x20);
        write_u32_leb(&mut self.buf, idx);
    }

    pub(crate) fn local_set(&mut self, idx: u32) {
        let start = self.buf.len();
        self.buf.push(0x21);
        write_u32_leb(&mut self.buf, idx);
        self.last_local_set = Some((start, self.buf.len(), idx));
    }

    pub(crate) fn local_tee(&mut self, idx: u32) {
        self.last_local_set = None;
        self.buf.push(0x22);
        write_u32_leb(&mut self.buf, idx);
    }

    pub(crate) fn global_get(&mut self, idx: u32) {
        self.buf.push(0x23);
        write_u32_leb(&mut self.buf, idx);
    }

    pub(crate) fn global_get_padded5(&mut self, idx: u32) -> u32 {
        self.buf.push(0x23);
        let off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, idx);
        off
    }

    pub(crate) fn global_set(&mut self, idx: u32) {
        self.buf.push(0x24);
        write_u32_leb(&mut self.buf, idx);
    }

    pub(crate) fn global_set_padded5(&mut self, idx: u32) -> u32 {
        self.buf.push(0x24);
        let off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, idx);
        off
    }

    // ---- Memory ----

    pub(crate) fn i32_load(&mut self, m: MemArg) {
        self.buf.push(0x28);
        self.write_memarg(m);
    }

    pub(crate) fn i64_load(&mut self, m: MemArg) {
        self.buf.push(0x29);
        self.write_memarg(m);
    }

    pub(crate) fn f32_load(&mut self, m: MemArg) {
        self.buf.push(0x2A);
        self.write_memarg(m);
    }

    pub(crate) fn f64_load(&mut self, m: MemArg) {
        self.buf.push(0x2B);
        self.write_memarg(m);
    }

    pub(crate) fn i32_load8_s(&mut self, m: MemArg) {
        self.buf.push(0x2C);
        self.write_memarg(m);
    }

    pub(crate) fn i32_load8_u(&mut self, m: MemArg) {
        self.buf.push(0x2D);
        self.write_memarg(m);
    }

    pub(crate) fn i32_load16_s(&mut self, m: MemArg) {
        self.buf.push(0x2E);
        self.write_memarg(m);
    }

    pub(crate) fn i32_load16_u(&mut self, m: MemArg) {
        self.buf.push(0x2F);
        self.write_memarg(m);
    }

    pub(crate) fn i64_load8_s(&mut self, m: MemArg) {
        self.buf.push(0x30);
        self.write_memarg(m);
    }

    pub(crate) fn i64_load8_u(&mut self, m: MemArg) {
        self.buf.push(0x31);
        self.write_memarg(m);
    }

    pub(crate) fn i64_load16_s(&mut self, m: MemArg) {
        self.buf.push(0x32);
        self.write_memarg(m);
    }

    pub(crate) fn i64_load16_u(&mut self, m: MemArg) {
        self.buf.push(0x33);
        self.write_memarg(m);
    }

    pub(crate) fn i64_load32_s(&mut self, m: MemArg) {
        self.buf.push(0x34);
        self.write_memarg(m);
    }

    pub(crate) fn i64_load32_u(&mut self, m: MemArg) {
        self.buf.push(0x35);
        self.write_memarg(m);
    }

    pub(crate) fn i32_store(&mut self, m: MemArg) {
        self.buf.push(0x36);
        self.write_memarg(m);
    }

    pub(crate) fn i64_store(&mut self, m: MemArg) {
        self.buf.push(0x37);
        self.write_memarg(m);
    }

    pub(crate) fn f32_store(&mut self, m: MemArg) {
        self.buf.push(0x38);
        self.write_memarg(m);
    }

    pub(crate) fn f64_store(&mut self, m: MemArg) {
        self.buf.push(0x39);
        self.write_memarg(m);
    }

    pub(crate) fn i32_store8(&mut self, m: MemArg) {
        self.buf.push(0x3A);
        self.write_memarg(m);
    }

    pub(crate) fn i32_store16(&mut self, m: MemArg) {
        self.buf.push(0x3B);
        self.write_memarg(m);
    }

    pub(crate) fn i64_store8(&mut self, m: MemArg) {
        self.buf.push(0x3C);
        self.write_memarg(m);
    }

    pub(crate) fn i64_store16(&mut self, m: MemArg) {
        self.buf.push(0x3D);
        self.write_memarg(m);
    }

    pub(crate) fn i64_store32(&mut self, m: MemArg) {
        self.buf.push(0x3E);
        self.write_memarg(m);
    }

    pub(crate) fn memory_size(&mut self) {
        self.buf.push(0x3F);
        self.buf.push(0x00);
    }

    pub(crate) fn memory_grow(&mut self) {
        self.buf.push(0x40);
        self.buf.push(0x00);
    }

    pub(crate) fn memory_init(&mut self, seg_idx: u32) {
        self.buf.push(0xFC);
        write_u32_leb(&mut self.buf, 8);
        write_u32_leb(&mut self.buf, seg_idx);
        self.buf.push(0x00);
    }

    pub(crate) fn memory_copy(&mut self) {
        self.buf.push(0xFC);
        write_u32_leb(&mut self.buf, 10);
        self.buf.push(0x00);
        self.buf.push(0x00);
    }

    pub(crate) fn memory_fill(&mut self) {
        self.buf.push(0xFC);
        write_u32_leb(&mut self.buf, 11);
        self.buf.push(0x00);
    }

    // ---- Threads / Atomics (0xFE) ----

    pub(crate) fn atomic_fence(&mut self) {
        self.buf.push(0xFE);
        write_u32_leb(&mut self.buf, atomic_op::ATOMIC_FENCE);
        self.buf.push(0x00);
    }

    pub(crate) fn atomic_mem(&mut self, sub: u32, m: MemArg) {
        self.buf.push(0xFE);
        write_u32_leb(&mut self.buf, sub);
        self.write_memarg(m);
    }

    // ---- Exception Handling (try_table / throw) ----

    pub(crate) fn throw(&mut self, tag_idx: u32) {
        self.buf.push(0x08);
        write_u32_leb(&mut self.buf, tag_idx);
    }

    pub(crate) fn throw_padded5(&mut self, tag_idx: u32) -> u32 {
        self.buf.push(0x08);
        let off = self.buf.len() as u32;
        write_u32_leb_padded5(&mut self.buf, tag_idx);
        off
    }

    /// Emit `try_table` with a single `(catch tag_idx label_depth)` clause.
    /// When `padded_tag` is true, encodes `tag_idx` as a 5-byte padded ULEB128
    /// and returns its byte offset for `R_WASM_EVENT_INDEX_LEB`.
    pub(crate) fn try_table_catch(
        &mut self,
        bt: BlockType,
        tag_idx: u32,
        label_depth: u32,
        padded_tag: bool,
    ) -> Option<u32> {
        self.buf.push(0x1F);
        self.write_block_type(bt);
        write_u32_leb(&mut self.buf, 1); // 1 catch clause
        self.buf.push(0x00); // catch tag label
        let tag_off = if padded_tag {
            let off = self.buf.len() as u32;
            write_u32_leb_padded5(&mut self.buf, tag_idx);
            Some(off)
        } else {
            write_u32_leb(&mut self.buf, tag_idx);
            None
        };
        write_u32_leb(&mut self.buf, label_depth);
        tag_off
    }

    pub(crate) fn v128_load(&mut self, m: MemArg) {
        self.buf.push(0xFD);
        write_u32_leb(&mut self.buf, 0x00);
        self.write_memarg(m);
    }

    pub(crate) fn v128_store(&mut self, m: MemArg) {
        self.buf.push(0xFD);
        write_u32_leb(&mut self.buf, 0x0B);
        self.write_memarg(m);
    }

    pub(crate) fn v128_const_zero(&mut self) {
        self.v128_const([0u8; 16]);
    }

    pub(crate) fn v128_const(&mut self, bytes: [u8; 16]) {
        self.buf.push(0xFD);
        write_u32_leb(&mut self.buf, 0x0C);
        self.buf.extend_from_slice(&bytes);
    }

    pub(crate) fn i8x16_shuffle(&mut self, lanes: [u8; 16]) {
        self.buf.push(0xFD);
        write_u32_leb(&mut self.buf, 0x0D);
        self.buf.extend_from_slice(&lanes);
    }

    pub(crate) fn op_fd(&mut self, sub: u32) {
        self.buf.push(0xFD);
        write_u32_leb(&mut self.buf, sub);
    }

    pub(crate) fn op_fd_lane(&mut self, sub: u32, lane: u8) {
        self.buf.push(0xFD);
        write_u32_leb(&mut self.buf, sub);
        self.buf.push(lane);
    }

    // ---- Constants ----

    pub(crate) fn i32_const(&mut self, val: i32) {
        self.buf.push(0x41);
        write_i32_leb(&mut self.buf, val);
    }

    pub(crate) fn i32_const_padded5(&mut self, val: i32) -> u32 {
        self.buf.push(0x41);
        let off = self.buf.len() as u32;
        write_i32_leb_padded5(&mut self.buf, val);
        off
    }

    pub(crate) fn i64_const(&mut self, val: i64) {
        self.buf.push(0x42);
        write_i64_leb(&mut self.buf, val);
    }

    pub(crate) fn i64_const_padded10(&mut self, val: i64) -> u32 {
        self.buf.push(0x42);
        let off = self.buf.len() as u32;
        write_i64_leb_padded10(&mut self.buf, val);
        off
    }

    pub(crate) fn f32_const_bits(&mut self, bits: u32) {
        self.buf.push(0x43);
        self.buf.extend_from_slice(&bits.to_le_bytes());
    }

    pub(crate) fn f64_const_bits(&mut self, bits: u64) {
        self.buf.push(0x44);
        self.buf.extend_from_slice(&bits.to_le_bytes());
    }

    // ---- Numeric single-byte & 0xFC opcodes ----

    pub(crate) fn op(&mut self, opcode: u8) {
        self.buf.push(opcode);
    }

    pub(crate) fn op_fc(&mut self, sub: u32) {
        self.buf.push(0xFC);
        write_u32_leb(&mut self.buf, sub);
    }
}

/// Core Wasm 2.0 numeric opcodes (`0x45..=0xC4`).
#[allow(dead_code)]
pub(crate) mod op {
    // i32 comparisons
    pub(crate) const I32_EQZ: u8 = 0x45;
    pub(crate) const I32_EQ: u8 = 0x46;
    pub(crate) const I32_NE: u8 = 0x47;
    pub(crate) const I32_LT_S: u8 = 0x48;
    pub(crate) const I32_LT_U: u8 = 0x49;
    pub(crate) const I32_GT_S: u8 = 0x4A;
    pub(crate) const I32_GT_U: u8 = 0x4B;
    pub(crate) const I32_LE_S: u8 = 0x4C;
    pub(crate) const I32_LE_U: u8 = 0x4D;
    pub(crate) const I32_GE_S: u8 = 0x4E;
    pub(crate) const I32_GE_U: u8 = 0x4F;

    // i64 comparisons
    pub(crate) const I64_EQZ: u8 = 0x50;
    pub(crate) const I64_EQ: u8 = 0x51;
    pub(crate) const I64_NE: u8 = 0x52;
    pub(crate) const I64_LT_S: u8 = 0x53;
    pub(crate) const I64_LT_U: u8 = 0x54;
    pub(crate) const I64_GT_S: u8 = 0x55;
    pub(crate) const I64_GT_U: u8 = 0x56;
    pub(crate) const I64_LE_S: u8 = 0x57;
    pub(crate) const I64_LE_U: u8 = 0x58;
    pub(crate) const I64_GE_S: u8 = 0x59;
    pub(crate) const I64_GE_U: u8 = 0x5A;

    // f32 comparisons
    pub(crate) const F32_EQ: u8 = 0x5B;
    pub(crate) const F32_NE: u8 = 0x5C;
    pub(crate) const F32_LT: u8 = 0x5D;
    pub(crate) const F32_GT: u8 = 0x5E;
    pub(crate) const F32_LE: u8 = 0x5F;
    pub(crate) const F32_GE: u8 = 0x60;

    // f64 comparisons
    pub(crate) const F64_EQ: u8 = 0x61;
    pub(crate) const F64_NE: u8 = 0x62;
    pub(crate) const F64_LT: u8 = 0x63;
    pub(crate) const F64_GT: u8 = 0x64;
    pub(crate) const F64_LE: u8 = 0x65;
    pub(crate) const F64_GE: u8 = 0x66;

    // i32 arithmetic
    pub(crate) const I32_CLZ: u8 = 0x67;
    pub(crate) const I32_CTZ: u8 = 0x68;
    pub(crate) const I32_POPCNT: u8 = 0x69;
    pub(crate) const I32_ADD: u8 = 0x6A;
    pub(crate) const I32_SUB: u8 = 0x6B;
    pub(crate) const I32_MUL: u8 = 0x6C;
    pub(crate) const I32_DIV_S: u8 = 0x6D;
    pub(crate) const I32_DIV_U: u8 = 0x6E;
    pub(crate) const I32_REM_S: u8 = 0x6F;
    pub(crate) const I32_REM_U: u8 = 0x70;
    pub(crate) const I32_AND: u8 = 0x71;
    pub(crate) const I32_OR: u8 = 0x72;
    pub(crate) const I32_XOR: u8 = 0x73;
    pub(crate) const I32_SHL: u8 = 0x74;
    pub(crate) const I32_SHR_S: u8 = 0x75;
    pub(crate) const I32_SHR_U: u8 = 0x76;
    pub(crate) const I32_ROTL: u8 = 0x77;
    pub(crate) const I32_ROTR: u8 = 0x78;

    // i64 arithmetic
    pub(crate) const I64_CLZ: u8 = 0x79;
    pub(crate) const I64_CTZ: u8 = 0x7A;
    pub(crate) const I64_POPCNT: u8 = 0x7B;
    pub(crate) const I64_ADD: u8 = 0x7C;
    pub(crate) const I64_SUB: u8 = 0x7D;
    pub(crate) const I64_MUL: u8 = 0x7E;
    pub(crate) const I64_DIV_S: u8 = 0x7F;
    pub(crate) const I64_DIV_U: u8 = 0x80;
    pub(crate) const I64_REM_S: u8 = 0x81;
    pub(crate) const I64_REM_U: u8 = 0x82;
    pub(crate) const I64_AND: u8 = 0x83;
    pub(crate) const I64_OR: u8 = 0x84;
    pub(crate) const I64_XOR: u8 = 0x85;
    pub(crate) const I64_SHL: u8 = 0x86;
    pub(crate) const I64_SHR_S: u8 = 0x87;
    pub(crate) const I64_SHR_U: u8 = 0x88;
    pub(crate) const I64_ROTL: u8 = 0x89;
    pub(crate) const I64_ROTR: u8 = 0x8A;

    // f32 arithmetic
    pub(crate) const F32_ABS: u8 = 0x8B;
    pub(crate) const F32_NEG: u8 = 0x8C;
    pub(crate) const F32_CEIL: u8 = 0x8D;
    pub(crate) const F32_FLOOR: u8 = 0x8E;
    pub(crate) const F32_TRUNC: u8 = 0x8F;
    pub(crate) const F32_SQRT: u8 = 0x91;
    pub(crate) const F32_ADD: u8 = 0x92;
    pub(crate) const F32_SUB: u8 = 0x93;
    pub(crate) const F32_MUL: u8 = 0x94;
    pub(crate) const F32_DIV: u8 = 0x95;

    // f64 arithmetic
    pub(crate) const F64_ABS: u8 = 0x99;
    pub(crate) const F64_NEG: u8 = 0x9A;
    pub(crate) const F64_CEIL: u8 = 0x9B;
    pub(crate) const F64_FLOOR: u8 = 0x9C;
    pub(crate) const F64_TRUNC: u8 = 0x9D;
    pub(crate) const F64_SQRT: u8 = 0x9F;
    pub(crate) const F64_ADD: u8 = 0xA0;
    pub(crate) const F64_SUB: u8 = 0xA1;
    pub(crate) const F64_MUL: u8 = 0xA2;
    pub(crate) const F64_DIV: u8 = 0xA3;

    // Conversions and reinterpretations
    pub(crate) const I32_WRAP_I64: u8 = 0xA7;
    pub(crate) const I64_EXTEND_I32_S: u8 = 0xAC;
    pub(crate) const I64_EXTEND_I32_U: u8 = 0xAD;
    pub(crate) const F32_CONVERT_I32_S: u8 = 0xB2;
    pub(crate) const F32_CONVERT_I32_U: u8 = 0xB3;
    pub(crate) const F32_CONVERT_I64_S: u8 = 0xB4;
    pub(crate) const F32_CONVERT_I64_U: u8 = 0xB5;
    pub(crate) const F32_DEMOTE_F64: u8 = 0xB6;
    pub(crate) const F64_CONVERT_I32_S: u8 = 0xB7;
    pub(crate) const F64_CONVERT_I32_U: u8 = 0xB8;
    pub(crate) const F64_CONVERT_I64_S: u8 = 0xB9;
    pub(crate) const F64_CONVERT_I64_U: u8 = 0xBA;
    pub(crate) const F64_PROMOTE_F32: u8 = 0xBB;
    pub(crate) const I32_REINTERPRET_F32: u8 = 0xBC;
    pub(crate) const I64_REINTERPRET_F64: u8 = 0xBD;
    pub(crate) const F32_REINTERPRET_I32: u8 = 0xBE;
    pub(crate) const F64_REINTERPRET_I64: u8 = 0xBF;

    // Sign-extension ops
    pub(crate) const I32_EXTEND8_S: u8 = 0xC0;
    pub(crate) const I32_EXTEND16_S: u8 = 0xC1;
    pub(crate) const I64_EXTEND8_S: u8 = 0xC2;
    pub(crate) const I64_EXTEND16_S: u8 = 0xC3;
    pub(crate) const I64_EXTEND32_S: u8 = 0xC4;

    // 0xFC nontrapping float-to-int saturating truncations
    pub(crate) const FC_I32_TRUNC_SAT_F32_S: u32 = 0;
    pub(crate) const FC_I32_TRUNC_SAT_F32_U: u32 = 1;
    pub(crate) const FC_I32_TRUNC_SAT_F64_S: u32 = 2;
    pub(crate) const FC_I32_TRUNC_SAT_F64_U: u32 = 3;
    pub(crate) const FC_I64_TRUNC_SAT_F32_S: u32 = 4;
    pub(crate) const FC_I64_TRUNC_SAT_F32_U: u32 = 5;
    pub(crate) const FC_I64_TRUNC_SAT_F64_S: u32 = 6;
    pub(crate) const FC_I64_TRUNC_SAT_F64_U: u32 = 7;
}

/// Wasm 2.0 128-bit SIMD (`0xFD`) sub-opcodes.
#[allow(dead_code)]
pub(crate) mod simd_op {
    // Splats
    pub(crate) const I8X16_SPLAT: u32 = 0x0F;
    pub(crate) const I16X8_SPLAT: u32 = 0x10;
    pub(crate) const I32X4_SPLAT: u32 = 0x11;
    pub(crate) const I64X2_SPLAT: u32 = 0x12;
    pub(crate) const F32X4_SPLAT: u32 = 0x13;
    pub(crate) const F64X2_SPLAT: u32 = 0x14;

    // Lane extract / replace
    pub(crate) const I8X16_EXTRACT_LANE_S: u32 = 0x15;
    pub(crate) const I8X16_EXTRACT_LANE_U: u32 = 0x16;
    pub(crate) const I8X16_REPLACE_LANE: u32 = 0x17;
    pub(crate) const I16X8_EXTRACT_LANE_S: u32 = 0x18;
    pub(crate) const I16X8_EXTRACT_LANE_U: u32 = 0x19;
    pub(crate) const I16X8_REPLACE_LANE: u32 = 0x1A;
    pub(crate) const I32X4_EXTRACT_LANE: u32 = 0x1B;
    pub(crate) const I32X4_REPLACE_LANE: u32 = 0x1C;
    pub(crate) const I64X2_EXTRACT_LANE: u32 = 0x1D;
    pub(crate) const I64X2_REPLACE_LANE: u32 = 0x1E;
    pub(crate) const F32X4_EXTRACT_LANE: u32 = 0x1F;
    pub(crate) const F32X4_REPLACE_LANE: u32 = 0x20;
    pub(crate) const F64X2_EXTRACT_LANE: u32 = 0x21;
    pub(crate) const F64X2_REPLACE_LANE: u32 = 0x22;

    // Comparisons
    pub(crate) const I8X16_EQ: u32 = 0x23;
    pub(crate) const I8X16_NE: u32 = 0x24;
    pub(crate) const I8X16_LT_S: u32 = 0x25;
    pub(crate) const I8X16_LT_U: u32 = 0x26;
    pub(crate) const I8X16_GT_S: u32 = 0x27;
    pub(crate) const I8X16_GT_U: u32 = 0x28;
    pub(crate) const I8X16_LE_S: u32 = 0x29;
    pub(crate) const I8X16_LE_U: u32 = 0x2A;
    pub(crate) const I8X16_GE_S: u32 = 0x2B;
    pub(crate) const I8X16_GE_U: u32 = 0x2C;

    pub(crate) const I16X8_EQ: u32 = 0x2D;
    pub(crate) const I16X8_NE: u32 = 0x2E;
    pub(crate) const I16X8_LT_S: u32 = 0x2F;
    pub(crate) const I16X8_LT_U: u32 = 0x30;
    pub(crate) const I16X8_GT_S: u32 = 0x31;
    pub(crate) const I16X8_GT_U: u32 = 0x32;
    pub(crate) const I16X8_LE_S: u32 = 0x33;
    pub(crate) const I16X8_LE_U: u32 = 0x34;
    pub(crate) const I16X8_GE_S: u32 = 0x35;
    pub(crate) const I16X8_GE_U: u32 = 0x36;

    pub(crate) const I32X4_EQ: u32 = 0x37;
    pub(crate) const I32X4_NE: u32 = 0x38;
    pub(crate) const I32X4_LT_S: u32 = 0x39;
    pub(crate) const I32X4_LT_U: u32 = 0x3A;
    pub(crate) const I32X4_GT_S: u32 = 0x3B;
    pub(crate) const I32X4_GT_U: u32 = 0x3C;
    pub(crate) const I32X4_LE_S: u32 = 0x3D;
    pub(crate) const I32X4_LE_U: u32 = 0x3E;
    pub(crate) const I32X4_GE_S: u32 = 0x3F;
    pub(crate) const I32X4_GE_U: u32 = 0x40;

    pub(crate) const F32X4_EQ: u32 = 0x41;
    pub(crate) const F32X4_NE: u32 = 0x42;
    pub(crate) const F32X4_LT: u32 = 0x43;
    pub(crate) const F32X4_GT: u32 = 0x44;
    pub(crate) const F32X4_LE: u32 = 0x45;
    pub(crate) const F32X4_GE: u32 = 0x46;

    pub(crate) const F64X2_EQ: u32 = 0x47;
    pub(crate) const F64X2_NE: u32 = 0x48;
    pub(crate) const F64X2_LT: u32 = 0x49;
    pub(crate) const F64X2_GT: u32 = 0x4A;
    pub(crate) const F64X2_LE: u32 = 0x4B;
    pub(crate) const F64X2_GE: u32 = 0x4C;

    // Bitwise
    pub(crate) const V128_NOT: u32 = 0x4D;
    pub(crate) const V128_AND: u32 = 0x4E;
    pub(crate) const V128_ANDNOT: u32 = 0x4F;
    pub(crate) const V128_OR: u32 = 0x50;
    pub(crate) const V128_XOR: u32 = 0x51;
    pub(crate) const V128_BITSELECT: u32 = 0x52;

    // i8x16 arithmetic / shifts
    pub(crate) const I8X16_ABS: u32 = 0x60;
    pub(crate) const I8X16_NEG: u32 = 0x61;
    pub(crate) const I8X16_SHL: u32 = 0x6B;
    pub(crate) const I8X16_SHR_S: u32 = 0x6C;
    pub(crate) const I8X16_SHR_U: u32 = 0x6D;
    pub(crate) const I8X16_ADD: u32 = 0x6E;
    pub(crate) const I8X16_SUB: u32 = 0x71;

    // Pairwise widening additions
    pub(crate) const I16X8_EXTADD_PAIRWISE_I8X16_S: u32 = 0x7C;
    pub(crate) const I16X8_EXTADD_PAIRWISE_I8X16_U: u32 = 0x7D;
    pub(crate) const I32X4_EXTADD_PAIRWISE_I16X8_S: u32 = 0x7E;
    pub(crate) const I32X4_EXTADD_PAIRWISE_I16X8_U: u32 = 0x7F;

    // i16x8 arithmetic / shifts / extmul
    pub(crate) const I16X8_ABS: u32 = 0x80;
    pub(crate) const I16X8_NEG: u32 = 0x81;
    pub(crate) const I16X8_SHL: u32 = 0x8B;
    pub(crate) const I16X8_SHR_S: u32 = 0x8C;
    pub(crate) const I16X8_SHR_U: u32 = 0x8D;
    pub(crate) const I16X8_ADD: u32 = 0x8E;
    pub(crate) const I16X8_SUB: u32 = 0x91;
    pub(crate) const I16X8_MUL: u32 = 0x95;
    pub(crate) const I16X8_EXTMUL_LOW_I8X16_S: u32 = 0x9C;
    pub(crate) const I16X8_EXTMUL_HIGH_I8X16_S: u32 = 0x9D;
    pub(crate) const I16X8_EXTMUL_LOW_I8X16_U: u32 = 0x9E;
    pub(crate) const I16X8_EXTMUL_HIGH_I8X16_U: u32 = 0x9F;

    // i32x4 arithmetic / shifts
    pub(crate) const I32X4_ABS: u32 = 0xA0;
    pub(crate) const I32X4_NEG: u32 = 0xA1;
    pub(crate) const I32X4_SHL: u32 = 0xAB;
    pub(crate) const I32X4_SHR_S: u32 = 0xAC;
    pub(crate) const I32X4_SHR_U: u32 = 0xAD;
    pub(crate) const I32X4_ADD: u32 = 0xAE;
    pub(crate) const I32X4_SUB: u32 = 0xB1;
    pub(crate) const I32X4_MUL: u32 = 0xB5;

    // i64x2 arithmetic / shifts / extend / comparisons
    pub(crate) const I64X2_ABS: u32 = 0xC0;
    pub(crate) const I64X2_NEG: u32 = 0xC1;
    pub(crate) const I64X2_EXTEND_LOW_I32X4_S: u32 = 0xC7;
    pub(crate) const I64X2_EXTEND_HIGH_I32X4_S: u32 = 0xC8;
    pub(crate) const I64X2_EXTEND_LOW_I32X4_U: u32 = 0xC9;
    pub(crate) const I64X2_EXTEND_HIGH_I32X4_U: u32 = 0xCA;
    pub(crate) const I64X2_SHL: u32 = 0xCB;
    pub(crate) const I64X2_SHR_S: u32 = 0xCC;
    pub(crate) const I64X2_SHR_U: u32 = 0xCD;
    pub(crate) const I64X2_ADD: u32 = 0xCE;
    pub(crate) const I64X2_SUB: u32 = 0xD1;
    pub(crate) const I64X2_MUL: u32 = 0xD5;
    pub(crate) const I64X2_EQ: u32 = 0xD6;
    pub(crate) const I64X2_NE: u32 = 0xD7;
    pub(crate) const I64X2_LT_S: u32 = 0xD8;
    pub(crate) const I64X2_GT_S: u32 = 0xD9;
    pub(crate) const I64X2_LE_S: u32 = 0xDA;
    pub(crate) const I64X2_GE_S: u32 = 0xDB;

    // f32x4 arithmetic
    pub(crate) const F32X4_ABS: u32 = 0xE0;
    pub(crate) const F32X4_NEG: u32 = 0xE1;
    pub(crate) const F32X4_SQRT: u32 = 0xE3;
    pub(crate) const F32X4_ADD: u32 = 0xE4;
    pub(crate) const F32X4_SUB: u32 = 0xE5;
    pub(crate) const F32X4_MUL: u32 = 0xE6;
    pub(crate) const F32X4_DIV: u32 = 0xE7;

    // f64x2 arithmetic
    pub(crate) const F64X2_ABS: u32 = 0xEC;
    pub(crate) const F64X2_NEG: u32 = 0xED;
    pub(crate) const F64X2_SQRT: u32 = 0xEF;
    pub(crate) const F64X2_ADD: u32 = 0xF0;
    pub(crate) const F64X2_SUB: u32 = 0xF1;
    pub(crate) const F64X2_MUL: u32 = 0xF2;
    pub(crate) const F64X2_DIV: u32 = 0xF3;

    // Conversions
    pub(crate) const F32X4_CONVERT_I32X4_S: u32 = 0xFA;
    pub(crate) const F32X4_CONVERT_I32X4_U: u32 = 0xFB;
    pub(crate) const F64X2_CONVERT_LOW_I32X4_S: u32 = 0xFE;
    pub(crate) const F64X2_CONVERT_LOW_I32X4_U: u32 = 0xFF;
}

/// WebAssembly threads / atomics (`0xFE` prefix) sub-opcodes.
#[allow(dead_code)]
pub(crate) mod atomic_op {
    pub(crate) const MEMORY_ATOMIC_NOTIFY: u32 = 0x00;
    pub(crate) const MEMORY_ATOMIC_WAIT32: u32 = 0x01;
    pub(crate) const MEMORY_ATOMIC_WAIT64: u32 = 0x02;
    pub(crate) const ATOMIC_FENCE: u32 = 0x03;

    pub(crate) const LOAD_BASE: u32 = 0x10;
    pub(crate) const STORE_BASE: u32 = 0x17;
    pub(crate) const RMW_ADD_BASE: u32 = 0x1E;
    pub(crate) const RMW_SUB_BASE: u32 = 0x25;
    pub(crate) const RMW_AND_BASE: u32 = 0x2C;
    pub(crate) const RMW_OR_BASE: u32 = 0x33;
    pub(crate) const RMW_XOR_BASE: u32 = 0x3A;
    pub(crate) const RMW_XCHG_BASE: u32 = 0x41;
    pub(crate) const RMW_CMPXCHG_BASE: u32 = 0x48;

    /// Return the sub-opcode offset (`0..=6`) within a `0xFE` atomic group for
    /// `(want_i32, width)` along with the natural alignment `log2(width)`.
    pub(crate) const fn slot(want_i32: bool, width: u8) -> (u32, u32) {
        match (want_i32, width) {
            (true, 1) => (2, 0),
            (true, 2) => (3, 1),
            (true, _) => (0, 2),
            (false, 1) => (4, 0),
            (false, 2) => (5, 1),
            (false, 4) => (6, 2),
            (false, _) => (1, 3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leb128_roundtrips_and_padded5() {
        let mut v = Vec::new();
        write_u32_leb(&mut v, 0);
        assert_eq!(v, [0x00]);
        v.clear();
        write_u32_leb(&mut v, 624485);
        assert_eq!(v, [0xE5, 0x8E, 0x26]);
        v.clear();
        write_i32_leb(&mut v, -123456);
        assert_eq!(v, [0xC0, 0xBB, 0x78]);
        v.clear();
        write_i64_leb(&mut v, i64::MIN);
        assert_eq!(v.len(), 10);
        v.clear();
        write_u32_leb_padded5(&mut v, 42);
        assert_eq!(v, [0xAA, 0x80, 0x80, 0x80, 0x00]);
    }
}
