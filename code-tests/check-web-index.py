#!/usr/bin/env python3
"""Check selected independently specified symbols and calls via MCT CLI."""
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent

def call(root, tool, args):
    import json  # MCT CLI arguments are its required JSON protocol.
    result = subprocess.run(
        ["mct-cli", "--root", str(root), "call", "--tool", tool, "--args", json.dumps(args)],
        check=True, capture_output=True, text=True,
    )
    return result.stdout

def require(text, *values):
    for value in values:
        if value not in text:
            raise AssertionError(f"Missing {value!r} in MCT output:\n{text}")

for language, suffix in (("javascript", "js"), ("typescript", "ts")):
    project = ROOT / language / "store"
    symbols = call(project, "list_symbols", {"path": f"src/orders.{suffix}", "limit": 100})
    require(symbols, "class,Store,", "class,PaymentGateway,", "method,checkout,", "method,returnOrder,")
    calls = call(project, "find_calls", {"function": "checkout", "path": f"src/orders.{suffix}"})
    require(calls, ",calls,find,", ",calls,charge,")
    if language == "typescript":
        require(symbols, "interface,Order,", "type_alias,OrderStatus,")
        require(calls, ",find,1,resolved,", ",charge,1,resolved,")
        signature = call(project, "find_symbol", {"name": "checkout", "path": "src/orders.ts"})
        require(signature, "checkout(id: string, quantity: number): Order")
        graph = call(project, "get_dependency_graph", {"module": "src/orders.ts"})
        require(graph, "src/orders.ts,src/catalog.ts")

html = call(ROOT, "list_symbols", {"path": "html/store/index.html"})
css = call(ROOT, "list_symbols", {"path": "css/store/styles.css"})
require(html, "element,search,", "element,products,", "element,message,")
require(css, "variable,--accent,", "rule,.store,", "rule,button:focus-visible,")
print("Web store MCT indexing checks passed (representative targets).")
