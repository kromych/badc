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

fn Type List.get(&self, usz idx) => self.entries[idx];
fn usz List.len(&self) => self.size;
fn void List.clear(&self) { self.size = 0; }
fn Type[] List.array_view(&self) => self.entries[0:self.size];
"#;

const BUNDLED_MODULES: &[(&str, &str)] = &[
    ("std::io", STD_IO_SRC),
    ("std::core::mem", STD_CORE_MEM_SRC),
    ("std::math", STD_MATH_SRC),
    ("std::sort", STD_SORT_SRC),
    ("std::os", STD_OS_SRC),
    ("std::collections::list", STD_LIST_SRC),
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
