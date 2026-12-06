import customtkinter as ctk

from notes.store import NoteStore
from notes.widgets import ConfirmDialog, Editor, NoteList


class NotesApp(ctk.CTk):
    def __init__(self, store):
        super().__init__()
        self.store = store
        self.title("Notes")
        self.geometry("720x480")
        self.grid_columnconfigure(1, weight=1)
        self.grid_rowconfigure(1, weight=1)

        self.query = ctk.StringVar()
        self.query.trace_add("write", self._refresh)
        ctk.CTkEntry(self, textvariable=self.query, placeholder_text="Search").grid(row=0, column=0)
        ctk.CTkOptionMenu(self, values=["System", "Light", "Dark"], command=ctk.set_appearance_mode).grid(row=0, column=1, sticky="e")

        self.list = NoteList(self, on_pick=self.open_note, width=200)
        self.list.grid(row=1, column=0, sticky="ns")
        self.editor = Editor(self)
        self.editor.grid(row=1, column=1, sticky="nsew")

        tools = ctk.CTkSegmentedButton(self, values=["Save", "Delete"], command=self._on_tool)
        tools.grid(row=2, column=1, sticky="e")
        self._refresh()

    def open_note(self, title):
        self.editor.load(title, self.store.notes[title])

    def _on_tool(self, value):
        title, body = self.editor.content()
        if value == "Save":
            self.store.save(title, body)
            self._refresh()
        else:
            ConfirmDialog(self, f"Delete {title}?", lambda: self._delete(title))

    def _delete(self, title):
        self.store.delete(title)
        self._refresh()

    def _refresh(self, *args):
        self.list.show(self.store.titles(self.query.get()))


def run(path):
    ctk.set_appearance_mode("System")
    ctk.set_default_color_theme("blue")
    NotesApp(NoteStore(path)).mainloop()
