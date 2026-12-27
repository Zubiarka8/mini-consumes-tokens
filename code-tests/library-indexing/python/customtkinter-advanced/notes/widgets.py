import customtkinter as ctk

from notes.store import word_count


class NoteList(ctk.CTkScrollableFrame):
    """A scrollable list of buttons, one per note."""

    def __init__(self, master, on_pick, **kwargs):
        super().__init__(master, **kwargs)
        self.on_pick = on_pick
        self.buttons = []

    def show(self, titles):
        for button in self.buttons:
            button.destroy()
        self.buttons = [
            ctk.CTkButton(self, text=title, command=lambda t=title: self.on_pick(t))
            for title in titles
        ]
        for row, button in enumerate(self.buttons):
            button.grid(row=row, column=0, padx=4, pady=2, sticky="ew")


class Editor(ctk.CTkFrame):
    def __init__(self, master, **kwargs):
        super().__init__(master, **kwargs)
        self.grid_columnconfigure(0, weight=1)
        self.grid_rowconfigure(1, weight=1)
        self.title = ctk.CTkEntry(self, placeholder_text="Title")
        self.title.grid(row=0, column=0, sticky="ew")
        self.body = ctk.CTkTextbox(self)
        self.body.grid(row=1, column=0, sticky="nsew")
        self.status = ctk.CTkLabel(self, text="")
        self.status.grid(row=2, column=0, sticky="w")
        self.body.bind("<KeyRelease>", self._update_status)

    def load(self, title, body):
        self.title.delete(0, "end")
        self.title.insert(0, title)
        self.body.delete("1.0", "end")
        self.body.insert("1.0", body)
        self._update_status()

    def content(self):
        return self.title.get(), self.body.get("1.0", "end-1c")

    def _update_status(self, event=None):
        self.status.configure(text=f"{word_count(self.content()[1])} words")


class ConfirmDialog(ctk.CTkToplevel):
    def __init__(self, master, message, on_confirm):
        super().__init__(master)
        self.title("Confirm")
        ctk.CTkLabel(self, text=message).pack(padx=20, pady=10)
        ctk.CTkButton(self, text="Delete", command=lambda: self._confirm(on_confirm)).pack(pady=10)
        self.grab_set()

    def _confirm(self, on_confirm):
        on_confirm()
        self.destroy()
