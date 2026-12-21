//! HTTP layer: router, session middleware and the request context shared by every handler.
mod account;
mod admin;
mod orders;
mod shop;

use crate::accounts::{self, Session};
use crate::db::{Db, StoreError};
use crate::models::User;
use crate::{cart, rules};
use axum::Router;
use axum::extract::{FromRequestParts, Request, State};
use axum::http::header::{COOKIE, LOCATION, SET_COOKIE};
use axum::http::{StatusCode, request::Parts};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use minijinja::Environment;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::services::ServeDir;

const UNAVAILABLE: &str = "The store is temporarily unavailable, so nothing could be loaded or changed. Please try again in a moment.";

pub type Fields = HashMap<String, String>;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub templates: Arc<Environment<'static>>,
    /// Confirmation emails are written here after the order commits; `None` skips them.
    pub mail_dir: Option<PathBuf>,
}

impl AppState {
    pub fn new(db: Db, mail_dir: Option<PathBuf>) -> AppState {
        let mut env = Environment::new();
        for (name, source) in TEMPLATES {
            env.add_template(name, source).expect("template parses");
        }
        AppState {
            db: Arc::new(db),
            templates: Arc::new(env),
            mail_dir,
        }
    }
}

const TEMPLATES: &[(&str, &str)] = &[
    ("layout.html", include_str!("../../templates/layout.html")),
    ("macros.html", include_str!("../../templates/macros.html")),
    ("catalog.html", include_str!("../../templates/catalog.html")),
    ("product.html", include_str!("../../templates/product.html")),
    (
        "favorites.html",
        include_str!("../../templates/favorites.html"),
    ),
    ("login.html", include_str!("../../templates/login.html")),
    (
        "register.html",
        include_str!("../../templates/register.html"),
    ),
    ("profile.html", include_str!("../../templates/profile.html")),
    (
        "membership.html",
        include_str!("../../templates/membership.html"),
    ),
    ("cart.html", include_str!("../../templates/cart.html")),
    (
        "checkout.html",
        include_str!("../../templates/checkout.html"),
    ),
    ("orders.html", include_str!("../../templates/orders.html")),
    ("order.html", include_str!("../../templates/order.html")),
    (
        "admin-orders.html",
        include_str!("../../templates/admin-orders.html"),
    ),
    (
        "admin-products.html",
        include_str!("../../templates/admin-products.html"),
    ),
    (
        "admin-returns.html",
        include_str!("../../templates/admin-returns.html"),
    ),
    (
        "admin-promotions.html",
        include_str!("../../templates/admin-promotions.html"),
    ),
    ("error.html", include_str!("../../templates/error.html")),
];

/// Set as a response extension to make the session middleware send a new session cookie.
#[derive(Clone)]
pub struct SetSession(pub String);

pub fn router(state: AppState) -> Router {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/static");
    let mut app = Router::new();
    for dir in ["img", "css", "js", "vendor"] {
        app = app.nest_service(&format!("/{dir}"), ServeDir::new(format!("{root}/{dir}")));
    }
    let pages = Router::new()
        .route("/", get(shop::catalog))
        .route("/products/{slug}", get(shop::product))
        .route("/favorites", get(shop::favorites))
        .route("/favorites/{id}", post(shop::favorite_add))
        .route("/favorites/{id}/remove", post(shop::favorite_remove))
        .route("/cart", get(shop::cart_page))
        .route("/cart/add", post(shop::cart_add))
        .route("/cart/update", post(shop::cart_update))
        .route("/cart/remove", post(shop::cart_remove))
        .route("/cart/clear", post(shop::cart_clear))
        .route(
            "/register",
            get(account::register_page).post(account::register),
        )
        .route("/login", get(account::login_page).post(account::login))
        .route("/logout", post(account::logout))
        .route("/profile", get(account::profile))
        .route("/profile/addresses", post(account::add_address))
        .route("/profile/password", post(account::change_password))
        .route(
            "/profile/addresses/{id}/default",
            post(account::default_address),
        )
        .route("/membership", get(account::membership))
        .route("/membership/join", post(account::join))
        .route(
            "/checkout",
            get(orders::checkout_page).post(orders::checkout),
        )
        .route("/orders", get(orders::list))
        .route("/orders/{id}", get(orders::detail))
        .route("/orders/{id}/cancel", post(orders::cancel))
        .route("/orders/{id}/returns", post(orders::request_return))
        .route("/admin/orders", get(admin::orders))
        .route("/admin/orders/{id}/advance", post(admin::advance))
        .route("/admin/products", get(admin::products))
        .route("/admin/products/{id}/restock", post(admin::restock))
        .route("/admin/products/{id}/price", post(admin::price))
        .route("/admin/promotions", get(admin::promotions))
        .route("/admin/promotions/coupons", post(admin::create_coupon))
        .route("/admin/promotions/policies", post(admin::publish_policy))
        .route("/admin/returns", get(admin::returns))
        .route("/admin/returns/{id}/approve", post(admin::approve))
        .route("/admin/returns/{id}/reject", post(admin::reject))
        .fallback(not_found)
        .layer(middleware::from_fn_with_state(state.clone(), session_layer))
        .with_state(state);
    app.merge(pages)
}

