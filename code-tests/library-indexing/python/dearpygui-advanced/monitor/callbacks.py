import dearpygui.dearpygui as dpg

from monitor.samples import moving_average, over_threshold


# Item callbacks receive (sender, app_data, user_data).
def on_threshold(sender, app_data, user_data):
    user_data["threshold"] = app_data


def on_clear(sender, app_data, user_data):
    user_data["buffer"].values.clear()
    dpg.set_value("series", [[], []])


def refresh(state):
    xs, ys = state["buffer"].series()
    dpg.set_value("series", [xs, ys])
    average = moving_average(ys, 5)
    dpg.set_value("average", f"avg: {average:.1f}" if average is not None else "avg: -")
    dpg.bind_item_theme("average", "alert" if over_threshold(average, state["threshold"]) else 0)
