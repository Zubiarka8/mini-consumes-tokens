use super::{Ctx, Fields, SetSession, get_field, required_fields};
use crate::db::StoreError;
use crate::models::roles;
use crate::{accounts, cart, rules};
use axum::Form;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use std::collections::BTreeMap;

type Reply = Result<Response, Response>;

pub async fn register_page(ctx: Ctx) -> Response {
    ctx.ok("register.html", json!({}))
}

pub async fn register(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let (name, email, password) = (
        get_field(&form, "name").trim(),
        get_field(&form, "email").trim(),
        get_field(&form, "password"),
    );
    let mut errors = required_fields(&form, &[("name", "your name")]);
    if let Some(m) = rules::email(email) {
        errors.insert("email".into(), m);
    }
    if let Some(m) = rules::password(password) {
        errors.insert("password".into(), m);
    } else if password != get_field(&form, "confirm") {
        errors.insert("confirm".into(), "The two passwords do not match.".into());
    }
    if !errors.is_empty() {
        return Ok(ctx.invalid(
            "register.html",
            StatusCode::UNPROCESSABLE_ENTITY,
            &form,
            errors,
            None,
            json!({}),
        ));
    }
    let created = ctx.state.db.tx(|c| {
        let user = accounts::register(c, name, email, password, roles::CUSTOMER)?;
        log_in(c, &ctx, user.id)
    });
    match created {
        Ok(token) => Ok(signed_in(&ctx, token, "Welcome! Your account is ready.")),
        Err(error) => Ok(ctx.rejected("register.html", &form, &error, json!({}))),
    }
}

/// Starts a fresh session for the user (against session fixation) and merges the guest cart into the account cart.
fn log_in(conn: &rusqlite::Connection, ctx: &Ctx, user_id: i64) -> Result<String, StoreError> {
    let session = accounts::create_session(conn, Some(user_id))?;
    cart::merge(
        conn,
        &cart::guest_owner(&ctx.session.token),
        &cart::user_owner(user_id),
    )?;
    accounts::delete_session(conn, &ctx.session.token)?;
    Ok(session.token)
}

fn signed_in(ctx: &Ctx, token: String, flash: &str) -> Response {
    if let Err(error) = ctx.state.db.with(|c| accounts::set_flash(c, &token, flash)) {
        eprintln!("flash message lost: {error}");
    }
    let mut response = ctx.redirect("/", None);
    response.extensions_mut().insert(SetSession(token));
    response
}

pub async fn login_page(ctx: Ctx) -> Response {
    ctx.ok("login.html", json!({}))
}

pub async fn login(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let (email, password) = (
        get_field(&form, "email").trim(),
        get_field(&form, "password"),
    );
    let mut errors = BTreeMap::new();
    if let Some(m) = rules::email(email) {
        errors.insert("email".to_string(), m);
    }
    if password.is_empty() {
        errors.insert("password".to_string(), "Enter your password.".to_string());
    }
    if !errors.is_empty() {
        return Ok(ctx.invalid(
            "login.html",
            StatusCode::UNPROCESSABLE_ENTITY,
            &form,
            errors,
            None,
            json!({}),
        ));
    }
    let outcome = ctx.state.db.tx(|c| {
        let user = accounts::authenticate(c, email, password)?;
        log_in(c, &ctx, user.id)
    });
    match outcome {
        Ok(token) => Ok(signed_in(&ctx, token, "You are logged in.")),
        // One generic message and one status for an unknown account and a wrong password.
        Err(error) => Ok(ctx.invalid(
            "login.html",
            StatusCode::UNAUTHORIZED,
            &form,
            BTreeMap::new(),
            Some(error.message),
            json!({}),
        )),
    }
}

pub async fn logout(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let token = ctx.state.db.tx(|c| {
        accounts::delete_session(c, &ctx.session.token)?;
        Ok(accounts::create_session(c, None)?.token)
    });
    match token {
        Ok(token) => Ok(signed_in(&ctx, token, "You are logged out.")),
        Err(error) => Ok(ctx.fail(&error)),
    }
}

fn profile_page(
    ctx: &Ctx,
    status: StatusCode,
    form: &Fields,
    error: Option<&StoreError>,
) -> Result<Response, Response> {
    let user = ctx.user()?;
    let addresses = ctx.load(|c| accounts::addresses(c, user.id))?;
    let extra = json!({ "addresses": addresses });
    Ok(match error {
        Some(error) => ctx.rejected("profile.html", form, error, extra),
        None => ctx.render(status, "profile.html", extra),
    })
}

pub async fn profile(ctx: Ctx) -> Reply {
    profile_page(&ctx, StatusCode::OK, &Fields::new(), None)
}

