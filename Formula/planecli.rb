class Planecli < Formula
  desc "Use Plane from your terminal"
  homepage "https://nguyenhuy158.github.io/planecli/"
  url "https://github.com/nguyenhuy158/planecli/archive/refs/tags/v0.7.0.tar.gz"
  sha256 "f7f8f103f2693942e6eafa14f1f2b819b0ca7a75dc546864d31bae3c03e3cb4e"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/planecli --version")
  end
end
