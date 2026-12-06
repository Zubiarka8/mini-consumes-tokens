import dearpygui.dearpygui as dpg
from interface.counter import Counter

def create_layout():
    counter = Counter()
    def increment():
        dpg.set_value("counter_value", str(counter.increment()))
    def reset():
        counter.reset()
        dpg.set_value("counter_value", str(counter.value))
    with dpg.window(label="Counter"):
        dpg.add_text("0", tag="counter_value")
        dpg.add_button(label="Add", callback=increment)
        dpg.add_button(label="Reset", callback=reset)
