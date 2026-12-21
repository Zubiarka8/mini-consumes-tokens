//! Functional tests: each test seeds its own SQLite file and drives the real router in process.
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum_storefront::{AppState, Db, accounts, cart, checkout, returns, router, seed};
use http_body_util::BodyExt;
use std::path::PathBuf;
use tower::ServiceExt;

const PASSWORD: &str = "12345678";

struct Fixture {
    app: Router,
    path: String,
    mail: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        let dir =
            std::env::temp_dir().join(format!("axum-storefront-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.db").to_str().unwrap().to_string();
        let db = Db::open(&path).unwrap();
        seed::run(&db, Some(PASSWORD)).unwrap();
        let mail = dir.join("mail");
        Fixture {
            app: router(AppState::new(db, Some(mail.clone()))),
            path,
            mail,
        }
    }

    fn db(&self) -> Db {
        Db::open(&self.path).unwrap()
    }

    fn client(&self) -> Client {
        Client {
            app: self.app.clone(),
            db: self.db(),
            cookie: None,
        }
    }

    async fn login(&self, email: &str) -> Client {
        let mut client = self.client();
        let reply = client
            .post("/login", &[("email", email), ("password", PASSWORD)])
            .await;
        assert_eq!(reply.status, StatusCode::SEE_OTHER, "login of {email}");
        client
    }

    fn stock(&self, slug: &str) -> i64 {
        self.db()
            .with(|c| {
                Ok(
                    c.query_row("SELECT stock FROM products WHERE slug = ?", [slug], |r| {
                        r.get(0)
                    })
                    .unwrap(),
                )
            })
            .unwrap()
    }

    fn number(&self, sql: &str) -> i64 {
        self.db()
            .with(|c| Ok(c.query_row(sql, [], |r| r.get(0)).unwrap()))
            .unwrap()
    }

    fn product(&self, slug: &str) -> i64 {
        self.number(&format!("SELECT id FROM products WHERE slug = '{slug}'"))
    }

    fn address(&self, email: &str) -> String {
        self.number(&format!("SELECT a.id FROM addresses a JOIN users u ON u.id = a.user_id WHERE u.email = '{email}'")).to_string()
    }
}

struct Reply {
    status: StatusCode,
    body: String,
    location: Option<String>,
}

struct Client {
    app: Router,
    db: Db,
    cookie: Option<String>,
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

impl Client {
    async fn send(&mut self, mut request: Request<Body>) -> Reply {
        if let Some(cookie) = &self.cookie {
            request
                .headers_mut()
                .insert(header::COOKIE, format!("sid={cookie}").parse().unwrap());
        }
        let response = self.app.clone().oneshot(request).await.unwrap();
        if let Some(set) = response.headers().get(header::SET_COOKIE) {
            self.cookie = set
                .to_str()
                .unwrap()
                .strip_prefix("sid=")
                .and_then(|v| v.split(';').next())
                .map(String::from);
        }
        let (status, location) = (
            response.status(),
            response
                .headers()
                .get(header::LOCATION)
                .map(|v| v.to_str().unwrap().to_string()),
        );
        let body =
            String::from_utf8_lossy(&response.into_body().collect().await.unwrap().to_bytes())
                .into_owned();
        Reply {
            status,
            body,
            location,
        }
    }

    async fn get(&mut self, path: &str) -> Reply {
        self.send(Request::get(path).body(Body::empty()).unwrap())
            .await
    }

    fn csrf(&mut self) -> String {
        match &self.cookie {
            Some(token) => self
                .db
                .with(|c| {
                    Ok(
                        c.query_row("SELECT csrf FROM sessions WHERE token = ?", [token], |r| {
                            r.get(0)
                        })
                        .unwrap_or_default(),
                    )
                })
                .unwrap(),
            None => String::new(),
        }
    }

    /// Posts a form; the first request of a client has no session yet, so it loads a page first.
    async fn post(&mut self, path: &str, fields: &[(&str, &str)]) -> Reply {
        if self.cookie.is_none() {
            self.get("/login").await;
        }
        let csrf = self.csrf();
        self.post_raw(path, fields, Some(&csrf)).await
    }

    async fn post_raw(&mut self, path: &str, fields: &[(&str, &str)], csrf: Option<&str>) -> Reply {
        let mut pairs: Vec<String> = fields
            .iter()
            .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
            .collect();
        if let Some(token) = csrf {
            pairs.push(format!("_csrf={token}"));
        }
        let request = Request::post(path)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(pairs.join("&")))
            .unwrap();
        self.send(request).await
    }

    async fn add_to_cart(&mut self, product: i64, quantity: &str) -> Reply {
        self.post(
            "/cart/add",
            &[
                ("product_id", &product.to_string()),
                ("quantity", quantity),
                ("next", "/"),
            ],
        )
        .await
    }
}

