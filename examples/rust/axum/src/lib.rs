//! Axum storefront example. The crate root is the re-export module: tests and `main` import from here.
pub mod accounts;
pub mod cart;
pub mod catalog;
pub mod checkout;
pub mod confirmation;
pub mod db;
pub mod inventory;
pub mod models;
pub mod orders;
pub mod pricing;
pub mod promotions;
pub mod returns;
pub mod rules;
pub mod seed;
pub mod web;

pub use db::{Db, StoreError};
pub use models::{Money, User};
pub use web::{AppState, router};
