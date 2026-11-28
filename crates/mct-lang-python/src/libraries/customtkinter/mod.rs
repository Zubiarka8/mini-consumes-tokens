//! CustomTkinter (`customtkinter`, themed Tkinter widgets) application
//! patterns through the shared Python parser: `CTk`/`CTkFrame` subclasses,
//! widgets built with `command=` callbacks, `bind`, `after` and `protocol`
//! handlers. A handler passed through `self` references the class's method;
//! a module function passed as `command=` keeps its path evidence.

use mct_core::RelationKind::{Calls, Extends, References};

use crate::libraries::{count_with_module, evidence, module, parse, relation};

const SOURCE: &str = r#"import customtkinter as ctk
from customtkinter import CTkButton, CTkEntry, CTkFrame, CTkLabel


class LoginFrame(CTkFrame):
    def __init__(self, master, on_login):
        super().__init__(master)
        self.on_login = on_login
        self.user = CTkEntry(self, placeholder_text="User")
        self.user.pack(pady=6)
        self.submit = CTkButton(self, text="Log in", command=self.submit_form)
        self.submit.pack(pady=6)
        self.user.bind("<Return>", self.on_enter)

    def submit_form(self):
        self.on_login(self.user.get())

    def on_enter(self, event):
        self.submit_form()


def change_theme(choice):
    ctk.set_appearance_mode(choice)


class App(ctk.CTk):
    def __init__(self):
        super().__init__()
        self.title("Shop")
        self.geometry("480x320")
        self.status = CTkLabel(self, text="")
        self.status.pack()
        LoginFrame(self, on_login=self.logged_in).pack(fill="both", expand=True)
        ctk.CTkOptionMenu(self, values=["Light", "Dark"], command=change_theme).pack()
        self.after(1000, self.tick)
        self.protocol("WM_DELETE_WINDOW", self.on_close)

    def logged_in(self, user):
        self.status.configure(text=f"Hello {user}")

    def tick(self):
        self.after(1000, self.tick)

    def on_close(self):
        self.destroy()


if __name__ == "__main__":
    ctk.set_default_color_theme("blue")
    App().mainloop()
"#;

#[test]
fn customtkinter_widgets_and_callbacks_are_indexed() {
    let parsed = parse("app/shop.py", SOURCE);
    // `ctk.CTk` through the module alias and the from-imported `CTkFrame`.
    assert_eq!(
        module(&parsed, "App", Extends, "CTk").as_deref(),
        Some("customtkinter")
    );
    assert_eq!(
        module(&parsed, "LoginFrame", Extends, "CTkFrame").as_deref(),
        Some("customtkinter")
    );
    for widget in ["CTkEntry", "CTkButton"] {
        relation(&parsed, "__init__", Calls, widget);
        assert_eq!(
            count_with_module(&parsed, Calls, widget, "customtkinter"),
            1,
            "{widget}"
        );
    }
    assert_eq!(
        count_with_module(&parsed, Calls, "CTkOptionMenu", "customtkinter"),
        1
    );
    // `command=self.submit_form`, `bind(…, self.on_enter)`,
    // `on_login=self.logged_in`, `after(…, self.tick)` and
    // `protocol(…, self.on_close)` reference the class's own methods.
    for (class, method) in [
        ("LoginFrame", "submit_form"),
        ("LoginFrame", "on_enter"),
        ("App", "logged_in"),
        ("App", "tick"),
        ("App", "on_close"),
    ] {
        let target = evidence(&parsed, "__init__", References, method).expect("qualifier");
        assert_eq!(target.qualifier.as_deref(), Some(class), "{method}");
    }
    // A timer that re-arms itself references its own method.
    relation(&parsed, "tick", References, "tick");
    // A module function as `command=` keeps its path evidence.
    let theme = evidence(&parsed, "__init__", References, "change_theme").expect("path");
    assert_eq!(theme.path.as_deref(), Some("app/shop.py"));
    // Module-level theme calls keep the module.
    assert_eq!(
        module(&parsed, "change_theme", Calls, "set_appearance_mode").as_deref(),
        Some("customtkinter")
    );
    assert_eq!(
        module(&parsed, "shop", Calls, "set_default_color_theme").as_deref(),
        Some("customtkinter")
    );
    // A callback stored in a field is called through it, with no claim.
    relation(&parsed, "submit_form", Calls, "on_login");
}
