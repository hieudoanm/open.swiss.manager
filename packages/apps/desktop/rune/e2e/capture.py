#!/usr/bin/env python3
"""End-to-end capture for OpenSwissManager (Rune).

Runs the debug binary headlessly — Rune's ``--snap`` renders the view tree
offscreen to PNG at a virtual timestamp, so no window, no Screen Recording
permission, and no real display are needed. The app reads the seeded fixture
database in e2e/fixtures/db (SWISS_MANAGER_DB_DIR — run e2e/seed_db.sh first
if missing; mock tournament data only). Theme is forced with
RUNE_THEME=light|dark; SWISS_MANAGER_OPEN deep-links into a tournament and
SWISS_MANAGER_TAB picks the section (players|pairings|standings|reports —
see src/state.rs).

    python3 e2e/capture.py

Output: e2e/screenshots/{light,dark}/NN-name.png
"""

import argparse
import os
import subprocess
import sys
from pathlib import Path

APP_DIR = Path(__file__).resolve().parent.parent
E2E_DIR = Path(__file__).resolve().parent
SHOTS = E2E_DIR / "screenshots"
DB_DIR = E2E_DIR / "fixtures" / "db"
DEFAULT_BINARY = APP_DIR / "target" / "debug" / "swiss-manager-rune"

# (shot name, SWISS_MANAGER_OPEN / SWISS_MANAGER_TAB or None for the list)
SCENARIOS = [
    ("01-tournaments", None, None),
    ("02-players", "mock", "players"),
    ("03-pairings", "mock", "pairings"),
    ("04-standings", "mock", "standings"),
    ("05-reports", "mock", "reports"),
]

SIZE = "1180x760"  # AppSpec window size (main.rs)
SCALE = "2"
AT = "2"


def run_scenario(binary: Path, theme: str, name: str,
                 open_name: str | None, tab: str | None) -> bool:
    env = dict(os.environ)
    env["RUNE_THEME"] = theme
    env["SWISS_MANAGER_DB_DIR"] = str(DB_DIR)
    env.pop("SWISS_MANAGER_OPEN", None)
    env.pop("SWISS_MANAGER_TAB", None)
    if open_name:
        env["SWISS_MANAGER_OPEN"] = open_name
    if tab:
        env["SWISS_MANAGER_TAB"] = tab
    out = SHOTS / theme / f"{name}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(binary),
        "--snap", str(out),
        "--at", AT,
        "--size", SIZE,
        "--scale", SCALE,
    ]
    proc = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=120)
    if proc.returncode != 0 or not out.exists():
        print(f"FAIL {theme}/{name}: rc={proc.returncode}\n{proc.stderr[-800:]}")
        return False
    print(f"shot {out}")
    return True


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--theme", choices=["light", "dark", "both"], default="both")
    ap.add_argument("--scenario", help="run scenarios whose name starts with this")
    args = ap.parse_args()

    binary = DEFAULT_BINARY
    if not binary.exists():
        sys.exit(f"error: no binary at {binary}; run `cargo build` first")
    if not (DB_DIR / "swiss-manager.db").exists():
        sys.exit(f"error: no fixture db at {DB_DIR}; run e2e/seed_db.sh first")

    themes = ["light", "dark"] if args.theme == "both" else [args.theme]
    results = []
    for theme in themes:
        for name, open_name, tab in SCENARIOS:
            if args.scenario and not name.startswith(args.scenario):
                continue
            results.append(run_scenario(binary, theme, name, open_name, tab))

    ok = all(results)
    print(f"\n{'PASS' if ok else 'FAIL'}: {sum(results)}/{len(results)} scenarios")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
