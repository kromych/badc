// A UEFI application: the firmware calls efi_main with the image's handle
// and the system table, and the program prints through the console's
// OutputString, which takes UTF-16.
export type table_header = struct {
	signature: u64,
	revision: u32,
	header_size: u32,
	crc32: u32,
	reserved: u32,
};

export type text_output = struct {
	reset: *fn(self: *text_output, extended: bool) u64,
	output_string: *fn(self: *text_output, text: *const u16) u64,
};

export type system_table = struct {
	hdr: table_header,
	firmware_vendor: *const u16,
	firmware_revision: u32,
	console_in_handle: *opaque,
	con_in: *opaque,
	console_out_handle: *opaque,
	con_out: *text_output,
};

const hello: [_]u16 = ['H', 'e', 'l', 'l', 'o', ' ', 'f', 'r', 'o', 'm', ' ',
	'H', 'a', 'r', 'e', '!', '\r', '\n', 0];

export @symbol("efi_main") fn efi_main(image: *opaque, st: *system_table) u64 = {
	st.con_out.output_string(st.con_out, &hello[0]);
	return 0;
};
