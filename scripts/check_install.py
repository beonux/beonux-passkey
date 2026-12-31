# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Check an installation: the files that belong there, and that the service is started as it asks. `--gone` checks that none is left."""

import re
import shutil
import subprocess
import sys
from pathlib import Path

WANTED = {
    "usr/lib/beonux/beonux-passkeyd",
    "usr/lib/systemd/system/beonux-passkey.service",
    "usr/lib/sysusers.d/beonux-passkey.conf",
    "usr/lib/udev/rules.d/70-beonux-passkey.rules",
    "usr/share/licenses/beonux-passkey/Apache-2.0.txt",
    "usr/share/licenses/beonux-passkey/MIT.txt",
    "usr/share/man/man8/beonux-passkeyd.8",
    "usr/share/polkit-1/actions/org.beonux.passkey.policy",
}


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def compare(stage: Path, wanted: set[str]) -> set[str]:
    """The files below this folder, which have to be these."""
    found = {str(path.relative_to(stage)) for path in stage.rglob("*") if path.is_file()}
    if found != wanted:
        raise SystemExit(f"installation: missing {sorted(wanted - found)}, not expected {sorted(found - wanted)}")
    return found


def main() -> None:
    stage = Path(sys.argv[1])
    if "--gone" in sys.argv:
        compare(stage, set())
        print("installation: nothing is left of it")
        return
    found = compare(stage, WANTED)

    # Without arguments the program opens nothing and says which ones it needs.
    program = stage / "usr/lib/beonux/beonux-passkeyd"
    said = subprocess.run([program], capture_output=True, text=True, timeout=10).stderr
    needs = re.search(r"needs ([A-Z ]+)", said)[1].split()

    start = re.search(r"^ExecStart=(\S+) (.+)$", read(stage / "usr/lib/systemd/system/beonux-passkey.service"), re.M)
    if start[1].lstrip("/") not in found or len(start[2].split()) != len(needs):
        raise SystemExit(f"the unit starts {start[0]}, and the program needs {needs}")

    page = stage / "usr/share/man/man8/beonux-passkeyd.8"
    synopsis = read(page).partition(".SH SYNOPSIS")[2].partition(".SH")[0]
    if re.findall(r"\b[A-Z]{3,}\b", synopsis) != needs:
        raise SystemExit(f"the manual page and the program differ: the program needs {needs}")
    if shutil.which("groff"):
        call = ["groff", "-man", "-Tutf8", "-ww", "-z", page]
        complaints = subprocess.run(call, capture_output=True, text=True).stderr
        if complaints:
            raise SystemExit(complaints)
    else:
        print("the layout of the manual page was not checked, as there is no groff here")
    print(f"installation: {len(found)} files, and the unit gives the service its {len(needs)} paths")


if __name__ == "__main__":
    main()
