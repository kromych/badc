//! A read of memory after it was given back. References cannot do this, the
//! compiler rejects it; with raw pointers, it is up to the program.

fn main() {
    let buf = Box::into_raw(Box::new([42, 0, 0, 0]));
    println!("before free: buf[0] = {}", unsafe { (*buf)[0] });
    drop(unsafe { Box::from_raw(buf) });

    // With --track-pointers, the SSA interpreter stops here:
    println!("after free:  buf[0] = {}", unsafe { (*buf)[0] });
}
