//! On-demand bundled C3 standard-library modules (`std::io`, `std::math`,
//! `std::core::mem`, `std::collections::list`, `std::sort`, `std::os`).

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::ModuleFile;
use super::parser::parse;
use super::sema::SourceUnit;

const STD_IO_SRC: &str = r#"
module std::io;

extern fn int printf(char* fmt, ...);
extern fn int putchar(int c);
extern fn int puts(char* s);
extern fn int fflush(void* stream);
extern fn void* fopen(char* path, char* mode);
extern fn int fclose(void* f);
extern fn usz fread(void* ptr, usz size, usz nmemb, void* f);
extern fn usz fwrite(void* ptr, usz size, usz nmemb, void* f);

fn void print(String s) {
    for (usz i = 0; i < s.len; i++) {
        putchar((int)s.ptr[i]);
    }
}

fn void printn(String s) {
    print(s);
    putchar(10);
}

fn void printfn(String fmt, any... args) {
    usz arg_i = 0;
    usz i = 0;
    while (i < fmt.len) {
        char c = fmt.ptr[i];
        if (c != '%' || i + 1 >= fmt.len) {
            putchar((int)c);
            i++;
            continue;
        }
        if (fmt.ptr[i + 1] == '%') {
            putchar('%');
            i += 2;
            continue;
        }
        usz start = i;
        i++;
        while (i < fmt.len) {
            char ch = fmt.ptr[i];
            if (ch == '-' || ch == '+' || ch == ' ' || ch == '#' || ch == '0'
                || ch == '.' || (ch >= '0' && ch <= '9')) {
                i++;
            } else {
                break;
            }
        }
        usz prefix_end = i;
        while (i < fmt.len && (fmt.ptr[i] == 'l' || fmt.ptr[i] == 'h' || fmt.ptr[i] == 'z')) {
            i++;
        }
        if (i >= fmt.len) {
            for (usz k = start; k < fmt.len; k++) putchar((int)fmt.ptr[k]);
            break;
        }
        char conv = fmt.ptr[i];
        i++;
        if (arg_i >= args.len) {
            for (usz k = start; k < i; k++) putchar((int)fmt.ptr[k]);
            continue;
        }
        any arg = args[arg_i];
        arg_i++;
        char[32] spec;
        usz sp = 0;
        for (usz k = start; k < prefix_end && sp < 26; k++) {
            spec[sp++] = fmt.ptr[k];
        }
        if (conv == 's') {
            if (arg.ptr == null) {
                spec[sp++] = 's';
                spec[sp] = 0;
                printf(&spec[0], "(null)");
            } else if (arg.type == String.typeid) {
                String* sv = (String*)arg.ptr;
                if (sp == 1) {
                    print(*sv);
                } else {
                    // Check for explicit `.N` precision in spec and clamp `sv.len` to it.
                    usz out_len = sv.len;
                    usz dot_pos = sp;
                    for (usz k = 1; k < sp; k++) {
                        if (spec[k] == '.') {
                            dot_pos = k;
                            usz prec = 0;
                            for (usz j = k + 1; j < sp; j++) {
                                if (spec[j] >= '0' && spec[j] <= '9') {
                                    prec = prec * 10 + (usz)(spec[j] - '0');
                                }
                            }
                            if (prec < out_len) out_len = prec;
                            break;
                        }
                    }
                    sp = dot_pos;
                    spec[sp++] = '.';
                    spec[sp++] = '*';
                    spec[sp++] = 's';
                    spec[sp] = 0;
                    printf(&spec[0], (int)out_len, sv.ptr);
                }
            } else {
                spec[sp++] = 's';
                spec[sp] = 0;
                printf(&spec[0], (char*)arg.ptr);
            }
        } else if (conv == 'd' || conv == 'i') {
            long val = 0;
            if (arg.ptr != null) {
                if (arg.type == int.typeid) { val = (long)(*(int*)arg.ptr); }
                else if (arg.type == long.typeid) { val = *(long*)arg.ptr; }
                else if (arg.type == short.typeid) { val = (long)(*(short*)arg.ptr); }
                else if (arg.type == ichar.typeid) { val = (long)(*(ichar*)arg.ptr); }
                else if (arg.type == char.typeid) { val = (long)(*(char*)arg.ptr); }
                else if (arg.type == uint.typeid) { val = (long)(*(uint*)arg.ptr); }
                else if (arg.type == ulong.typeid) { val = (long)(*(ulong*)arg.ptr); }
                else if (arg.type == ushort.typeid) { val = (long)(*(ushort*)arg.ptr); }
                else if (arg.type == bool.typeid) { val = *(bool*)arg.ptr ? 1L : 0L; }
                else { val = (long)(*(int*)arg.ptr); }
            }
            spec[sp++] = 'l';
            spec[sp++] = 'l';
            spec[sp++] = conv;
            spec[sp] = 0;
            printf(&spec[0], val);
        } else if (conv == 'u' || conv == 'x' || conv == 'X' || conv == 'o') {
            ulong val = 0;
            if (arg.ptr != null) {
                if (arg.type == uint.typeid) { val = (ulong)(*(uint*)arg.ptr); }
                else if (arg.type == ulong.typeid) { val = *(ulong*)arg.ptr; }
                else if (arg.type == int.typeid) { val = (ulong)(uint)(*(int*)arg.ptr); }
                else if (arg.type == long.typeid) { val = (ulong)(*(long*)arg.ptr); }
                else if (arg.type == ushort.typeid) { val = (ulong)(*(ushort*)arg.ptr); }
                else if (arg.type == short.typeid) { val = (ulong)(ushort)(*(short*)arg.ptr); }
                else if (arg.type == char.typeid) { val = (ulong)(*(char*)arg.ptr); }
                else if (arg.type == ichar.typeid) { val = (ulong)(char)(*(ichar*)arg.ptr); }
                else if (arg.type == bool.typeid) { val = *(bool*)arg.ptr ? 1UL : 0UL; }
                else { val = (ulong)(*(uint*)arg.ptr); }
            }
            spec[sp++] = 'l';
            spec[sp++] = 'l';
            spec[sp++] = conv;
            spec[sp] = 0;
            printf(&spec[0], val);
        } else if (conv == 'f' || conv == 'F' || conv == 'e' || conv == 'E' || conv == 'g' || conv == 'G') {
            double val = 0.0;
            if (arg.ptr != null) {
                if (arg.type == double.typeid) { val = *(double*)arg.ptr; }
                else if (arg.type == float.typeid) { val = (double)(*(float*)arg.ptr); }
                else if (arg.type == int.typeid) { val = (double)(*(int*)arg.ptr); }
                else if (arg.type == long.typeid) { val = (double)(*(long*)arg.ptr); }
            }
            spec[sp++] = conv;
            spec[sp] = 0;
            printf(&spec[0], val);
        } else if (conv == 'c') {
            int chv = 0;
            if (arg.ptr != null) {
                if (arg.type == char.typeid) { chv = (int)(*(char*)arg.ptr); }
                else if (arg.type == ichar.typeid) { chv = (int)(*(ichar*)arg.ptr); }
                else if (arg.type == short.typeid) { chv = (int)(*(short*)arg.ptr); }
                else if (arg.type == ushort.typeid) { chv = (int)(*(ushort*)arg.ptr); }
                else if (arg.type == long.typeid) { chv = (int)(*(long*)arg.ptr); }
                else if (arg.type == ulong.typeid) { chv = (int)(*(ulong*)arg.ptr); }
                else { chv = *(int*)arg.ptr; }
            }
            putchar(chv);
        } else if (conv == 'b') {
            bool bv = false;
            if (arg.ptr != null) {
                if (arg.type == bool.typeid) { bv = *(bool*)arg.ptr; }
                else if (arg.type == int.typeid || arg.type == uint.typeid) { bv = *(int*)arg.ptr != 0; }
                else if (arg.type == long.typeid || arg.type == ulong.typeid) { bv = *(long*)arg.ptr != 0; }
                else if (arg.type == short.typeid || arg.type == ushort.typeid) { bv = *(short*)arg.ptr != 0; }
                else if (arg.type == char.typeid || arg.type == ichar.typeid) { bv = *(char*)arg.ptr != 0; }
                else { bv = *(bool*)arg.ptr; }
            }
            print(bv ? "true" : "false");
        } else if (conv == 'p') {
            spec[sp++] = 'p';
            spec[sp] = 0;
            printf(&spec[0], arg.ptr);
        } else {
            for (usz k = start; k < i; k++) putchar((int)fmt.ptr[k]);
        }
    }
    putchar(10);
}

