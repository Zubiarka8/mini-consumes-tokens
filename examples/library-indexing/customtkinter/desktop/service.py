from app import create_window
from desktop.window import CounterWindow

def run(settings):
    window = create_window()
    window.title(settings["title"])
    CounterWindow(window).pack()
    window.mainloop()
