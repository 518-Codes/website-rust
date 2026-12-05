mod app;
pub mod config;
mod console;
pub mod events;
pub mod http;
pub mod listeners;
pub mod mail;
pub mod markdown;
pub mod models;
pub mod notifications;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod services;
pub mod testing;

pub use app::{configure, create};
