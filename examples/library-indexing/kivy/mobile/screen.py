from kivy.uix.boxlayout import BoxLayout
from kivy.uix.button import Button
from kivy.uix.label import Label
from mobile.counter import Counter
from app import create_button

class CounterScreen(BoxLayout):
    def __init__(self, **kwargs):
        super().__init__(**kwargs)
        self.counter = Counter()
        self.label = Label(text="0")
        add = create_button()
        add.bind(on_press=self.increment)
        reset = Button(text="Reset")
        reset.bind(on_press=self.reset)
        for widget in (self.label, add, reset):
            self.add_widget(widget)

    def increment(self, button):
        self.label.text = str(self.counter.increment())

    def reset(self, button):
        self.counter.reset()
        self.label.text = str(self.counter.value)
