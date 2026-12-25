import customtkinter as ctk
from desktop.counter import Counter

class CounterWindow(ctk.CTkFrame):
    def __init__(self, parent):
        super().__init__(parent)
        self.counter = Counter()
        self.label = ctk.CTkLabel(self, text="0")
        self.label.pack()
        ctk.CTkButton(self, text="Add", command=self.increment).pack()
        ctk.CTkButton(self, text="Reset", command=self.reset).pack()

    def increment(self):
        self.label.configure(text=str(self.counter.increment()))

    def reset(self):
        self.counter.reset()
        self.label.configure(text=str(self.counter.value))