async fn not_found(ctx: Ctx) -> Response {
    ctx.error(StatusCode::NOT_FOUND, "We could not find that page.")
}

fn cookie(headers: &axum::http::HeaderMap, name: &str) -> Option<String> {
    let header = headers.get(COOKIE)?.to_str().ok()?;
    header
        .split(';')
        .filter_map(|part| part.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_string())
}

async fn session_layer(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let known = cookie(request.headers(), "sid").and_then(|token| {
        state
            .db
            .with(|c| accounts::find_session(c, &token))
            .ok()
            .flatten()
    });
    let fresh = known.is_none();
    let Some(session) = known.or_else(|| state.db.with(|c| accounts::create_session(c, None)).ok())
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    request.extensions_mut().insert(session.clone());
    let mut response = next.run(request).await;
    let token = response
        .extensions_mut()
        .remove::<SetSession>()
        .map(|s| s.0)
        .or(fresh.then(|| session.token.clone()));
    if let Some(token) = token {
        let value = format!("sid={token}; Path=/; HttpOnly; SameSite=Lax");
        response
            .headers_mut()
            .append(SET_COOKIE, value.parse().expect("cookie header"));
    }
    response
}

/// Everything a handler needs about the current request: state, session, signed-in user and URL.
pub struct Ctx {
    pub state: AppState,
    pub session: Session,
    pub user: Option<User>,
    pub uri: String,
}

impl FromRequestParts<AppState> for Ctx {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Response> {
        let session = parts
            .extensions
            .get::<Session>()
            .cloned()
            .ok_or_else(|| StatusCode::INTERNAL_SERVER_ERROR.into_response())?;
        let user = match session.user_id {
            Some(id) => match state.db.with(|c| accounts::find_by_id(c, id)) {
                Ok(user) => user,
                Err(error) => {
                    eprintln!("session user lookup failed: {error}");
                    return Err((
                        StatusCode::SERVICE_UNAVAILABLE,
                        Html(format!(
                            "<!DOCTYPE html><title>Unavailable</title><p>{UNAVAILABLE}</p>"
                        )),
                    )
                        .into_response());
                }
            },
            None => None,
        };
        let uri = parts
            .uri
            .path_and_query()
            .map_or("/".to_string(), |p| p.to_string());
        Ok(Ctx {
            state: state.clone(),
            session,
            user,
            uri,
        })
    }
}

pub fn get_field<'a>(form: &'a Fields, key: &str) -> &'a str {
    form.get(key).map_or("", String::as_str)
}

/// Only local paths are valid redirect targets.
pub fn safe_next(next: &str) -> &str {
    if next.starts_with('/') && !next.starts_with("//") {
        next
    } else {
        "/"
    }
}

impl Ctx {
    pub fn owner(&self) -> String {
        self.user.as_ref().map_or_else(
            || cart::guest_owner(&self.session.token),
            |u| cart::user_owner(u.id),
        )
    }

    /// The database failed: say so (503) instead of showing empty data or a missing page. Nothing is read from the database here.
    pub fn unavailable(&self) -> Response {
        self.render_with(
            StatusCode::SERVICE_UNAVAILABLE,
            "error.html",
            json!({ "status": 503, "message": UNAVAILABLE }),
            (None, None),
        )
    }

    /// Runs a read; a database failure becomes the 503 page.
    pub fn load<T>(
        &self,
        f: impl FnOnce(&rusqlite::Connection) -> Result<T, StoreError>,
    ) -> Result<T, Response> {
        self.state.db.with(f).map_err(|error| {
            eprintln!("read failed on {}: {error}", self.uri);
            self.unavailable()
        })
    }

    pub fn render(&self, status: StatusCode, name: &str, extra: Value) -> Response {
        let layout = self.state.db.with(|c| {
            Ok((
                accounts::take_flash(c, &self.session.token)?,
                cart::count(c, &self.owner())?,
            ))
        });
        match layout {
            Ok((flash, count)) => self.render_with(status, name, extra, (flash, Some(count))),
            Err(_) => self.unavailable(),
        }
    }