fn void print_int(long v) {
    printf("%lld", v);
}

fn void println_int(long v) {
    printf("%lld\n", v);
}

fn void print_double(double v) {
    printf("%.6f", v);
}

fn void println_double(double v) {
    printf("%.6f\n", v);
}
"#;

const STD_CORE_MEM_SRC: &str = r#"
module std::core::mem;

extern fn void* malloc(usz size);
extern fn void* calloc(usz nmemb, usz size);
extern fn void* realloc(void* ptr, usz size);
extern fn void free(void* ptr);
extern fn void* memcpy(void* dst, void* src, usz n);
extern fn void* memmove(void* dst, void* src, usz n);
extern fn void* memset(void* dst, int c, usz n);
extern fn int memcmp(void* a, void* b, usz n);

fn void* alloc(usz size) => malloc(size);
fn void* zero_alloc(usz size) => calloc(1, size);
fn void copy(void* dst, void* src, usz len) { memcpy(dst, src, len); }
fn void move(void* dst, void* src, usz len) { memmove(dst, src, len); }
fn void set(void* dst, char val, usz len) { memset(dst, (int)val, len); }
fn void clear(void* dst, usz len) { memset(dst, 0, len); }
fn bool equals(void* a, void* b, usz len) => memcmp(a, b, len) == 0;
"#;

