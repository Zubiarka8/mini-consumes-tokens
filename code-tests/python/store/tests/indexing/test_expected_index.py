"""The expected index describes the real source."""

import ast
import pprint
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SYMBOLS = ast.literal_eval((ROOT / "expected-index" / "symbols.txt").read_text(encoding="utf-8"))
CASES = ast.literal_eval((ROOT / "expected-index" / "cases.txt").read_text(encoding="utf-8"))
ALL = [symbol for entry in SYMBOLS["files"].values() for symbol in entry["symbols"]]
BY_QUALIFIED = {symbol["qualified_name"]: symbol for symbol in ALL}


def symbol(qualified: str) -> dict:
    assert qualified in BY_QUALIFIED, f"missing from symbols.txt: {qualified}"
    return BY_QUALIFIED[qualified]


class StalenessTests(unittest.TestCase):
    def test_symbols_file_is_current(self) -> None:
        import importlib.util

        spec = importlib.util.spec_from_file_location("build_expected_index",
                                                      ROOT / "scripts" / "build_expected_index.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        expected = pprint.pformat(module.build(), width=120, sort_dicts=False, compact=True) + "\n"
        actual = (ROOT / "expected-index" / "symbols.txt").read_text(encoding="utf-8")
        self.assertEqual(actual, expected, "run scripts/build_expected_index.py")

    def test_every_source_file_is_listed(self) -> None:
        on_disk = {path.relative_to(ROOT).as_posix() for path in (ROOT / "src").rglob("*.py")}
        self.assertEqual(on_disk, set(SYMBOLS["files"]))

    def test_recorded_lines_point_at_the_definition(self) -> None:
        for entry_path, entry in SYMBOLS["files"].items():
            lines = (ROOT / entry_path).read_text(encoding="utf-8").splitlines()
            for item in entry["symbols"]:
                if item["kind"] in {"class", "function", "method", "nested-function"}:
                    text = lines[item["line"] - 1]
                    self.assertIn(item["name"], text, f'{entry_path}:{item["line"]}')


class CaseTests(unittest.TestCase):
    def test_inheritance(self) -> None:
        for case in CASES["inheritance"]:
            self.assertEqual(symbol(case["class"])["bases"], case["bases"], case["class"])

    def test_overrides(self) -> None:
        for case in CASES["overrides"]:
            base = symbol(f'{case["base"]}.{case["method"]}')
            self.assertEqual(base["kind"], "method")
            module = case["base"].rsplit(".", 1)[0]
            for name in case["overriders"]:
                self.assertEqual(symbol(f'{module}.{name}.{case["method"]}')["kind"], "method")
                self.assertIn(case["base"].rsplit(".", 1)[1], symbol(f"{module}.{name}")["bases"] +
                              [base_name for base_name in symbol(f"{module}.{name}")["bases"]])

    def test_ambiguous_names(self) -> None:
        for case in CASES["ambiguous_names"]:
            found = [item for item in ALL if item["name"] == case["name"]]
            self.assertEqual(len(found), case["count"], case["name"])

    def test_shadowing_locals(self) -> None:
        for case in CASES["shadowing"]:
            item = symbol(case["function"])
            self.assertEqual(item["locals"], case["locals"], case["function"])
            if "parameters" in case:
                self.assertEqual([p["name"] for p in item["parameters"]], case["parameters"])

    def test_nested_generators_and_async(self) -> None:
        for name in CASES["nested_functions"]:
            self.assertEqual(symbol(name)["kind"], "nested-function", name)
        for name in CASES["generators"]:
            self.assertTrue(symbol(name)["is_generator"], name)
        for name in CASES["async_functions"]:
            self.assertTrue(symbol(name)["is_async"], name)

    def test_parameter_kinds(self) -> None:
        for name, expected in CASES["parameter_kinds"].items():
            actual = [[p["name"], p["kind"]] for p in symbol(name)["parameters"]]
            self.assertEqual(actual, expected)

    def test_duplicate_groups_have_identical_bodies(self) -> None:
        for group in CASES["duplicate_groups"]:
            dumps = []
            for name in group:
                item = symbol(name)
                tree = ast.parse((ROOT / item["file"]).read_text(encoding="utf-8"))
                node = next(n for n in ast.walk(tree)
                            if isinstance(n, (ast.FunctionDef, ast.ClassDef)) and n.lineno == item["line"])
                dumps.append(ast.dump(ast.Module(body=node.body, type_ignores=[])))
            self.assertEqual(len(set(dumps)), 1, group)

    def test_dead_code_is_never_referenced(self) -> None:
        names = {name.rsplit(".", 1)[1] for name in CASES["dead_code"]}
        for path in (ROOT / "src").rglob("*.py"):
            if path.name == "dead_code.py":
                continue
            text = path.read_text(encoding="utf-8")
            for name in names:
                self.assertNotIn(name, text, f"{name} referenced in {path}")
        for path in (ROOT / "tests").rglob("*.py"):
            if path.name == "test_expected_index.py":
                continue
            for name in names:
                self.assertNotIn(name, path.read_text(encoding="utf-8"))

    def test_cross_file_calls_exist_in_source(self) -> None:
        for call in CASES["cross_file_calls"]:
            caller = symbol(call["caller"])
            callee = symbol(call["callee"])
            self.assertIn(callee["name"], call["via"])
            tree = ast.parse((ROOT / caller["file"]).read_text(encoding="utf-8"))
            node = next(n for n in ast.walk(tree)
                        if isinstance(n, ast.FunctionDef) and n.lineno == caller["line"])
            called = {n.func.attr for n in ast.walk(node)
                      if isinstance(n, ast.Call) and isinstance(n.func, ast.Attribute)}
            self.assertIn(callee["name"], called, call["caller"])

    def test_declared_versus_runtime_symbols_exist(self) -> None:
        for case in CASES["declared_versus_runtime"]:
            symbol(case["symbol"])


if __name__ == "__main__":
    unittest.main()
