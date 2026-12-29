//! Size load commands and lay out file and virtual segments.

use super::{
    C5Error, CODESIGN_LC_PAD, Code, DYLD_INFO_COMMAND_SIZE, DYSYMTAB_COMMAND_SIZE,
    ENTRY_POINT_COMMAND_SIZE, LINKEDIT_DATA_COMMAND_SIZE, Layout, MACH_HEADER_64_SIZE,
    MAX_PATH_LEN, MIN_MACOS, MIN_MACOS_INIT_OFFSETS, MachOWriter, NamedCounts, NamedFamily,
    NamedOut, PAGE_SIZE, SDK_MACOS, SECTION_64_SIZE, SEGMENT_COMMAND_64_SIZE, SYMTAB_COMMAND_SIZE,
    TLV_DESCRIPTOR_SIZE, Vec, build_version, format, id_dylib, load_dylib, load_dylinker, round_up,
    rpath, tlv_storage_present, tlv_storage_sizes, uuid_command,
};
use crate::badc_codegen::DylibLoad;

impl<'a> MachOWriter<'a> {
    /// Whether the image lays out a thread-local template: a descriptor
    /// reads it and an initializer fills it. Without one, the template's
    /// relocations name no slot.
    pub(super) fn thread_template_written(&self, l: &Layout) -> bool {
        self.tls_present && l.thread_storage_init > 0
    }

    /// Family whose region holds a named section's bytes.
    fn named_family(&self, n: &crate::badc_codegen::NamedSection) -> NamedFamily {
        if n.bss {
            NamedFamily::Bss
        } else if n.offset < self.layout.ro_len {
            NamedFamily::Const
        } else if n.offset < self.layout.relro_total {
            NamedFamily::DataConst
        } else {
            NamedFamily::Data
        }
    }

    /// The region a family's own section covers, stopping where its first
    /// named section begins.
    fn head_of(&self, f: NamedFamily, full: u64) -> u64 {
        self.named
            .iter()
            .filter(|n| self.named_family(n) == f)
            .map(|n| n.offset)
            .min()
            .unwrap_or(full)
    }

    fn named_count(&self, f: NamedFamily) -> usize {
        self.named
            .iter()
            .filter(|n| self.named_family(n) == f)
            .count()
    }