const STD_MATH_SRC: &str = r#"
module std::math;

const double PI = 3.14159265358979323846;
const double TAU = 6.28318530717958647692;
const double E = 2.71828182845904523536;

extern fn double sin(double x);
extern fn double cos(double x);
extern fn double tan(double x);
extern fn double asin(double x);
extern fn double acos(double x);
extern fn double atan(double x);
extern fn double atan2(double y, double x);
extern fn double sinh(double x);
extern fn double cosh(double x);
extern fn double tanh(double x);
extern fn double exp(double x);
extern fn double log(double x);
extern fn double log2(double x);
extern fn double log10(double x);
extern fn double pow(double x, double y);
extern fn double fmod(double x, double y);

fn double sqrt(double x) => $$sqrt(x);
fn double abs(double x) => $$abs(x);
fn double floor(double x) => $$floor(x);
fn double ceil(double x) => $$ceil(x);
fn double trunc(double x) => $$trunc(x);
fn double round(double x) => $$round(x);
fn double exp10(double x) => pow(10.0, x);
fn double min(double a, double b) => a < b ? a : b;
fn double max(double a, double b) => a > b ? a : b;
fn double clamp(double x, double lo, double hi) => x < lo ? lo : (x > hi ? hi : x);
"#;

const STD_SORT_SRC: &str = r#"
module std::sort;

fn void quicksort_int_range(int* a, isz lo, isz hi) {
    if (lo >= hi) return;
    int pivot = a[(lo + hi) / 2];
    isz i = lo;
    isz j = hi;
    while (i <= j) {
        while (a[i] < pivot) i++;
        while (a[j] > pivot) j--;
        if (i <= j) {
            int tmp = a[i];
            a[i] = a[j];
            a[j] = tmp;
            i++;
            j--;
        }
    }
    if (lo < j) quicksort_int_range(a, lo, j);
    if (i < hi) quicksort_int_range(a, i, hi);
}

fn void quicksort_ints(int[] slice) {
    if (slice.len <= 1) return;
    quicksort_int_range(slice.ptr, 0, (isz)slice.len - 1);
}
"#;

const STD_OS_SRC: &str = r#"
module std::os;

