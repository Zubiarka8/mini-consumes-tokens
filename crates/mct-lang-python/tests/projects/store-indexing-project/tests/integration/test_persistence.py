import io
import json
import tempfile
import unittest
from pathlib import Path

from store.application import build_application
from store.common.clock import FixedClock
from store.common.errors import PersistenceError
from store.configuration import StoreConfiguration
from store.persistence.json_store import JsonFileStore
from store.persistence.repository import InMemoryRepository
from store.persistence.unit_of_work import UnitOfWork
from store.interface.sample_data import seed_sample_data
from tests.support import START


class JsonStoreTests(unittest.TestCase):
    def test_round_trip(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            store = JsonFileStore(Path(folder) / "data.json")
            self.assertFalse(store.exists())
            self.assertEqual(store.save({"things": [{"id": "1"}, {"id": "2"}]}), 2)
            self.assertEqual(store.load(), {"things": [{"id": "1"}, {"id": "2"}]})
            store.delete()
            self.assertFalse(store.exists())

    def test_corrupt_file_raises(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "data.json"
            path.write_text("{not json", encoding="utf-8")
            with self.assertRaises(PersistenceError):
                JsonFileStore(path).load()


class SnapshotTests(unittest.TestCase):
    def build(self, path: Path):
        configuration = StoreConfiguration(data_file=path, seed_sample_data=False)
        return build_application(configuration, clock=FixedClock(START), stream=io.StringIO())

    def test_stock_and_reference_data_survive_a_restart(self) -> None:
        """Only brands, categories, warehouses and stock are bound; products are not."""
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "store.json"
            first = self.build(path)
            seed_sample_data(first)
            expected_stock = {item.sku: item.on_hand for item in first.inventory.stock_levels()}
            self.assertGreater(first.save(), 0)
            second = self.build(path)
            self.assertGreater(second.load(), 0)
            restored = {item.sku: item.on_hand for item in second.inventory.stock_levels()}
            self.assertEqual(restored, expected_stock)
            self.assertIsNone(second.catalog.get_by_sku("HOM-1001"))

    def test_file_is_valid_json(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "store.json"
            app = self.build(path)
            seed_sample_data(app)
            app.save()
            payload = json.loads(path.read_text(encoding="utf-8"))
            self.assertIsInstance(payload, dict)

    def test_without_a_file_save_is_a_no_op(self) -> None:
        app = build_application(StoreConfiguration(), clock=FixedClock(START), stream=io.StringIO())
        self.assertEqual(app.save(), 0)
        self.assertEqual(app.load(), 0)


class UnitOfWorkTests(unittest.TestCase):
    def test_rollback_restores_state(self) -> None:
        from store.common.entities import Entity

        class Thing(Entity):
            pass

        repository: InMemoryRepository[Thing] = InMemoryRepository()
        repository.add(Thing(id="a"))
        with self.assertRaises(RuntimeError):
            with UnitOfWork(repository):
                repository.add(Thing(id="b"))
                raise RuntimeError("boom")
        self.assertEqual([thing.id for thing in repository.list_all()], ["a"])

    def test_commit_keeps_changes(self) -> None:
        from store.common.entities import Entity

        class Thing(Entity):
            pass

        repository: InMemoryRepository[Thing] = InMemoryRepository()
        with UnitOfWork(repository):
            repository.add(Thing(id="x"))
        self.assertEqual(repository.count(), 1)


if __name__ == "__main__":
    unittest.main()
