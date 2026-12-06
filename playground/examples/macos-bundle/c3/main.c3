// macOS AArch64 Loadable Bundle (.bundle, Mach-O MH_BUNDLE for dlopen):
// @export names the symbols the bundle exports.
module bundle;

fn uint bundle_api_version() @export("bundle_api_version") => 1;

fn long bundle_transform(long x, long scale) @export("bundle_transform") => x * scale + 1;
