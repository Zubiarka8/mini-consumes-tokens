import dearpygui.dearpygui as dpg

from monitor.callbacks import on_clear, on_threshold


def toggle_pause(sender, app_data, user_data):
    user_data["paused"] = not user_data["paused"]


def build_alert_theme():
    with dpg.theme(tag="alert"):
        with dpg.theme_component(dpg.mvText):
            dpg.add_theme_color(dpg.mvThemeCol_Text, (255, 80, 80))


def build_window(state):
    build_alert_theme()
    with dpg.window(tag="main", label="CPU monitor"):
        dpg.add_slider_float(label="Threshold", default_value=state["threshold"], max_value=100,
                             callback=on_threshold, user_data=state)
        with dpg.group(horizontal=True):
            dpg.add_button(label="Clear", callback=on_clear, user_data=state)
            dpg.add_checkbox(label="Paused", callback=toggle_pause, user_data=state)
        dpg.add_text("avg: -", tag="average")
        with dpg.plot(label="Load", height=-1, width=-1):
            dpg.add_plot_axis(dpg.mvXAxis, label="sample")
            with dpg.plot_axis(dpg.mvYAxis, label="%"):
                dpg.add_line_series([], [], tag="series")
    with dpg.handler_registry():
        dpg.add_key_press_handler(dpg.mvKey_Spacebar, callback=toggle_pause, user_data=state)