pub async fn add_address(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let user = ctx.user()?;
    let errors = required_fields(
        &form,
        &[
            ("line1", "a street address"),
            ("city", "a city"),
            ("postal_code", "a postal code"),
        ],
    );
    if let Some((field, message)) = errors.iter().next() {
        return profile_page(
            &ctx,
            StatusCode::UNPROCESSABLE_ENTITY,
            &form,
            Some(&StoreError::field(message.clone(), field.clone())),
        );
    }
    let added = ctx.state.db.tx(|c| {
        accounts::add_address(
            c,
            user.id,
            get_field(&form, "line1").trim(),
            get_field(&form, "city").trim(),
            get_field(&form, "postal_code").trim(),
        )
    });
    match added {
        Ok(()) => Ok(ctx.redirect("/profile", Some("Address added."))),
        Err(error) => profile_page(&ctx, StatusCode::UNPROCESSABLE_ENTITY, &form, Some(&error)),
    }
}

pub async fn default_address(
    ctx: Ctx,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Form(form): Form<Fields>,
) -> Reply {
    ctx.check_csrf(&form)?;
    let user = ctx.user()?;
    match ctx
        .state
        .db
        .tx(|c| accounts::set_default_address(c, user.id, id))
    {
        Ok(()) => Ok(ctx.redirect("/profile", Some("Default address updated."))),
        Err(error) => Ok(ctx.missing(&error)),
    }
}

fn membership_page(
    ctx: &Ctx,
    status: StatusCode,
    form: &Fields,
    error: Option<&StoreError>,
) -> Response {
    let plans = match ctx.load(accounts::plans) {
        Ok(plans) => plans,
        Err(response) => return response,
    };
    let extra = json!({ "plans": plans });
    match error {
        Some(error) => ctx.rejected("membership.html", form, error, extra),
        None => ctx.render(status, "membership.html", extra),
    }
}

pub async fn membership(ctx: Ctx) -> Response {
    membership_page(&ctx, StatusCode::OK, &Fields::new(), None)
}

pub async fn join(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let user = ctx.user()?;
    if let Some(message) = rules::card(get_field(&form, "card")) {
        return Ok(membership_page(
            &ctx,
            StatusCode::UNPROCESSABLE_ENTITY,
            &form,
            Some(&StoreError::field(message, "card")),
        ));
    }
    match ctx.state.db.tx(|c| {
        accounts::join_plan(
            c,
            user.id,
            get_field(&form, "plan"),
            get_field(&form, "card"),
        )
    }) {
        Ok(()) => Ok(ctx.redirect(
            "/membership",
            Some("Welcome to the club. Your membership is active."),
        )),
        Err(error) => {
            Ok(
                membership_page(&ctx, StatusCode::UNPROCESSABLE_ENTITY, &form, Some(&error))
                    .into_response(),
            )
        }
    }
}

pub async fn change_password(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let user = ctx.user()?;
    let (current, password) = (get_field(&form, "current"), get_field(&form, "password"));
    let mut errors = BTreeMap::new();
    if current.is_empty() {
        errors.insert(
            "current".to_string(),
            "Enter your current password.".to_string(),
        );
    }
    if let Some(m) = rules::password(password) {
        errors.insert("password".to_string(), m);
    } else if password != get_field(&form, "confirm") {
        errors.insert(
            "confirm".to_string(),
            "The two passwords do not match.".to_string(),
        );
    }
    let changed = if errors.is_empty() {
        ctx.state
            .db
            .tx(|c| accounts::change_password(c, user.id, &ctx.session.token, current, password))
    } else {
        Ok(())
    };
    match changed {
        Ok(()) if errors.is_empty() => {
            Ok(ctx.redirect("/profile", Some("Your password was changed.")))
        }
        Ok(()) => Ok(password_rejected(&ctx, &form, errors)),
        Err(error) => Ok(password_rejected(
            &ctx,
            &form,
            BTreeMap::from([(error.field.unwrap_or_default(), error.message)]),
        )),
    }
}

fn password_rejected(ctx: &Ctx, form: &Fields, errors: BTreeMap<String, String>) -> Response {
    let addresses = match ctx
        .user
        .as_ref()
        .map(|u| ctx.load(|c| accounts::addresses(c, u.id)))
    {
        Some(Ok(addresses)) => addresses,
        Some(Err(response)) => return response,
        None => Vec::new(),
    };
    ctx.invalid(
        "profile.html",
        StatusCode::UNPROCESSABLE_ENTITY,
        form,
        errors,
        None,
        json!({ "addresses": addresses }),
    )
}
