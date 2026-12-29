//! `__objc_imageinfo`: a version, which is 0, and flags for the runtime of
//! Objective-C, 32 bits each. An image has one, merged from those of its objects
//! as ld64 merges them.

use super::link_err;
use super::object::{InputSection, NativeObject, SectionFamily};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use alloc::format;

const MODULE: &str = "linker::objc_info";

const SECTION: &str = "__DATA,__objc_imageinfo";

/// The class data is signed, in some objects.
const SIGNED_CLASS_DATA: u32 = 1 << 4;
/// The categories have class properties, in all objects.
const CATEGORY_CLASS_PROPERTIES: u32 = 1 << 6;
const SWIFT_ABI: u32 = 0xff << 8;
const SWIFT_VERSION: u32 = 0xffff << 16;

pub(super) fn is_image_info(s: &InputSection) -> bool {
    s.name == SECTION
}

/// The alignment that a section needs even if its object asks for less.
pub(super) fn least_align(s: &InputSection) -> u64 {
    if is_image_info(s) { 4 } else { 1 }
}

fn flags(info: &[u8]) -> u32 {
    let flags = info.get(4..8).and_then(|b| b.try_into().ok());
    flags.map_or(0, u32::from_le_bytes)
}

/// Merge the info of another object into that of the image.
pub(super) fn merge(image: &mut [u8], object: &[u8]) {
    let (a, b) = (flags(image), flags(object));
    let of_swift = |mask: u32| match (a & mask, b & mask) {
        (0, given) | (given, 0) => given,
        (a, b) => a.min(b),
    };
    let merged = (a | b) & SIGNED_CLASS_DATA
        | a & b & CATEGORY_CLASS_PROPERTIES
        | of_swift(SWIFT_ABI)
        | of_swift(SWIFT_VERSION);
    if let Some(at) = image.get_mut(4..8) {
        at.copy_from_slice(&merged.to_le_bytes());
    }
}

/// Code for two ABIs of Swift does not go into one image.
pub(super) fn check_swift_abi(objs: &[NativeObject]) -> Result<(), C5Error> {
    let infos = objs.iter().flat_map(|o| {
        let infos = o.sections.iter().filter(|s| is_image_info(s));
        infos.map(move |s| (o, s))
    });
    let mut first: Option<(u32, &str)> = None;
    for (o, s) in infos {
        let family = match s.family {
            SectionFamily::RoData => &o.rodata,
            SectionFamily::RelRo => &o.relro,
            _ => &o.data,
        };
        let info = family.get(s.offset as usize..(s.offset + s.size) as usize);
        let abi = (flags(info.unwrap_or_default()) & SWIFT_ABI) >> 8;
        if abi == 0 {
            continue;
        }
        let (known, from) = *first.get_or_insert((abi, &o.source));
        if known != abi {
            let text = format!(
                "{from} has version {known} of Swift's ABI, and {} version {abi}",
                o.source
            );
            return Err(link_err(Code::LINK, MODULE, &text));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The results of ld64 for the flags of two objects.
    #[test]
    fn flags_merge_as_with_ld64() {
        for (a, b, merged) in [
            (0x40, 0x40, 0x40),
            (0x40, 0, 0),
            (0x10, 0x40, 0x10),
            (0x50, 0x40, 0x50),
            (0x0500_0740, 0x40, 0x0500_0740),
            (0x40, 0x0500_0740, 0x0500_0740),
            (0x0508_0740, 0x0500_0740, 0x0500_0740),
            (0x0500_0740, 0, 0x0500_0700),
        ] {
            let info = |flags: u32| [[0; 4], flags.to_le_bytes()].concat();
            let mut image = info(a);
            merge(&mut image, &info(b));
            assert_eq!(image, info(merged), "{a:#x} and {b:#x}");
        }
    }
}
