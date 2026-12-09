"""Compare expected-index/ with what the real MCT CLI returns.

Requires `mct-cli` on PATH and an index built with
`mct-cli --root . init --force --no-obsidian`. The output formats parsed here
(TOON tables) were checked against mct-cli 0.3.2; nothing is assumed beyond them.

Usage: python3 scripts/compare_with_mct.py
"""

from __future__ import annotations

import ast
import json
import pprint
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXPECTED = ROOT / "expected-index"

# declared kind (expected-index) -> kind label used by MCT
KIND_MAP = {
    "class": "class",
    "function": "function",
    "nested-function": "function",
    "method": "method",
    "module-variable": "variable",
    "class-variable": "field",
}


def call(tool: str, args: dict) -> str:
    result = subprocess.run(
        ["mct-cli", "--root", str(ROOT), "call", "--tool", tool, "--args", json.dumps(args)],
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise RuntimeError(f"{tool} failed: {result.stderr.strip() or result.stdout.strip()}")
    return result.stdout


def parse_tables(text: str) -> dict[str, list[dict[str, str]]]:
    """Parse TOON tables `name[N]{a,b,c}:` followed by indented rows."""
    tables: dict[str, list[dict[str, str]]] = {}
    columns: list[str] | None = None
    rows: list[dict[str, str]] = []
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.endswith("}:") and "[" in stripped and "{" in stripped:
            name = stripped[: stripped.index("[")]
            columns = stripped[stripped.index("{") + 1 : -2].split(",")
            rows = tables.setdefault(name, [])
        elif columns and line.startswith("  ") and stripped:
            cells = stripped.split(",", len(columns) - 1)
            rows.append(dict(zip(columns, cells)))
        else:
            columns = None
    return tables


def check_symbols(report: dict) -> None:
    index = ast.literal_eval((EXPECTED / "symbols.txt").read_text())
    text = call("list_symbols", {"path": "src/store", "limit": 20000})
    got = parse_tables(text).get("symbols", [])
    actual: dict[tuple[str, str, int], str] = {}
    by_file_name: dict[tuple[str, str], list[tuple[int, str]]] = {}
    ends: dict[tuple[str, str, int], int] = {}
    for row in got:
        path, name, line = row["path"], row["name"], int(row["line"])
        actual[(path, name, line)] = row["kind"]
        ends[(path, name, line)] = int(row["end_line"])
        if row["kind"] != "variable":
            by_file_name.setdefault((path, name), []).append((line, row["kind"]))

    missing, kind_mismatch, line_mismatch = [], [], []
    expected_keys: set[tuple[str, str, int]] = set()
    checked = 0
    for path, info in index["files"].items():
        for sym in info["symbols"]:
            want_kind = KIND_MAP.get(sym["kind"])
            if want_kind is None:
                continue
            checked += 1
            key = (path, sym["name"], sym["line"])
            expected_keys.add(key)
            label = f"{sym['qualified_name']} ({sym['kind']}) {path}:{sym['line']}"
            if key in actual:
                if actual[key] != want_kind:
                    kind_mismatch.append(f"{label}: MCT says {actual[key]}")
                continue
            near = by_file_name.get((path, sym["name"]))
            if near:
                line_mismatch.append(f"{label}: MCT lines {[n for n, _ in near]}")
            else:
                missing.append(label)

    # Parameters and locals: MCT lists them as plain `variable` rows with no
    # marker, so only presence can be compared, not their role.
    var_rows = {(p, n, ln) for (p, n, ln), k in actual.items() if k == "variable"}
    var_missing = []
    skipped_receivers = 0
    var_checked = 0
    for path, info in index["files"].items():
        for sym in info["symbols"]:
            if sym["kind"] not in ("function", "method", "nested-function"):
                continue
            end = ends.get((path, sym["name"], sym["line"]))
            if end is None:
                continue  # already reported as missing or line mismatch
            for param in sym.get("parameters", []):
                if param["name"] in ("self", "cls"):
                    skipped_receivers += 1
                    continue
                var_checked += 1
                if not any(p == path and n == param["name"] and sym["line"] <= ln <= end
                           for p, n, ln in var_rows):
                    var_missing.append(f"{sym['qualified_name']} parameter {param['name']}")

    extras = sorted(
        f"{p}:{ln} {k} {n}"
        for (p, n, ln), k in actual.items()
        if k in ("class", "function", "method", "field") and (p, n, ln) not in expected_keys
    )
    kinds: dict[str, int] = {}
    for k in actual.values():
        kinds[k] = kinds.get(k, 0) + 1
    report["symbols"] = {
        "mct_rows": len(got),
        "mct_kinds": kinds,
        "expected_checked": checked,
        "missing": missing,
        "kind_mismatch": kind_mismatch,
        "line_mismatch": line_mismatch,
        "extra_declarations": extras,
        "parameters_checked": var_checked,
        "parameters_not_listed": var_missing,
        "self_cls_receivers_not_compared": skipped_receivers,
    }


def check_inheritance(report: dict) -> None:
    cases = ast.literal_eval((EXPECTED / "cases.txt").read_text())
    wrong, unresolved, ok = [], [], 0
    for case in cases["inheritance"]:
        name = case["class"].rsplit(".", 1)[1]
        want = {b.rsplit(".", 1)[-1] for b in case["bases"]}
        text = call("type_hierarchy", {"symbol": name})
        parents = parse_tables(text).get("parents", [])
        direct = [r for r in parents if r["level"] == "1" and r["type"] == name]
        got = {r["related"] for r in direct}
        for r in direct:
            if r["resolution"] != "resolved":
                unresolved.append(f"{name} -> {r['related']} ({r['resolution']})")
        if got == want:
            ok += 1
        else:
            wrong.append(f"{name}: expected bases {sorted(want)}, MCT {sorted(got)}")
    report["inheritance"] = {"checked": len(cases["inheritance"]), "match": ok,
                             "mismatch": wrong, "not_resolved": unresolved}


def check_calls(report: dict) -> None:
    cases = ast.literal_eval((EXPECTED / "cases.txt").read_text())
    results = []
    for case in cases["cross_file_calls"]:
        caller_name = case["caller"].rsplit(".", 1)[1]
        callee_name = case["callee"].rsplit(".", 1)[1]
        caller_file = "src/" + case["caller"].rsplit(".", 2)[0].replace(".", "/") + ".py"
        callee_file = "src/" + case["callee"].rsplit(".", 2)[0].replace(".", "/") + ".py"
        text = call("find_callers", {"function": callee_name, "limit": 200})
        rows = parse_tables(text).get("relations", [])
        hits = [r for r in rows if r["from"] == caller_name and r["path"] == caller_file]
        entry = {"call": f"{case['caller']} -> {case['callee']}", "found": bool(hits)}
        if hits:
            entry["resolution"] = sorted({r["resolution"] for r in hits})
            entry["candidates"] = sorted({r["candidates"] for r in hits})
            entry["points_to_expected_file"] = any(callee_file in r["targets"] for r in hits)
        results.append(entry)
    report["cross_file_calls"] = results


def check_dead_and_duplicates(report: dict) -> None:
    cases = ast.literal_eval((EXPECTED / "cases.txt").read_text())
    text = call("find_dead_code", {"path": "src/store/edge_cases"})
    dead = {r["name"] for r in parse_tables(text).get("candidates", [])}
    want = {q.rsplit(".", 1)[1] for q in cases["dead_code"]}
    report["dead_code"] = {
        "expected_found": sorted(want & dead),
        "expected_not_reported": sorted(want - dead),
        "reported_not_expected": sorted(dead - want),
    }
    dup = call("find_duplicate_code",
               {"path": "src/store/edge_cases", "min_lines": 2, "min_tokens": 5})
    members = [r for r in parse_tables(dup).get("members", [])
               if "duplicates.py" in r["path"]]
    seen = sorted({r["symbol"] for r in members})
    expected = {q.rsplit(".", 1)[1] for group in cases["duplicate_groups"] for q in group}
    report["duplicates"] = {
        "expected_names": sorted(expected),
        "member_symbols_reported": seen,
        "expected_not_reported": sorted(expected - set(seen)),
        "note": "thresholds lowered to min_lines=2, min_tokens=5 and path-filtered; "
                "MCT groups methods and functions, whole classes were not reported",
    }


def main() -> int:
    report: dict = {}
    for step in (check_symbols, check_inheritance, check_calls, check_dead_and_duplicates):
        try:
            step(report)
        except Exception as error:  # report, do not hide
            report[step.__name__] = {"error": str(error)}
    pprint.pprint(report, width=120, sort_dicts=False, compact=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
