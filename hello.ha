// badc has Hare's language and not its standard library, whose `fmt` would
// print this. The C library does it here.
@symbol("printf") fn printf(format: *const u8, ...) int;

export fn main() void = {
	const i = 123;
	const format = "Hello, %d\n\0";
	printf(*(&format: **const u8), i);
};
