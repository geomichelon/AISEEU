"""SPDX-License-Identifier: Apache-2.0
Render a Homebrew formula from a verified native macOS candidate archive.
No network requests, tap creation, release creation or publishing.
"""
import argparse
import json
from pathlib import Path

from package_candidate import sha256, verify_candidate, version

TARGET = "aarch64-apple-darwin"


def render(archive, local):
    verify_candidate(archive, TARGET)
    url = (archive.resolve().as_uri() if local else
           f"https://github.com/geomichelon/AISEEU/releases/download/v{version()}/{archive.name}")
    return f'''# Generated from the candidate archive; do not publish before release approval.
class Aiseeu < Formula
  desc "Local-first AI and software engineering intelligence"
  homepage "https://github.com/geomichelon/AISEEU"
  url {json.dumps(url)}
  version "{version()}"
  sha256 "{sha256(archive)}"
  license "Apache-2.0"

  depends_on arch: :arm64
  depends_on macos: :sequoia

  def install
    bin.install "aiseeu"
    doc.install "LICENSE", "CANDIDATE.md", "BUILD-INFO.json", "SBOM.cdx.json", "THIRD-PARTY-NOTICES.txt", "NATIVE-LINKAGE.txt", "NOTICE-REVIEW.json"
  end

  test do
    assert_equal "aiseeu #{{version}}", shell_output("#{{bin}}/aiseeu --version").strip
    assert_match "synthetic fixture only", shell_output("#{{bin}}/aiseeu demo")
  end
end
'''


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--local", action="store_true", help="Use a file URL for isolated CI")
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(render(args.archive, args.local))