extern fn void exit(int code) @noreturn;
extern fn void abort() @noreturn;
extern fn char* getenv(char* name);
"#;

const STD_LIST_SRC: &str = r#"
module std::collections::list{Type};

extern fn void* realloc(void* ptr, usz size);
extern fn void free(void* ptr);

struct List {
    usz size;
    usz capacity;
    Type* entries;
}

fn void List.init(&self, usz initial_cap = 8) {
    self.size = 0;
    self.capacity = initial_cap;
    self.entries = (Type*)realloc(null, initial_cap * Type.sizeof);
}

fn void List.free(&self) {
    if (self.entries != null) {
        free(self.entries);
    }
    self.entries = null;
    self.size = 0;
    self.capacity = 0;
}

fn void List.push(&self, Type elem) {
    if (self.size >= self.capacity) {
        usz new_cap = self.capacity == 0 ? 8 : self.capacity * 2;
        self.entries = (Type*)realloc(self.entries, new_cap * Type.sizeof);
        self.capacity = new_cap;
    }
    self.entries[self.size] = elem;
    self.size++;
}

fn Type List.pop(&self) {
    self.size--;
    return self.entries[self.size];
}

fn Type* List.get_ref(&self, usz idx) @operator(&[]) => &self.entries[idx];
fn Type List.get(&self, usz idx) @operator([]) => self.entries[idx];
fn void List.set(&self, usz idx, Type elem) @operator([]=) { self.entries[idx] = elem; }
fn usz List.len(&self) @operator(len) => self.size;
fn void List.clear(&self) { self.size = 0; }
fn Type[] List.array_view(&self) => self.entries[0:self.size];
"#;

const STD_DSTRING_SRC: &str = r#"
module std::core::dstring;

extern fn void* realloc(void* ptr, usz size);
extern fn void free(void* ptr);
extern fn void* memcpy(void* dst, void* src, usz n);
extern fn usz strlen(char* s);

struct DString {
    usz size;
    usz capacity;
    char* data;
}

fn void DString.init(&self, usz initial_cap = 32) {
    usz cap = initial_cap < 16 ? 16 : initial_cap;
    self.data = (char*)realloc(null, cap);
    self.size = 0;
    self.capacity = cap;
    self.data[0] = 0;
}

fn void DString.free(&self) {
    if (self.data != null) {
        free(self.data);
    }
    self.data = null;
    self.size = 0;
    self.capacity = 0;
}

fn void DString.reserve(&self, usz extra) {
    usz needed = self.size + extra + 1;
    if (needed <= self.capacity) return;
    usz new_cap = self.capacity == 0 ? 32 : self.capacity * 2;
    while (new_cap < needed) {
        new_cap *= 2;
    }
    self.data = (char*)realloc(self.data, new_cap);
    self.capacity = new_cap;
}

fn void DString.append_char(&self, char c) {
    self.reserve(1);
    self.data[self.size] = c;
    self.size++;
    self.data[self.size] = 0;
}

fn void DString.append_str(&self, String s) {
    if (s.len == 0) return;
    self.reserve(s.len);
    memcpy(self.data + self.size, s.ptr, s.len);
    self.size += s.len;
    self.data[self.size] = 0;
}

fn void DString.append_cstr(&self, char* s) {
    if (s == null) return;
    usz n = strlen(s);
    if (n == 0) return;
    self.reserve(n);
    memcpy(self.data + self.size, s, n);
    self.size += n;
    self.data[self.size] = 0;
}

fn String DString.str_view(&self) => self.data[0:self.size];
fn char* DString.zstr_view(&self) => self.data;
fn usz DString.len(&self) @operator(len) => self.size;
fn char DString.char_at(&self, usz idx) @operator([]) => self.data[idx];
fn void DString.clear(&self) {
    self.size = 0;
    if (self.data != null) self.data[0] = 0;
}
"#;

const STD_MAP_SRC: &str = r#"
module std::collections::map{Key, Value};

extern fn void* calloc(usz nmemb, usz size);
extern fn void free(void* ptr);
extern fn int memcmp(void* a, void* b, usz n);

