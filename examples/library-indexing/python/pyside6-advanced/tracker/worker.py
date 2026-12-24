from PySide6.QtCore import QObject, QRunnable, Signal, Slot

from .store import load_tasks


class WorkerSignals(QObject):
    """QRunnable is not a QObject, so its signals live on a helper object."""

    loaded = Signal(list)
    failed = Signal(str)


class LoadTasksWorker(QRunnable):
    def __init__(self, path):
        super().__init__()
        self.path = path
        self.signals = WorkerSignals()

    @Slot()
    def run(self):
        try:
            tasks = load_tasks(self.path)
        except (OSError, ValueError) as error:
            self.signals.failed.emit(str(error))
        else:
            self.signals.loaded.emit(tasks)
