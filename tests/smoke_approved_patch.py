"""Synthetic approved patch test. No model, no user repository."""
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from review_instrumentation_patch import review


def git(root, *args):
    return subprocess.check_output(["git", "-C", str(root), *args])


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        git(root, "init", "-q")
        (root / "gateway.py").write_text("client.responses.create(x)\n")
        (root / "other.py").write_text("pass\n")
        git(root, "add", ".")
        git(root, "-c", "user.name=CI", "-c", "user.email=ci@example.invalid", "-c", "commit.gpgsign=false", "commit", "-qm", "fixture")
        revision = git(root, "rev-parse", "HEAD").decode().strip()
        blob = git(root, "rev-parse", "HEAD:gateway.py").decode().strip()
        plan = {"schema":"aiseeu.instrumentation-plan.v1", "revision":revision, "sites":[{"file":"gateway.py","blob":blob}]}
        (root / "gateway.py").write_text("# reviewed\nclient.responses.create(x)\n")
        patch = git(root, "diff")
        git(root, "restore", "gateway.py")
        result = review(root, plan, patch)
        assert result["mode"] == "preview_only"
        assert not git(root, "diff")
        try:
            review(root, plan, patch, "wrong")
            raise AssertionError("wrong digest accepted")
        except ValueError:
            pass
        (root / "other.py").write_text("pass\n# disallowed\n")
        other = git(root, "diff")
        git(root, "restore", "other.py")
        try:
            review(root, plan, other)
            raise AssertionError("foreign path accepted")
        except ValueError:
            pass
        result = review(root, plan, patch, result["patch_sha256"])
        assert result["mode"] == "applied_unstaged"
        assert git(root, "diff") == patch
        assert not git(root, "diff", "--cached")
        print("Owner-approved patch smoke passed")


if __name__ == "__main__":
    main()
