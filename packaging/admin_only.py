"""A folder that only administrators may change, for the checks and tests that run Libre Panel
with administrator rights (a Windows runner of CI is an administrator).

With those rights Libre Panel loads plugin folders, starts programs and writes its picture
file only where nobody without them may change the file or folder, as its owner and DACL say
(rust/rights/src/acl.rs, libre_panel.rights): a folder made in Program Files is not one by
itself. Its owner is the account that made it, which may change its DACL, and Program Files'
CREATOR OWNER entry gives that account full rights in it. :func:`admin_only` makes it one
after the folder and what the check lays in it are made: SYSTEM and the Administrators group
with full rights, Users with reading and running, nothing inherited from above, and the
Administrators group the owner of the folder and of everything in it.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

# SYSTEM, the Administrators group, Users (by their well-known SIDs: every language of Windows)
SYSTEM, ADMINISTRATORS, USERS = "*S-1-5-18", "*S-1-5-32-544", "*S-1-5-32-545"


def commands(folder: Path) -> list[list[str]]:
    """The icacls calls that make ``folder`` one only administrators may change."""
    grants = [f"{SYSTEM}:(OI)(CI)F", f"{ADMINISTRATORS}:(OI)(CI)F", f"{USERS}:(OI)(CI)RX"]
    return [
        # (its entries its own, which what is in it inherits anew: the account's goes)
        ["icacls", str(folder), "/inheritance:r", "/grant:r", *grants, "/Q"],
        ["icacls", str(folder), "/setowner", ADMINISTRATORS, "/T", "/C", "/Q"],
    ]


def admin_only(folder: Path) -> None:
    """On Windows: ``folder`` and what is in it changeable by administrators alone (see the
    module). Elsewhere nothing: as root Libre Panel judges by owner and mode, and a folder root
    makes is root's."""
    if sys.platform != "win32":
        return
    for command in commands(folder):
        done = subprocess.run(command, capture_output=True, text=True, check=False)
        if done.returncode != 0:
            raise SystemExit(f"FAIL: {' '.join(command)}: {done.stdout}{done.stderr}")
