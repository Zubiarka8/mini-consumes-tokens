use axum_storefront::{AppState, Db, router, seed};
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let data_dir = PathBuf::from(
        args.iter()
            .find_map(|a| a.strip_prefix("--data-dir="))
            .unwrap_or("data"),
    );
    std::fs::create_dir_all(&data_dir).expect("create data directory");
    let db = Db::open(data_dir.join("storefront.db").to_str().expect("utf-8 path"))
        .expect("open database");
    if args.iter().any(|a| a == "--seed") {
        let password = std::env::var("STORE_SEED_PASSWORD").ok();
        match seed::run(&db, password.as_deref()) {
            Ok(used) if password.is_none() => {
                println!("Seeded. Generated demo password for all four users: {used}")
            }
            Ok(_) => println!("Seeded."),
            Err(error) => {
                eprintln!("Seed refused: {error}");
                std::process::exit(1);
            }
        }
    }
    let mail_dir = data_dir.join("mail");
    // Retry confirmations that a crash or a failure left pending before the previous run ended.
    let (delivered, failing) = axum_storefront::confirmation::recover(&db, &mail_dir);
    if delivered + failing > 0 {
        println!("Pending confirmations: {delivered} delivered, {failing} still failing.");
    }
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}"))
        .await
        .expect("bind port");
    println!("Storefront on http://127.0.0.1:{port}");
    axum::serve(listener, router(AppState::new(db, Some(mail_dir))))
        .await
        .expect("serve");
}
