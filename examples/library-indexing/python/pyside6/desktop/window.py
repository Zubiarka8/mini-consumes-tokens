from PySide6.QtWidgets import QLabel, QPushButton, QVBoxLayout, QWidget
from desktop.counter import Counter

class CounterWindow(QWidget):
    def __init__(self):
        super().__init__()
        self.counter = Counter()
        self.label = QLabel("0")
        add = QPushButton("Add")
        reset = QPushButton("Reset")
        add.clicked.connect(self.increment)
        reset.clicked.connect(self.reset)
        layout = QVBoxLayout(self)
        for widget in (self.label, add, reset):
            layout.addWidget(widget)

    def increment(self):
        self.label.setText(str(self.counter.increment()))

    def reset(self):
        self.counter.reset()
        self.label.setText(str(self.counter.value))