    /// Every load command's size, so the header and the code placement past
    /// the stream are known.
    pub(super) fn size_load_commands(&mut self) {
        let build = self.build;
        let ro_len = build.data_ro_len.min(build.data.len()) as u64;
        let relro_total = build
            .data_relro_len
            .clamp(build.data_ro_len, build.data.len()) as u64;
        self.layout.ro_len = ro_len;
        self.layout.relro_total = relro_total;
        let ro_head = self.head_of(NamedFamily::Const, ro_len);
        let relro_head_len = self.head_of(NamedFamily::DataConst, relro_total) - ro_len;
        let data_head_len = self.head_of(NamedFamily::Data, build.data.len() as u64) - relro_total;
        let bss_head_len = self.head_of(NamedFamily::Bss, build.bss_size as u64);
        let named_ro_align = self
            .named
            .iter()
            .filter(|n| self.named_family(n) == NamedFamily::Const)
            .map(|n| n.align.max(1))
            .max()
            .unwrap_or(1);
        let counts = NamedCounts {
            code: build.named_code_sections.len() as u8,
            konst: self.named_count(NamedFamily::Const) as u8,
            data_const: self.named_count(NamedFamily::DataConst) as u8,
            data: self.named_count(NamedFamily::Data) as u8,
        };
        let named_bss_count = self.named_count(NamedFamily::Bss) as u64;
        let l = &mut self.layout;
        l.relro_size = relro_total - ro_len;
        l.data_const_present = l.relro_size > 0;
        l.provenance = super::super::provenance_comment();
        l.ro_head = ro_head;
        l.relro_head_len = relro_head_len;
        l.data_head_len = data_head_len;
        l.bss_head_len = bss_head_len;
        l.const_marker_off = round_up(l.ro_head, 8);
        l.jt_len = build.rodata.bytes.len() as u64;
        let const_tail = l.const_marker_off + l.provenance.len() as u64;
        l.jt_off = round_up(const_tail, 8);
        l.const_size = if l.jt_len > 0 {
            l.jt_off + l.jt_len
        } else {
            const_tail
        };
        l.named_ro_align = named_ro_align;
        l.named_ro_shift = round_up(l.const_size - l.ro_head, l.named_ro_align);
        l.named_ro_size = ro_len - l.ro_head;
        l.const_region_size = if l.named_ro_size > 0 {
            l.ro_head + l.named_ro_shift + l.named_ro_size
        } else {
            l.const_size
        };
        l.counts = counts;
        l.unwind_size = self.unwind.unwind_info_size();
        l.eh_frame_size = self.unwind.eh_frame.len() as u64;
        l.init_offsets_size = (self.init_func_offsets.len() * 4) as u64;
        l.code_head = (build.named_code_sections.iter())
            .map(|n| n.offset + n.size)
            .max()
            .unwrap_or(0);
        let text_sections = 2
            + l.counts.code as usize
            + l.counts.konst as usize
            + l.trailing_text_sections() as usize;
        let c = &mut self.commands;
        c.text_seg_size = (SEGMENT_COMMAND_64_SIZE + text_sections * SECTION_64_SIZE) as u64;
        c.data_const_seg_size = if l.data_const_present {
            (SEGMENT_COMMAND_64_SIZE + (1 + l.counts.data_const as usize) * SECTION_64_SIZE) as u64
        } else {
            0
        };
        l.has_bss_section = build.bss_size > 0;
        let (tdata, tbss) = tlv_storage_present(tlv_storage_sizes(build));
        let tlv_sections = 1 + u64::from(tdata) + u64::from(tbss);
        let data_seg_section_count: u64 = 2
            + if self.tls_present { tlv_sections } else { 0 }
            + if l.has_bss_section { 1 } else { 0 }
            + l.counts.data as u64
            + named_bss_count;
        c.data_seg_size =
            SEGMENT_COMMAND_64_SIZE as u64 + data_seg_section_count * SECTION_64_SIZE as u64;
        // ld64 gives only an executable `__PAGEZERO` and a dynamic linker.
        self.layout.pagezero = !self.is_dylib;
        if !self.is_dylib {
            c.dylinker = load_dylinker("/usr/lib/dyld");
        }
        c.dylib_lcs = build
            .imports
            .dylibs
            .iter()
            .filter(|d| d.load != DylibLoad::MainExecutable)
            .map(|d| load_dylib(&d.path))
            .collect();
        // dyld refuses an image built against SDK 15.4 or later that loads
        // no library; one that binds none loads libSystem.
        if c.dylib_lcs.is_empty() {
            let runtime = crate::badc_codegen::ResolvedDylib::runtime_default(
                crate::badc_codegen::Target::MacOSAarch64,
            );
            c.dylib_lcs.push(load_dylib(&runtime.path));
        }
        let default_minos = if self.init_func_offsets.is_empty() {
            MIN_MACOS
        } else {
            MIN_MACOS_INIT_OFFSETS
        };
        let minos = build
            .mach_o
            .min_os
            .map_or(default_minos, |v| v.max(MIN_MACOS));
        c.build_version = build_version(minos, build.mach_o.sdk.unwrap_or(SDK_MACOS));
        c.uuid = uuid_command(&build.text, &build.data, &build.rodata);
        // The install name is `@rpath/<name>`, so a consumer linking by
        // name resolves it through its rpath at runtime.
        c.id_dylib = (self.is_dylib && !build.mach_o.bundle).then(|| {
            let install_name = match build.shared_lib_name.as_deref() {
                Some(name) => alloc::format!("@rpath/{name}"),
                None => alloc::string::String::from("@rpath/c5-output.dylib"),
            };
            id_dylib(&install_name)
        });
        c.rpath_lcs = build.rpath.iter().map(|path| rpath(path)).collect();
        let size = |lcs: &[Vec<u8>]| lcs.iter().map(|lc| lc.len() as u64).sum::<u64>();
        let paths = c.dylib_lcs.len() as u64 + u64::from(c.id_dylib.is_some());
        c.header_pad = CODESIGN_LC_PAD.max(build.mach_o.header_pad).max(
            match build.mach_o.header_pad_max_install_names {
                true => paths * MAX_PATH_LEN,
                false => 0,
            },
        );
        let entry_lc_size = match &c.id_dylib {
            Some(lc) => lc.len() as u64,
            None if self.is_dylib => 0,
            None => ENTRY_POINT_COMMAND_SIZE as u64,
        };
        c.sizeofcmds = u64::from(self.layout.pagezero) * SEGMENT_COMMAND_64_SIZE as u64
            + c.text_seg_size
            + c.data_const_seg_size
            + c.data_seg_size
            + SEGMENT_COMMAND_64_SIZE as u64
            + DYLD_INFO_COMMAND_SIZE as u64
            + SYMTAB_COMMAND_SIZE as u64
            + DYSYMTAB_COMMAND_SIZE as u64
            + c.dylinker.len() as u64
            + size(&c.dylib_lcs)
            + size(&c.rpath_lcs)
            + c.build_version.len() as u64
            + c.uuid.len() as u64
            + entry_lc_size
            + LINKEDIT_DATA_COMMAND_SIZE as u64;
    }

