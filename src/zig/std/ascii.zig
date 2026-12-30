pub const whitespace = [_]u8{ ' ', '\t', '\n', '\r', 0x0b, 0x0c };

pub fn isAscii(ch: u8) bool {
    return ch < 128;
}

pub fn isDigit(ch: u8) bool {
    return ch >= '0' and ch <= '9';
}

pub fn isHex(ch: u8) bool {
    return isDigit(ch) or (ch >= 'a' and ch <= 'f') or (ch >= 'A' and ch <= 'F');
}

pub fn isLower(ch: u8) bool {
    return ch >= 'a' and ch <= 'z';
}

pub fn isUpper(ch: u8) bool {
    return ch >= 'A' and ch <= 'Z';
}

pub fn isAlphabetic(ch: u8) bool {
    return isLower(ch) or isUpper(ch);
}

pub fn isAlphanumeric(ch: u8) bool {
    return isAlphabetic(ch) or isDigit(ch);
}

pub fn isWhitespace(ch: u8) bool {
    return ch == ' ' or ch == '\t' or ch == '\n' or ch == '\r' or ch == 0x0b or ch == 0x0c;
}

pub fn isControl(ch: u8) bool {
    return ch < 0x20 or ch == 0x7f;
}

pub fn isPrint(ch: u8) bool {
    return ch >= 0x20 and ch <= 0x7e;
}

pub fn toLower(ch: u8) u8 {
    if (isUpper(ch)) return ch + 32;
    return ch;
}

pub fn toUpper(ch: u8) u8 {
    if (isLower(ch)) return ch - 32;
    return ch;
}

pub fn eqlIgnoreCase(a: []const u8, b: []const u8) bool {
    if (a.len != b.len) return false;
    var i: usize = 0;
    while (i < a.len) : (i += 1) {
        if (toLower(a[i]) != toLower(b[i])) return false;
    }
    return true;
}

pub fn startsWithIgnoreCase(haystack: []const u8, needle: []const u8) bool {
    if (needle.len > haystack.len) return false;
    return eqlIgnoreCase(haystack[0..needle.len], needle);
}

pub fn endsWithIgnoreCase(haystack: []const u8, needle: []const u8) bool {
    if (needle.len > haystack.len) return false;
    return eqlIgnoreCase(haystack[haystack.len - needle.len ..], needle);
}
