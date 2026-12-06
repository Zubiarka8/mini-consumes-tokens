from pathlib import Path

from PySide6.QtWidgets import QApplication

from .window import MainWindow


def run(argv):
    app = QApplication(argv)
    app.setOrganizationName("Example")
    app.setApplicationName("Tracker")
    window = MainWindow(Path.home() / ".tracker.json")
    window.show()
    return app.exec()
