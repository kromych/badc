# Build

- **badc: Build Binary** builds the active file's project for the status
  bar's target: an executable, a shared library or an object, and the
  kinds of the target's system -- a freestanding Linux executable, a macOS
  bundle, Windows GUI, native and driver images, UEFI images.
- The playground's module builds by default. With `badc.build.backend`
  set to `cli`, a badc executable builds the files on disk with
  `badc.libraryPaths` and `badc.libraries`.
- A Mach-O or PE image can be signed with a new self-signed certificate,
  or with a PEM certificate and private key.
- **Tasks: Run Build Task** offers a `badc` task for each kind the status
  bar's target has.