faultdef NOT_FOUND;

struct Entry {
    Key key;
    Value value;
    char state; // 0 = empty, 1 = occupied, 2 = tombstone
}

struct HashMap {
    usz count;
    usz tombstones;
    usz capacity;
    Entry* table;
}

fn ulong hash_key(Key k) {
    $if (Key.typeid == String.typeid):
        ulong h = 14695981039346656037UL;
        for (usz i = 0; i < k.len; i++) {
            h ^= (ulong)k.ptr[i];
            h *= 1099511628211UL;
        }
        return h;
    $else
        char* p = (char*)&k;
        ulong h = 14695981039346656037UL;
        for (usz i = 0; i < Key.sizeof; i++) {
            h ^= (ulong)p[i];
            h *= 1099511628211UL;
        }
        return h;
    $endif
}

fn bool keys_equal(Key a, Key b) {
    $if (Key.typeid == String.typeid):
        return a == b;
    $else
        return memcmp(&a, &b, Key.sizeof) == 0;
    $endif
}

fn void HashMap.init(&self, usz initial_cap = 16) {
    usz cap = 16;
    while (cap < initial_cap) cap *= 2;
    self.table = (Entry*)calloc(cap, Entry.sizeof);
    self.count = 0;
    self.tombstones = 0;
    self.capacity = cap;
}

fn void HashMap.free(&self) {
    if (self.table != null) {
        free(self.table);
    }
    self.table = null;
    self.count = 0;
    self.tombstones = 0;
    self.capacity = 0;
}

fn void HashMap.rehash(&self, usz new_cap) {
    Entry* old_table = self.table;
    usz old_cap = self.capacity;
    self.table = (Entry*)calloc(new_cap, Entry.sizeof);
    self.capacity = new_cap;
    self.count = 0;
    self.tombstones = 0;
    if (old_table != null) {
        for (usz i = 0; i < old_cap; i++) {
            if (old_table[i].state == 1) {
                self.set(old_table[i].key, old_table[i].value);
            }
        }
        free(old_table);
    }
}

fn void HashMap.set(&self, Key key, Value val) {
    if (self.capacity == 0) {
        self.init(16);
    } else if ((self.count + self.tombstones + 1) * 10 >= self.capacity * 7) {
        usz next_cap = (self.count + 1) * 10 >= self.capacity * 7 ? self.capacity * 2 : self.capacity;
        self.rehash(next_cap);
    }
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    usz first_tomb = self.capacity;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) {
            usz dst = first_tomb < self.capacity ? first_tomb : idx;
            if (first_tomb < self.capacity && self.tombstones > 0) {
                self.tombstones--;
            }
            self.table[dst].key = key;
            self.table[dst].value = val;
            self.table[dst].state = 1;
            self.count++;
            return;
        }
        if (e.state == 1 && keys_equal(e.key, key)) {
            e.value = val;
            return;
        }
        if (e.state == 2 && first_tomb == self.capacity) {
            first_tomb = idx;
        }
        idx = (idx + 1) & mask;
    }
    if (first_tomb < self.capacity) {
        if (self.tombstones > 0) self.tombstones--;
        self.table[first_tomb].key = key;
        self.table[first_tomb].value = val;
        self.table[first_tomb].state = 1;
        self.count++;
    }
}

fn Value? HashMap.get(&self, Key key) {
    if (self.capacity == 0) return NOT_FOUND?;
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) return NOT_FOUND?;
        if (e.state == 1 && keys_equal(e.key, key)) return e.value;
        idx = (idx + 1) & mask;
    }
    return NOT_FOUND?;
}

fn bool HashMap.has_key(&self, Key key) {
    if (self.capacity == 0) return false;
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) return false;
        if (e.state == 1 && keys_equal(e.key, key)) return true;
        idx = (idx + 1) & mask;
    }
    return false;
}

fn bool HashMap.remove(&self, Key key) {
    if (self.capacity == 0) return false;
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) return false;
        if (e.state == 1 && keys_equal(e.key, key)) {
            e.state = 2;
            self.count--;
            self.tombstones++;
            return true;
        }
        idx = (idx + 1) & mask;
    }
    return false;
}

