import sys
import tempfile
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from notes.store import NoteStore, word_count  # noqa: E402


class StoreTests(unittest.TestCase):
    def test_saved_notes_are_searchable_and_persisted(self):
        with tempfile.TemporaryDirectory() as tmp:
            store = NoteStore(Path(tmp) / "notes.json")
            store.save("Groceries", "milk eggs")
            store.save("Ideas", "a b c")
            self.assertEqual(store.titles("gro"), ["Groceries"])
            self.assertEqual(NoteStore(store.path).titles(), ["Groceries", "Ideas"])
            store.delete("Ideas")
            self.assertEqual(NoteStore(store.path).titles(), ["Groceries"])

    def test_word_count(self):
        self.assertEqual(word_count("  two  words "), 2)


if __name__ == "__main__":
    unittest.main()
