from kivy.app import App
from kivy.uix.screenmanager import ScreenManager

from stopwatch.engine import Stopwatch
from stopwatch.screens import HistoryScreen, TimerScreen


class StopwatchApp(App):
    def build(self):
        self.stopwatch = Stopwatch()
        history = HistoryScreen(name="history")
        manager = ScreenManager()
        manager.add_widget(TimerScreen(self.stopwatch, history, name="timer"))
        manager.add_widget(history)
        return manager

    def on_stop(self):
        self.stopwatch.running = False
