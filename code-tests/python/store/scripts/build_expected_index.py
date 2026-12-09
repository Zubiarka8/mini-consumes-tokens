"""Derive the declared-symbol index of ``src/store`` with the standard ``ast`` module.

Only what the source *declares* is recorded: names, kinds, scopes, base classes,
decorators, parameters and return annotations as written. Nothing is inferred
from running the code, so runtime types never appear here.

Usage:
    python3 scripts/build_expected_index.py            # rewrite expected-index/symbols.txt
    python3 scripts/build_expected_index.py --check    # exit 1 if the file is stale
"""

from __future__ import annotations

import ast
import pprint
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "src"
OUTPUT = ROOT / "expected-index" / "symbols.txt"


def unparse(node: ast.AST | None) -> str | None:
    return ast.unparse(node) if node is not None else None


def describe_parameters(arguments: ast.arguments) -> list[dict[str, Any]]:
    result: list[dict[str, Any]] = []
    positional = arguments.posonlyargs + arguments.args
    defaults = [None] * (len(positional) - len(arguments.defaults)) + list(arguments.defaults)
    only = len(arguments.posonlyargs)
    for index, (arg, default) in enumerate(zip(positional, defaults)):
        kind = "positional-only" if index < only else "positional-or-keyword"
        result.append(parameter(arg, kind, default))
    if arguments.vararg:
        result.append(parameter(arguments.vararg, "var-positional", None))
    for arg, default in zip(arguments.kwonlyargs, arguments.kw_defaults):
        result.append(parameter(arg, "keyword-only", default))
    if arguments.kwarg:
        result.append(parameter(arguments.kwarg, "var-keyword", None))
    return result


def parameter(arg: ast.arg, kind: str, default: ast.AST | None) -> dict[str, Any]:
    return {"name": arg.arg, "kind": kind, "annotation": unparse(arg.annotation),
            "default": unparse(default)}


def local_names(function: ast.FunctionDef | ast.AsyncFunctionDef) -> list[str]:
    """Names bound directly in the function body (not in nested scopes)."""
    names: list[str] = []
    separate_scopes = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.Lambda,
                       ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)
    declared_elsewhere: set[str] = set()

    def visit(node: ast.AST) -> None:
        for child in ast.iter_child_nodes(node):
            if isinstance(child, separate_scopes):
                continue
            if isinstance(child, (ast.Global, ast.Nonlocal)):
                declared_elsewhere.update(child.names)
            if isinstance(child, ast.Name) and isinstance(child.ctx, ast.Store):
                names.append(child.id)
            visit(child)

    for statement in function.body:
        if isinstance(statement, separate_scopes):
            continue
        if isinstance(statement, (ast.Global, ast.Nonlocal)):
            declared_elsewhere.update(statement.names)
        visit(statement)
    seen: dict[str, None] = {}
    for name in names:
        if name not in declared_elsewhere:
            seen.setdefault(name, None)
    return list(seen)


