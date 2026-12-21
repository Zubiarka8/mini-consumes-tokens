use super::{Ctx, Fields, get_field};
use crate::{catalog, inventory, orders, returns, rules};
use axum::Form;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;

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
