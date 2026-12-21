use super::{Ctx, Fields, get_field, safe_next};
use crate::catalog::{self, Filter};
use crate::db::StoreError;
use crate::{cart, pricing, rules};
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::response::Response;
use axum::{Form, http::Uri};
use serde_json::json;

type Reply = Result<Response, Response>;

fn favorite_ids(ctx: &Ctx) -> Vec<i64> {
    ctx.user
        .as_ref()
        .and_then(|u| ctx.state.db.with(|c| catalog::favorite_ids(c, u.id)).ok())
        .unwrap_or_default()
}

fn catalog_page(ctx: &Ctx, query: &Fields, rejection: Option<(&Fields, &StoreError)>) -> Response {
    let filter = Filter {
        q: get_field(query, "q").trim().to_string(),
        category: get_field(query, "category").to_string(),
        in_stock: get_field(query, "in_stock") == "1",
        sort: get_field(query, "sort").to_string(),
        page: get_field(query, "page").parse().unwrap_or(1),
    };
    let found = ctx
        .state
        .db
        .with(|c| Ok((catalog::search(c, &filter)?, catalog::categories(c)?)));
    let Ok(((products, pages), categories)) = found else {
        return ctx.error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The catalog is unavailable right now.",
        );
    };
    let extra = json!({
        "products": products, "pages": pages, "page": filter.page.clamp(1, pages), "categories": categories, "filter": query,
        "favorites": favorite_ids(ctx),
    });
    match rejection {
        Some((form, error)) => ctx.rejected("catalog.html", form, error, extra),
        None => ctx.ok("catalog.html", extra),
    }
}

pub async fn catalog(ctx: Ctx, Query(query): Query<Fields>) -> Response {
    catalog_page(&ctx, &query, None)
}

fn product_page(ctx: &Ctx, slug: &str, rejection: Option<(&Fields, &StoreError)>) -> Response {
    match ctx.state.db.with(|c| catalog::by_slug(c, slug)) {
        Ok(Some(product)) => {
            let extra = json!({ "product": product, "favorites": favorite_ids(ctx) });
            match rejection {
                Some((form, error)) => ctx.rejected("product.html", form, error, extra),
                None => ctx.ok("product.html", extra),
            }
        }
        _ => ctx.error(StatusCode::NOT_FOUND, "We could not find that product."),
    }
}

pub async fn product(ctx: Ctx, Path(slug): Path<String>) -> Response {
    product_page(&ctx, &slug, None)
}

pub async fn favorites(ctx: Ctx) -> Reply {
    let user = ctx.user()?;
    let products = ctx
        .state
        .db
        .with(|c| catalog::favorites(c, user.id))
        .unwrap_or_default();
    Ok(ctx.ok("favorites.html", json!({ "products": products })))
}

async fn set_favorite(ctx: Ctx, id: i64, form: Fields, on: bool) -> Reply {
    ctx.check_csrf(&form)?;
    let user = ctx.user()?;
    match ctx
        .state
        .db
        .tx(|c| catalog::set_favorite(c, user.id, id, on))
    {
        Ok(()) => Ok(ctx.redirect(
            safe_next(get_field(&form, "next")),
            Some(if on {
                "Added to your favorites."
            } else {
                "Removed from your favorites."
            }),
        )),
        Err(error) => Ok(ctx.error(StatusCode::NOT_FOUND, &error.message)),
    }
}

pub async fn favorite_add(ctx: Ctx, Path(id): Path<i64>, Form(form): Form<Fields>) -> Reply {
    set_favorite(ctx, id, form, true).await
}

pub async fn favorite_remove(ctx: Ctx, Path(id): Path<i64>, Form(form): Form<Fields>) -> Reply {
    set_favorite(ctx, id, form, false).await
}

fn cart_view(ctx: &Ctx, rejection: Option<(&Fields, &StoreError)>) -> Response {
    let owner = ctx.owner();
    let lines = ctx
        .state
        .db
        .with(|c| cart::lines(c, &owner))
        .unwrap_or_default();
    let quote = ctx
        .state
        .db
        .with(|c| pricing::quote(c, ctx.user.as_ref(), &lines, ""))
        .ok()
        .map(|q| q.summary());
    let extra = json!({ "lines": lines, "quote": quote });
    match rejection {
        Some((form, error)) => ctx.rejected("cart.html", form, error, extra),
        None => ctx.ok("cart.html", extra),
    }
}

pub async fn cart_page(ctx: Ctx) -> Response {
    cart_view(&ctx, None)
}

pub async fn cart_add(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let product_id: i64 = get_field(&form, "product_id").parse().unwrap_or(0);
    let field = format!("qty-{product_id}");
    let outcome = match rules::quantity(get_field(&form, "quantity"), false) {
        None => Err(StoreError::field(rules::QUANTITY_MESSAGE, field)),
        Some(quantity) => ctx
            .state
            .db
            .tx(|c| cart::add(c, &ctx.owner(), ctx.user.as_ref(), product_id, quantity)),
    };
    let next = safe_next(get_field(&form, "next")).to_string();
    match outcome {
        Ok(()) => Ok(ctx.redirect(&next, Some("Added to your cart."))),
        Err(error) if error.field.is_none() => Ok(ctx.error(StatusCode::NOT_FOUND, &error.message)),
        Err(error) => {
            // Show the page the visitor came from again, with the error next to its quantity field and the input kept.
            let mut form = form;
            form.insert("product_id".into(), product_id.to_string());
            let uri: Uri = next.parse().unwrap_or_else(|_| Uri::from_static("/"));
            let query = Query::<Fields>::try_from_uri(&uri)
                .map(|q| q.0)
                .unwrap_or_default();
            Ok(match uri.path().strip_prefix("/products/") {
                Some(slug) => product_page(&ctx, slug, Some((&form, &error))),
                None => catalog_page(&ctx, &query, Some((&form, &error))),
            })
        }
    }
}

pub async fn cart_update(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let product_id: i64 = get_field(&form, "product_id").parse().unwrap_or(0);
    let field = format!("qty-{product_id}");
    let outcome = match rules::quantity(get_field(&form, "quantity"), true) {
        None => Err(StoreError::field(
            "Enter a whole number from 0 to 99.",
            field,
        )),
        Some(quantity) => ctx
            .state
            .db
            .tx(|c| cart::set_quantity(c, &ctx.owner(), product_id, quantity)),
    };
    match outcome {
        Ok(()) => Ok(ctx.redirect("/cart", Some("Cart updated."))),
        Err(error) => Ok(cart_view(&ctx, Some((&form, &error)))),
    }
}

pub async fn cart_remove(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    let product_id: i64 = get_field(&form, "product_id").parse().unwrap_or(0);
    match ctx
        .state
        .db
        .tx(|c| cart::remove(c, &ctx.owner(), product_id))
    {
        Ok(()) => Ok(ctx.redirect("/cart", Some("Item removed."))),
        Err(error) => Ok(ctx.fail(&error)),
    }
}

pub async fn cart_clear(ctx: Ctx, Form(form): Form<Fields>) -> Reply {
    ctx.check_csrf(&form)?;
    match ctx.state.db.tx(|c| cart::clear(c, &ctx.owner())) {
        Ok(()) => Ok(ctx.redirect("/cart", Some("Your cart is empty."))),
        Err(error) => Ok(ctx.fail(&error)),
    }
}
