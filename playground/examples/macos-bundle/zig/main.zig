// macOS AArch64 Loadable Bundle (.bundle, Mach-O MH_BUNDLE for dlopen):
// export names the symbols the bundle exports.

export fn bundle_api_version() u32 {
    return 1;
}

export fn bundle_transform(x: i64, scale: i64) i64 {
    return x * scale + 1;
}
