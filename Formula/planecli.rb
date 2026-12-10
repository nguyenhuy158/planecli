class Planecli < Formula
  desc "Use Plane from your terminal"
  homepage "https://nguyenhuy158.github.io/planecli/"
  url "https://github.com/nguyenhuy158/planecli/archive/refs/tags/v0.3.0.tar.gz"
  sha256 "71c15b30c632c70dd5363bdceb14fba138ec4ad6f8b68e7af6f0e463d31a1bd8"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/planecli --version")
  end
end
