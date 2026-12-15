#!/usr/bin/env python3
"""Restore drill of docs/tasks/11-team-ui.md: two dev servers on two empty data folders,
A as the coordinator and B as an ops user. Passes when the three fill scripts are equal
apart from their header lines.

Usage: scripts/restore-drill.py [--data VS_DATA] [--binary dev-server] [--out FOLDER]

Without --binary it runs `cargo build -p dev-server` first. Everything it writes is in
--out (default target/restore-drill), which it empties at the start.
"""

import argparse
import json
import re
import shutil
import sys
from pathlib import Path

from dev_server import ROOT, Refused, Server, build

CUSTOMER = "TOBIS"
TOBIS_FILES = ["dbo_Theater_2026-12-07_123050.sql", "dbo_Adresse_2026-12-07_123050.sql", "dbo_Ort_2026-12-07_123050.sql"]
SHARC_FILE = "sharc/2026-12-03 FFA SHARC.xlsx"
ACCEPTS = 10
REJECTS = 2


def step(text):
    print(f"\n== {text}")


def warnings_of(label, report, found):
    for warning in report.get("warnings") or []:
        found.append(f"{label}: {warning}")
        print(f"   warning: {warning}")


def export(server, folder):
    folder.mkdir(parents=True)
    result = server.call("exportFill", {"customer": CUSTOMER, "directory": str(folder)})
    print(f"   {server.name} exported {result['filled']} fills, {result['rejected']} rejected, {result['reviewOpen']} open")
    return result


def open_files(server, reference_file, package_file, found):
    report = server.call("openTransferFile", {"file": reference_file})
    warnings_of(f"{server.name} reference file", report, found)
    report = server.call("openTransferFile", {"file": package_file})
    warnings_of(f"{server.name} package", report, found)
    return report


def body(path):
    """The file without its leading comment lines, which carry the times."""
    lines = Path(path).read_text(encoding="utf-8-sig").splitlines()
    start = next((index for index, line in enumerate(lines) if not line.startswith("--")), len(lines))
    return lines[start:]


