use super::{Ctx, Fields, get_field};
use crate::{catalog, inventory, orders, promotions, returns, rules};
use axum::Form;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;
use std::collections::BTreeMap;

type Reply = Result<Response, Response>;

pub async fn orders(ctx: Ctx, Query(query): Query<Fields>) -> Reply {
    ctx.staff()?;
    let found = ctx
        .state
        .db
        .with(|c| orders::search(c, get_field(&query, "q"), get_field(&query, "status")))
        .unwrap_or_default();
    Ok(ctx.ok(
        "admin-orders.html",
        json!({ "orders": found, "filter": query }),
    ))
}

pub async fn advance(ctx: Ctx, Path(id): Path<i64>, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    ctx.staff()?;
    match ctx.state.db.tx(|c| orders::advance(c, id)) {
        Ok(state) => Ok(ctx.redirect(
            "/admin/orders",
            Some(&format!("Order {id} is now {}.", state.to_lowercase())),
        )),
        Err(error) => Ok(ctx.error(StatusCode::UNPROCESSABLE_ENTITY, &error.message)),
    }
}

fn products_page(ctx: &Ctx, rejection: Option<(&Fields, &crate::db::StoreError)>) -> Response {
    let products = ctx.state.db.with(catalog::all).unwrap_or_default();
    let extra = json!({ "products": products });
    match rejection {
        Some((form, error)) => ctx.rejected("admin-products.html", form, error, extra),
        None => ctx.ok("admin-products.html", extra),
    }
}

pub async fn products(ctx: Ctx) -> Reply {
    ctx.manager()?;
    Ok(products_page(&ctx, None))
}

pub async fn restock(ctx: Ctx, Path(id): Path<i64>, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    ctx.manager()?;
    let field = format!("restock-{id}");
    let outcome = match rules::quantity(get_field(&form, "quantity"), false) {
        None => Err(crate::db::StoreError::field(rules::QUANTITY_MESSAGE, field)),
        Some(quantity) => ctx.state.db.tx(|c| inventory::restock(c, id, quantity)),
    };
    match outcome {
        Ok(()) => Ok(ctx.redirect("/admin/products", Some("Stock updated."))),
        Err(error) => Ok(products_page(&ctx, Some((&form, &error)))),
    }
}

pub async fn returns(ctx: Ctx) -> Reply {
    ctx.manager()?;
    let pending = ctx.state.db.with(returns::pending).unwrap_or_default();
    Ok(ctx.ok("admin-returns.html", json!({ "returns": pending })))
}

async fn decide(ctx: Ctx, id: i64, form: Fields, approve: bool) -> Reply {
    ctx.check_csrf(&form)?;
    ctx.manager()?;
    let outcome = ctx.state.db.tx(|c| {
        if approve {
            returns::approve(c, id)
        } else {
            returns::reject(c, id)
        }
    });
    match outcome {
        Ok(_) => Ok(ctx.redirect(
            "/admin/returns",
            Some(if approve {
                "Return approved and restocked."
            } else {
                "Return rejected."
            }),
        )),
        Err(error) => Ok(ctx.error(StatusCode::UNPROCESSABLE_ENTITY, &error.message)),
    }
}

pub async fn approve(ctx: Ctx, Path(id): Path<i64>, Form(form): Form<Fields>) -> Reply {
    decide(ctx, id, form, true).await
}

pub async fn reject(ctx: Ctx, Path(id): Path<i64>, Form(form): Form<Fields>) -> Reply {
    decide(ctx, id, form, false).await
}

pub async fn price(ctx: Ctx, Path(id): Path<i64>, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    ctx.manager()?;
    let field = format!("price-{id}");
    let outcome = match rules::price(get_field(&form, "price")) {
        None => Err(crate::db::StoreError::field(rules::PRICE_MESSAGE, field)),
        Some(cents) => ctx.state.db.tx(|c| catalog::set_price(c, id, cents)),
    };
    match outcome {
        Ok(()) => Ok(ctx.redirect("/admin/products", Some("Price updated."))),
        Err(error) => Ok(products_page(&ctx, Some((&form, &error)))),
    }
}

fn promotions_page(
    ctx: &Ctx,
    status: StatusCode,
    form: &Fields,
    errors: BTreeMap<String, String>,
) -> Response {
    let (coupons, policies) = ctx
        .state
        .db
        .with(|c| Ok((promotions::coupons(c)?, promotions::policies(c)?)))
        .unwrap_or_default();
    ctx.invalid(
        "admin-promotions.html",
        status,
        form,
        errors,
        None,
        json!({ "coupons": coupons, "policies": policies }),
    )
}

pub async fn promotions(ctx: Ctx) -> Reply {
    ctx.manager()?;
    Ok(promotions_page(
        &ctx,
        StatusCode::OK,
        &Fields::new(),
        BTreeMap::new(),
    ))
}

pub async fn create_coupon(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    ctx.manager()?;
    match ctx
        .state
        .db
        .with(|c| Ok(promotions::create_coupon(c, &form)))
    {
        Ok(Ok(())) => Ok(ctx.redirect("/admin/promotions", Some("Coupon created."))),
        Ok(Err(errors)) => Ok(promotions_page(
            &ctx,
            StatusCode::UNPROCESSABLE_ENTITY,
            &form,
            errors,
        )),
        Err(error) => Ok(ctx.error(StatusCode::INTERNAL_SERVER_ERROR, &error.message)),
    }
}

pub async fn publish_policy(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    ctx.manager()?;
    // One transaction, so a failed insert cannot leave every policy inactive.
    let outcome = ctx.state.db.tx(|c| {
        promotions::publish_policy(c, &form).map_err(|errors| {
            crate::db::StoreError::new(serde_json::to_string(&errors).unwrap_or_default())
        })
    });
    match outcome {
        Ok(version) => Ok(ctx.redirect(
            "/admin/promotions",
            Some(&format!("Return policy v{version} is now active.")),
        )),
        Err(error) => match serde_json::from_str::<BTreeMap<String, String>>(&error.message) {
            Ok(errors) => Ok(promotions_page(
                &ctx,
                StatusCode::UNPROCESSABLE_ENTITY,
                &form,
                errors,
            )),
            Err(_) => Ok(ctx.error(StatusCode::INTERNAL_SERVER_ERROR, &error.message)),
        },
    }
}
