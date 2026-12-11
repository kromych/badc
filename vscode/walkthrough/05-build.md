# Cross-Platform Native Builds, `-I` / `-L` Paths & Signing

Emit native executables, shared libraries, relocatable objects, freestanding ELF images, Mach-O bundles, and Windows PE GUI / driver / UEFI binaries for all five targets:

- **Bundled WASM backend:** zero-toolchain cross-compilation with automatic virtual header mounting from `badc.native.includePaths` (`-I`) and optional Mach-O CMS / PE Authenticode code signing
- **Native CLI backend (`badc`):** full host filesystem linking with `-I` include paths, `-L` library paths, and `-l` libraries
- Use **`badc: Configure Include Paths (-I)...`**, **`Configure Library Paths (-L)...`**, and **`Configure Libraries (-l)...`** from the Command Palette or directly inside **`badc: Build Native Binary...`**
