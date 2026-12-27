from PySide6.QtCore import QSettings, QThreadPool, Slot
from PySide6.QtGui import QAction, QKeySequence
from PySide6.QtWidgets import (
    QLineEdit,
    QListView,
    QMainWindow,
    QMessageBox,
    QVBoxLayout,
    QWidget,
)

from .models import OpenTaskFilter, TaskListModel
from .store import save_tasks
from .worker import LoadTasksWorker


class MainWindow(QMainWindow):
    def __init__(self, data_path):
        super().__init__()
        self.data_path = data_path
        self.settings = QSettings()
        self.model = TaskListModel(parent=self)
        self.proxy = OpenTaskFilter(self)
        self.proxy.setSourceModel(self.model)

        self.input = QLineEdit(placeholderText="New task")
        self.input.returnPressed.connect(self.add_from_input)
        self.filter = QLineEdit(placeholderText="Filter")
        self.filter.textChanged.connect(self.proxy.setFilterFixedString)
        view = QListView()
        view.setModel(self.proxy)

        add = QAction("&Add task", self)
        add.setShortcut(QKeySequence.StandardKey.New)
        add.triggered.connect(self.add_from_input)
        self.menuBar().addMenu("&Tasks").addAction(add)

        layout = QVBoxLayout()
        for widget in (self.input, self.filter, view):
            layout.addWidget(widget)
        central = QWidget()
        central.setLayout(layout)
        self.setCentralWidget(central)
        self.restoreGeometry(self.settings.value("geometry", b""))
        self.start_loading()

    def start_loading(self):
        worker = LoadTasksWorker(self.data_path)
        worker.signals.loaded.connect(self.model.replace_all)
        worker.signals.failed.connect(self.show_error)
        QThreadPool.globalInstance().start(worker)

    @Slot()
    def add_from_input(self):
        title = self.input.text().strip()
        if title:
            self.model.add_task(title)
            self.input.clear()

    @Slot(str)
    def show_error(self, message):
        QMessageBox.warning(self, "Could not load tasks", message)

    def closeEvent(self, event):
        save_tasks(self.data_path, self.model.tasks())
        self.settings.setValue("geometry", self.saveGeometry())
        super().closeEvent(event)
