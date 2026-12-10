class Planecli < Formula
  desc "Use Plane from your terminal"
  homepage "https://nguyenhuy158.github.io/planecli/"
  url "https://github.com/nguyenhuy158/planecli/archive/refs/tags/v0.2.0.tar.gz"
  sha256 "185c2e84ef55b80758a0755f2b36c0fa72c6c2d2af716f0eb2043be1c26a25f4"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/planecli --version")
  end
end
