class Planecli < Formula
  desc "Use Plane from your terminal"
  homepage "https://nguyenhuy158.github.io/planecli/"
  url "https://github.com/nguyenhuy158/planecli/archive/refs/tags/v0.4.0.tar.gz"
  sha256 "f054ebd459ad59e9fa3b22a4ae94693f73356ecb0a9e8b1a3830ede8e8bb42e7"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/planecli --version")
  end
end
