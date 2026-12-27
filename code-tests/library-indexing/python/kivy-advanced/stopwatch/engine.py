from kivy.clock import Clock
from kivy.event import EventDispatcher
from kivy.properties import BooleanProperty, NumericProperty


class Stopwatch(EventDispatcher):
    """Counts time with the Kivy clock and fires a custom `on_lap` event."""

    elapsed = NumericProperty(0)
    running = BooleanProperty(False)

    def __init__(self, **kwargs):
        self.register_event_type("on_lap")
        super().__init__(**kwargs)
        self._event = None

    def toggle(self):
        self.running = not self.running

    def lap(self):
        self.dispatch("on_lap", self.elapsed)

    def on_running(self, instance, value):
        # Called by Kivy when the `running` property changes.
        if value:
            self._event = Clock.schedule_interval(self._tick, 0.1)
        elif self._event is not None:
            self._event.cancel()

    def on_lap(self, elapsed):
        # Default handler, required for a registered event type.
        pass

    def _tick(self, dt):
        self.elapsed += dt
