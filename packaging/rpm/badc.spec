# The release's binaries are packaged as they are: stripped, and maybe for another machine than this.
%global debug_package %{nil}
%global _build_id_links none
%global __os_install_post %{nil}
%global _docdir_fmt %%{NAME}

%ifarch x86_64
%global archive 0
%else
%global archive 1
%endif

Name:           badc
Version:        @VERSION@
Release:        1%{?dist}
Summary:        Compilers for C, C3, Fortran, Hare, Modula-2, Rust, and Zig
License:        MIT
URL:            https://badc.dev/
Source0:        https://github.com/kromych/badc/releases/download/v%{version}/badx-v%{version}-x86_64-unknown-linux-gnu.tar.gz
Source1:        https://github.com/kromych/badc/releases/download/v%{version}/badx-v%{version}-aarch64-unknown-linux-gnu.tar.gz
Source2:        https://github.com/kromych/badc/releases/download/v%{version}/badc-share-v%{version}.tar.gz
ExclusiveArch:  x86_64 aarch64
Suggests:       cargo
Suggests:       python3

%description
badc compiles C, C3, Fortran, Hare, Modula-2, Rust, and Zig to native programs
for Linux, macOS, and Windows on x86-64 and ARM64, and to WebAssembly. The
optimizer, assembler, linker, JIT, C headers, and runtime libraries are parts
of the one executable, badx. The names @LINKS@
are links to it.

%prep
%setup -q -T -b %{archive} -a 2 -n badx-v%{version}-%{_target_cpu}-unknown-linux-gnu

%build

%install
install -D -m 755 badx %{buildroot}%{_bindir}/badx
for name in @LINKS@; do ln -s badx %{buildroot}%{_bindir}/$name; done
install -D -m 644 badr_cargo.py %{buildroot}%{_datadir}/badc/badr_cargo.py
mkdir -p %{buildroot}%{_mandir}
cp -a badc-share-v%{version}/man1 %{buildroot}%{_mandir}/
cp -a badc-share-v%{version}/examples %{buildroot}%{_datadir}/badc/

%files
%license LICENSE
%doc README.md
%{_bindir}/bad*
%{_datadir}/badc
%{_mandir}/man1/bad*.1*
