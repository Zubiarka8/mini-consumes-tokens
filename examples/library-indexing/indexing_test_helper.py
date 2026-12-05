"""Helpers for per-project indexing integration tests."""
import json
import os
from pathlib import Path
import subprocess

def check_index(project, tool, args, expected, source, target):
    project = Path(project).resolve()
    cli = Path(os.environ.get("MCT_CLI", Path(__file__).resolve().parents[2] / "target/debug/mct-cli")).resolve()
    command = [str(cli), "--root", str(project)]
    subprocess.run(command + ["init"], check=True, capture_output=True, text=True)
    def call(name, arguments):
        return subprocess.run(command + ["call", "--tool", name, "--args", json.dumps(arguments)],
                              check=True, capture_output=True, text=True).stdout
    output = call(tool, args)
    assert expected in output, f"Missing {expected!r} in {output}"
    graph = call("get_dependency_graph", {"module": source})
    edge = f"{source},{target},1"
    assert edge in graph, f"Missing {edge!r} in {graph}"
