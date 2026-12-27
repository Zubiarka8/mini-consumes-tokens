"""Task persistence with no Qt dependency, so it can be tested headless."""
from dataclasses import asdict, dataclass
import json
from pathlib import Path


@dataclass
class Task:
    title: str
    done: bool = False


def load_tasks(path: Path) -> list[Task]:
    if not path.exists():
        return []
    return [Task(**item) for item in json.loads(path.read_text(encoding="utf-8"))]


def save_tasks(path: Path, tasks: list[Task]) -> None:
    path.write_text(json.dumps([asdict(task) for task in tasks]), encoding="utf-8")
