//! Writes the Unicode tables of the bundled Rust library from the reference compiler's
//! `char` methods:
//!
//!     RUSTC_BOOTSTRAP=1 rustc -O scripts/gen_unicode_tables.rs -o target/gen_unicode_tables
//!     target/gen_unicode_tables > src/rust/sema/core_prelude/unicode_tables.rs

#![feature(case_ignorable, casefold, default_ignorable, titlecase)]

const DIGIT_0: u32 = b'0' as u32;

/// `count` characters with six bits each, from '0' on.
fn number(out: &mut String, value: u32, count: u32) {
    assert!(count == 6 || value < 1 << (6 * count));
    for i in (0..count).rev() {
        out.push(char::from_u32(DIGIT_0 + (value >> (6 * i) & 63)).unwrap());
    }
}

fn table(name: &str, doc: &str, digits: &str) {
    println!("\n    /// {doc}\n    pub(crate) static {name}: &[u8] = b\"\\");
    let digits: Vec<char> = digits.chars().collect();
    let lines: Vec<String> = digits
        .chunks(88)
        .map(|line| line.iter().collect::<String>().replace('\\', "\\\\"))
        .collect();
    println!("        {}\";", lines.join("\\\n        "));
}

/// The code points at which the property begins or ends to hold.
fn property(name: &str, doc: &str, holds: impl Fn(char) -> bool) {
    let mut out = String::new();
    let mut last = false;
    for code in 0..=0x110000 {
        let now = char::from_u32(code).is_some_and(&holds);
        if now != last {
            number(&mut out, code, 4);
            last = now;
        }
    }
    table(name, doc, &out);
}

/// Runs of characters `stride` apart whose images are `stride` apart.
struct Run {
    first: u32,
    count: u32,
    stride: u32,
    image: u32,
}

/// The mapping of the characters that do not map to `default`.
fn mapping<I: IntoIterator<Item = char>, D: IntoIterator<Item = char>>(
    name: &str,
    what: &str,
    map: impl Fn(char) -> I,
    default: impl Fn(char) -> D,
) {
    let mut runs: Vec<Run> = Vec::new();
    let mut special = String::new();
    for c in '\0'..=char::MAX {
        let image: Vec<char> = map(c).into_iter().collect();
        if image.iter().copied().eq(default(c)) {
            continue;
        }
        let code = c as u32;
        let [image] = image[..] else {
            number(&mut special, code, 4);
            for i in 0..3 {
                number(&mut special, image.get(i).map_or(0, |&c| c as u32), 4);
            }
            continue;
        };
        let image = image as u32;
        // A run with one element so far takes either stride.
        let run = runs.iter_mut().rev().take(2).find(|r| {
            let step = code - r.first - r.stride * (r.count - 1);
            let fits = if r.count == 1 { step <= 2 } else { step == r.stride };
            fits && image.wrapping_sub(r.image) == code - r.first && r.count < 4095
        });
        match run {
            Some(r) => {
                if r.count == 1 {
                    r.stride = code - r.first;
                }
                r.count += 1;
            }
            None => runs.push(Run { first: code, count: 1, stride: 1, image }),
        }
    }
    runs.sort_by_key(|r| r.first);
    // Interleaved runs of stride 2 would need more than one lookup.
    for pair in runs.windows(2) {
        assert!(pair[0].first + pair[0].stride * (pair[0].count - 1) < pair[1].first);
    }
    let mut out = String::new();
    for r in &runs {
        number(&mut out, r.first, 4);
        number(&mut out, r.count, 2);
        number(&mut out, r.stride, 1);
        number(&mut out, r.image, 4);
    }
    table(name, &format!("The runs of characters with one {what} character."), &out);
    let doc = format!("The characters with a {what} mapping to more than one character.");
    table(&format!("{name}_SPECIAL"), &doc, &special);
}

fn main() {
    let (major, minor, patch) = char::UNICODE_VERSION;
    println!("/// Written by scripts/gen_unicode_tables.rs. Each character has six bits of a number.");
    println!("pub(crate) mod unicode_tables {{");
    println!("    pub(crate) const VERSION: (u8, u8, u8) = ({major}, {minor}, {patch});");
    property("ALPHABETIC", "Where `Alphabetic` begins or ends.", char::is_alphabetic);
    property("NUMERIC", "Where the categories `N*` begin or end.", char::is_numeric);
    property("LOWERCASE", "Where `Lowercase` begins or ends.", char::is_lowercase);
    property("UPPERCASE", "Where `Uppercase` begins or ends.", char::is_uppercase);
    property("TITLECASE", "Where the category `Lt` begins or ends.", char::is_titlecase);
    property("CASE_IGNORABLE", "Where `Case_Ignorable` begins or ends.", char::is_case_ignorable);
    property(
        "DEFAULT_IGNORABLE",
        "Where `Default_Ignorable_Code_Point` begins or ends.",
        char::is_default_ignorable,
    );
    property("ESCAPED", "Where the characters that `Debug` writes as `\\\\u{..}` begin or end.", |c| {
        c.escape_debug().nth(1) == Some('u')
    });
    mapping("TO_LOWER", "lowercase", char::to_lowercase, |c| [c]);
    mapping("TO_UPPER", "uppercase", char::to_uppercase, |c| [c]);
    // These two have only what differs from the other mapping of the same case.
    mapping("TO_TITLE", "titlecase", char::to_titlecase, char::to_uppercase);
    mapping("TO_FOLDED", "folded", char::to_casefold_unnormalized, char::to_lowercase);
    println!("}}");
}