fn usz HashMap.len(&self) @operator(len) => self.count;
fn bool HashMap.is_empty(&self) => self.count == 0;
fn void HashMap.clear(&self) {
    for (usz i = 0; i < self.capacity; i++) {
        self.table[i].state = 0;
    }
    self.count = 0;
    self.tombstones = 0;
}
"#;

const STD_IO_FILE_SRC: &str = r#"
module std::io::file;

extern fn void* fopen(char* path, char* mode);
extern fn int fclose(void* f);
extern fn usz fread(void* ptr, usz size, usz nmemb, void* f);
extern fn usz fwrite(void* ptr, usz size, usz nmemb, void* f);
extern fn int fseek(void* f, long offset, int whence);
extern fn long ftell(void* f);
extern fn void* malloc(usz size);

faultdef IO_ERROR;

struct File {
    void* handle;
}

fn File? open(char* path, char* mode) {
    void* h = fopen(path, mode);
    if (h == null) return IO_ERROR?;
    File f = { h };
    return f;
}

fn void File.close(&self) {
    if (self.handle != null) {
        fclose(self.handle);
        self.handle = null;
    }
}

fn usz File.write(&self, char[] data) {
    if (self.handle == null || data.len == 0) return 0;
    return fwrite(data.ptr, 1, data.len, self.handle);
}

fn usz File.read(&self, char[] buf) {
    if (self.handle == null || buf.len == 0) return 0;
    return fread(buf.ptr, 1, buf.len, self.handle);
}

fn void? save(char* path, char[] data) {
    File f = open(path, "wb")!;
    defer f.close();
    if (data.len > 0) {
        usz n = f.write(data);
        if (n != data.len) return IO_ERROR?;
    }
}

fn char[]? load_new(char* path) {
    File f = open(path, "rb")!;
    defer f.close();
    fseek(f.handle, 0, 2); // SEEK_END
    long flen = ftell(f.handle);
    if (flen < 0) return IO_ERROR?;
    fseek(f.handle, 0, 0); // SEEK_SET
    usz n = (usz)flen;
    char* buf = (char*)malloc(n + 1);
    if (buf == null) return IO_ERROR?;
    usz got = n > 0 ? fread(buf, 1, n, f.handle) : 0;
    buf[got] = 0;
    return buf[0:got];
}
"#;

const BUNDLED_MODULES: &[(&str, &str)] = &[
    ("std::io", STD_IO_SRC),
    ("std::io::file", STD_IO_FILE_SRC),
    ("std::core::mem", STD_CORE_MEM_SRC),
    ("std::core::dstring", STD_DSTRING_SRC),
    ("std::math", STD_MATH_SRC),
    ("std::sort", STD_SORT_SRC),
    ("std::os", STD_OS_SRC),
    ("std::collections::list", STD_LIST_SRC),
    ("std::collections::map", STD_MAP_SRC),
];

pub fn is_stdlib_module(name: &str) -> bool {
    BUNDLED_MODULES.iter().any(|&(m, _)| m == name)
}

pub fn collect_unit_imports(file: &ModuleFile) -> Vec<String> {
    let mut out = Vec::new();
    for sec in &file.sections {
        for imp in &sec.imports {
            out.push(imp.path.join("::"));
        }
    }
    out
}

/// Collect literal file paths referenced by `$embed("...")` in a parsed file.
pub fn collect_unit_embeds(file: &ModuleFile) -> Vec<String> {
    let mut out = Vec::new();
    for sec in &file.sections {
        for decl in &sec.decls {
            collect_decl_embeds(decl, &mut out);
        }
    }
    out
}

