#!/usr/bin/env python3
"""A prioritized checklist of the vanilla branches no passing harness matched yet.

    python3 tools/generated_checklist.py .local/vanilla-coverage/summary.json
    python3 tools/generated_checklist.py .local/vanilla-coverage --out-dir DIR
    python3 tools/generated_checklist.py --help

The input is a coverage report from tools/vanilla_coverage.py (its
`summary.json`, schema 1; a folder holding one is accepted too). Only the
report's per-class branch and instruction counters are read, so a partial
report — a handful of harnesses, or a hand-made file with just `classes` —
works as well as a full nightly one. Nothing is re-measured here and the
coverage format is not forked.

The output is deterministic in the input: no clock, no paths, no input-order
dependence (shuffling `classes` changes nothing).

- `checklist.json` (with --out-dir): totals, and the packages, areas and
  classes that still have missed branches, each ranked. A class is
  `uncovered` when no branch of it ran, `partial` when some did.
- `checklist.md` (with --out-dir): the same as a Markdown checklist grouped
  by area, then package, then class, ready to paste into an issue.
- stdout: a short human summary (headline totals and the top packages).

Ranking, for packages, areas and classes alike: missed branches descending,
then missed instructions descending, then name ascending — biggest prize
first, ties broken without reference to input order. Classes with no missed
branches are counted in the totals but not listed; branch coverage is the
ranking metric because it is the coverage tool's definition of *matched*.

Generated checklists are never committed: write them wherever --out-dir
points (a coverage folder is the natural home) and regenerate after the
next coverage run.
"""

import argparse
import json
from pathlib import Path
import sys


def _pct(covered, total):
    return round(100 * covered / total, 4) if total else None


def _counter(entry, kind, name):
    """{covered, missed, total, pct} for one counter of a class entry."""
    raw = entry.get(kind) or {}
    if not isinstance(raw, dict):
        raise ValueError(f"class {name}: {kind} must be an object with covered/missed")
    counts = {}
    for field in ("covered", "missed"):
        value = raw.get(field, 0)
        if isinstance(value, bool) or not isinstance(value, int) or value < 0:
            raise ValueError(f"class {name}: {kind}.{field} must be a non-negative integer, got {value!r}")
        counts[field] = value
    total = counts["covered"] + counts["missed"]
    return {**counts, "total": total, "pct": _pct(counts["covered"], total)}


def _area(package):
    """The coverage tool's area for a dotted package: its first three segments."""
    segments = package.split(".") if package else []
    return ".".join(segments[:3]) if len(segments) > 2 else package


def _normalise(entry, seen):
    if not isinstance(entry, dict):
        raise ValueError(f"class entries must be objects, got {entry!r}")
    name = entry.get("name")
    if not isinstance(name, str) or "." not in name:
        raise ValueError(f"class name must be a dotted name, got {name!r}")
    if name in seen:
        raise ValueError(f"duplicate class in report: {name}")
    seen.add(name)
    package = entry.get("package")
    if package is None:
        package = name.rpartition(".")[0]
    if not isinstance(package, str) or not package or not name.startswith(package + "."):
        raise ValueError(f"class {name}: package must be a non-empty prefix of the class name")
    side = entry.get("side") or "unknown"
    if not isinstance(side, str):
        raise ValueError(f"class {name}: side must be a string")
    branches = _counter(entry, "branches", name)
    instructions = _counter(entry, "instructions", name)
    status = None
    if branches["missed"]:
        status = "uncovered" if not branches["covered"] else "partial"
    return {"name": name, "package": package, "area": _area(package), "side": side,
            "status": status, "branches": branches, "instructions": instructions}


def _ranked_key(item):
    return (-item["branches"]["missed"], -item["instructions"]["missed"], item["name"])