def header(path):
    lines = Path(path).read_text(encoding="utf-8-sig").splitlines()
    kept = [line for line in lines[: len(lines) - len(body(path))]]
    return [re.sub(r"\d{4}-\d{2}-\d{2} \d{2}:\d{2}", "TIME", line) for line in kept]


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--data", type=Path, default=ROOT.parent / "sharc_dev_data" / "VS_DATA")
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "restore-drill")
    parser.add_argument("--ports", type=int, nargs=2, default=[8821, 8822])
    options = parser.parse_args()

    sources = [options.data / name for name in TOBIS_FILES + [SHARC_FILE]]
    missing = [str(path) for path in sources if not path.exists()]
    if missing:
        sys.exit("missing: " + ", ".join(missing) + "\npass the folder with --data")

    binary = options.binary or build()

    out = options.out.resolve()
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    files = out / "files"
    files.mkdir()

    a = Server("A", binary, options.ports[0], out)
    b = Server("B", binary, options.ports[1], out)
    found = []
    record = {}
    try:
        step("1. A: import, reference, fill, package")
        a.start()
        tobis = a.call("importFiles", {"paths": [str(path) for path in sources[:3]], "prefix": "tobis"})
        sharc = a.call("importFiles", {"paths": [str(sources[3])], "prefix": "sharc"})
        for outcome in tobis["outcomes"] + sharc["outcomes"]:
            print(f"   {outcome['table']}: {outcome['status']}, {outcome['rows']} rows")
        theater = a.call("suggestTheaterSource", {"table": tobis["outcomes"][0]["table"]})
        sheets = [a.call("suggestTheaterSource", {"table": outcome["table"]}) for outcome in sharc["outcomes"]]
        a.call("setReferenceSource", {"source": {"name": "TOBIS", "tables": [theater]}})
        a.call("setReferenceSource", {"source": {"name": "SHARC", "tables": sheets}})
        reference = a.call("exportReference", {"directory": str(files)})
        print(f"   reference: {reference['manifest']['numbers']}, stamp {reference['manifest']['referenceStamp']}")
        run = a.call("runFill", {"customer": CUSTOMER, "source": theater})
        print(f"   run: {run['counts']}")
        print(f"   matcher check: {run['check']}")
        package = a.call("createPackage", {"customer": CUSTOMER, "directory": str(files)})
        record["runA"] = run

        step("2. B: open the files, decide, export")
        b.start()
        open_files(b, reference["file"], package["file"], found)
        accepted = []
        for row in b.call("fillRows", {"customer": CUSTOMER, "status": "review"}):
            if len(accepted) == ACCEPTS:
                break
            if row["proposedFfa"] is None:
                continue
            decision = {"kind": "accept", "ffaNr": row["proposedFfa"]}
            try:
                b.call("decideFill", {"customer": CUSTOMER, "theaterId": row["theaterId"], "decision": decision})
                accepted.append(row["theaterId"])
            except Refused as refused:
                print(f"   not accepted: {refused}")
        rejected = []
        for row in b.call("fillRows", {"customer": CUSTOMER, "status": "auto"})[:REJECTS]:
            b.call("decideFill", {"customer": CUSTOMER, "theaterId": row["theaterId"], "decision": {"kind": "reject"}})
            rejected.append(row["theaterId"])
        print(f"   accepted {accepted}, rejected {rejected}")
        first = export(b, out / "export-B-before")

        step("3. B: delete the data folder, open the files and the decisions file, export")
        b.stop()
        shutil.rmtree(b.data)
        b.start()
        open_files(b, reference["file"], package["file"], found)
        preview = b.call("loadDecisions", {"file": first["decisions"], "mode": "preview"})
        print(f"   in the file: {preview['decisions']}")
        restored = b.call("loadDecisions", {"file": first["decisions"], "mode": "fileWins"})
        warnings_of("B decisions file", restored, found)
        second = export(b, out / "export-B-restored")
        record["loadB"] = restored

        step("4. A: load B's decisions file, the file wins, export")
        collected = a.call("loadDecisions", {"file": first["decisions"], "mode": "fileWins"})
        warnings_of("A decisions file", collected, found)
        third = export(a, out / "export-A")
        record["loadA"] = collected
    finally:
        a.stop()
        b.stop()

    step("Result")
    failed = False
    exports = {"B before": first, "B restored": second, "A": third}
    for label, load in (("B", restored), ("A", collected)):
        print(f"   LoadReport {label}: decisions {load['decisions']}, skipped {len(load['skipped'])}, "
              f"result differences {len(load['resultDifferences'])}")
        if load["skipped"] or load["resultDifferences"]:
            failed = True
    for key, name, must in (("script", "fill script", True), ("undoScript", "undo script", True),
                            ("conflicts", "conflicts", False), ("report", "report", False)):
        bodies = {label: body(result[key]) for label, result in exports.items()}
        equal = len({tuple(lines) for lines in bodies.values()}) == 1
        print(f"   {name}: {'equal' if equal else 'DIFFERENT'} ({len(bodies['A'])} lines without the header)")
        if not equal:
            failed = failed or must
            for label in ("B restored", "A"):
                differing = [index for index, pair in enumerate(zip(bodies["B before"], bodies[label])) if pair[0] != pair[1]]
                if differing or len(bodies["B before"]) != len(bodies[label]):
                    print(f"      B before / {label}: {len(differing)} lines differ, "
                          f"{len(bodies['B before'])} / {len(bodies[label])} lines; first at {differing[:1]}")
    headers = {label: header(result["script"]) for label, result in exports.items()}
    if len({tuple(lines) for lines in headers.values()}) != 1:
        print("   fill script headers differ beyond the times:")
        for label, lines in headers.items():
            print(f"      {label}: {lines[2:5]}")
    print(f"   warnings: {len(found)}")
    for warning in found:
        print(f"      {warning}")
    if len(accepted) < ACCEPTS or len(rejected) < REJECTS:
        failed = True
        print(f"   only {len(accepted)} accepted and {len(rejected)} rejected")

    record.update(exports=exports, warnings=found, accepted=accepted, rejected=rejected, passed=not failed)
    (out / "report.json").write_text(json.dumps(record, indent=2, ensure_ascii=False))
    print(f"\n{'FAILED' if failed else 'PASSED'}; details in {out / 'report.json'}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