fn collect_decl_embeds(decl: &super::ast::TopDecl, out: &mut Vec<String>) {
    use super::ast::{FnBody, TopDecl};
    match decl {
        TopDecl::GlobalVar(v) => {
            if let Some(e) = &v.init {
                collect_expr_embeds(e, out);
            }
        }
        TopDecl::Const(c) => collect_expr_embeds(&c.value, out),
        TopDecl::Fn(f) => match &f.body {
            Some(FnBody::Block(stmts, _)) => stmts.iter().for_each(|s| collect_stmt_embeds(s, out)),
            Some(FnBody::Expr(e)) => collect_expr_embeds(e, out),
            None => {}
        },
        TopDecl::Macro(m) => match &m.body {
            FnBody::Block(stmts, _) => stmts.iter().for_each(|s| collect_stmt_embeds(s, out)),
            FnBody::Expr(e) => collect_expr_embeds(e, out),
        },
        TopDecl::CtIf(ci) => {
            collect_expr_embeds(&ci.cond, out);
            ci.then_decls
                .iter()
                .for_each(|d| collect_decl_embeds(d, out));
            ci.else_decls
                .iter()
                .for_each(|d| collect_decl_embeds(d, out));
        }
        _ => {}
    }
}

fn collect_stmt_embeds(stmt: &super::ast::Stmt, out: &mut Vec<String>) {
    use super::ast::{IfCond, StmtKind};
    match &stmt.kind {
        StmtKind::Block(stmts) => stmts.iter().for_each(|s| collect_stmt_embeds(s, out)),
        StmtKind::VarDecl(v) => {
            if let Some(e) = &v.init {
                collect_expr_embeds(e, out);
            }
        }
        StmtKind::MultiVarDecl(vs) => {
            for v in vs {
                if let Some(e) = &v.init {
                    collect_expr_embeds(e, out);
                }
            }
        }
        StmtKind::Expr(e) | StmtKind::CtEcho(e) | StmtKind::CtError(e) => {
            collect_expr_embeds(e, out)
        }
        StmtKind::Return(Some(e)) => collect_expr_embeds(e, out),
        StmtKind::If {
            cond,
            then_br,
            else_br,
            ..
        } => {
            match cond {
                IfCond::Expr(e)
                | IfCond::VarBind { expr: e, .. }
                | IfCond::TryBind { expr: e, .. }
                | IfCond::CatchBind { expr: e, .. } => {
                    collect_expr_embeds(e, out);
                }
            }
            collect_stmt_embeds(then_br, out);
            if let Some(eb) = else_br {
                collect_stmt_embeds(eb, out);
            }
        }
        StmtKind::While { cond, body, .. } => {
            let (IfCond::Expr(e)
            | IfCond::VarBind { expr: e, .. }
            | IfCond::TryBind { expr: e, .. }
            | IfCond::CatchBind { expr: e, .. }) = cond;
            collect_expr_embeds(e, out);
            collect_stmt_embeds(body, out);
        }
        StmtKind::DoWhile { body, cond, .. } => {
            collect_stmt_embeds(body, out);
            if let Some(c) = cond {
                collect_expr_embeds(c, out);
            }
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
            ..
        } => {
            if let Some(i) = init {
                collect_stmt_embeds(i, out);
            }
            if let Some(c) = cond {
                collect_expr_embeds(c, out);
            }
            if let Some(s) = step {
                collect_expr_embeds(s, out);
            }
            collect_stmt_embeds(body, out);
        }
        StmtKind::Foreach {
            collection, body, ..
        } => {
            collect_expr_embeds(collection, out);
            collect_stmt_embeds(body, out);
        }
        StmtKind::Switch { expr, cases, .. } => {
            if let Some(e) = expr {
                collect_expr_embeds(e, out);
            }
            for c in cases {
                c.stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
            }
        }
        StmtKind::Defer { body, .. } => collect_stmt_embeds(body, out),
        StmtKind::Assert { cond, .. } | StmtKind::CtAssert { cond, .. } => {
            collect_expr_embeds(cond, out);
        }
        StmtKind::CtIf {
            cond,
            then_stmts,
            else_stmts,
        } => {
            collect_expr_embeds(cond, out);
            then_stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
            else_stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
        }
        StmtKind::CtFor { body, .. } | StmtKind::CtForeach { body, .. } => {
            body.iter().for_each(|s| collect_stmt_embeds(s, out));
        }
        StmtKind::CtSwitch { cases, default, .. } => {
            for (_, stmts) in cases {
                stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
            }
            default.iter().for_each(|s| collect_stmt_embeds(s, out));
        }
        _ => {}
    }
}

