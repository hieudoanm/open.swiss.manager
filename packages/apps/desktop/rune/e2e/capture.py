#!/usr/bin/env python3
"""End-to-end capture for OpenSwissManager (Rune).

Runs the debug binary headlessly — Rune's ``--snap`` renders the view tree
offscreen to PNG at a virtual timestamp, so no window, no Screen Recording
permission, and no real display are needed. The app reads the seeded fixture
database in e2e/fixtures/db (SWISS_MANAGER_DB_DIR — run e2e/seed_db.sh first
if missing; mock tournament data only). Theme is forced with
RUNE_THEME=light|dark; SWISS_MANAGER_OPEN deep-links into a tournament,
SWISS_MANAGER_TAB picks the section (players|pairings|standings|reports —
see src/state.rs), and SWISS_MANAGER_PROJECTOR enters display mode. The
workflow GIF replays a scripted round-pairing and keyboard result-entry
session against a temporary copy of the fixture.

    python3 e2e/capture.py

Output: e2e/screenshots/{light,dark}/NN-name.png and
e2e/screenshots/workflow.gif
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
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
    ("06-projector", "mock", "pairings"),
]

SIZE = "1180x760"  # AppSpec window size (main.rs)
SCALE = "2"
AT = "2"


def scenario_env(theme: str, db_dir: Path, open_name: str | None, tab: str | None) -> dict[str, str]:
    env = dict(os.environ)
    env["RUNE_THEME"] = theme
    env["SWISS_MANAGER_DB_DIR"] = str(db_dir)
    env.pop("SWISS_MANAGER_OPEN", None)
    env.pop("SWISS_MANAGER_TAB", None)
    env.pop("SWISS_MANAGER_PROJECTOR", None)
    if open_name:
        env["SWISS_MANAGER_OPEN"] = open_name
    if tab:
        env["SWISS_MANAGER_TAB"] = tab
    return env


def run_scenario(binary: Path, theme: str, name: str,
                 open_name: str | None, tab: str | None) -> bool:
    env = scenario_env(theme, DB_DIR, open_name, tab)
    if name == "06-projector":
        env["SWISS_MANAGER_PROJECTOR"] = "1"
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


def write_tree(binary: Path, db_dir: Path, out: Path,
               open_name: str | None = None, tab: str | None = None) -> bool:
    env = scenario_env("light", db_dir, open_name, tab)
    cmd = [
        str(binary),
        "--tree", str(out),
        "--at", "0.5",
        "--size", SIZE,
        "--scale", "1",
    ]
    proc = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=120)
    return proc.returncode == 0 and out.exists()


def center(tree_path: Path, label: str) -> tuple[float, float]:
    tree = json.loads(tree_path.read_text())
    matches = [e for e in tree["elements"] if e.get("text") == label]
    if not matches:
        raise ValueError(f"no element labelled {label!r} in {tree_path}")
    x, y, w, h = matches[0]["rect"]
    return (x + w / 2.0, y + h / 2.0)


def build_workflow_script(binary: Path, db_dir: Path, tmp: Path) -> Path:
    list_tree = tmp / "list-tree.json"
    pairings_tree = tmp / "pairings-tree.json"
    if not write_tree(binary, db_dir, list_tree):
        raise RuntimeError("could not capture the tournament-list element tree")
    if not write_tree(binary, db_dir, pairings_tree, "mock", "pairings"):
        raise RuntimeError("could not capture the pairings element tree")

    open_at = center(list_tree, "Open")
    pair_at = center(pairings_tree, "Pair round 3")
    standings_at = center(pairings_tree, "Standings")
    projector_at = center(pairings_tree, "Projector")
    reports_at = center(pairings_tree, "Reports")

    events = [
        {"t": 0.5, "type": "tap", "x": round(open_at[0], 1), "y": round(open_at[1], 1)},
        {"t": 1.7, "type": "tap", "x": round(pair_at[0], 1), "y": round(pair_at[1], 1)},
    ]
    keys = ["1", "d", "0", "1", "0", "d", "1", "0", "d", "1"]
    for index, key in enumerate(keys):
        events.append({"t": round(2.9 + index * 0.45, 2), "type": "key", "name": key})
    events.extend([
        {"t": 8.0, "type": "tap", "x": round(standings_at[0], 1), "y": round(standings_at[1], 1)},
        {"t": 9.4, "type": "tap", "x": round(projector_at[0], 1), "y": round(projector_at[1], 1)},
        {"t": 11.2, "type": "key", "name": "Escape"},
        {"t": 12.0, "type": "tap", "x": round(reports_at[0], 1), "y": round(reports_at[1], 1)},
        {"t": 13.2, "type": "mark", "name": "end"},
    ])
    path = tmp / "workflow-script.json"
    path.write_text(json.dumps(events, indent=2) + "\n")
    return path


def run_workflow(binary: Path) -> bool:
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        print("FAIL workflow: ffmpeg is required to encode workflow.gif")
        return False

    out = SHOTS / "workflow.gif"
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="swiss-rune-capture-") as td:
        tmp = Path(td)
        work_db_dir = tmp / "db"
        work_db_dir.mkdir()
        shutil.copy2(DB_DIR / "swiss-manager.db", work_db_dir / "swiss-manager.db")
        try:
            script = build_workflow_script(binary, work_db_dir, tmp)
        except (RuntimeError, ValueError) as error:
            print(f"FAIL workflow: {error}")
            return False

        mp4 = tmp / "workflow.mp4"
        env = scenario_env("light", work_db_dir, None, None)
        cmd = [
            str(binary),
            "--script", str(script),
            "--video", str(mp4),
            "--duration", "auto",
            "--fps", "30",
            "--video-fps", "30",
            "--size", SIZE,
            "--scale", "1",
        ]
        proc = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=180)
        if proc.returncode != 0 or not mp4.exists():
            print(f"FAIL workflow video: rc={proc.returncode}\n{proc.stderr[-1200:]}")
            return False

        palette_filter = (
            "fps=12,scale=900:-1:flags=lanczos,split[s0][s1];"
            "[s0]palettegen=max_colors=128[p];"
            "[s1][p]paletteuse=dither=bayer:bayer_scale=4"
        )
        gif = subprocess.run(
            [ffmpeg, "-hide_banner", "-loglevel", "error", "-y",
             "-i", str(mp4), "-vf", palette_filter, str(out)],
            capture_output=True,
            text=True,
            timeout=120,
        )
        if gif.returncode != 0 or not out.exists():
            print(f"FAIL workflow gif: rc={gif.returncode}\n{gif.stderr[-800:]}")
            return False
        print(f"shot {out}")
        return True


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--theme", choices=["light", "dark", "both"], default="both")
    ap.add_argument("--scenario", help="run scenarios whose name starts with this")
    ap.add_argument("--skip-gif", action="store_true", help="capture only the still screenshots")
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
    if not args.skip_gif and not args.scenario:
        results.append(run_workflow(binary))

    ok = all(results)
    print(f"\n{'PASS' if ok else 'FAIL'}: {sum(results)}/{len(results)} captures")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
