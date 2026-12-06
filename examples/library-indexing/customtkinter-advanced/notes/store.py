"""Note storage, tested without a display."""
import json
from pathlib import Path


def word_count(text):
    return len(text.split())


class NoteStore:
    def __init__(self, path):
        self.path = Path(path)
        self.notes = json.loads(self.path.read_text()) if self.path.exists() else {}

    def titles(self, query=""):
        return sorted(t for t in self.notes if query.lower() in t.lower())

    def save(self, title, body):
        self.notes[title] = body
        self.path.write_text(json.dumps(self.notes, indent=2))

    def delete(self, title):
        self.notes.pop(title, None)
        self.path.write_text(json.dumps(self.notes, indent=2))