def _aggregate(classes, key):
    """Per-key totals over every class (listed or not), then ranked, missed only."""
    groups = {}
    for entry in classes:
        group = groups.setdefault(entry[key], {
            "branches": {"covered": 0, "missed": 0}, "instructions": {"covered": 0, "missed": 0},
            "classes_total": 0, "classes_with_missed": 0, "uncovered": 0, "partial": 0})
        group["classes_total"] += 1
        for kind in ("branches", "instructions"):
            group[kind]["covered"] += entry[kind]["covered"]
            group[kind]["missed"] += entry[kind]["missed"]
        if entry["status"]:
            group["classes_with_missed"] += 1
            group[entry["status"]] += 1
    ranked = []
    for name, group in groups.items():
        if not group["branches"]["missed"]:
            continue
        for kind in ("branches", "instructions"):
            total = group[kind]["covered"] + group[kind]["missed"]
            group[kind] = {**group[kind], "total": total,
                           "pct": _pct(group[kind]["covered"], total)}
        ranked.append({key: name, **group})
    ranked.sort(key=lambda item: (-item["branches"]["missed"], -item["instructions"]["missed"], item[key]))
    for index, item in enumerate(ranked, 1):
        item["rank"] = index
    return ranked


def build_checklist(summary):
    """The checklist document for a vanilla-coverage summary (schema 1)."""
    if not isinstance(summary, dict):
        raise ValueError("coverage report must be a JSON object")
    if "schema" in summary and summary["schema"] != 1:
        raise ValueError(f"unsupported coverage schema {summary['schema']!r}: expected 1")
    raw_classes = summary.get("classes")
    if not isinstance(raw_classes, list):
        raise ValueError("coverage report has no classes list")
    seen = set()
    classes = [_normalise(entry, seen) for entry in raw_classes]

    branches = {"covered": sum(c["branches"]["covered"] for c in classes),
                "missed": sum(c["branches"]["missed"] for c in classes)}
    branches["total"] = branches["covered"] + branches["missed"]
    branches["pct"] = _pct(branches["covered"], branches["total"])
    with_missed = [c for c in classes if c["status"]]

    ranked_classes = []
    for index, entry in enumerate(sorted(with_missed, key=_ranked_key), 1):
        ranked_classes.append({"rank": index, "name": entry["name"], "package": entry["package"],
                               "area": entry["area"], "side": entry["side"], "status": entry["status"],
                               "branches": entry["branches"], "instructions": entry["instructions"]})
    packages = _aggregate(classes, "package")
    areas = _aggregate(classes, "area")
    for area in areas:
        area["packages_with_missed"] = sum(1 for p in packages if _area(p["package"]) == area["area"])

    run = summary.get("run") if isinstance(summary.get("run"), dict) else {}
    return {
        "schema": 1,
        "source": {key: summary.get(key) for key in
                   ("minecraft_version", "jacoco_version", "generated_at", "definition")}
                  | {"harnesses": {key: run[key] for key in ("selected", "passed", "failed") if key in run}},
        "totals": {
            "branches": branches,
            "classes_total": len(classes),
            "classes_with_missed_branches": len(with_missed),
            "uncovered_classes": sum(1 for c in classes if c["status"] == "uncovered"),
            "partial_classes": sum(1 for c in classes if c["status"] == "partial"),
            "classes_without_missed_branches": len(classes) - len(with_missed),
            "packages_with_missed_branches": len(packages),
        },
        "areas": areas,
        "packages": packages,
        "classes": ranked_classes,
    }


def _shown(pct):
    return f"{pct:.1f}%" if pct is not None else "n/a"


def _plural(count, word):
    return f"{count} {word}" if count == 1 else f"{count} {word}s"