    /// The file and vmaddr layout; the kernel slides an image by whole pages.
    pub(super) fn layout_segments(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &mut self.layout;
        l.header_plus_lcs = MACH_HEADER_64_SIZE as u64 + self.commands.sizeofcmds;
        l.text_align = build.text_align.max(16) as u64;
        l.entry_file_offset = round_up(l.header_plus_lcs + self.commands.header_pad, l.text_align);
        l.lc_pad_bytes = (l.entry_file_offset - l.header_plus_lcs) as usize;
        let code_size = build.text.len() as u64;
        l.ro_align = (crate::badc_codegen::layout::data_image_align(build.data_align) as u64)
            .max(l.named_ro_align);
        let widest = l.text_align.max(l.ro_align);
        if widest > PAGE_SIZE {
            return Err(C5Error::hard(
                Code::LIMIT,
                format!(
                    "Mach-O: section alignment {widest} exceeds the {PAGE_SIZE}-byte page the \
                     loader slides an image by"
                ),
            ));
        }
        l.const_fileoff = round_up(l.entry_file_offset + code_size, l.ro_align);
        l.unwind_fileoff = round_up(l.const_fileoff + l.const_region_size, 4);
        l.eh_frame_fileoff = round_up(l.unwind_fileoff + l.unwind_size, 8);
        l.init_offsets_fileoff = round_up(l.eh_frame_fileoff + l.eh_frame_size, 4);
        l.text_filesize = round_up(l.init_offsets_fileoff + l.init_offsets_size, PAGE_SIZE);
        l.data_const_fileoff = l.text_filesize;
        l.data_const_size = if l.data_const_present {
            round_up(l.relro_size, PAGE_SIZE)
        } else {
            0
        };
        l.data_fileoff = l.data_const_fileoff + l.data_const_size;
        l.got_size = (build.imports.imports.len() * 8) as u64;
        l.data_align = crate::badc_codegen::layout::data_image_align(build.data_align) as u64;
        l.data_section_offset_in_segment = round_up(l.got_size, l.data_align);
        l.program_data_size = build.data.len() as u64;
        l.writable_data_size = l.program_data_size - l.relro_total;
        let post_data_offset_in_segment: u64 =
            round_up(l.data_section_offset_in_segment + l.writable_data_size, 8);
        l.thread_vars_size = (self.n_tlv as u64) * TLV_DESCRIPTOR_SIZE;
        l.thread_vars_offset_in_segment = if self.tls_present {
            post_data_offset_in_segment
        } else {
            0
        };
        l.thread_storage_size = build.tls_len() as u64;
        // dyld copies the template into a per-thread `malloc` block, so
        // the objects' alignment holds up to 16 by the allocation; the
        // section is placed and marked at the image's alignment, as ld64
        // does.
        l.thread_storage_align =
            crate::badc_codegen::layout::tls_image_align(build.tls_align) as u64;
        l.thread_storage_offset_in_segment = if self.tls_present {
            round_up(
                l.thread_vars_offset_in_segment + l.thread_vars_size,
                l.thread_storage_align,
            )
        } else {
            0
        };
        l.thread_storage_init = tlv_storage_sizes(build).0;
        let data_segment_file_used: u64 = if self.tls_present {
            if l.thread_storage_init > 0 {
                l.thread_storage_offset_in_segment + l.thread_storage_init
            } else {
                l.thread_vars_offset_in_segment + l.thread_vars_size
            }
        } else {
            l.data_section_offset_in_segment + l.writable_data_size
        };
        let bss_offset_in_segment = if self.tls_present {
            l.thread_storage_offset_in_segment + l.thread_storage_size
        } else {
            l.data_section_offset_in_segment + l.writable_data_size
        };
        let bss_offset_in_segment = if build.bss_size > 0 {
            round_up(
                bss_offset_in_segment,
                crate::badc_codegen::layout::bss_image_align(build.data_align) as u64,
            )
        } else {
            bss_offset_in_segment
        };
        let data_segment_vm_used = bss_offset_in_segment + build.bss_size as u64;
        l.data_filesize = round_up(data_segment_file_used.max(PAGE_SIZE), PAGE_SIZE);
        l.data_vmsize = round_up(data_segment_vm_used.max(PAGE_SIZE), PAGE_SIZE);
        l.bss_base_vmaddr = l.data_vmaddr() + bss_offset_in_segment;
        let named_out: Vec<NamedOut> = self
            .named
            .iter()
            .map(|n| {
                let family = self.named_family(n);
                let (addr, fileoff) = match family {
                    NamedFamily::Bss => (self.layout.bss_base_vmaddr + n.offset, 0),
                    _ => {
                        let a = self.data_off_to_vaddr(n.offset);
                        let l = &self.layout;
                        let f = match family {
                            NamedFamily::Const => l.const_fileoff + (a - l.const_vmaddr()),
                            NamedFamily::DataConst => {
                                l.data_const_fileoff + (a - l.data_const_vmaddr())
                            }
                            _ => l.data_fileoff + (a - l.data_vmaddr()),
                        };
                        (a, f as u32)
                    }
                };
                NamedOut {
                    name: &n.name,
                    family,
                    literals: n.literals,
                    start: n.offset,
                    size: n.size,
                    addr,
                    fileoff,
                    align_log2: n.align.max(1).trailing_zeros(),
                }
            })
            .collect();
        let code = (build.named_code_sections.iter()).map(|n| NamedOut {
            name: &n.name,
            family: NamedFamily::Code,
            literals: None,
            start: n.offset,
            size: n.size,
            addr: self.layout.code_vmaddr_base() + n.offset,
            fileoff: (self.layout.entry_file_offset + n.offset) as u32,
            align_log2: n.align.max(1).trailing_zeros(),
        });
        self.named_out = code.chain(named_out).collect();
        let l = &mut self.layout;
        l.idx_text = 1 + l.counts.code;
        l.idx_const = l.idx_text + 1;
        l.idx_named_const = l.idx_const + 1;
        l.idx_data_const = l.idx_named_const + l.counts.konst + l.trailing_text_sections();
        l.idx_named_data_const = l.idx_data_const + 1;
        l.idx_got = if l.data_const_present {
            l.idx_named_data_const + l.counts.data_const
        } else {
            l.idx_data_const
        };
        l.idx_data = l.idx_got + 1;
        l.idx_named_data = l.idx_data + 1;
        l.idx_bss = l.idx_named_data + l.counts.data + if self.tls_present { 2 } else { 0 };
        l.idx_named_bss = l.idx_bss + u8::from(l.has_bss_section);
        Ok(())
    }