#[tokio::test]
async fn catalog_filters_and_pages() {
    let fx = Fixture::new("catalog");
    let mut guest = fx.client();
    let first = guest.get("/").await;
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.body.matches("class=\"card h-100\"").count(), 6);
    assert!(first.body.contains("Log in to save favorites"));
    let second = guest.get("/?page=2").await;
    assert_eq!(second.body.matches("class=\"card h-100\"").count(), 6);
    let search = guest.get("/?q=mug").await;
    assert!(search.body.contains("Enamel Mug") && !search.body.contains("Fountain Pen"));
    let none = guest.get("/?q=zzz").await;
    assert!(none.body.contains("No products match your search."));
    let stocked = guest.get("/?in_stock=1&category=stationery").await;
    assert!(!stocked.body.contains("Brass Pencil Case") && stocked.body.contains("Fountain Pen"));
    let cheap = guest.get("/?sort=price_asc").await;
    assert!(cheap.body.find("Dot Grid Notebook").unwrap() < cheap.body.find("Enamel Mug").unwrap());
    let product = guest.get("/products/enamel-mug").await;
    assert!(
        product.body.contains("28 in stock") && product.body.contains("alt=\"White enamel mug\"")
    );
    assert_eq!(
        guest.get("/products/nope").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn registration_errors_are_linked_to_fields_and_keep_input() {
    let fx = Fixture::new("register");
    let mut client = fx.client();
    let bad = client
        .post(
            "/register",
            &[
                ("name", "Dana"),
                ("email", "dana@"),
                ("password", "12ab"),
                ("confirm", "12ab"),
            ],
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        bad.body
            .contains("Enter a valid email address, like name@example.com.")
    );
    assert!(
        bad.body
            .contains("Use 8 to 64 digits (0-9) only: no letters, spaces or symbols.")
    );
    assert!(
        bad.body
            .contains("aria-describedby=\"email-error\" aria-invalid=\"true\"")
    );
    assert!(bad.body.contains("id=\"form-summary\" role=\"alert\""));
    assert!(bad.body.contains("value=\"Dana\"") && bad.body.contains("value=\"dana@\""));
    assert!(!bad.body.contains("12ab"), "the password is never echoed");
    let mismatch = client
        .post(
            "/register",
            &[
                ("name", "Dana"),
                ("email", "dana@example.com"),
                ("password", "12345678"),
                ("confirm", "12345679"),
            ],
        )
        .await;
    assert!(mismatch.body.contains("The two passwords do not match."));
    let duplicate = client
        .post(
            "/register",
            &[
                ("name", "Alice"),
                ("email", "ALICE@storefront.example"),
                ("password", "12345678"),
                ("confirm", "12345678"),
            ],
        )
        .await;
    assert!(
        duplicate
            .body
            .contains("An account with that email already exists.")
    );
    let ok = client
        .post(
            "/register",
            &[
                ("name", "Dana"),
                ("email", "dana@example.com"),
                ("password", "00123456"),
                ("confirm", "00123456"),
            ],
        )
        .await;
    assert_eq!(ok.status, StatusCode::SEE_OTHER);
    assert!(
        client
            .get("/profile")
            .await
            .body
            .contains("dana@example.com")
    );
}

#[tokio::test]
async fn failed_logins_show_one_generic_message() {
    let fx = Fixture::new("login");
    let mut client = fx.client();
    let wrong = client
        .post(
            "/login",
            &[
                ("email", "alice@storefront.example"),
                ("password", "99999999"),
            ],
        )
        .await;
    let unknown = client
        .post(
            "/login",
            &[
                ("email", "nobody@storefront.example"),
                ("password", "99999999"),
            ],
        )
        .await;
    assert_eq!(
        (wrong.status, unknown.status),
        (StatusCode::UNAUTHORIZED, StatusCode::UNAUTHORIZED)
    );
    for reply in [&wrong, &unknown] {
        assert!(
            reply
                .body
                .contains("role=\"alert\">Email or password is incorrect.</div>")
        );
        assert!(reply.body.contains("value=\"") && !reply.body.contains("99999999"));
    }
    assert!(wrong.body.contains("alice@storefront.example"));
    let format = client
        .post("/login", &[("email", "nope"), ("password", "")])
        .await;
    assert_eq!(format.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        format.body.contains("Enter your password.")
            && format.body.contains("aria-invalid=\"true\"")
    );
    assert_eq!(
        client.get("/orders").await.status,
        StatusCode::SEE_OTHER,
        "still a guest"
    );
}

#[tokio::test]
async fn roles_and_ownership_are_enforced() {
    let fx = Fixture::new("roles");
    let mut guest = fx.client();
    let redirect = guest.get("/orders").await;
    assert_eq!(
        (redirect.status, redirect.location.as_deref()),
        (StatusCode::SEE_OTHER, Some("/login"))
    );
    assert_eq!(
        guest.get("/admin/orders").await.location.as_deref(),
        Some("/login")
    );
    let mut bruno = fx.login("bruno@storefront.example").await;
    assert_eq!(bruno.get("/orders/1").await.status, StatusCode::FORBIDDEN);
    assert_eq!(
        bruno.post("/orders/1/cancel", &[]).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(bruno.get("/orders/999").await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        bruno.get("/admin/orders").await.status,
        StatusCode::FORBIDDEN
    );
    let mut sam = fx.login("sam.support@storefront.example").await;
    assert_eq!(sam.get("/orders/1").await.status, StatusCode::OK);
    assert_eq!(sam.get("/admin/orders").await.status, StatusCode::OK);
    assert_eq!(
        sam.get("/admin/products").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        sam.post("/admin/returns/1/approve", &[]).await.status,
        StatusCode::FORBIDDEN
    );
    let stale = bruno.post_raw("/cart/clear", &[], Some("wrong")).await;
    assert_eq!(stale.status, StatusCode::FORBIDDEN);
    assert_eq!(guest.get("/nowhere").await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn favorites_are_stored_per_account() {
    let fx = Fixture::new("favorites");
    let mut alice = fx.login("alice@storefront.example").await;
    let id = fx.product("fountain-pen");
    assert_eq!(
        alice
            .post(&format!("/favorites/{id}"), &[("next", "/")])
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    assert!(alice.get("/favorites").await.body.contains("Fountain Pen"));
    let mut bruno = fx.login("bruno@storefront.example").await;
    assert!(
        bruno
            .get("/favorites")
            .await
            .body
            .contains("You have no favorites yet.")
    );
    alice
        .post(
            &format!("/favorites/{id}/remove"),
            &[("next", "/favorites")],
        )
        .await;
    assert!(
        alice
            .get("/favorites")
            .await
            .body
            .contains("You have no favorites yet.")
    );
}

#[tokio::test]
async fn cart_rejections_name_the_quantity_field() {
    let fx = Fixture::new("cart");
    let mut guest = fx.client();
    let mug = fx.product("enamel-mug");
    let text = guest.add_to_cart(mug, "abc").await;
    assert_eq!(text.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        text.body.contains("Enter a number from 1 to 99.")
            && text.body.contains(&format!(
                "aria-describedby=\"qty-{mug}-error\" aria-invalid=\"true\""
            ))
    );
    assert!(
        text.body.contains("value=\"abc\""),
        "the typed quantity is kept"
    );
    let many = guest.add_to_cart(mug, "29").await;
    assert!(many.body.contains("Only 28 of Enamel Mug in stock"));
    let out = guest
        .add_to_cart(fx.product("brass-pencil-case"), "1")
        .await;
    assert!(out.body.contains("Brass Pencil Case is out of stock."));
    let members = guest.add_to_cart(fx.product("copper-saucepan"), "1").await;
    assert!(
        members
            .body
            .contains("Copper Saucepan is for members only.")
    );
    assert_eq!(
        guest.add_to_cart(mug, "2").await.status,
        StatusCode::SEE_OTHER
    );
    assert!(guest.get("/cart").await.body.contains("Cart (2)"));
    assert_eq!(
        guest
            .post(
                "/cart/update",
                &[("product_id", &mug.to_string()), ("quantity", "29")]
            )
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    guest
        .post(
            "/cart/update",
            &[("product_id", &mug.to_string()), ("quantity", "0")],
        )
        .await;
    assert!(
        guest
            .get("/cart")
            .await
            .body
            .contains("Your cart is empty.")
    );
    let mut bruno = fx.login("bruno@storefront.example").await;
    assert_eq!(
        bruno
            .add_to_cart(fx.product("copper-saucepan"), "1")
            .await
            .status,
        StatusCode::SEE_OTHER,
        "members may buy members-only items"
    );
}

#[tokio::test]
async fn guest_cart_merges_into_the_account_cart_capped_at_stock() {
    let fx = Fixture::new("merge");
    let beanie = fx.product("wool-beanie");
    let mut alice = fx.login("alice@storefront.example").await;
    alice.add_to_cart(beanie, "15").await;
    let mut guest = fx.client();
    guest.add_to_cart(beanie, "10").await;
    guest.add_to_cart(fx.product("fountain-pen"), "2").await;
    let reply = guest
        .post(
            "/login",
            &[
                ("email", "alice@storefront.example"),
                ("password", PASSWORD),
            ],
        )
        .await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER);
    let lines = fx
        .db()
        .with(|c| cart::lines(c, &cart::user_owner(alice_id(&fx))))
        .unwrap();
    let mut held: Vec<(i64, i64)> = lines.iter().map(|l| (l.product_id, l.quantity)).collect();
    held.sort();
    assert_eq!(
        held,
        vec![(beanie, 18), (fx.product("fountain-pen"), 2)],
        "15 + 10 is capped at the 18 in stock"
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM cart_items WHERE owner LIKE 'g:%'"),
        0,
        "the guest cart is gone"
    );
    assert!(guest.get("/cart").await.body.contains("Cart (20)"));
}

fn alice_id(fx: &Fixture) -> i64 {
    fx.number("SELECT id FROM users WHERE email = 'alice@storefront.example'")
}

#[tokio::test]
async fn each_coupon_rejection_has_its_own_message() {
    let fx = Fixture::new("coupons");
    let fx_ref = &fx;
    let db = fx.db();
    let alice = db
        .with(|c| accounts::find_by_email(c, "alice@storefront.example"))
        .unwrap()
        .unwrap();
    let bruno = db
        .with(|c| accounts::find_by_email(c, "bruno@storefront.example"))
        .unwrap()
        .unwrap();
    let line = |price: i64| {
        vec![axum_storefront::models::CartLine {
            product_id: 1,
            name: "x".into(),
            slug: "x".into(),
            unit_price_cents: price,
            unit_price: String::new(),
            quantity: 1,
            stock: 9,
            members_only: false,
            total_cents: price,
            total: String::new(),
        }]
    };
    let quote = |user: Option<&axum_storefront::User>, price: i64, code: &str| {
        db.with(|c| axum_storefront::pricing::quote(c, user, &line(price), code))
    };
    assert_eq!(
        quote(None, 5000, "WELCOME10").unwrap_err().message,
        "Log in to use a coupon."
    );
    assert_eq!(
        quote(Some(&alice), 5000, "NOPE").unwrap_err().message,
        "That coupon code does not exist."
    );
    assert_eq!(
        quote(Some(&alice), 5000, "EXPIRED5").unwrap_err().message,
        "That coupon has expired."
    );
    assert_eq!(
        quote(Some(&alice), 5000, "PLUS15").unwrap_err().message,
        "That coupon is for members only."
    );
    assert_eq!(
        quote(Some(&alice), 5000, "BIG20").unwrap_err().message,
        "Spend at least $100.00 to use that coupon."
    );
    assert_eq!(
        quote(Some(&alice), 5000, "welcome10")
            .unwrap()
            .coupon_discount_cents,
        500
    );
    assert_eq!(
        quote(Some(&alice), 20_000, "BIG20")
            .unwrap()
            .coupon_discount_cents,
        2000
    );
    // Bruno is a Plus member: 10% member discount first, then the 15% coupon on what is left, and free shipping.
    let member = quote(Some(&bruno), 10_000, "PLUS15").unwrap();
    assert_eq!(
        (
            member.member_discount_cents,
            member.coupon_discount_cents,
            member.shipping_cents,
            member.total_cents()
        ),
        (1000, 1350, 0, 7650)
    );
    // The field-level error reaches the page as well.
    let mut client = fx_ref.login("alice@storefront.example").await;
    client.add_to_cart(fx.product("enamel-mug"), "1").await;
    let page = client
        .post(
            "/checkout",
            &[
                ("key", "k1"),
                ("address", &fx.address("alice@storefront.example")),
                ("card", "4242 4242 4242 4242"),
                ("coupon", "EXPIRED5"),
            ],
        )
        .await;
    assert_eq!(page.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        page.body.contains("That coupon has expired.")
            && page
                .body
                .contains("aria-describedby=\"coupon-error\" aria-invalid=\"true\"")
    );
    assert!(page.body.contains("value=\"EXPIRED5\""));
}

#[tokio::test]
async fn checkout_retry_returns_the_first_order_and_keys_are_per_customer() {
    let fx = Fixture::new("idempotency");
    let mug = fx.product("enamel-mug");
    let stock = fx.stock("enamel-mug");
    let mut alice = fx.login("alice@storefront.example").await;
    let address = fx.address("alice@storefront.example");
    alice.add_to_cart(mug, "2").await;
    let form = [
        ("key", "shared-key"),
        ("address", address.as_str()),
        ("card", "4242424242424242"),
        ("coupon", "WELCOME10"),
    ];
    let first = alice.post("/checkout", &form).await;
    assert_eq!(first.status, StatusCode::SEE_OTHER);
    let order = first.location.clone().unwrap();
    let again = alice.post("/checkout", &form).await;
    assert_eq!(
        again.location.as_deref(),
        Some(order.as_str()),
        "a retry returns the first order"
    );
    assert_eq!(fx.stock("enamel-mug"), stock - 2, "stock is reserved once");
    assert_eq!(fx.number("SELECT COUNT(*) FROM coupon_uses"), 1);
    assert!(
        fx.mail
            .join(format!("order-{}.txt", order.rsplit('/').next().unwrap()))
            .exists(),
        "confirmation email in the local backend"
    );
    // The same key from another customer is a different order, not a replay of Alice's.
    let mut bruno = fx.login("bruno@storefront.example").await;
    let bruno_address = fx.address("bruno@storefront.example");
    bruno.add_to_cart(mug, "1").await;
    let other = bruno
        .post(
            "/checkout",
            &[
                ("key", "shared-key"),
                ("address", bruno_address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", ""),
            ],
        )
        .await;
    assert_eq!(other.status, StatusCode::SEE_OTHER);
    assert_ne!(other.location.as_deref(), Some(order.as_str()));
    assert_eq!(fx.stock("enamel-mug"), stock - 3);
    // Using Alice's address for Bruno is refused.
    bruno.add_to_cart(mug, "1").await;
    let stolen = bruno
        .post(
            "/checkout",
            &[
                ("key", "k2"),
                ("address", address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", ""),
            ],
        )
        .await;
    assert!(stolen.body.contains("Choose one of your own addresses."));
}

#[tokio::test]
async fn a_declined_card_rolls_the_whole_checkout_back() {
    let fx = Fixture::new("decline");
    let mug = fx.product("enamel-mug");
    let stock = fx.stock("enamel-mug");
    let orders_before = fx.number("SELECT COUNT(*) FROM orders");
    let movements_before = fx.number("SELECT COUNT(*) FROM stock_movements");
    let mut alice = fx.login("alice@storefront.example").await;
    alice.add_to_cart(mug, "3").await;
    let address = fx.address("alice@storefront.example");
    let declined = alice
        .post(
            "/checkout",
            &[
                ("key", "k"),
                ("address", address.as_str()),
                ("card", "4000 0000 0000 0002"),
                ("coupon", "WELCOME10"),
            ],
        )
        .await;
    assert_eq!(declined.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        declined.body.contains("Your card was declined.")
            && !declined.body.contains("value=\"4000")
    );
    assert_eq!(fx.stock("enamel-mug"), stock);
    assert_eq!(
        (
            fx.number("SELECT COUNT(*) FROM orders"),
            fx.number("SELECT COUNT(*) FROM stock_movements")
        ),
        (orders_before, movements_before)
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM coupon_uses"),
        0,
        "the coupon is not consumed"
    );
    assert_eq!(
        fx.number("SELECT quantity FROM cart_items WHERE owner = 'u:3'"),
        3,
        "the cart is kept"
    );
    let badcard = alice
        .post(
            "/checkout",
            &[
                ("key", "k"),
                ("address", address.as_str()),
                ("card", "12"),
                ("coupon", ""),
            ],
        )
        .await;
    assert!(badcard.body.contains("Enter a 16-digit card number."));
    // The same key can be retried with a good card, because the failed attempt left nothing behind.
    let retry = alice
        .post(
            "/checkout",
            &[
                ("key", "k"),
                ("address", address.as_str()),
                ("card", "4242 4242 4242 4242"),
                ("coupon", ""),
            ],
        )
        .await;
    assert_eq!(retry.status, StatusCode::SEE_OTHER);
}

#[test]
fn concurrent_checkouts_of_the_last_unit_sell_it_once() {
    let fx = Fixture::new("concurrency");
    let pen = fx.product("fountain-pen");
    let setup = fx.db();
    setup
        .with(|c| {
            Ok(
                c.execute("UPDATE products SET stock = 1 WHERE id = ?", [pen])
                    .map(|_| ())?,
            )
        })
        .unwrap();
    let users: Vec<_> = (0..6)
        .map(|n| {
            setup
                .tx(|c| {
                    let user = accounts::register(
                        c,
                        "Racer",
                        &format!("racer{n}@example.com"),
                        PASSWORD,
                        "customer",
                    )?;
                    accounts::add_address(c, user.id, "1 Race Road", "Portville", "40100")?;
                    cart::add(c, &cart::user_owner(user.id), Some(&user), pen, 1)?;
                    Ok(user)
                })
                .unwrap()
        })
        .collect();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(users.len()));
    let handles: Vec<_> = users
        .into_iter()
        .map(|user| {
            let (path, barrier) = (fx.path.clone(), barrier.clone());
            std::thread::spawn(move || {
                let db = Db::open(&path).unwrap(); // its own connection, so the database does the arbitration
                let address = db.with(|c| accounts::addresses(c, user.id)).unwrap()[0].id;
                barrier.wait();
                let result =
                    checkout::place_order(&db, &user, address, "4242424242424242", "race", "");
                (user.id, result)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let winners: Vec<_> = results.iter().filter(|(_, r)| r.is_ok()).collect();
    assert_eq!(
        winners.len(),
        1,
        "exactly one checkout wins the last unit: {results:?}"
    );
    for (id, result) in &results {
        if let Err(error) = result {
            assert_eq!(error.message, "Not enough stock for Fountain Pen.");
            assert_eq!(
                fx.number(&format!(
                    "SELECT quantity FROM cart_items WHERE owner = 'u:{id}'"
                )),
                1,
                "a loser keeps the cart"
            );
        }
    }
    assert_eq!(fx.stock("fountain-pen"), 0);
    assert_eq!(fx.number(&format!("SELECT COALESCE(SUM(delta), 0) FROM stock_movements WHERE product_id = {pen} AND reason = 'sale'")), -1);
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM orders WHERE idempotency_key = 'race'"),
        1
    );
}

#[tokio::test]
async fn cancellation_releases_stock_and_refunds_only_before_dispatch() {
    let fx = Fixture::new("cancel");
    let mut alice = fx.login("alice@storefront.example").await;
    let notebook = fx.product("dot-grid-notebook");
    let stock = fx.stock("dot-grid-notebook");
    alice.add_to_cart(notebook, "4").await;
    let address = fx.address("alice@storefront.example");
    let placed = alice
        .post(
            "/checkout",
            &[
                ("key", "c1"),
                ("address", address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", ""),
            ],
        )
        .await;
    let order = placed.location.unwrap();
    assert_eq!(fx.stock("dot-grid-notebook"), stock - 4);
    assert_eq!(
        alice.post(&format!("{order}/cancel"), &[]).await.status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(fx.stock("dot-grid-notebook"), stock);
    let id: i64 = order.rsplit('/').next().unwrap().parse().unwrap();
    assert_eq!(
        fx.number(&format!(
            "SELECT refunded_cents - total_cents FROM orders WHERE id = {id}"
        )),
        0,
        "full refund"
    );
    let again = alice.post(&format!("{order}/cancel"), &[]).await;
    assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        again
            .body
            .contains("Only orders that have not shipped can be cancelled.")
    );
    assert_eq!(
        fx.stock("dot-grid-notebook"),
        stock,
        "a second cancel does not release stock twice"
    );
    assert!(
        fx.db()
            .with(|c| axum_storefront::inventory::movements(c, notebook))
            .unwrap()
            .ends_with(&[(-4, "sale".into()), (4, "cancellation".into())])
    );
}

#[tokio::test]
async fn shipments_move_forward_only_and_every_move_is_tracked() {
    let fx = Fixture::new("shipping");
    let mut alice = fx.login("alice@storefront.example").await;
    alice.add_to_cart(fx.product("enamel-mug"), "1").await;
    let address = fx.address("alice@storefront.example");
    let id: i64 = alice
        .post(
            "/checkout",
            &[
                ("key", "s1"),
                ("address", address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", ""),
            ],
        )
        .await
        .location
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let mut sam = fx.login("sam.support@storefront.example").await;
    assert!(
        !sam.get(&format!("/orders/{id}"))
            .await
            .body
            .contains("TRK-")
    );
    for expected in ["Packed", "In transit", "Delivered"] {
        assert_eq!(
            sam.post(&format!("/admin/orders/{id}/advance"), &[])
                .await
                .status,
            StatusCode::SEE_OTHER
        );
        assert!(
            sam.get(&format!("/orders/{id}"))
                .await
                .body
                .contains(&format!("badge text-bg-secondary\">{expected}"))
        );
    }
    assert!(
        sam.get(&format!("/orders/{id}"))
            .await
            .body
            .contains(&format!("TRK-{id:06}"))
    );
    let past = sam.post(&format!("/admin/orders/{id}/advance"), &[]).await;
    assert_eq!(past.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        fx.number(&format!(
            "SELECT COUNT(*) FROM tracking_events WHERE order_id = {id}"
        )),
        4
    );
    assert_eq!(
        alice
            .post(&format!("/orders/{id}/cancel"), &[])
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "delivered orders cannot be cancelled"
    );
    let filtered = sam.get("/admin/orders?status=Delivered&q=").await;
    assert!(filtered.body.contains(&format!("#{id}")));
}

#[tokio::test]
async fn partial_returns_refund_pro_rata_and_approval_restocks() {
    let fx = Fixture::new("returns");
    let mut alice = fx.login("alice@storefront.example").await;
    let mug = fx.product("enamel-mug");
    let line =
        fx.number("SELECT id FROM order_lines WHERE product_name = 'Enamel Mug' AND order_id = 1");
    let key = format!("qty-{line}");
    let stock = fx.stock("enamel-mug");
    let too_many = alice
        .post("/orders/1/returns", &[(key.as_str(), "3")])
        .await;
    assert_eq!(too_many.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        too_many
            .body
            .contains("You can return at most 2 of Enamel Mug.")
            && too_many.body.contains(&format!(
                "aria-describedby=\"{key}-error\" aria-invalid=\"true\""
            ))
    );
    assert!(
        alice
            .post("/orders/1/returns", &[(key.as_str(), "x")])
            .await
            .body
            .contains("Enter a whole number from 0 to 99.")
    );
    assert!(
        alice
            .post("/orders/1/returns", &[(key.as_str(), "0")])
            .await
            .body
            .contains("Choose at least one item to return.")
    );
    assert_eq!(
        alice
            .post("/orders/1/returns", &[(key.as_str(), "1")])
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    // 1 mug of a $29.50 goods total, no discount: $12.00 minus the 10% restocking fee of policy v2.
    assert_eq!(
        fx.number("SELECT refund_cents FROM return_requests WHERE id = 1"),
        1080
    );
    assert_eq!(
        fx.number("SELECT returned_quantity FROM order_lines WHERE id = 1"),
        1
    );
    assert!(
        alice
            .post("/orders/1/returns", &[(key.as_str(), "2")])
            .await
            .body
            .contains("You can return at most 1 of Enamel Mug.")
    );
    let mut manager = fx.login("maria.manager@storefront.example").await;
    assert!(
        manager
            .get("/admin/returns")
            .await
            .body
            .contains("Return #1")
    );
    assert_eq!(fx.stock("enamel-mug"), stock);
    assert_eq!(
        manager.post("/admin/returns/1/approve", &[]).await.status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(fx.stock("enamel-mug"), stock + 1, "approval restocks");
    assert_eq!(
        fx.number("SELECT refunded_cents FROM orders WHERE id = 1"),
        1080
    );
    assert_eq!(
        manager.post("/admin/returns/1/approve", &[]).await.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "decided once"
    );
    assert!(
        fx.db()
            .with(|c| axum_storefront::inventory::movements(c, mug))
            .unwrap()
            .contains(&(1, "return".into()))
    );
    // A rejected return gives the quantity back to the customer.
    alice
        .post("/orders/1/returns", &[(key.as_str(), "1")])
        .await;
    manager.post("/admin/returns/2/reject", &[]).await;
    assert_eq!(
        fx.number("SELECT returned_quantity FROM order_lines WHERE id = 1"),
        1
    );
    assert_eq!(
        fx.stock("enamel-mug"),
        stock + 1,
        "rejection does not restock"
    );
}

#[tokio::test]
async fn the_return_window_comes_from_the_policy_stored_on_the_order() {
    let fx = Fixture::new("window");
    let mut alice = fx.login("alice@storefront.example").await;
    // Policy v2 (30 days) is stored on the order: day 20 is inside, day 40 is outside, even though v1 would allow only 14.
    fx.db().with(|c| Ok(c.execute("UPDATE orders SET delivered_at = strftime('%Y-%m-%dT%H:%M:%SZ','now','-20 days') WHERE id = 1", []).map(|_| ())?)).unwrap();
    assert_eq!(
        alice
            .post("/orders/1/returns", &[("qty-1", "1")])
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    fx.db().with(|c| Ok(c.execute("UPDATE orders SET delivered_at = strftime('%Y-%m-%dT%H:%M:%SZ','now','-40 days') WHERE id = 1", []).map(|_| ())?)).unwrap();
    let closed = alice.post("/orders/1/returns", &[("qty-1", "1")]).await;
    assert!(closed.body.contains("The 30-day return window has closed."));
    // Orders that are not delivered cannot be returned.
    let db = fx.db();
    let err = db.tx(|c| {
        let owner = cart::user_owner(alice_id(&fx));
        cart::add(c, &owner, None, fx.product("wool-beanie"), 1)?;
        let alice = accounts::find_by_id(c, alice_id(&fx))?.unwrap();
        let id = checkout::place_in(
            c,
            &alice,
            accounts::addresses(c, alice.id)?[0].id,
            "4242424242424242",
            "w1",
            "",
        )?;
        returns::request(c, id, &Default::default()).map(|_| ())
    });
    assert_eq!(
        err.unwrap_err().message,
        "Only delivered orders can be returned."
    );
}

#[tokio::test]
async fn membership_discounts_and_seed_is_repeatable() {
    let fx = Fixture::new("seed");
    let counts = |fx: &Fixture| {
        [
            "categories",
            "products",
            "plans",
            "coupons",
            "return_policies",
            "users",
            "orders",
            "stock_movements",
        ]
        .map(|t| fx.number(&format!("SELECT COUNT(*) FROM {t}")))
    };
    let first = counts(&fx);
    assert_eq!(first[..7], [3, 12, 2, 4, 2, 4, 1]);
    seed::run(&fx.db(), Some(PASSWORD)).unwrap();
    assert_eq!(counts(&fx), first, "seeding twice changes nothing");
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM return_policies WHERE active = 1"),
        1
    );
    for bad in ["abc12345", "1234567", "١٢٣٤٥٦٧٨", "1234 5678"] {
        assert!(
            seed::run(&fx.db(), Some(bad)).is_err(),
            "{bad} breaks the demo password policy"
        );
    }
    assert!(
        seed::run(&fx.db(), None)
            .unwrap()
            .chars()
            .all(|c| c.is_ascii_digit()),
        "a generated password is all digits"
    );
    let mut dana = fx.client();
    dana.post(
        "/register",
        &[
            ("name", "Dana"),
            ("email", "dana@example.com"),
            ("password", "12345678"),
            ("confirm", "12345678"),
        ],
    )
    .await;
    assert_eq!(dana.get("/membership").await.status, StatusCode::OK);
    let declined = dana
        .post(
            "/membership/join",
            &[("plan", "plus"), ("card", "4000 0000 0000 0002")],
        )
        .await;
    assert!(declined.body.contains("Your card was declined."));
    assert_eq!(
        dana.post(
            "/membership/join",
            &[("plan", "plus"), ("card", "4242 4242 4242 4242")]
        )
        .await
        .status,
        StatusCode::SEE_OTHER
    );
    assert!(
        dana.get("/membership")
            .await
            .body
            .contains("You are on the Plus plan.")
    );
}

#[tokio::test]
async fn pages_are_responsive_and_assets_are_local() {
    let fx = Fixture::new("assets");
    let mut guest = fx.client();
    let page = guest.get("/").await.body;
    assert!(page.contains("name=\"viewport\" content=\"width=device-width, initial-scale=1\""));
    assert!(
        page.contains("/vendor/bootstrap-5.3.9/bootstrap.min.css")
            && !page.contains("http://")
            && !page.contains("https://")
    );
    assert!(
        page.contains("navbar-expand-lg")
            && page.contains("row-cols-1 row-cols-sm-2 row-cols-lg-3")
    );
    for asset in [
        "/css/store.css",
        "/js/store.js",
        "/vendor/bootstrap-5.3.9/bootstrap.min.css",
        "/img/placeholder.svg",
        "/img/photos/enamel-mug-1.jpg",
    ] {
        assert_eq!(guest.get(asset).await.status, StatusCode::OK, "{asset}");
    }
    assert_eq!(
        guest.get("/img/photos/missing.jpg").await.status,
        StatusCode::NOT_FOUND
    );
    let missing = guest.get("/nowhere").await;
    assert!(missing.body.contains("Not found") && missing.body.contains("Back to the catalog"));
}

#[tokio::test]
async fn password_change_checks_the_current_password_and_the_digit_policy() {
    let fx = Fixture::new("password");
    let mut alice = fx.login("alice@storefront.example").await;
    let mut other = fx.login("alice@storefront.example").await; // a second session of the same account
    let post = |current: &'static str, new: &'static str, confirm: &'static str| {
        [
            ("current", current),
            ("password", new),
            ("confirm", confirm),
        ]
    };
    let empty = alice.post("/profile/password", &post("", "", "")).await;
    assert_eq!(empty.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        empty.body.contains("Enter your current password.")
            && empty.body.contains("Enter a password.")
    );
    assert!(
        empty
            .body
            .contains("aria-describedby=\"current-error\" aria-invalid=\"true\"")
    );
    let letters = alice
        .post("/profile/password", &post(PASSWORD, "abcd1234", "abcd1234"))
        .await;
    assert!(
        letters
            .body
            .contains("Use 8 to 64 digits (0-9) only: no letters, spaces or symbols.")
    );
    assert!(
        !letters.body.contains("abcd1234"),
        "passwords are never echoed"
    );
    let mismatch = alice
        .post("/profile/password", &post(PASSWORD, "87654321", "87654322"))
        .await;
    assert!(mismatch.body.contains("The two passwords do not match."));
    let wrong = alice
        .post(
            "/profile/password",
            &post("99999999", "87654321", "87654321"),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        wrong.body.contains("Your current password is incorrect.")
            && wrong.body.contains("aria-describedby=\"current-error\"")
    );
    let hash_before = fx
        .db()
        .with(|c| {
            Ok(
                c.query_row("SELECT password_hash FROM users WHERE id = 3", [], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
            )
        })
        .unwrap();
    let ok = alice
        .post("/profile/password", &post(PASSWORD, "00876543", "00876543"))
        .await;
    assert_eq!(ok.status, StatusCode::SEE_OTHER);
    let hash_after = fx
        .db()
        .with(|c| {
            Ok(
                c.query_row("SELECT password_hash FROM users WHERE id = 3", [], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
            )
        })
        .unwrap();
    assert_ne!(hash_before, hash_after);
    assert!(
        alice
            .get("/profile")
            .await
            .body
            .contains("Your password was changed.")
    );
    assert_eq!(
        other.get("/orders").await.status,
        StatusCode::SEE_OTHER,
        "the other session ended"
    );
    let mut fresh = fx.client();
    assert_eq!(
        fresh
            .post(
                "/login",
                &[
                    ("email", "alice@storefront.example"),
                    ("password", PASSWORD)
                ]
            )
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        fresh
            .post(
                "/login",
                &[
                    ("email", "alice@storefront.example"),
                    ("password", "00876543")
                ]
            )
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        fx.client().get("/profile").await.status,
        StatusCode::SEE_OTHER,
        "guests cannot reach the page"
    );
}

#[tokio::test]
async fn managers_administer_coupons_and_policies() {
    let fx = Fixture::new("promotions");
    for email in ["alice@storefront.example", "sam.support@storefront.example"] {
        let mut denied = fx.login(email).await;
        assert_eq!(
            denied.get("/admin/promotions").await.status,
            StatusCode::FORBIDDEN,
            "{email}"
        );
        assert_eq!(
            denied
                .post("/admin/promotions/coupons", &[("code", "NEWONE")])
                .await
                .status,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            denied
                .post("/admin/promotions/policies", &[("window_days", "5")])
                .await
                .status,
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(
        fx.client()
            .get("/admin/promotions")
            .await
            .location
            .as_deref(),
        Some("/login")
    );
    let mut manager = fx.login("maria.manager@storefront.example").await;
    let page = manager.get("/admin/promotions").await;
    assert!(
        page.body.contains("WELCOME10") && page.body.contains("v2") && page.body.contains("Active")
    );
    let coupon = |code: &'static str,
                  kind: &'static str,
                  value: &'static str,
                  minimum: &'static str,
                  until: &'static str,
                  limit: &'static str| {
        [
            ("code", code),
            ("kind", kind),
            ("value", value),
            ("min_subtotal", minimum),
            ("valid_until", until),
            ("max_redemptions", limit),
        ]
    };
    let bad = manager
        .post(
            "/admin/promotions/coupons",
            &coupon("x!", "percent", "150", "ten", "2030-02-31", "-1"),
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    for message in [
        "Use 3 to 20 letters or digits.",
        "Enter a percentage from 1 to 100.",
        "Enter a price like 12.50.",
        "Enter a date like 2030-01-31.",
        "Enter a whole number.",
    ] {
        assert!(bad.body.contains(message), "{message}");
    }
    assert!(
        bad.body
            .contains("aria-describedby=\"valid_until-error\" aria-invalid=\"true\"")
            && bad.body.contains("value=\"2030-02-31\"")
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM coupons"),
        4,
        "a rejected form writes nothing"
    );
    let duplicate = manager
        .post(
            "/admin/promotions/coupons",
            &coupon("welcome10", "percent", "5", "", "2030-01-31", ""),
        )
        .await;
    assert!(
        duplicate
            .body
            .contains("A coupon with that code already exists.")
    );
    let made = manager
        .post(
            "/admin/promotions/coupons",
            &coupon("SPRING5", "fixed", "5", "20.00", "2030-01-31", "2"),
        )
        .await;
    assert_eq!(made.status, StatusCode::SEE_OTHER);
    assert_eq!(
        fx.number("SELECT value FROM coupons WHERE code = 'SPRING5'"),
        5
    );
    assert_eq!(
        fx.number("SELECT min_subtotal_cents FROM coupons WHERE code = 'SPRING5'"),
        2000
    );
    assert!(
        manager
            .get("/admin/promotions")
            .await
            .body
            .contains("SPRING5")
    );
    // The new coupon works at checkout for a customer and respects its minimum.
    let mut alice = fx.login("alice@storefront.example").await;
    let address = fx.address("alice@storefront.example");
    alice.add_to_cart(fx.product("enamel-mug"), "1").await;
    let low = alice
        .post(
            "/checkout",
            &[
                ("key", "p1"),
                ("address", address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", "SPRING5"),
            ],
        )
        .await;
    assert!(
        low.body
            .contains("Spend at least $20.00 to use that coupon.")
    );
    alice.add_to_cart(fx.product("fountain-pen"), "1").await;
    let paid = alice
        .post(
            "/checkout",
            &[
                ("key", "p1"),
                ("address", address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", "SPRING5"),
            ],
        )
        .await;
    assert_eq!(paid.status, StatusCode::SEE_OTHER);
    assert_eq!(
        fx.number("SELECT discount_cents FROM orders ORDER BY id DESC LIMIT 1"),
        500
    );
    // Policies: a bad form changes nothing; a good one becomes the only active version.
    let policy_before = fx.number("SELECT COUNT(*) FROM return_policies");
    let bad_policy = manager
        .post(
            "/admin/promotions/policies",
            &[
                ("window_days", "0"),
                ("fee_percent", "101"),
                ("summary", ""),
            ],
        )
        .await;
    assert_eq!(bad_policy.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        bad_policy
            .body
            .contains("Enter a number of days from 1 to 365.")
            && bad_policy
                .body
                .contains("Enter a percentage from 0 to 100.")
            && bad_policy.body.contains("Enter a summary.")
    );
    assert_eq!(
        (
            fx.number("SELECT COUNT(*) FROM return_policies"),
            fx.number("SELECT COUNT(*) FROM return_policies WHERE active = 1")
        ),
        (policy_before, 1)
    );
    let published = manager
        .post(
            "/admin/promotions/policies",
            &[
                ("window_days", "7"),
                ("fee_percent", "25"),
                ("summary", "One week, 25% fee."),
            ],
        )
        .await;
    assert_eq!(published.status, StatusCode::SEE_OTHER);
    assert_eq!(
        fx.number("SELECT version FROM return_policies WHERE active = 1"),
        3
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM return_policies WHERE active = 1"),
        1
    );
    // New orders store v3; the seeded order keeps v2 and its 30-day window.
    assert_eq!(
        fx.number("SELECT policy_version FROM orders WHERE id = 1"),
        2
    );
    alice.add_to_cart(fx.product("enamel-mug"), "1").await;
    alice
        .post(
            "/checkout",
            &[
                ("key", "p2"),
                ("address", address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", ""),
            ],
        )
        .await;
    assert_eq!(
        fx.number("SELECT policy_version FROM orders ORDER BY id DESC LIMIT 1"),
        3
    );
}

#[tokio::test]
async fn managers_change_prices_and_existing_orders_keep_theirs() {
    let fx = Fixture::new("prices");
    let mut manager = fx.login("maria.manager@storefront.example").await;
    let mug = fx.product("enamel-mug");
    assert!(
        manager
            .get("/admin/products")
            .await
            .body
            .contains("value=\"12.00\"")
    );
    for bad in ["", "0", "abc", "1.234", "-5"] {
        let reply = manager
            .post(&format!("/admin/products/{mug}/price"), &[("price", bad)])
            .await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{bad:?}");
        assert!(
            reply.body.contains("Enter a price like 12.50.")
                && reply.body.contains(&format!(
                    "aria-describedby=\"price-{mug}-error\" aria-invalid=\"true\""
                ))
        );
    }
    assert_eq!(
        manager
            .post(
                &format!("/admin/products/{mug}/price"),
                &[("price", "13.5")]
            )
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        fx.number("SELECT price_cents FROM products WHERE slug = 'enamel-mug'"),
        1350
    );
    assert!(
        fx.client()
            .get("/products/enamel-mug")
            .await
            .body
            .contains("$13.50")
    );
    assert_eq!(fx.number("SELECT unit_price_cents FROM order_lines WHERE order_id = 1 AND product_name = 'Enamel Mug'"), 1200, "placed orders keep their price");
    let mut sam = fx.login("sam.support@storefront.example").await;
    assert_eq!(
        sam.post(&format!("/admin/products/{mug}/price"), &[("price", "1")])
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert!(
        manager
            .get("/admin/orders")
            .await
            .body
            .contains("Admin sections")
    );
}

// ---- Defensive regressions from the independent review ----

#[test]
fn a_failed_commit_leaves_no_open_transaction_on_the_reused_connection() {
    let fx = Fixture::new("commit-failure");
    let db = fx.db();
    // A deferred foreign key is only checked at COMMIT, and SQLite keeps the transaction open when that check fails.
    let failed = db.tx(|c| {
        c.execute_batch("PRAGMA defer_foreign_keys = ON")?;
        c.execute(
            "INSERT INTO addresses (user_id, line1, city, postal_code) VALUES (9999, 'Nowhere', 'Nowhere', '0')",
            [],
        )?;
        Ok(())
    });
    assert!(
        failed.unwrap_err().internal,
        "a commit failure is a database failure, not a rejected request"
    );
    assert!(
        db.with(|c| Ok(c.is_autocommit())).unwrap(),
        "no transaction is left open"
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM addresses WHERE user_id = 9999"),
        0,
        "the pending row is gone"
    );
    assert_eq!(
        db.with(|c| Ok(c
            .query_row(
                "SELECT COUNT(*) FROM addresses WHERE user_id = 9999",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap()))
            .unwrap(),
        0,
        "later reads on the same connection see no pending state"
    );
    // The next transaction on the same connection begins and commits normally.
    db.tx(|c| {
        Ok(c.execute(
            "UPDATE products SET stock = stock + 1 WHERE slug = 'enamel-mug'",
            [],
        )
        .map(|_| ())?)
    })
    .unwrap();
    assert_eq!(fx.stock("enamel-mug"), 29);
}

#[tokio::test]
async fn login_reconciles_account_cart_lines_with_stock() {
    let fx = Fixture::new("stale-cart");
    let beanie = fx.product("wool-beanie");
    let pen = fx.product("fountain-pen");
    let mut alice = fx.login("alice@storefront.example").await;
    alice.add_to_cart(beanie, "5").await;
    alice.add_to_cart(pen, "6").await;
    alice.post("/logout", &[]).await;
    let mut guest = fx.client();
    guest.add_to_cart(beanie, "3").await;
    // Both beanies sell out and the pens drop to 2 while the carts wait.
    fx.db().with(|c| Ok(c.execute_batch("UPDATE products SET stock = 0 WHERE slug = 'wool-beanie'; UPDATE products SET stock = 2 WHERE slug = 'fountain-pen'")?)).unwrap();
    assert_eq!(
        guest
            .post(
                "/login",
                &[
                    ("email", "alice@storefront.example"),
                    ("password", PASSWORD)
                ]
            )
            .await
            .status,
        StatusCode::SEE_OTHER
    );
    let lines = fx
        .db()
        .with(|c| cart::lines(c, &cart::user_owner(alice_id(&fx))))
        .unwrap();
    let held: Vec<(i64, i64)> = lines.iter().map(|l| (l.product_id, l.quantity)).collect();
    assert_eq!(
        held,
        vec![(pen, 2)],
        "the sold-out line is gone and the other is capped at stock"
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM cart_items WHERE owner LIKE 'g:%'"),
        0
    );
    let address = fx.address("alice@storefront.example");
    let paid = guest
        .post(
            "/checkout",
            &[
                ("key", "stale"),
                ("address", address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", ""),
            ],
        )
        .await;
    assert_eq!(
        paid.status,
        StatusCode::SEE_OTHER,
        "checkout no longer trips over the stale line"
    );
    assert_eq!(fx.stock("fountain-pen"), 0);
}

#[tokio::test]
async fn database_failures_are_503_not_empty_pages_or_404() {
    let fx = Fixture::new("db-failure");
    let mut alice = fx.login("alice@storefront.example").await;
    let mut manager = fx.login("maria.manager@storefront.example").await;
    alice.add_to_cart(fx.product("enamel-mug"), "1").await;
    // Reads that work now: a real empty history and a real 404 stay what they are.
    assert_eq!(alice.get("/orders/999").await.status, StatusCode::NOT_FOUND);
    assert!(alice.get("/orders").await.body.contains("#1"));
    let db = fx.db();
    db.with(|c| Ok(c.execute_batch("DROP TABLE tracking_events; DROP TABLE addresses; DROP TABLE product_images; DROP TABLE return_requests")?)).unwrap_or_else(|e| panic!("{e}"));
    for (as_manager, path) in [
        (false, "/orders"),
        (false, "/orders/1"),
        (false, "/checkout"),
        (true, "/admin/orders"),
        (true, "/admin/products"),
        (true, "/admin/returns"),
        (false, "/profile"),
    ] {
        let client = if as_manager { &mut manager } else { &mut alice };
        let reply = client.get(path).await;
        assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert!(
            reply.body.contains("temporarily unavailable")
                && !reply.body.contains("No orders")
                && !reply.body.contains("not been placed"),
            "{path}"
        );
    }
    let order = alice.get("/orders/999").await;
    assert_eq!(
        order.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "an unreadable store never claims the order is missing"
    );
    let cancel = alice.post("/orders/1/cancel", &[]).await;
    assert_eq!(cancel.status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        !cancel.body.contains("Only orders that have not shipped"),
        "no business message for a database failure"
    );
}

#[tokio::test]
async fn the_order_stands_when_the_confirmation_cannot_be_written() {
    let fx = Fixture::new("mail-failure");
    std::fs::write(&fx.mail, "a file where the mail directory should be").unwrap();
    let mug = fx.product("enamel-mug");
    let stock = fx.stock("enamel-mug");
    let mut alice = fx.login("alice@storefront.example").await;
    alice.add_to_cart(mug, "1").await;
    let address = fx.address("alice@storefront.example");
    let form = [
        ("key", "mail-1"),
        ("address", address.as_str()),
        ("card", "4242424242424242"),
        ("coupon", ""),
    ];
    let first = alice.post("/checkout", &form).await;
    assert_eq!(
        first.status,
        StatusCode::SEE_OTHER,
        "the committed order is still confirmed"
    );
    let location = first.location.clone().unwrap();
    let page = alice.get(&location).await;
    assert!(
        page.body.contains("could not save its confirmation email")
            && page.body.contains("please do not order again")
    );
    assert!(
        page.body
            .contains("The confirmation email for this order has not been saved yet."),
        "the notice persists on the order page"
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM pending_confirmations"),
        1,
        "operators can find it"
    );
    assert_eq!(fx.stock("enamel-mug"), stock - 1);
    // The mail location is repaired; resubmitting the same form returns the same order, retries the file and charges nothing more.
    std::fs::remove_file(&fx.mail).unwrap();
    let again = alice.post("/checkout", &form).await;
    assert_eq!(again.location, first.location);
    assert_eq!(fx.stock("enamel-mug"), stock - 1, "no second purchase");
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM orders WHERE idempotency_key = 'mail-1'"),
        1
    );
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 0);
    assert!(
        fx.mail
            .join(format!(
                "order-{}.txt",
                location.rsplit('/').next().unwrap()
            ))
            .exists()
    );
    assert!(
        !alice
            .get(&location)
            .await
            .body
            .contains("has not been saved yet")
    );
}

// ---- Durable confirmation recovery ----

fn mail_file(fx: &Fixture, order_id: i64) -> std::path::PathBuf {
    fx.mail.join(format!("order-{order_id}.txt"))
}

fn expected_mail(order_id: i64) -> String {
    axum_storefront::confirmation::body(order_id, "alice@storefront.example")
}

/// Places Alice's order straight through the domain function, as a process that exits right after the commit would leave it.
fn commit_without_delivery(fx: &Fixture, key: &str) -> i64 {
    let db = fx.db();
    let alice = db
        .with(|c| accounts::find_by_email(c, "alice@storefront.example"))
        .unwrap()
        .unwrap();
    db.tx(|c| {
        cart::add(
            c,
            &cart::user_owner(alice.id),
            Some(&alice),
            fx.product("enamel-mug"),
            1,
        )
    })
    .unwrap();
    let address = db.with(|c| accounts::addresses(c, alice.id)).unwrap()[0].id;
    checkout::place_order(&db, &alice, address, "4242424242424242", key, "").unwrap()
}

fn leftovers(fx: &Fixture) -> Vec<String> {
    std::fs::read_dir(&fx.mail)
        .map(|d| {
            d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn the_retry_record_is_committed_with_the_purchase_and_survives_a_restart() {
    let fx = Fixture::new("outbox");
    let (orders, movements, stock) = (
        fx.number("SELECT COUNT(*) FROM orders"),
        fx.number("SELECT COUNT(*) FROM stock_movements"),
        fx.stock("enamel-mug"),
    );
    let id = commit_without_delivery(&fx, "crash-1");
    // The process "exits" here: the order, the stock movement and the retry record are all committed together.
    assert_eq!(fx.number(&format!("SELECT COUNT(*) FROM pending_confirmations WHERE order_id = {id} AND error = 'awaiting delivery'")), 1);
    assert!(!mail_file(&fx, id).exists());
    // Restart: a new connection and a new recovery pass on the same database and mail directory.
    let reopened = Db::open(&fx.path).unwrap();
    assert_eq!(
        axum_storefront::confirmation::recover(&reopened, &fx.mail),
        (1, 0)
    );
    assert_eq!(
        std::fs::read_to_string(mail_file(&fx, id)).unwrap(),
        expected_mail(id)
    );
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 0);
    assert_eq!(
        axum_storefront::confirmation::recover(&reopened, &fx.mail),
        (0, 0),
        "recovery is idempotent"
    );
    assert_eq!(
        (
            fx.number("SELECT COUNT(*) FROM orders"),
            fx.number("SELECT COUNT(*) FROM stock_movements"),
            fx.stock("enamel-mug")
        ),
        (orders + 1, movements + 1, stock - 1),
        "one order, one movement, no second purchase"
    );
    assert_eq!(
        leftovers(&fx),
        vec![format!("order-{id}.txt")],
        "no temporary file is left behind"
    );
}

#[test]
fn a_declined_purchase_leaves_no_retry_record() {
    let fx = Fixture::new("outbox-decline");
    let db = fx.db();
    let alice = db
        .with(|c| accounts::find_by_email(c, "alice@storefront.example"))
        .unwrap()
        .unwrap();
    db.tx(|c| {
        cart::add(
            c,
            &cart::user_owner(alice.id),
            Some(&alice),
            fx.product("enamel-mug"),
            1,
        )
    })
    .unwrap();
    let address = db.with(|c| accounts::addresses(c, alice.id)).unwrap()[0].id;
    assert!(
        checkout::place_order(&db, &alice, address, "4000000000000002", "declined", "").is_err()
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM pending_confirmations"),
        0,
        "the record rolls back with the purchase"
    );
}

#[tokio::test]
async fn an_incomplete_confirmation_file_is_repaired_on_retry() {
    let fx = Fixture::new("torn-file");
    let id = commit_without_delivery(&fx, "torn-1");
    std::fs::create_dir_all(&fx.mail).unwrap();
    std::fs::write(mail_file(&fx, id), "To: alice@stor").unwrap(); // a torn write from an earlier crash
    let stock = fx.stock("enamel-mug");
    let mut alice = fx.login("alice@storefront.example").await;
    let address = fx.address("alice@storefront.example");
    let retry = alice
        .post(
            "/checkout",
            &[
                ("key", "torn-1"),
                ("address", address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", ""),
            ],
        )
        .await;
    assert_eq!(
        retry.location.as_deref(),
        Some(format!("/orders/{id}").as_str())
    );
    assert_eq!(
        std::fs::read_to_string(mail_file(&fx, id)).unwrap(),
        expected_mail(id),
        "the torn file was replaced, not trusted"
    );
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 0);
    assert_eq!(
        (
            fx.number("SELECT COUNT(*) FROM orders WHERE idempotency_key = 'torn-1'"),
            fx.stock("enamel-mug")
        ),
        (1, stock),
        "no second order or stock movement"
    );
    assert_eq!(leftovers(&fx), vec![format!("order-{id}.txt")]);
}

#[tokio::test]
async fn a_complete_file_with_an_outstanding_pending_row_is_reconciled() {
    let fx = Fixture::new("stale-row");
    let id = commit_without_delivery(&fx, "stale-1");
    std::fs::create_dir_all(&fx.mail).unwrap();
    std::fs::write(mail_file(&fx, id), expected_mail(id)).unwrap(); // the file was published, clearing the row then failed
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 1);
    let (orders, movements) = (
        fx.number("SELECT COUNT(*) FROM orders"),
        fx.number("SELECT COUNT(*) FROM stock_movements"),
    );
    let mut alice = fx.login("alice@storefront.example").await;
    let address = fx.address("alice@storefront.example");
    let retry = alice
        .post(
            "/checkout",
            &[
                ("key", "stale-1"),
                ("address", address.as_str()),
                ("card", "4242424242424242"),
                ("coupon", ""),
            ],
        )
        .await;
    assert_eq!(retry.status, StatusCode::SEE_OTHER);
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM pending_confirmations"),
        0,
        "the row is reconciled"
    );
    assert_eq!(
        (
            fx.number("SELECT COUNT(*) FROM orders"),
            fx.number("SELECT COUNT(*) FROM stock_movements")
        ),
        (orders, movements)
    );
    assert!(
        !alice
            .get(&format!("/orders/{id}"))
            .await
            .body
            .contains("has not been saved yet")
    );
}

#[tokio::test]
async fn a_failure_clearing_the_pending_row_is_recoverable_without_a_second_purchase() {
    let fx = Fixture::new("clear-failure");
    let mug = fx.product("enamel-mug");
    let mut alice = fx.login("alice@storefront.example").await;
    alice.add_to_cart(mug, "1").await;
    let address = fx.address("alice@storefront.example");
    let form = [
        ("key", "clear-1"),
        ("address", address.as_str()),
        ("card", "4242424242424242"),
        ("coupon", ""),
    ];
    fx.db().with(|c| Ok(c.execute_batch("CREATE TRIGGER block_clear BEFORE DELETE ON pending_confirmations BEGIN SELECT RAISE(ABORT, 'blocked'); END")?)).unwrap();
    let first = alice.post("/checkout", &form).await;
    assert_eq!(first.status, StatusCode::SEE_OTHER);
    let id: i64 = first
        .location
        .as_deref()
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(mail_file(&fx, id)).unwrap(),
        expected_mail(id),
        "the file is complete"
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM pending_confirmations"),
        1,
        "the row could not be cleared"
    );
    let (orders, movements, stock) = (
        fx.number("SELECT COUNT(*) FROM orders"),
        fx.number("SELECT COUNT(*) FROM stock_movements"),
        fx.stock("enamel-mug"),
    );
    fx.db()
        .with(|c| Ok(c.execute_batch("DROP TRIGGER block_clear")?))
        .unwrap();
    assert_eq!(
        axum_storefront::confirmation::recover(&fx.db(), &fx.mail),
        (1, 0),
        "a restart reconciles it"
    );
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 0);
    assert_eq!(
        (
            fx.number("SELECT COUNT(*) FROM orders"),
            fx.number("SELECT COUNT(*) FROM stock_movements"),
            fx.stock("enamel-mug")
        ),
        (orders, movements, stock)
    );
    assert_eq!(
        alice.post("/checkout", &form).await.location,
        first.location,
        "the same form still returns the same order"
    );
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM orders WHERE idempotency_key = 'clear-1'"),
        1
    );
}

#[test]
fn concurrent_deliveries_publish_one_complete_file_and_leave_no_temporary_files() {
    let fx = Fixture::new("concurrent-mail");
    let id = commit_without_delivery(&fx, "race-1");
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let (path, mail, barrier) = (fx.path.clone(), fx.mail.clone(), barrier.clone());
            std::thread::spawn(move || {
                let db = Db::open(&path).unwrap();
                barrier.wait();
                axum_storefront::confirmation::deliver(&db, &mail, id, "alice@storefront.example")
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap().unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(mail_file(&fx, id)).unwrap(),
        expected_mail(id)
    );
    assert_eq!(leftovers(&fx), vec![format!("order-{id}.txt")]);
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 0);
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM orders WHERE idempotency_key = 'race-1'"),
        1
    );
}

#[test]
fn a_failed_publication_keeps_the_record_and_leaves_no_temporary_file() {
    let fx = Fixture::new("publish-failure");
    let id = commit_without_delivery(&fx, "pub-1");
    std::fs::create_dir_all(mail_file(&fx, id)).unwrap(); // a directory where the file must go, so the final rename fails
    let outcome =
        axum_storefront::confirmation::deliver(&fx.db(), &fx.mail, id, "alice@storefront.example");
    assert!(outcome.is_err());
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM pending_confirmations"),
        1,
        "the record stays"
    );
    assert_ne!(
        fx.db()
            .with(|c| Ok(c
                .query_row("SELECT error FROM pending_confirmations", [], |r| r
                    .get::<_, String>(0))
                .unwrap()))
            .unwrap(),
        "awaiting delivery",
        "the failure is recorded for the operator"
    );
    assert_eq!(
        leftovers(&fx),
        vec![format!("order-{id}.txt")],
        "only the blocking directory remains"
    );
}

#[test]
fn rows_written_by_the_earlier_snapshot_are_recovered() {
    let fx = Fixture::new("legacy-row");
    let id = commit_without_delivery(&fx, "legacy-1");
    fx.db().with(|c| Ok(c.execute("UPDATE pending_confirmations SET error = 'Not a directory (os error 20)' WHERE order_id = ?", [id]).map(|_| ())?)).unwrap();
    assert_eq!(
        axum_storefront::confirmation::recover(&fx.db(), &fx.mail),
        (1, 0)
    );
    assert_eq!(
        std::fs::read_to_string(mail_file(&fx, id)).unwrap(),
        expected_mail(id)
    );
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 0);
}

#[test]
fn a_directory_sync_failure_after_rename_keeps_the_row_until_a_durable_retry() {
    let fx = Fixture::new("dir-sync");
    let id = commit_without_delivery(&fx, "sync-1");
    let db = fx.db();
    let mail = fx.mail.clone();
    let failing =
        |_: &std::path::Path| Err(std::io::Error::other("injected directory sync failure"));
    let (orders, movements, stock) = (
        fx.number("SELECT COUNT(*) FROM orders"),
        fx.number("SELECT COUNT(*) FROM stock_movements"),
        fx.stock("enamel-mug"),
    );
    // First attempt: the file is written and renamed, then the directory sync fails.
    let first = axum_storefront::confirmation::deliver_with(
        &db,
        &mail,
        id,
        "alice@storefront.example",
        &failing,
    );
    assert!(
        first
            .unwrap_err()
            .contains("injected directory sync failure")
    );
    assert_eq!(
        std::fs::read_to_string(mail_file(&fx, id)).unwrap(),
        expected_mail(id),
        "the file is visible and complete"
    );
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 1);
    // Retry while syncing still fails: the matching file must not be trusted, so the row stays.
    let retry = axum_storefront::confirmation::deliver_with(
        &db,
        &mail,
        id,
        "alice@storefront.example",
        &failing,
    );
    assert!(retry.is_err(), "a matching file alone is not durable");
    assert_eq!(
        fx.number("SELECT COUNT(*) FROM pending_confirmations"),
        1,
        "the row stays while the sync fails"
    );
    // Concurrent retries with a failing sync keep it too.
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let (path, mail) = (fx.path.clone(), mail.clone());
            std::thread::spawn(move || {
                let db = Db::open(&path).unwrap();
                axum_storefront::confirmation::deliver_with(
                    &db,
                    &mail,
                    id,
                    "alice@storefront.example",
                    &|_| Err(std::io::Error::other("still failing")),
                )
            })
        })
        .collect();
    assert!(handles.into_iter().all(|h| h.join().unwrap().is_err()));
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 1);
    // The sync works again: the same matching file is synced and only now the row is cleared.
    let synced = std::cell::Cell::new(0);
    let counting = |dir: &std::path::Path| {
        synced.set(synced.get() + 1);
        assert_eq!(dir, mail.as_path());
        Ok(())
    };
    axum_storefront::confirmation::deliver_with(
        &db,
        &mail,
        id,
        "alice@storefront.example",
        &counting,
    )
    .unwrap();
    assert_eq!(
        synced.get(),
        1,
        "the directory was synced for the existing file"
    );
    assert_eq!(fx.number("SELECT COUNT(*) FROM pending_confirmations"), 0);
    assert_eq!(
        (
            fx.number("SELECT COUNT(*) FROM orders"),
            fx.number("SELECT COUNT(*) FROM stock_movements"),
            fx.stock("enamel-mug")
        ),
        (orders, movements, stock),
        "no duplicate purchase"
    );
    assert_eq!(leftovers(&fx), vec![format!("order-{id}.txt")]);
}
