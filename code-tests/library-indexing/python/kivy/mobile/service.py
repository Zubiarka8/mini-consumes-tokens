from kivy.app import App
from mobile.screen import CounterScreen

class CounterApp(App):
    def build(self):
        return CounterScreen()

def run(settings):
    CounterApp(title=settings["title"]).run()
