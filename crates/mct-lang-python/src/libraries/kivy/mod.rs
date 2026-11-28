//! Kivy (`kivy`, multi-touch UI framework) application patterns through the
//! shared Python parser: `App` and layout subclasses, Kivy properties as
//! class attributes, `bind(on_press=self.increment)` and `Clock` schedules.
//! Kivy calls `build`, `on_start` and `on_<property>` handlers by name;
//! they are methods, which `find_dead_code` never reports.

use mct_core::RelationKind::{Calls, Extends, References};
use mct_core::SymbolKind;

use crate::libraries::{evidence, has_relation, module, parse, relation};

const SOURCE: &str = r#"from kivy.app import App
from kivy.clock import Clock
from kivy.properties import NumericProperty, StringProperty
from kivy.uix.boxlayout import BoxLayout
from kivy.uix.button import Button
from kivy.uix.label import Label


class CounterWidget(BoxLayout):
    count = NumericProperty(0)
    title = StringProperty("Counter")

    def __init__(self, **kwargs):
        super().__init__(orientation="vertical", **kwargs)
        self.label = Label(text="0")
        self.add_widget(self.label)
        button = Button(text="+1")
        button.bind(on_press=self.increment)
        self.add_widget(button)
        self.bind(count=self.on_count_changed)
        Clock.schedule_interval(self.tick, 1.0)

    def increment(self, instance):
        self.count += 1

    def on_count_changed(self, instance, value):
        self.label.text = str(value)

    def on_title(self, instance, value):
        self.label.text = value

    def tick(self, dt):
        self.count += 1


class CounterApp(App):
    def build(self):
        return CounterWidget()

    def on_start(self):
        Clock.schedule_once(lambda dt: print("started"))


if __name__ == "__main__":
    CounterApp().run()
"#;

#[test]
fn kivy_apps_properties_and_bindings_are_indexed() {
    let parsed = parse("app/counter.py", SOURCE);
    // Each base keeps the last module of its `kivy.uix.*` import.
    assert_eq!(
        module(&parsed, "CounterWidget", Extends, "BoxLayout").as_deref(),
        Some("boxlayout")
    );
    assert_eq!(
        module(&parsed, "CounterApp", Extends, "App").as_deref(),
        Some("app")
    );
    // Kivy properties are class-level fields built by a call.
    for (field, property) in [("count", "NumericProperty"), ("title", "StringProperty")] {
        let symbol = parsed
            .symbols
            .iter()
            .find(|s| s.name == field)
            .expect("field");
        assert_eq!(
            (symbol.kind, symbol.parent.as_deref()),
            (SymbolKind::Field, Some("CounterWidget"))
        );
        assert_eq!(
            module(&parsed, "CounterWidget", Calls, property).as_deref(),
            Some("properties")
        );
    }
    // Event and property bindings and clock schedules through `self`
    // reference the widget's own methods.
    for method in ["increment", "on_count_changed", "tick"] {
        let target = evidence(&parsed, "__init__", References, method).expect("qualifier");
        assert_eq!(
            target.qualifier.as_deref(),
            Some("CounterWidget"),
            "{method}"
        );
    }
    let schedule = evidence(&parsed, "__init__", Calls, "schedule_interval").expect("receiver");
    assert_eq!(schedule.qualifier.as_deref(), Some("Clock"));
    let bind = evidence(&parsed, "__init__", Calls, "bind").expect("receiver");
    assert_eq!(bind.qualifier.as_deref(), Some("Button"));
    // Convention handlers are methods of their class.
    for (name, class) in [
        ("build", "CounterApp"),
        ("on_start", "CounterApp"),
        ("on_title", "CounterWidget"),
    ] {
        let symbol = parsed
            .symbols
            .iter()
            .find(|s| s.name == name)
            .expect("method");
        assert_eq!(
            (symbol.kind, symbol.parent.as_deref()),
            (SymbolKind::Method, Some(class)),
            "{name}"
        );
    }
    relation(&parsed, "build", Calls, "CounterWidget");
    relation(&parsed, "counter", Calls, "CounterApp");
    // Not modeled: the property-name convention (`on_title` for `title`)
    // records nothing.
    assert!(!has_relation(&parsed, References, "on_title"));
}
