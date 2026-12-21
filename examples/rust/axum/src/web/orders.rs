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
    let (addresses, lines) = ctx
        .state
        .db
        .with(|c| {
            Ok((
                accounts::addresses(c, user.id)?,
                cart::lines(c, &cart::user_owner(user.id))?,
            ))
        })
        .unwrap_or_default();
    let quote = ctx
        .state
        .db
        .with(|c| pricing::quote(c, Some(user), &lines, ""))
        .ok()
        .map(|q| q.summary());
    let extra = json!({ "addresses": addresses, "lines": lines, "quote": quote, "key": key });
    Ok(match error {
        Some(error) => ctx.rejected("checkout.html", form, error, extra),
        None => ctx.ok("checkout.html", extra),
    })
}

pub async fn checkout_page(ctx: Ctx) -> Reply {
    let key = ctx.state.db.with(|c| random_hex(c, 16)).unwrap_or_default();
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
            send_confirmation(&ctx, order_id, &user.email);
            Ok(ctx.redirect(
                &format!("/orders/{order_id}"),
                Some("Thank you! Your order is confirmed."),
            ))
        }
        Err(error) => checkout_view(&ctx, &form, &key, Some(&error)),
    }
}

/// Local mail backend: one text file per order, written after the transaction commits.
fn send_confirmation(ctx: &Ctx, order_id: i64, to: &str) {
    if let Some(dir) = &ctx.state.mail_dir {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(
            dir.join(format!("order-{order_id}.txt")),
            format!("To: {to}\nSubject: Order {order_id} confirmed\n\nThank you for your order.\n"),
        );
    }
}

pub async fn list(ctx: Ctx) -> Reply {
    let user = ctx.user()?;
    let orders = ctx
        .state
        .db
        .with(|c| orders::for_user(c, user.id))
        .unwrap_or_default();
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
    let found = ctx
        .state
        .db
        .with(|c| Ok((orders::find(c, id)?, returns::for_order(c, id)?)));
    let Ok((Some(order), returns)) = found else {
        return Ok(ctx.error(StatusCode::NOT_FOUND, "We could not find that order."));
    };
    if order.user_id != user.id && !user.is_staff() {
        return Ok(ctx.error(
            StatusCode::FORBIDDEN,
            "That order belongs to another customer.",
        ));
    }
    let extra = json!({ "order": order, "returns": returns, "own": order.user_id == user.id });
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
    match ctx.state.db.with(|c| orders::owner_of(c, id)) {
        Ok(Some(owner)) if owner == user.id => Ok(()),
        Ok(Some(_)) => Err(ctx.error(
            StatusCode::FORBIDDEN,
            "That order belongs to another customer.",
        )),
        _ => Err(ctx.error(StatusCode::NOT_FOUND, "We could not find that order.")),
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
            Some((&form, &StoreError::new(error.message))),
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
