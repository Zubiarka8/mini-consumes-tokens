from app import create_app
from desktop.window import CounterWindow

def run(settings):
    application = create_app([])
    window = CounterWindow()
    window.setWindowTitle(settings["title"])
    window.show()
    return application.exec()
