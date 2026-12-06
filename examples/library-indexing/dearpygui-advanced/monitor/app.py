import random

import dearpygui.dearpygui as dpg

from monitor.callbacks import refresh
from monitor.samples import SampleBuffer
from monitor.ui import build_window


def run():
    state = {"buffer": SampleBuffer(120), "threshold": 75.0, "paused": False}
    dpg.create_context()
    build_window(state)
    dpg.create_viewport(title="Monitor", width=640, height=420)
    dpg.setup_dearpygui()
    dpg.set_primary_window("main", True)
    dpg.show_viewport()
    # A manual render loop, so samples are pushed between frames.
    while dpg.is_dearpygui_running():
        if not state["paused"]:
            state["buffer"].push(random.uniform(0, 100))
            refresh(state)
        dpg.render_dearpygui_frame()
    dpg.destroy_context()
