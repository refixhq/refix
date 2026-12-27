"""Check that a crate has a breaking release whenever a crate that it re-exports has one.

release-plz gives a crate only a patch release when nothing but its dependencies changed.
"""

import re
import subprocess
import sys
import tomllib
from pathlib import Path


def compatible_series(manifest: str) -> list[str]:
    """Return the part of the version in `manifest` that changes with a breaking release."""
    major, minor, _ = tomllib.loads(manifest)["package"]["version"].split(".", 2)
    return [major, minor] if major == "0" else [major]


def has_breaking_release(crate: Path, base: str) -> bool:
    """Return whether the version of `crate` is a breaking release after the one at `base`."""
    manifest = crate / "Cargo.toml"
    before = subprocess.run(
        ["git", "show", f"{base}:{manifest}"],
        capture_output=True,
        check=False,
        text=True,
    )
    if before.returncode != 0:
        # The crate is new.
        return False
    return compatible_series(before.stdout) != compatible_series(manifest.read_text())


def re_exported_crates(crate: Path) -> list[Path]:
    """Return the crates of the workspace that `crate` offers items of."""
    root = (crate / "src/lib.rs").read_text() if (crate / "src/lib.rs").exists() else ""
    names = re.findall(r"^pub use (\w+)", root, re.MULTILINE)
    crates = [Path("crates") / name.replace("_", "-") for name in names]
    return [crate for crate in crates if crate.is_dir()]


def main(base: str) -> int:
    """Print each crate that needs a breaking release, and return the exit code."""
    missing = [
        (crate.name, re_exported.name)
        for crate in sorted(Path("crates").iterdir())
        for re_exported in re_exported_crates(crate)
        if has_breaking_release(re_exported, base)
        and not has_breaking_release(crate, base)
    ]
    for crate, re_exported in missing:
        print(f"{crate} re-exports {re_exported}, so it needs a breaking release too")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