def checklist_text(checklist):
    """The full Markdown checklist: by area, then package, then class."""
    totals = checklist["totals"]
    branches = totals["branches"]
    lines = ["# Vanilla branches not yet matched",
             "",
             "Generated by `tools/generated_checklist.py` from a `tools/vanilla_coverage.py` report; "
             "regenerate it after a coverage run rather than editing it. A class is listed when a "
             "passing harness has not run some of its branches: `uncovered` means none ran, "
             "`partial` means some did. Ranked by missed branches, then missed instructions, then name.",
             "",
             f"Branch coverage: {branches['covered']:,} of {branches['total']:,} branches "
             f"({_shown(branches['pct'])}, {branches['missed']:,} missed). "
             f"{totals['classes_with_missed_branches']:,} of {totals['classes_total']:,} classes have "
             f"missed branches ({totals['uncovered_classes']:,} uncovered, {totals['partial_classes']:,} partial) "
             f"in {_plural(totals['packages_with_missed_branches'], 'package')}.",
             ""]
    if not checklist["classes"]:
        lines.append("Nothing to list: no class in the report has a missed branch.")
        return "\n".join(lines) + "\n"
    for area in checklist["areas"]:
        lines.append(f"## {area['area']} — {area['branches']['missed']:,} missed branches")
        lines.append("")
        for package in (p for p in checklist["packages"] if _area(p["package"]) == area["area"]):
            lines.append(f"### {package['package']} — {package['branches']['missed']:,} missed branches "
                         f"({_shown(package['branches']['pct'])} covered, {package['uncovered']} uncovered, "
                         f"{package['partial']} partial)")
            lines.append("")
            for entry in (c for c in checklist["classes"] if c["package"] == package["package"]):
                short = entry["name"][len(package["package"]) + 1:]
                lines.append(f"- [ ] {short} — {entry['branches']['missed']:,} missed branches "
                             f"({entry['branches']['covered']:,}/{entry['branches']['total']:,}, "
                             f"{_shown(entry['branches']['pct'])}), {entry['status']}, {entry['side']}")
            lines.append("")
    return "\n".join(lines).rstrip("\n") + "\n"


def summary_text(checklist, top=20):
    """The short human summary: headline totals and the top-ranked packages."""
    totals = checklist["totals"]
    branches = totals["branches"]
    lines = [f"Vanilla branches not yet matched: {branches['missed']:,} missed of {branches['total']:,} "
             f"({_shown(branches['pct'])} covered) across {totals['classes_with_missed_branches']:,} classes "
             f"({totals['uncovered_classes']:,} uncovered, {totals['partial_classes']:,} partial) "
             f"in {_plural(totals['packages_with_missed_branches'], 'package')}."]
    if checklist["packages"]:
        shown = checklist["packages"] if top <= 0 else checklist["packages"][:top]
        lines += ["", "Top packages by missed branches:"]
        for package in shown:
            lines.append(f"  {package['rank']}. {package['package']} — {package['branches']['missed']:,} missed "
                         f"({_shown(package['branches']['pct'])} covered, {package['uncovered']} uncovered, "
                         f"{package['partial']} partial)")
        if len(shown) < len(checklist["packages"]):
            lines.append(f"  … and {_plural(len(checklist['packages']) - len(shown), 'more package')} "
                         f"(see the full checklist with --out-dir)")
    return "\n".join(lines) + "\n"


def load_summary(path):
    """The parsed coverage report at path (a folder holding summary.json works too)."""
    if path.is_dir():
        path = path / "summary.json"
    return json.loads(path.read_text(encoding="utf-8"))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0],
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("report", type=Path, help="a vanilla-coverage summary.json, or a folder holding one")
    parser.add_argument("--out-dir", type=Path, default=None,
                        help="write checklist.json and checklist.md into this folder (created if needed)")
    parser.add_argument("--top", type=int, default=20, help="packages in the stdout summary (default 20; 0 or less = all)")
    parser.add_argument("--quiet", action="store_true", help="print nothing (files still written with --out-dir)")
    args = parser.parse_args(argv)
    try:
        checklist = build_checklist(load_summary(args.report))
    except (OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    if args.out_dir:
        args.out_dir.mkdir(parents=True, exist_ok=True)
        (args.out_dir / "checklist.json").write_text(
            json.dumps(checklist, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        (args.out_dir / "checklist.md").write_text(checklist_text(checklist), encoding="utf-8")
    if not args.quiet:
        print(summary_text(checklist, top=args.top), end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
