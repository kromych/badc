use core::fmt::Write;

/// Append `s` as a JSON string literal (including surrounding quotes).
pub fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

pub struct JsonObj {
    buf: String,
    first: bool,
}

impl JsonObj {
    pub fn new() -> Self {
        Self {
            buf: String::from("{"),
            first: true,
        }
    }

    fn sep(&mut self, key: &str) {
        if !self.first {
            self.buf.push(',');
        }
        self.first = false;
        push_json_str(&mut self.buf, key);
        self.buf.push(':');
    }

    pub fn bool(&mut self, key: &str, v: bool) {
        self.sep(key);
        self.buf.push_str(if v { "true" } else { "false" });
    }

    pub fn str(&mut self, key: &str, v: &str) {
        self.sep(key);
        push_json_str(&mut self.buf, v);
    }

    pub fn opt_i64(&mut self, key: &str, v: Option<i64>) {
        self.sep(key);
        match v {
            Some(n) => {
                let _ = write!(self.buf, "{n}");
            }
            None => self.buf.push_str("null"),
        }
    }

    pub fn u64(&mut self, key: &str, v: u64) {
        self.sep(key);
        let _ = write!(self.buf, "{v}");
    }

    pub fn u32(&mut self, key: &str, v: u32) {
        self.sep(key);
        let _ = write!(self.buf, "{v}");
    }

    pub fn opt_u32(&mut self, key: &str, v: Option<u32>) {
        self.sep(key);
        match v {
            Some(n) => {
                let _ = write!(self.buf, "{n}");
            }
            None => self.buf.push_str("null"),
        }
    }

    pub fn opt_usize(&mut self, key: &str, v: Option<usize>) {
        self.sep(key);
        match v {
            Some(n) => {
                let _ = write!(self.buf, "{n}");
            }
            None => self.buf.push_str("null"),
        }
    }

    pub fn usize(&mut self, key: &str, v: usize) {
        self.sep(key);
        let _ = write!(self.buf, "{v}");
    }

    pub fn f64(&mut self, key: &str, v: f64) {
        self.sep(key);
        if v.is_finite() {
            let _ = write!(self.buf, "{v:.3}");
        } else {
            self.buf.push('0');
        }
    }

    pub fn raw(&mut self, key: &str, raw_json: &str) {
        self.sep(key);
        self.buf.push_str(raw_json);
    }

    pub fn finish(mut self) -> String {
        self.buf.push('}');
        self.buf
    }
}
