class Badc < Formula
  desc "Compilers for C, C3, Fortran, Hare, Modula-2, Rust, and Zig"
  homepage "https://badc.dev/"
  url "https://github.com/kromych/badc/releases/download/v@VERSION@/badx-v@VERSION@-aarch64-apple-darwin.tar.gz"
  sha256 "@aarch64-apple-darwin@"
  license "MIT"

  on_macos do
    depends_on arch: :arm64
  end

  on_linux do
    on_arm do
      url "https://github.com/kromych/badc/releases/download/v@VERSION@/badx-v@VERSION@-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "@aarch64-unknown-linux-gnu@"
    end
    on_intel do
      url "https://github.com/kromych/badc/releases/download/v@VERSION@/badx-v@VERSION@-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "@x86_64-unknown-linux-gnu@"
    end
  end

  resource "share" do
    url "https://github.com/kromych/badc/releases/download/v@VERSION@/badc-share-v@VERSION@.tar.gz"
    sha256 "@share@"
  end

  def install
    bin.install "badx"
    %w[@LINKS@].each { |name| bin.install_symlink "badx" => name }
    pkgshare.install "badr_cargo.py"
    resource("share").stage do
      man1.install Dir["man1/*"]
      pkgshare.install "examples"
    end
  end

  test do
    (testpath/"hello.c").write <<~C
      #include <stdio.h>
      int main(void) { puts("hello"); return 0; }
    C
    system bin/"badc", "-O", "hello.c", "-o", "hello"
    assert_equal "hello\n", shell_output("./hello")
  end
end
