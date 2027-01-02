//! The bundled library: the part of Zig's `std` that small programs use, with the same names. The
//! analysis parses each file when the program first needs it.

pub const ArrayList = array_list.ArrayList;
pub const ArrayListUnmanaged = ArrayList;
pub const Io = @import("Io.zig");
pub const Random = @import("Random.zig");
pub const StringHashMap = hash_map.StringHashMap;
pub const Target = @import("Target.zig");

pub const array_list = @import("array_list.zig");
pub const ascii = @import("ascii.zig");
pub const builtin = lang;
pub const c = @import("c.zig");
pub const crypto = @import("crypto.zig");
pub const debug = @import("debug.zig");
pub const fmt = @import("fmt.zig");
pub const fs = @import("fs.zig");
pub const hash_map = @import("hash_map.zig");
pub const heap = @import("heap.zig");
pub const io = Io;
pub const lang = @import("lang.zig");
pub const log = @import("log.zig");
pub const math = @import("math.zig");
pub const mem = @import("mem.zig");
pub const meta = @import("meta.zig");
pub const os = @import("os.zig");
pub const process = @import("process.zig");
pub const sort = @import("sort.zig");
pub const start = @import("start.zig");
pub const testing = @import("testing.zig");
pub const time = @import("time.zig");
pub const unicode = @import("unicode.zig");
pub const zig = @import("zig.zig");
