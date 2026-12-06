from kivy.lang import Builder
from kivy.properties import ListProperty, ObjectProperty, StringProperty
from kivy.uix.screenmanager import Screen

from stopwatch.laps import LapLog, format_seconds

Builder.load_string("""
<TimerScreen>:
    BoxLayout:
        orientation: "vertical"
        Label:
            text: root.display
        Button:
            text: "Start / stop"
            on_release: root.stopwatch.toggle()
        Button:
            text: "Lap"
            on_release: root.stopwatch.lap()

<HistoryScreen>:
    Label:
        text: "\\n".join(root.rows)
""")


class TimerScreen(Screen):
    display = StringProperty(format_seconds(0))
    stopwatch = ObjectProperty(None)

    def __init__(self, stopwatch, history, **kwargs):
        super().__init__(stopwatch=stopwatch, **kwargs)
        self.log = LapLog()
        self.history = history
        stopwatch.bind(elapsed=self._show, on_lap=self._record)

    def _show(self, instance, elapsed):
        self.display = format_seconds(elapsed)

    def _record(self, instance, elapsed):
        split = self.log.record(elapsed)
        self.history.add_row(format_seconds(split))


class HistoryScreen(Screen):
    rows = ListProperty([])

    def add_row(self, text):
        self.rows.append(text)
