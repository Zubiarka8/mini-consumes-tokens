import dearpygui.dearpygui as dpg
from interface.layout import create_layout

def run(settings):
    dpg.create_context()
    create_layout()
    dpg.create_viewport(title=settings["title"])
    dpg.setup_dearpygui()
    dpg.show_viewport()
    dpg.start_dearpygui()
    dpg.destroy_context()