    fn render_with(
        &self,
        status: StatusCode,
        name: &str,
        extra: Value,
        layout: (Option<String>, Option<i64>),
    ) -> Response {
        let (flash, count) = layout;
        let mut context = Map::new();
        context.insert("user".into(), json!(self.user));
        context.insert("csrf".into(), json!(self.session.csrf));
        context.insert("cart_count".into(), json!(count));
        context.insert("flash".into(), json!(flash));
        context.insert("uri".into(), json!(self.uri));
        context.insert("errors".into(), json!({}));
        context.insert("values".into(), json!({}));
        if let Value::Object(extra) = extra {
            context.extend(extra);
        }
        let html = self
            .state
            .templates
            .get_template(name)
            .and_then(|t| t.render(minijinja::value::Serde(&Value::Object(context))));
        match html {
            Ok(body) => (status, Html(body)).into_response(),
            Err(error) => {
                eprintln!("template {name}: {error}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Template error").into_response()
            }
        }
    }

    pub fn ok(&self, name: &str, extra: Value) -> Response {
        self.render(StatusCode::OK, name, extra)
    }

    pub fn error(&self, status: StatusCode, message: &str) -> Response {
        self.render(
            status,
            "error.html",
            json!({ "status": status.as_u16(), "message": message }),
        )
    }

    /// A rejected submission: the page is shown again with the field errors, the kept input and a 422 status.
    /// Passwords and card numbers are never echoed back.
    pub fn rejected(
        &self,
        name: &str,
        form: &Fields,
        error: &StoreError,
        extra: Value,
    ) -> Response {
        if error.internal {
            return self.unavailable();
        }
        let mut errors = BTreeMap::new();
        let mut general = None;
        match &error.field {
            Some(field) => drop(errors.insert(field.clone(), error.message.clone())),
            None => general = Some(error.message.clone()),
        }
        self.invalid(
            name,
            StatusCode::UNPROCESSABLE_ENTITY,
            form,
            errors,
            general,
            extra,
        )
    }

    pub fn invalid(
        &self,
        name: &str,
        status: StatusCode,
        form: &Fields,
        errors: BTreeMap<String, String>,
        error: Option<String>,
        extra: Value,
    ) -> Response {
        let values: Fields = form
            .iter()
            .filter(|(k, _)| !k.contains("password") && k.as_str() != "card" && !k.starts_with('_'))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut merged = json!({ "errors": errors, "values": values, "error": error });
        if let (Value::Object(base), Value::Object(more)) = (&mut merged, extra) {
            base.extend(more);
        }
        self.render(status, name, merged)
    }

    pub fn redirect(&self, to: &str, flash: Option<&str>) -> Response {
        if let Some(message) = flash
            && let Err(error) = self
                .state
                .db
                .with(|c| accounts::set_flash(c, &self.session.token, message))
        {
            eprintln!("flash message lost: {error}");
        }
        (StatusCode::SEE_OTHER, [(LOCATION, to)]).into_response()
    }

    pub fn check_csrf(&self, form: &Fields) -> Result<(), Response> {
        if get_field(form, "_csrf") == self.session.csrf {
            Ok(())
        } else {
            Err(self.error(
                StatusCode::FORBIDDEN,
                "Your form expired. Go back, reload the page and try again.",
            ))
        }
    }

    pub fn user(&self) -> Result<&User, Response> {
        self.user
            .as_ref()
            .ok_or_else(|| self.redirect("/login", None))
    }

    pub fn staff(&self) -> Result<&User, Response> {
        let user = self.user()?;
        if user.is_staff() {
            Ok(user)
        } else {
            Err(self.error(
                StatusCode::FORBIDDEN,
                "You do not have access to that page.",
            ))
        }
    }

    pub fn manager(&self) -> Result<&User, Response> {
        let user = self.user()?;
        if user.is_manager() {
            Ok(user)
        } else {
            Err(self.error(
                StatusCode::FORBIDDEN,
                "You do not have access to that page.",
            ))
        }
    }

    pub fn fail(&self, error: &StoreError) -> Response {
        if error.internal {
            return self.unavailable();
        }
        self.redirect_back(&error.message)
    }

    /// 404 for a rejected lookup, 503 when the database itself failed.
    pub fn missing(&self, error: &StoreError) -> Response {
        if error.internal {
            return self.unavailable();
        }
        self.error(StatusCode::NOT_FOUND, &error.message)
    }

    fn redirect_back(&self, message: &str) -> Response {
        self.error(StatusCode::UNPROCESSABLE_ENTITY, message)
    }
}

pub fn required_fields(form: &Fields, rules: &[(&str, &str)]) -> BTreeMap<String, String> {
    rules
        .iter()
        .filter_map(|(key, noun)| {
            rules::required(get_field(form, key), noun).map(|m| (key.to_string(), m))
        })
        .collect()
}
