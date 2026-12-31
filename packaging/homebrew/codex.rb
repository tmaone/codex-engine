# typed: strict
# frozen_string_literal: true

# Homebrew formula for the `codex` engine CLI.
#
# Tap layout: `tmaone/homebrew-codex`, formula at `Formula/codex.rb` (this file copied verbatim).
#   brew tap tmaone/codex
#   brew install codex
#
# The formula installs the prebuilt macOS tarball from the GitHub release (arm64 or Intel) — it
# does not build from source. `version` and both `sha256` digests are pinned from the release
# build: `.github/workflows/release.yml` writes `codex-<tag>-<target>.tar.gz.sha256` next to each
# tarball and attaches both to the draft release; `packaging/homebrew/pin-sha256.sh <dist-dir>`
# rewrites the two digests here from those files. Until the tag exists both digests are the all-zero
# placeholder (the formula cannot install an unpinned binary).
class Codex < Formula
  desc "Machine-configuration graph, write gate and agent surface in one CLI"
  homepage "https://github.com/tmaone/codex-engine"
  version "0.1.0-rc.1"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/tmaone/codex-engine/releases/download/v#{version}/codex-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000" # pinned by pin-sha256.sh
    end

    on_intel do
      url "https://github.com/tmaone/codex-engine/releases/download/v#{version}/codex-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000" # pinned by pin-sha256.sh
    end
  end

  def install
    bin.install "codex"
    # the systemd user unit (`codex-daemon.service`) is Linux-only and ships as
    # `packaging/linux/codex-daemon.service` in the repository; `install.sh` places it
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/codex --version")
    assert_equal version.to_s, shell_output("#{bin}/codex --version").split.last
  end
end
