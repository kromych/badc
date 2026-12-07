// macOS AArch64 Loadable Bundle (.bundle, Mach-O MH_BUNDLE for dlopen):
// export fn keeps a function's name, which the bundle exports.
export fn bundle_api_version() u32 = 1;

export fn bundle_transform(x: i64, scale: i64) i64 = x * scale + 1;
