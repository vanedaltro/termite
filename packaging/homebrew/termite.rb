# Homebrew formula for the Termite C library, headers and pkg-config file.
#
# This is a template: packaging/render.py fills in @VERSION@, @BASE_URL@ and
# the archive checksums from a release's C library archives, and the release
# workflow attaches the rendered formula to the GitHub release. It is not
# submitted to homebrew-core or any tap. Install a rendered copy with
#   brew install --formula ./termite.rb
class Termite < Formula
  desc "Terminal UI runtime with a C ABI, C++ headers and bindings"
  homepage "https://github.com/vanedaltro/termite"
  version "@VERSION@"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "@BASE_URL@/termite-@VERSION@-aarch64-apple-darwin.tar.gz"
      sha256 "@SHA256:aarch64-apple-darwin@"
    end
    on_intel do
      url "@BASE_URL@/termite-@VERSION@-x86_64-apple-darwin.tar.gz"
      sha256 "@SHA256:x86_64-apple-darwin@"
    end
  end

  on_linux do
    on_arm do
      url "@BASE_URL@/termite-@VERSION@-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "@SHA256:aarch64-unknown-linux-gnu@"
    end
    on_intel do
      url "@BASE_URL@/termite-@VERSION@-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "@SHA256:x86_64-unknown-linux-gnu@"
    end
  end

  def install
    lib.install Dir["lib/libtermite_ffi.*"]
    include.install Dir["include/*"]
    (lib/"pkgconfig").install "lib/pkgconfig/termite.pc"
    inreplace lib/"pkgconfig/termite.pc", /^prefix=.*$/, "prefix=#{opt_prefix}"
    doc.install "README.md", "CHANGELOG.md"
  end

  test do
    (testpath/"abi.c").write <<~C
      #include <stdio.h>
      #include "termite.h"
      int main(void) {
        printf("%u\\n", termite_abi_version() >> 16);
        return 0;
      }
    C
    system ENV.cc, "abi.c", "-I#{include}", "-L#{lib}", "-ltermite_ffi",
           "-Wl,-rpath,#{lib}", "-o", "abi"
    assert_equal "1", shell_output("./abi").strip
  end
end
