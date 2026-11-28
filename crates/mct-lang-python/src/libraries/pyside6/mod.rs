//! PySide6 (Qt for Python) application patterns through the shared Python
//! parser: widget subclasses, `Signal` class attributes, `@Slot` methods,
//! and the signal/slot connections that make a method a callback.
//!
//! `signal.connect(self.on_clicked)` and `QTimer.singleShot(0, self.refresh)`
//! reference the enclosing class's method, so a slot that only Qt calls is
//! still used in the index. Qt's virtual overrides (`closeEvent`) are
//! methods nothing in the source calls; a method is never a
//! `find_dead_code` candidate, so they need no note.

use mct_core::RelationKind::{Calls, Extends, References};
use mct_core::SymbolKind;

use crate::libraries::{evidence, has_relation, module, parse, relation};

const SOURCE: &str = r#"
import sys

from PySide6.QtCore import QObject, QTimer, Signal, Slot
from PySide6.QtGui import QCloseEvent
from PySide6.QtWidgets import QApplication, QLabel, QMainWindow, QPushButton, QVBoxLayout, QWidget


class Counter(QObject):
    changed = Signal(int)

    def __init__(self):
        super().__init__()
        self.value = 0

    @Slot()
    def increment(self):
        self.value += 1
        self.changed.emit(self.value)


def log_value(value):
    print(value)


class MainWindow(QMainWindow):
    def __init__(self, counter: Counter):
        super().__init__()
        self.counter = counter
        self.label = QLabel("0")
        self.button = QPushButton("Add")
        self.button.clicked.connect(counter.increment)
        self.button.clicked.connect(self.on_clicked)
        counter.changed.connect(self.show_value)
        counter.changed.connect(log_value)
        layout = QVBoxLayout()
        layout.addWidget(self.label)
        layout.addWidget(self.button)
        central = QWidget()
        central.setLayout(layout)
        self.setCentralWidget(central)
        QTimer.singleShot(0, self.refresh)

    @Slot()
    def on_clicked(self):
        self.statusBar().showMessage("clicked")

    @Slot(int)
    def show_value(self, value: int):
        self.label.setText(str(value))

    def refresh(self):
        self.show_value(self.counter.value)

    def closeEvent(self, event: QCloseEvent):
        event.accept()


def main():
    app = QApplication(sys.argv)
    window = MainWindow(Counter())
    window.show()
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
"#;

#[test]
fn pyside6_widgets_signals_and_slots_are_indexed() {
    let parsed = parse("app/window.py", SOURCE);
    // Widget and object subclasses extend the Qt class of their module.
    assert_eq!(
        module(&parsed, "Counter", Extends, "QObject").as_deref(),
        Some("QtCore")
    );
    assert_eq!(
        module(&parsed, "MainWindow", Extends, "QMainWindow").as_deref(),
        Some("QtWidgets")
    );
    // A `Signal(int)` class attribute is a field of its class and a call.
    let changed = parsed
        .symbols
        .iter()
        .find(|s| s.name == "changed")
        .expect("changed");
    assert_eq!(
        (changed.kind, changed.parent.as_deref()),
        (SymbolKind::Field, Some("Counter"))
    );
    assert_eq!(
        module(&parsed, "Counter", Calls, "Signal").as_deref(),
        Some("QtCore")
    );
    // `@Slot()` and `@Slot(int)` reference `Slot` from each slot.
    for slot in ["increment", "on_clicked", "show_value"] {
        assert_eq!(
            module(&parsed, slot, References, "Slot").as_deref(),
            Some("QtCore"),
            "{slot}"
        );
    }
    // A slot connected through `self` is a reference to the class's method.
    for slot in ["on_clicked", "show_value", "refresh"] {
        let target = evidence(&parsed, "__init__", References, slot).expect("qualifier");
        assert_eq!(target.qualifier.as_deref(), Some("MainWindow"), "{slot}");
    }
    // A module-level function connected as a slot keeps its path evidence.
    let log = evidence(&parsed, "__init__", References, "log_value").expect("path");
    assert_eq!(log.path.as_deref(), Some("app/window.py"));
    // Not modeled: another object's method as a slot (`counter.increment`).
    assert!(!has_relation(&parsed, References, "increment"));
    // Widgets built in `__init__` are calls; layout methods have the
    // local's class as receiver.
    for widget in ["QLabel", "QPushButton", "QVBoxLayout", "QWidget"] {
        assert_eq!(
            module(&parsed, "__init__", Calls, widget).as_deref(),
            Some("QtWidgets")
        );
    }
    let add = evidence(&parsed, "__init__", Calls, "addWidget").expect("receiver");
    assert_eq!(add.qualifier.as_deref(), Some("QVBoxLayout"));
    // The application object and its event loop.
    assert_eq!(
        module(&parsed, "main", Calls, "QApplication").as_deref(),
        Some("QtWidgets")
    );
    let exec = evidence(&parsed, "main", Calls, "exec").expect("receiver");
    assert_eq!(exec.qualifier.as_deref(), Some("QApplication"));
    // A Qt virtual override is a method; its event type is a reference.
    let close = parsed
        .symbols
        .iter()
        .find(|s| s.name == "closeEvent")
        .expect("closeEvent");
    assert_eq!(
        (close.kind, close.parent.as_deref()),
        (SymbolKind::Method, Some("MainWindow"))
    );
    assert_eq!(
        module(&parsed, "closeEvent", References, "QCloseEvent").as_deref(),
        Some("QtGui")
    );
    relation(&parsed, "increment", Calls, "emit");
}
