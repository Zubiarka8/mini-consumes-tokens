use super::{Ctx, Fields, get_field};
use crate::db::{StoreError, random_hex};
use crate::{accounts, cart, checkout, orders, pricing, returns, rules};
use axum::Form;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;
use std::collections::HashMap;

type Reply = Result<Response, Response>;

fn checkout_view(
    ctx: &Ctx,
    form: &Fields,
    key: &str,
    error: Option<&StoreError>,
) -> Result<Response, Response> {
    let user = ctx.user()?;
    let (addresses, lines) = ctx.load(|c| {
        Ok((
            accounts::addresses(c, user.id)?,
            cart::lines(c, &cart::user_owner(user.id))?,
        ))
    })?;
    let quote = ctx
        .load(|c| pricing::quote(c, Some(user), &lines, ""))?
        .summary();
    let extra = json!({ "addresses": addresses, "lines": lines, "quote": quote, "key": key });
    Ok(match error {
        Some(error) => ctx.rejected("checkout.html", form, error, extra),
        None => ctx.ok("checkout.html", extra),
    })
}

pub async fn checkout_page(ctx: Ctx) -> Reply {
    let key = ctx.load(|c| random_hex(c, 16))?;
    checkout_view(&ctx, &Fields::new(), &key, None)
}

pub async fn checkout(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let user = ctx.user()?;
    let key = get_field(&form, "key").to_string();
    let reject = |message: String, field: &str| {
        checkout_view(&ctx, &form, &key, Some(&StoreError::field(message, field)))
    };
    if key.is_empty() || key.len() > 64 {
        return reject(
            "The form expired. Reload the page and try again.".into(),
            "key",
        );
    }
    let Ok(address_id) = get_field(&form, "address").parse::<i64>() else {
        return reject("Choose a delivery address.".into(), "address");
    };
    if let Some(message) = rules::card(get_field(&form, "card")) {
        return reject(message, "card");
    }
    let coupon = get_field(&form, "coupon").trim();
    match checkout::place_order(
        &ctx.state.db,
        user,
        address_id,
        get_field(&form, "card"),
        &key,
        coupon,
    ) {
        Ok(order_id) => {
            let notice = deliver_confirmation(&ctx, order_id, &user.email);
            Ok(ctx.redirect(&format!("/orders/{order_id}"), Some(&notice)))
        }
        Err(error) => checkout_view(&ctx, &form, &key, Some(&error)),
    }
}

/// Local mail backend: one text file per order, written after the transaction commits. A failure never undoes the order:
/// it is logged, recorded in `pending_confirmations` for an operator, and the customer is told the order stands.
/// Submitting the same checkout form again returns the same order and retries the file, without a second purchase.
fn deliver_confirmation(ctx: &Ctx, order_id: i64, to: &str) -> String {
    let confirmed = format!("Thank you! Your order #{order_id} is confirmed.");
    let Some(dir) = &ctx.state.mail_dir else {
        return confirmed;
    };
    let path = dir.join(format!("order-{order_id}.txt"));
    if path.exists() {
        return confirmed;
    }
    let body =
        format!("To: {to}\nSubject: Order {order_id} confirmed\n\nThank you for your order.\n");
    let written = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, body));
    let recorded = ctx.state.db.with(|c| {
        match &written {
            Ok(()) => c.execute("DELETE FROM pending_confirmations WHERE order_id = ?", [order_id])?,
            Err(error) => c.execute(
                "INSERT OR REPLACE INTO pending_confirmations (order_id, email, error) VALUES (?, ?, ?)",
                rusqlite::params![order_id, to, error.to_string()],
            )?,
        };
        Ok(())
    });
    match written {
        Ok(()) => confirmed,
        Err(error) => {
            eprintln!(
                "order {order_id} committed, but its confirmation could not be written to {}: {error} (recorded: {})",
                path.display(),
                recorded.is_ok()
            );
            format!(
                "Your order #{order_id} is confirmed and paid, but we could not save its confirmation email. Your order is safe: please do not order again. Support can resend the email."
            )
        }
    }
}

pub async fn list(ctx: Ctx) -> Reply {
    let user = ctx.user()?;
    let orders = ctx.load(|c| orders::for_user(c, user.id))?;
    Ok(ctx.ok("orders.html", json!({ "orders": orders })))
}

/// A customer sees only their own orders; support and managers see any. Others get 403.
fn detail_view(
    ctx: &Ctx,
    id: i64,
    status: StatusCode,
    rejection: Option<(&Fields, &StoreError)>,
) -> Result<Response, Response> {
    let user = ctx.user()?;
    // A database failure is a 503; only a missing row is a 404.
    let (found, returns, pending) = ctx.load(|c| {
        let found = orders::find(c, id)?;
        let pending = orders::confirmation_pending(c, id)?;
        Ok((found, returns::for_order(c, id)?, pending))
    })?;
    let Some(order) = found else {
        return Ok(ctx.error(StatusCode::NOT_FOUND, "We could not find that order."));
    };
    if order.user_id != user.id && !user.is_staff() {
        return Ok(ctx.error(
            StatusCode::FORBIDDEN,
            "That order belongs to another customer.",
        ));
    }
    let extra = json!({ "order": order, "returns": returns, "own": order.user_id == user.id, "confirmation_pending": pending && order.user_id == user.id });
    Ok(match rejection {
        Some((form, error)) => ctx.rejected("order.html", form, error, extra),
        None => ctx.render(status, "order.html", extra),
    })
}

pub async fn detail(ctx: Ctx, Path(id): Path<i64>) -> Reply {
    detail_view(&ctx, id, StatusCode::OK, None)
}

fn own_order(ctx: &Ctx, id: i64) -> Result<(), Response> {
    let user = ctx.user()?;
    match ctx.load(|c| orders::owner_of(c, id))? {
        Some(owner) if owner == user.id => Ok(()),
        Some(_) => Err(ctx.error(
            StatusCode::FORBIDDEN,
            "That order belongs to another customer.",
        )),
        None => Err(ctx.error(StatusCode::NOT_FOUND, "We could not find that order.")),
    }
}

pub async fn cancel(ctx: Ctx, Path(id): Path<i64>, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    own_order(&ctx, id)?;
    match ctx.state.db.tx(|c| orders::cancel(c, id)) {
        Ok(()) => Ok(ctx.redirect(
            &format!("/orders/{id}"),
            Some("Order cancelled and refunded in full."),
        )),
        Err(error) => detail_view(
            &ctx,
            id,
            StatusCode::UNPROCESSABLE_ENTITY,
            Some((&form, &error)),
        ),
    }
}

pub async fn request_return(ctx: Ctx, Path(id): Path<i64>, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    own_order(&ctx, id)?;
    let mut quantities = HashMap::new();
    for (key, value) in &form {
        let Some(line_id) = key.strip_prefix("qty-").and_then(|n| n.parse::<i64>().ok()) else {
            continue;
        };
        match rules::quantity(value, true) {
            Some(quantity) => drop(quantities.insert(line_id, quantity)),
            None => {
                return detail_view(
                    &ctx,
                    id,
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Some((
                        &form,
                        &StoreError::field("Enter a whole number from 0 to 99.", key.clone()),
                    )),
                );
            }
        }
    }
    match ctx.state.db.tx(|c| returns::request(c, id, &quantities)) {
        Ok(_) => Ok(ctx.redirect(
            &format!("/orders/{id}"),
            Some("Return requested. A manager will review it."),
        )),
        Err(error) => detail_view(
            &ctx,
            id,
            StatusCode::UNPROCESSABLE_ENTITY,
            Some((&form, &error)),
        ),
    }
}
