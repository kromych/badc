//! The graphics of a program that runs as its own Wasm module: the host
//! passes the program's calls of `<playground.h>` here, so both engines
//! encode a frame with the same code.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};

use badc::{C5Error, HostCall};

use crate::gfx::{MAX_ARGS, PlaygroundGfx, ProgramMemory};
use crate::json::push_json_str;
use crate::pack_bytes;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// The size in bytes of the running program's memory.
    fn host_program_size() -> usize;
    /// Copies `len` bytes at `addr` of the program's memory to `dst`.
    fn host_program_read(addr: usize, dst: *mut u8, len: usize);
    /// Copies `len` bytes at `src` to `addr` of the program's memory.
    fn host_program_write(addr: usize, src: *const u8, len: usize);
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_program_size() -> usize {
    0
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_program_read(_addr: usize, _dst: *mut u8, _len: usize) {}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_program_write(_addr: usize, _src: *const u8, _len: usize) {}

thread_local! {
    static GFX: RefCell<Option<PlaygroundGfx>> = const { RefCell::new(None) };
    static SLOTS: Cell<[f64; MAX_ARGS]> = const { Cell::new([0.0; MAX_ARGS]) };
    static ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The memory of the program's instance, reached through the host.
struct InstanceMemory;

impl InstanceMemory {
    /// `addr` as an address of `len` bytes the memory holds.
    fn span(what: &str, addr: u64, len: usize) -> Result<usize, C5Error> {
        if addr == 0 {
            return Err(C5Error::Runtime(format!(
                "null pointer dereference: {what} of {len} bytes at 0x0"
            )));
        }
        let size = unsafe { host_program_size() };
        usize::try_from(addr)
            .ok()
            .filter(|a| a.checked_add(len).is_some_and(|end| end <= size))
            .ok_or_else(|| {
                C5Error::Runtime(format!(
                    "out-of-bounds: {what} of {len} bytes at 0x{addr:x} past memory of {size} bytes"
                ))
            })
    }

    fn copy(at: usize, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        // SAFETY: the host writes `len` bytes, the capacity reserved.
        unsafe {
            host_program_read(at, out.as_mut_ptr(), len);
            out.set_len(len);
        }
        out
    }
}

impl ProgramMemory for InstanceMemory {
    fn read_bytes(&self, addr: u64, len: usize) -> Result<Cow<'_, [u8]>, C5Error> {
        if len == 0 {
            return Ok(Cow::Borrowed(&[]));
        }
        Ok(Cow::Owned(Self::copy(Self::span("load", addr, len)?, len)))
    }

    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> Result<(), C5Error> {
        if !data.is_empty() {
            let at = Self::span("store", addr, data.len())?;
            unsafe { host_program_write(at, data.as_ptr(), data.len()) };
        }
        Ok(())
    }

    fn read_cstring(&self, addr: u64, max_len: usize) -> Result<Vec<u8>, C5Error> {
        let start = Self::span("load", addr, 1)?;
        let limit = (unsafe { host_program_size() } - start).min(max_len + 1);
        let mut out = Vec::new();
        while out.len() < limit {
            let step = (limit - out.len()).min(64);
            let part = Self::copy(start + out.len(), step);
            if let Some(n) = part.iter().position(|&b| b == 0) {
                out.extend_from_slice(&part[..n]);
                return Ok(out);
            }
            out.extend_from_slice(&part);
        }
        Err(C5Error::Runtime(format!(
            "read_cstring: missing NUL terminator within {max_len} bytes past addr 0x{addr:x}"
        )))
    }
}

/// Starts the graphics state of a program about to run, in place of the last
/// program's.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_program_start() {
    GFX.set(Some(PlaygroundGfx::new(true)));
    ERROR.take();
}

/// The names of the functions `wasm_program_call` takes by index, as a JSON
/// array.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_program_functions() -> u64 {
    pack_bytes(crate::render_string_array_json(&PlaygroundGfx::function_names()).into_bytes())
}

/// The address of the `f64` slots a call's arguments are written to and its
/// result is read from.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_program_slots() -> *mut f64 {
    SLOTS.with(|s| s.as_ptr().cast())
}

/// Calls function `index` with the arguments in the slots: 0 when it
/// returned, with the result in the first slot; the suspension tag when the
/// program waits for the page's next frame; -1 when it stopped the program,
/// with the message in `wasm_program_error`.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_program_call(index: usize) -> i32 {
    let mut slots = SLOTS.get();
    let done = GFX.with_borrow_mut(|g| {
        g.get_or_insert_with(|| PlaygroundGfx::new(true))
            .call_numeric(index, &mut slots, &mut InstanceMemory)
    });
    match done {
        Ok(HostCall::Return(_)) => {
            SLOTS.set(slots);
            0
        }
        Ok(HostCall::Suspend(tag)) => tag as i32,
        Err(e) => {
            ERROR.set(e.to_string());
            -1
        }
    }
}

/// The message of the call that stopped the program, as a JSON string.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_program_error() -> u64 {
    let mut out = String::new();
    push_json_str(&mut out, &ERROR.take());
    pack_bytes(out.into_bytes())
}

/// Applies the input of the next frame: 0 when the page asks the program to
/// stop, which `pg_frame()` returns, else 1.
///
/// # Safety
/// `input_ptr` must be valid for reads of `input_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasm_program_input(input_ptr: *const u8, input_len: usize) -> i32 {
    let input = unsafe { core::slice::from_raw_parts(input_ptr, input_len) };
    GFX.with_borrow_mut(|g| {
        g.as_mut().map_or(0, |gfx| {
            gfx.apply_input(input);
            i32::from(!gfx.stop_requested())
        })
    })
}

/// Submits the commands of an unfinished frame and drops the program's
/// graphics state; whether the program drew.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_program_finish() -> i32 {
    GFX.take().map_or(0, |mut gfx| {
        gfx.flush_on_exit();
        i32::from(gfx.was_used())
    })
}
