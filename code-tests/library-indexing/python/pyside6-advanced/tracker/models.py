from PySide6.QtCore import (
    Property,
    QAbstractListModel,
    QModelIndex,
    QSortFilterProxyModel,
    Qt,
    Signal,
    Slot,
)

from .store import Task


class TaskListModel(QAbstractListModel):
    """A list model: Qt calls rowCount, data and roleNames, not the application."""

    DoneRole = Qt.ItemDataRole.UserRole + 1
    countChanged = Signal()

    def __init__(self, tasks=None, parent=None):
        super().__init__(parent)
        self._tasks = list(tasks or [])

    def rowCount(self, parent=QModelIndex()):
        return 0 if parent.isValid() else len(self._tasks)

    def data(self, index, role=Qt.ItemDataRole.DisplayRole):
        if not index.isValid():
            return None
        task = self._tasks[index.row()]
        if role == Qt.ItemDataRole.DisplayRole:
            return task.title
        if role == self.DoneRole:
            return task.done
        return None

    def roleNames(self):
        return {Qt.ItemDataRole.DisplayRole: b"title", self.DoneRole: b"done"}

    def _get_count(self):
        return len(self._tasks)

    count = Property(int, _get_count, notify=countChanged)

    def tasks(self):
        return list(self._tasks)

    @Slot(list)
    def replace_all(self, tasks):
        self.beginResetModel()
        self._tasks = list(tasks)
        self.endResetModel()
        self.countChanged.emit()

    @Slot(str)
    def add_task(self, title):
        row = len(self._tasks)
        self.beginInsertRows(QModelIndex(), row, row)
        self._tasks.append(Task(title))
        self.endInsertRows()
        self.countChanged.emit()


class OpenTaskFilter(QSortFilterProxyModel):
    """Hides finished tasks; Qt calls filterAcceptsRow for every source row."""

    def filterAcceptsRow(self, source_row, source_parent):
        index = self.sourceModel().index(source_row, 0, source_parent)
        if self.sourceModel().data(index, TaskListModel.DoneRole):
            return False
        return super().filterAcceptsRow(source_row, source_parent)