class Collector(ast.NodeVisitor):
    def __init__(self, module: str, path: str) -> None:
        self.module = module
        self.path = path
        self.scope: list[str] = []
        self.symbols: list[dict[str, Any]] = []

    def qualified(self, name: str) -> str:
        return ".".join([self.module, *self.scope, name])

    def in_class(self) -> bool:
        return bool(self.scope) and self.scope_kinds[-1] == "class"

    scope_kinds: list[str] = []

    def add(self, kind: str, name: str, node: ast.AST, **extra: Any) -> None:
        self.symbols.append({"kind": kind, "name": name, "qualified_name": self.qualified(name),
                             "file": self.path, "line": node.lineno, **extra})

    def visit_ClassDef(self, node: ast.ClassDef) -> None:
        self.add("class", node.name, node, bases=[ast.unparse(base) for base in node.bases],
                 decorators=[ast.unparse(item) for item in node.decorator_list])
        self.descend(node, "class")

    def visit_FunctionDef(self, node: ast.FunctionDef) -> None:
        self.function(node, False)

    def visit_AsyncFunctionDef(self, node: ast.AsyncFunctionDef) -> None:
        self.function(node, True)

    def function(self, node: ast.FunctionDef | ast.AsyncFunctionDef, is_async: bool) -> None:
        in_class = bool(self.scope_kinds) and self.scope_kinds[-1] == "class"
        in_function = "function" in self.scope_kinds
        kind = "method" if in_class else ("nested-function" if in_function else "function")
        self.add(kind, node.name, node, is_async=is_async,
                 decorators=[ast.unparse(item) for item in node.decorator_list],
                 parameters=describe_parameters(node.args), returns=unparse(node.returns),
                 locals=local_names(node),
                 is_generator=any(isinstance(item, (ast.Yield, ast.YieldFrom))
                                  for item in ast.walk(node)))
        self.descend(node, "function")

    def descend(self, node: ast.AST, kind: str) -> None:
        self.scope.append(node.name)  # type: ignore[attr-defined]
        self.scope_kinds.append(kind)
        for child in node.body:  # type: ignore[attr-defined]
            self.visit_statement(child, kind)
        self.scope.pop()
        self.scope_kinds.pop()

    def visit_statement(self, statement: ast.stmt, owner: str) -> None:
        if isinstance(statement, ast.AnnAssign) and isinstance(statement.target, ast.Name):
            if owner == "class":
                self.add("class-variable", statement.target.id, statement,
                         annotation=unparse(statement.annotation))
            return
        if isinstance(statement, ast.Assign) and owner == "class":
            for target in statement.targets:
                if isinstance(target, ast.Name):
                    self.add("class-variable", target.id, statement, annotation=None)
            return
        self.visit(statement)

    def collect_module(self, tree: ast.Module) -> None:
        for statement in tree.body:
            if isinstance(statement, ast.AnnAssign) and isinstance(statement.target, ast.Name):
                self.add("module-variable", statement.target.id, statement,
                         annotation=unparse(statement.annotation))
            elif isinstance(statement, ast.Assign):
                for target in statement.targets:
                    if isinstance(target, ast.Name):
                        self.add("module-variable", target.id, statement, annotation=None)
            else:
                self.visit(statement)


def module_name(path: Path) -> str:
    relative = path.relative_to(SOURCE).with_suffix("")
    parts = list(relative.parts)
    if parts[-1] == "__init__":
        parts.pop()
    return ".".join(parts)


def imports_of(tree: ast.Module) -> list[str]:
    found: list[str] = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            found.extend(alias.name for alias in node.names)
        elif isinstance(node, ast.ImportFrom) and node.module and node.level == 0:
            found.extend(f"{node.module}.{alias.name}" for alias in node.names)
    return sorted(set(found))


def build() -> dict[str, Any]:
    files: dict[str, Any] = {}
    for path in sorted(SOURCE.rglob("*.py")):
        tree = ast.parse(path.read_text(encoding="utf-8"))
        relative = path.relative_to(ROOT).as_posix()
        collector = Collector(module_name(path), relative)
        collector.scope_kinds = []
        collector.collect_module(tree)
        files[relative] = {"module": module_name(path), "imports": imports_of(tree),
                           "symbols": collector.symbols}
    total = sum(len(item["symbols"]) for item in files.values())
    return {"note": "Declared symbols only, derived with ast; see expected-index/README.md.",
            "symbol_count": total, "files": files}


def main(argv: list[str]) -> int:
    text = pprint.pformat(build(), width=120, sort_dicts=False, compact=True) + "\n"
    if "--check" in argv:
        current = OUTPUT.read_text(encoding="utf-8") if OUTPUT.exists() else ""
        if current != text:
            print("expected-index/symbols.txt is stale; rerun scripts/build_expected_index.py")
            return 1
        print("expected-index/symbols.txt is up to date")
        return 0
    OUTPUT.write_text(text, encoding="utf-8")
    print(f"wrote {OUTPUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
