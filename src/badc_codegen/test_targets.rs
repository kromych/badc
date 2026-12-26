//! Native targets and optimization levels available to this test build.

use super::Target;

/// The host backend is built even without its cross-compilation feature.
pub(crate) fn native_target_enabled(target: Target) -> bool {
    (target.is_aarch64() && cfg!(badc_aarch64)) || (target.is_x86_64() && cfg!(badc_x86_64))
}

pub(crate) fn optimization_levels() -> &'static [bool] {
    if cfg!(feature = "optimizer") {
        &[false, true]
    } else {
        &[false]
    }
}

pub(crate) const ELF_TARGETS: &[Target] = &[
    #[cfg(badc_x86_64)]
    Target::LinuxX64,
    #[cfg(badc_aarch64)]
    Target::LinuxAarch64,
];

pub(crate) const PE_TARGETS: &[Target] = &[
    #[cfg(badc_x86_64)]
    Target::WindowsX64,
    #[cfg(badc_aarch64)]
    Target::WindowsAarch64,
];

pub(crate) fn native_targets() -> impl Iterator<Item = Target> {
    Target::NATIVE
        .into_iter()
        .filter(|&t| native_target_enabled(t))
}

/// An available ELF backend for tests independent of the instruction set.
pub(crate) fn test_elf_target() -> Target {
    ELF_TARGETS[0]
}
