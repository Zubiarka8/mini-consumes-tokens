"""Scores with no pygame dependency, so they can be tested headless."""
import json
from pathlib import Path


def score_for(elapsed_seconds: float, rocks_dodged: int) -> int:
    return int(elapsed_seconds * 10) + rocks_dodged * 5


class HighScores:
    def __init__(self, path: Path, keep: int = 5):
        self.path = path
        self.keep = keep

    def load(self) -> list[int]:
        if not self.path.exists():
            return []
        return json.loads(self.path.read_text(encoding="utf-8"))

    def record(self, score: int) -> list[int]:
        scores = sorted([*self.load(), score], reverse=True)[: self.keep]
        self.path.write_text(json.dumps(scores), encoding="utf-8")
        return scores