    pub(super) fn data_off_to_vaddr(&self, off: u64) -> u64 {
        self.layout.data_off_to_vaddr(off)
    }

    /// The named sections of one family, in address order.
    pub(super) fn named_in(&self, f: NamedFamily) -> Vec<&NamedOut<'a>> {
        let mut v: Vec<&NamedOut> = self.named_out.iter().filter(|n| n.family == f).collect();
        v.sort_by_key(|n| n.addr);
        v
    }

    /// Section holding a data-stream offset: the named section covering it,
    /// else its family's own.
    pub(super) fn data_off_sect_index(&self, off: u64) -> u8 {
        let l = &self.layout;
        let runs: [(NamedFamily, u8, u64); 4] = [
            (NamedFamily::Const, l.idx_named_const, 0),
            (NamedFamily::DataConst, l.idx_named_data_const, 0),
            (NamedFamily::Data, l.idx_named_data, 0),
            (NamedFamily::Bss, l.idx_named_bss, l.program_data_size),
        ];
        for (family, base, origin) in runs {
            let rel = off.wrapping_sub(origin);
            if off >= origin
                && let Some(k) = self
                    .named_in(family)
                    .iter()
                    .position(|n| rel >= n.start && rel < n.start + n.size)
            {
                return base + k as u8;
            }
        }
        if off < l.ro_len {
            l.idx_const
        } else if off < l.relro_total {
            l.idx_data_const
        } else if off < l.program_data_size {
            l.idx_data
        } else if l.has_bss_section {
            l.idx_bss
        } else if l.program_data_size > 0 {
            // With no `__bss`, the end of the data stream bounds the section
            // that ends there, as an empty init / fini array does.
            self.data_off_sect_index(l.program_data_size - 1)
        } else {
            l.idx_const
        }
    }
}
