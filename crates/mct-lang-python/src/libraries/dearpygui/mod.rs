//! Dear PyGui (`dearpygui`, GPU-accelerated immediate-mode GUI) application
//! patterns through the shared Python parser. Items take `callback=` and
//! the viewport takes handler functions: a module function passed that way
//! keeps its path evidence and a method passed through `self` references
//! the class's method. Item tags (`tag="panel"`) are strings, not symbols.

use mct_core::RelationKind::{Calls, References};

use crate::libraries::{evidence, has_relation, module, parse, relation};

const SOURCE: &str = r#"import dearpygui.dearpygui as dpg


def save_callback(sender, app_data, user_data):
    print(f"saved {user_data}: {dpg.get_value('name')}")


def on_resize(sender, app_data):
    dpg.set_item_width("panel", app_data[0] // 2)


class Settings:
    def __init__(self):
        self.volume = 50

    def on_volume(self, sender, value):
        self.volume = value

    def build(self, parent):
        with dpg.group(parent=parent):
            dpg.add_slider_int(label="Volume", default_value=self.volume, callback=self.on_volume)


def build_ui(settings):
    with dpg.window(label="Editor", tag="panel"):
        dpg.add_input_text(label="Name", tag="name")
        dpg.add_button(label="Save", callback=save_callback, user_data="draft")
        settings.build("panel")
    with dpg.handler_registry():
        dpg.add_key_press_handler(dpg.mvKey_S, callback=save_callback)
    dpg.set_viewport_resize_callback(on_resize)


def main():
    dpg.create_context()
    dpg.create_viewport(title="Editor", width=800, height=600)
    build_ui(Settings())
    dpg.setup_dearpygui()
    dpg.show_viewport()
    dpg.start_dearpygui()
    dpg.destroy_context()


if __name__ == "__main__":
    main()
"#;

#[test]
fn dearpygui_items_and_callbacks_are_indexed() {
    let parsed = parse("app/editor.py", SOURCE);
    // `import dearpygui.dearpygui as dpg`: every `dpg.*` call names the
    // `dearpygui` module.
    for (from, to) in [
        ("main", "create_context"),
        ("main", "create_viewport"),
        ("main", "setup_dearpygui"),
        ("main", "start_dearpygui"),
        ("build_ui", "window"),
        ("build_ui", "add_button"),
        ("build_ui", "handler_registry"),
        ("build", "add_slider_int"),
        ("save_callback", "get_value"),
    ] {
        assert_eq!(
            module(&parsed, from, Calls, to).as_deref(),
            Some("dearpygui"),
            "{from} -> {to}"
        );
    }
    // `callback=save_callback` on an item and a key handler, and a resize
    // handler passed positionally, reference the module functions.
    assert_eq!(
        parsed
            .relations
            .iter()
            .filter(|r| r.kind == References && r.to_name == "save_callback")
            .count(),
        2
    );
    for name in ["save_callback", "on_resize"] {
        let target = evidence(&parsed, "build_ui", References, name).expect("path");
        assert_eq!(target.path.as_deref(), Some("app/editor.py"), "{name}");
    }
    // `callback=self.on_volume` references the class's method.
    let volume = evidence(&parsed, "build", References, "on_volume").expect("qualifier");
    assert_eq!(volume.qualifier.as_deref(), Some("Settings"));
    // Tags are strings: no symbol or relation named after them.
    for tag in ["panel", "name"] {
        assert!(!has_relation(&parsed, References, tag), "{tag}");
    }
    relation(&parsed, "main", Calls, "build_ui");
}
