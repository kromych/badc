pub fn utf8ByteSequenceLength(first_byte: u8) !u3 {
    if (first_byte < 0x80) return 1;
    if ((first_byte & 0xe0) == 0xc0) return 2;
    if ((first_byte & 0xf0) == 0xe0) return 3;
    if ((first_byte & 0xf8) == 0xf0) return 4;
    return error.Utf8InvalidStartByte;
}

pub fn utf8CodepointSequenceLength(cp: u21) !u3 {
    if (cp < 0x80) return 1;
    if (cp < 0x800) return 2;
    if (cp < 0x10000) return 3;
    if (cp < 0x110000) return 4;
    return error.CodepointTooLarge;
}

const Utf8DecodeError = error{
    Utf8ExpectedContinuation,
    Utf8OverlongEncoding,
    Utf8EncodesSurrogateHalf,
    Utf8CodepointTooLarge,
};

/// The code point of `bytes`, whose length is that of its sequence.
pub fn utf8Decode(bytes: []const u8) Utf8DecodeError!u21 {
    if (bytes.len == 1) return bytes[0];
    const least: u21, const lead_mask: u8 = switch (bytes.len) {
        2 => .{ 0x80, 0x1f },
        3 => .{ 0x800, 0x0f },
        4 => .{ 0x10000, 0x07 },
        else => unreachable,
    };
    var cp: u21 = bytes[0] & lead_mask;
    for (bytes[1..]) |b| {
        if (b & 0xc0 != 0x80) return error.Utf8ExpectedContinuation;
        cp = (cp << 6) | (b & 0x3f);
    }
    if (cp < least) return error.Utf8OverlongEncoding;
    if (cp >= 0xd800 and cp <= 0xdfff) return error.Utf8EncodesSurrogateHalf;
    if (cp > 0x10ffff) return error.Utf8CodepointTooLarge;
    return cp;
}

pub fn utf8Encode(cp: u21, out: []u8) error{ Utf8CannotEncodeSurrogateHalf, CodepointTooLarge }!u3 {
    const len = try utf8CodepointSequenceLength(cp);
    if (cp >= 0xd800 and cp <= 0xdfff) return error.Utf8CannotEncodeSurrogateHalf;
    if (len == 1) {
        out[0] = @intCast(cp);
    } else if (len == 2) {
        out[0] = @intCast(0xc0 | (cp >> 6));
        out[1] = @intCast(0x80 | (cp & 0x3f));
    } else if (len == 3) {
        out[0] = @intCast(0xe0 | (cp >> 12));
        out[1] = @intCast(0x80 | ((cp >> 6) & 0x3f));
        out[2] = @intCast(0x80 | (cp & 0x3f));
    } else {
        out[0] = @intCast(0xf0 | (cp >> 18));
        out[1] = @intCast(0x80 | ((cp >> 12) & 0x3f));
        out[2] = @intCast(0x80 | ((cp >> 6) & 0x3f));
        out[3] = @intCast(0x80 | (cp & 0x3f));
    }
    return len;
}

pub fn utf8ValidateSlice(input: []const u8) bool {
    var i: usize = 0;
    while (i < input.len) {
        const len = utf8ByteSequenceLength(input[i]) catch return false;
        if (i + len > input.len) return false;
        _ = utf8Decode(input[i..][0..len]) catch return false;
        i += len;
    }
    return true;
}

pub fn utf8CountCodepoints(s: []const u8) !usize {
    var n: usize = 0;
    var i: usize = 0;
    while (i < s.len) {
        const len = try utf8ByteSequenceLength(s[i]);
        if (i + len > s.len) return error.TruncatedInput;
        i += len;
        n += 1;
    }
    return n;
}

pub const Utf8Iterator = struct {
    bytes: []const u8,
    i: usize,

    pub fn nextCodepointSlice(it: *Utf8Iterator) ?[]const u8 {
        if (it.i >= it.bytes.len) return null;
        const len = utf8ByteSequenceLength(it.bytes[it.i]) catch 1;
        const end = @min(it.i + len, it.bytes.len);
        const s = it.bytes[it.i..end];
        it.i = end;
        return s;
    }

    pub fn nextCodepoint(it: *Utf8Iterator) ?u21 {
        const slice = it.nextCodepointSlice() orelse return null;
        return utf8Decode(slice) catch null;
    }
};

pub const Utf8View = struct {
    bytes: []const u8,

    pub fn init(s: []const u8) !Utf8View {
        if (!utf8ValidateSlice(s)) return error.InvalidUtf8;
        return .{ .bytes = s };
    }

    pub fn initUnchecked(s: []const u8) Utf8View {
        return .{ .bytes = s };
    }

    pub fn iterator(s: Utf8View) Utf8Iterator {
        return .{ .bytes = s.bytes, .i = 0 };
    }
};
