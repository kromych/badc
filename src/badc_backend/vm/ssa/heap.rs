//! The allocation functions (C99 7.20.3) and `posix_memalign` over the
//! interpreter's heap.

use super::{Allocation, C5Error, Memory, format, host_index, host_index_u64};

pub(super) const NAMES: &[&str] = &["malloc", "calloc", "realloc", "posix_memalign", "free"];

/// Argument `idx` of an allocation function, a `size_t`: every bit
/// pattern is a size, the largest ones sizes no memory can hold.
fn alloc_size(name: &str, args: &[i64], idx: usize) -> Result<u64, C5Error> {
    let raw = (args.get(idx).copied())
        .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing size arg")))?;
    Ok(raw as u64)
}

/// A heap block of `n` bytes for the guest, or a null pointer with
/// `errno` set to ENOMEM when `n` is `None` (a size past `size_t`) or
/// cannot be allocated.
pub(super) fn guest_alloc(mem: &mut Memory, n: Option<u64>) -> i64 {
    let base = n.map_or(0, |n| mem.heap_alloc(n));
    if base == 0 {
        mem.set_enomem();
    }
    base as i64
}

pub(super) fn call(name: &str, args: &[i64], mem: &mut Memory) -> Option<Result<i64, C5Error>> {
    NAMES.contains(&name).then(|| run(name, args, mem))
}

fn run(name: &str, args: &[i64], mem: &mut Memory) -> Result<i64, C5Error> {
    match name {
        // `void *malloc(size_t n)` -- bump-pointer heap. A null pointer
        // with `errno` set to ENOMEM when the space cannot be allocated
        // (C99 7.20.3), as the C libraries do.
        "malloc" => {
            let n = alloc_size(name, args, 0)?;
            Ok(guest_alloc(mem, Some(n)))
        }
        // `void *calloc(size_t nmemb, size_t size)` (C99 7.20.3.1): a
        // product past `size_t` is space that cannot be allocated. The
        // heap hands out zeroed bytes.
        "calloc" => {
            let n = alloc_size(name, args, 0)?.checked_mul(alloc_size(name, args, 1)?);
            Ok(guest_alloc(mem, n))
        }
        // `void *realloc(void *ptr, size_t size)` (C99 7.20.3.4): a new
        // object holding the old one's bytes up to the lesser size; when
        // it cannot be allocated, a null pointer, and the old object
        // stays as it was.
        "realloc" => {
            let ptr = args.first().copied().unwrap_or(0);
            let n = alloc_size(name, args, 1)?;
            if ptr == 0 {
                return Ok(guest_alloc(mem, Some(n)));
            }
            let p = host_index(ptr);
            let Some(old) = mem.allocation_at(p) else {
                return Err(C5Error::Runtime(format!(
                    "realloc of unknown pointer 0x{p:x} (not returned by malloc)"
                )));
            };
            let Allocation { len, freed, id, .. } = mem.allocations[old];
            if freed && mem.track_pointers {
                return Err(C5Error::Runtime(format!(
                    "realloc of allocation #{id} at 0x{p:x} after it was freed"
                )));
            }
            let base = guest_alloc(mem, Some(n));
            if base != 0 {
                mem.copy_within(host_index(base), p, len.min(host_index_u64(n)))?;
                if !freed {
                    mem.release(old);
                }
            }
            Ok(base)
        }
        "posix_memalign" => {
            let out_ptr = args.first().copied().unwrap_or(0);
            let align = alloc_size(name, args, 1)?;
            let n = alloc_size(name, args, 2)?;
            if !align.is_power_of_two() || align < 8 {
                return Ok(22);
            }
            let base = mem.heap_alloc_aligned(n, align);
            if base == 0 {
                return Ok(12);
            }
            mem.write_bytes(host_index(out_ptr), &(base as u64).to_le_bytes())?;
            Ok(0)
        }
        "free" => mem
            .free(host_index(args.first().copied().unwrap_or(0)))
            .map(|()| 0),
        _ => unreachable!("{name} is no allocation function"),
    }
}
