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

fn void printfn(char* fmt, ...) {
    // Simplified variadic forwarding is handled via direct C printf calls
    // or fixed-arg wrappers; see print_int / print_double below for VM/JIT portability.
    puts(fmt);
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

faultdef NOT_FOUND;

struct Entry {
    Key key;
    Value value;
    char state; // 0 = empty, 1 = occupied, 2 = tombstone
}

struct HashMap {
    usz count;
    usz capacity;
    Entry* table;
}

fn ulong hash_key(Key k) {
    ulong h = (ulong)k;
    h ^= h >> 33;
    h *= 0xff51afd7ed558ccdUL;
    h ^= h >> 33;
    h *= 0xc4ceb9fe1a85ec53UL;
    h ^= h >> 33;
    return h;
}

fn void HashMap.init(&self, usz initial_cap = 16) {
    usz cap = 16;
    while (cap < initial_cap) cap *= 2;
    self.table = (Entry*)calloc(cap, Entry.sizeof);
    self.count = 0;
    self.capacity = cap;
}

fn void HashMap.free(&self) {
    if (self.table != null) {
        free(self.table);
    }
    self.table = null;
    self.count = 0;
    self.capacity = 0;
}

fn void HashMap.rehash(&self, usz new_cap) {
    Entry* old_table = self.table;
    usz old_cap = self.capacity;
    self.table = (Entry*)calloc(new_cap, Entry.sizeof);
    self.capacity = new_cap;
    self.count = 0;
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
    } else if ((self.count + 1) * 10 >= self.capacity * 7) {
        self.rehash(self.capacity * 2);
    }
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    usz first_tomb = self.capacity;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) {
            usz dst = first_tomb < self.capacity ? first_tomb : idx;
            self.table[dst].key = key;
            self.table[dst].value = val;
            self.table[dst].state = 1;
            self.count++;
            return;
        }
        if (e.state == 1 && e.key == key) {
            e.value = val;
            return;
        }
        if (e.state == 2 && first_tomb == self.capacity) {
            first_tomb = idx;
        }
        idx = (idx + 1) & mask;
    }
}

fn Value? HashMap.get(&self, Key key) {
    if (self.capacity == 0) return NOT_FOUND?;
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) return NOT_FOUND?;
        if (e.state == 1 && e.key == key) return e.value;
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
        if (e.state == 1 && e.key == key) return true;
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
        if (e.state == 1 && e.key == key) {
            e.state = 2;
            self.count--;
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
                    file,
                });
            }
        }
    }
    out
}
