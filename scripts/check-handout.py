#!/usr/bin/env python3
"""Checks a folder that goes to the ops users, such as the USB stick: lists what is in it, and
opens the reference file and every customer package on an empty data folder, as an ops user does.
Passes when there is an installer, one reference file, and every package opens without a warning.

Usage: scripts/check-handout.py FOLDER [--customers NAME ...] [--binary dev-server] [--out FOLDER]

Without --customers it expects one package per folder in docs/VS, except stammdaten. Without
--binary it runs `cargo build -p dev-server` first. It only reads FOLDER; what it writes is in
--out (default target/check-handout), which it empties at the start.
"""

import argparse
import re
import shutil
import sys
from pathlib import Path

from dev_server import ROOT, Refused, Server, build

INSTALLERS = (".exe", ".msi", ".dmg", ".appimage", ".deb", ".rpm")
GUIDES = (".pdf", ".md", ".html", ".docx")


def plain(name):
    return re.sub(r"[^a-z0-9]", "", name.lower())


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("folder", type=Path)
    parser.add_argument("--customers", nargs="+")
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "check-handout")
    parser.add_argument("--port", type=int, default=8823)
    options = parser.parse_args()
    # A Windows console can't print every character of a warning.
    sys.stdout.reconfigure(errors="replace")

    folder = options.folder.resolve()
    if not folder.is_dir():
        sys.exit(f"{folder} is not a folder")
    found = sorted(path for path in folder.rglob("*") if path.is_file())
    team_files = [path for path in found if path.suffix == ".matchduck"]
    references = [path for path in team_files if path.name.startswith("matchduck_reference_")]
    packages = [path for path in team_files if "_package_" in path.name]
    installers = [path for path in found if path.suffix.lower() in INSTALLERS]
    guides = [path for path in found if path.suffix.lower() in GUIDES]
    listed = set(references + packages + installers + guides)
    expected = options.customers
    if expected is None:
        dumps = ROOT / "docs" / "VS"
        expected = sorted(path.name for path in dumps.iterdir() if path.is_dir() and path.name != "stammdaten") if dumps.is_dir() else []

    problems = []
    notes = []
    print(f"== {folder}")
    for label, paths in (("installer", installers), ("reference file", references), ("package", packages), ("guide", guides)):
        for path in paths:
            print(f"   {label}: {path.relative_to(folder)}")
    for path in found:
        if path not in listed:
            print(f"   other: {path.relative_to(folder)}")
    if not installers:
        problems.append("No installer in the folder.")
    elif not any(path.suffix.lower() in (".exe", ".msi") for path in installers):
        notes.append("No Windows installer (.exe or .msi) in the folder.")
    if len(references) != 1:
        problems.append(f"{len(references)} reference files in the folder; there must be exactly one.")
    if not packages:
        problems.append("No customer package in the folder.")
    if not guides:
        notes.append("No guide in the folder (docs/guide.md, section \"As an ops user\").")
    if problems and (len(references) != 1 or not packages):
        finish(problems, notes)

    binary = options.binary or build()
    out = options.out.resolve()
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    server = Server("check", binary, options.port, out)
    opened = {}
    try:
        server.start()
        print("\n== Open the reference file")
        preview = server.call("inspectTransferFile", {"file": str(references[0])})
        result = server.call("openTransferFile", {"file": str(references[0])})
        numbers = (result.get("reference") or {}).get("numbers")
        print(f"   {references[0].name}: matchduck {preview['appVersion']}, {preview['createdAt']}, sources {preview['sources']}")
        if numbers:
            print(f"   numbers: {numbers}")
        for warning in preview["warnings"] + result["warnings"]:
            problems.append(f"{references[0].name}: {warning}")

        print("\n== Open the packages")
        for package in packages:
            try:
                preview = server.call("inspectTransferFile", {"file": str(package)})
                result = server.call("openTransferFile", {"file": str(package)})
            except Refused as refused:
                problems.append(f"{package.name}: {refused}")
                print(f"   {package.name}: REFUSED")
                continue
            customer = preview["customer"]
            counts = result["customer"]["counts"]
            warnings = list(dict.fromkeys(preview["warnings"] + result["warnings"]))
            print(f"   {package.name}: {customer}, {counts['theaters']} theaters, {counts['review']} in review, "
                  f"{counts['auto']} automatic, {preview['decisionsInFile']} decisions in the file, "
                  f"{len(warnings)} warnings")
            for warning in warnings:
                problems.append(f"{package.name}: {warning}")
            if result["skipped"]:
                problems.append(f"{package.name}: {len(result['skipped'])} decisions of the package weren't added.")
            if result["customer"].get("outdated") or result["customer"].get("problem"):
                problems.append(f"{package.name}: the run is outdated or has a problem after opening.")
            if plain(customer) in opened:
                problems.append(f"{package.name} and {opened[plain(customer)]} are both for {customer}.")
            opened[plain(customer)] = package.name
    finally:
        server.stop()

    missing = [name for name in expected if plain(name) not in opened]
    if missing:
        notes.append("No package for: " + ", ".join(missing) + ".")
    finish(problems, notes)


def finish(problems, notes):
    print("\n== Result")
    for problem in problems:
        print(f"   PROBLEM: {problem}")
    for note in notes:
        print(f"   check: {note}")
    print("\nFAILED" if problems else "\nPASSED" + (", with points to check" if notes else ""))
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
