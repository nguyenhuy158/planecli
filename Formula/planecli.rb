class Planecli < Formula
  desc "Use Plane from your terminal"
  homepage "https://nguyenhuy158.github.io/planecli/"
  url "https://github.com/nguyenhuy158/planecli/archive/refs/tags/v0.5.0.tar.gz"
  sha256 "bf7334a7bc2e78f60fe93e6ecb14893a5c6a301166badfa6a8f8d4c5362a0bae"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/planecli --version")
  end
end