fn collect_expr_embeds(expr: &super::ast::Expr, out: &mut Vec<String>) {
    use super::ast::ExprKind;
    match &expr.kind {
        ExprKind::CtEmbed(p) => {
            if let ExprKind::StringLit(b) = &p.kind
                && let Ok(s) = core::str::from_utf8(b)
            {
                out.push(String::from(s));
            }
        }
        ExprKind::Unary { expr: e, .. }
        | ExprKind::Try(e)
        | ExprKind::Catch(e)
        | ExprKind::Rethrow(e)
        | ExprKind::ForceUnwrap(e)
        | ExprKind::OptionalFault(e)
        | ExprKind::Cast { expr: e, .. }
        | ExprKind::Field { base: e, .. }
        | ExprKind::Lengthof(e) => collect_expr_embeds(e, out),
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs, .. }
        | ExprKind::Elvis { lhs, rhs }
        | ExprKind::OptionalOr { lhs, rhs } => {
            collect_expr_embeds(lhs, out);
            collect_expr_embeds(rhs, out);
        }
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        }
        | ExprKind::CtTernary {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_expr_embeds(cond, out);
            collect_expr_embeds(then_expr, out);
            collect_expr_embeds(else_expr, out);
        }
        ExprKind::Call {
            callee,
            args,
            trailing_body,
        } => {
            collect_expr_embeds(callee, out);
            args.iter().for_each(|a| collect_expr_embeds(&a.value, out));
            if let Some((_, stmts)) = trailing_body {
                stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
            }
        }
        ExprKind::Index { base, index, .. } => {
            collect_expr_embeds(base, out);
            collect_expr_embeds(index, out);
        }
        ExprKind::Slice {
            base, start, end, ..
        } => {
            collect_expr_embeds(base, out);
            if let Some(s) = start {
                collect_expr_embeds(s, out);
            }
            if let Some(e) = end {
                collect_expr_embeds(e, out);
            }
        }
        ExprKind::InitList(elems) | ExprKind::TypedInit { elems, .. } => {
            elems
                .iter()
                .for_each(|e| collect_expr_embeds(&e.value, out));
        }
        ExprKind::VectorLit(es) | ExprKind::BuiltinCall { args: es, .. } => {
            es.iter().for_each(|e| collect_expr_embeds(e, out));
        }
        ExprKind::StmtExpr(stmts) => stmts.iter().for_each(|s| collect_stmt_embeds(s, out)),
        _ => {}
    }
}

/// Resolve any imported bundled stdlib modules not already provided by `provided`.
pub fn resolve_stdlib_units(user_units: &[SourceUnit]) -> Vec<SourceUnit> {
    let mut provided = BTreeSet::new();
    let mut queue = Vec::new();
    for u in user_units {
        for sec in &u.file.sections {
            let mname = if sec.name.is_empty() {
                u.default_module.clone()
            } else {
                sec.name.join("::")
            };
            provided.insert(mname);
            for imp in &sec.imports {
                queue.push(imp.path.join("::"));
            }
        }
    }

    let mut out = Vec::new();
    let mut loaded = BTreeSet::new();
    while let Some(name) = queue.pop() {
        if provided.contains(&name) || loaded.contains(&name) {
            continue;
        }
        // Exact match or prefix match (e.g. `import std::collections;` pulls `std::collections::list`).
        for &(mname, src) in BUNDLED_MODULES {
            let matches = mname == name || mname.starts_with(&alloc::format!("{name}::"));
            if matches
                && !provided.contains(mname)
                && loaded.insert(String::from(mname))
                && let Ok(file) = parse(src)
            {
                for imp in collect_unit_imports(&file) {
                    queue.push(imp);
                }
                out.push(SourceUnit {
                    default_module: String::from(mname),
                    file_name: alloc::format!("<stdlib:{mname}>"),
                    external_only: false,
                    file,
                });
            }
        }
    }
    out
}
