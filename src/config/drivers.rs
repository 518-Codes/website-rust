//! The session, cache, and queue drivers keep their data in `rust_*` tables by default. The PHP
//! app's `sessions`, `cache`, `cache_locks`, `jobs`, `failed_jobs`, and `job_batches` tables have
//! columns and payloads the Rust drivers can't share, and the two apps may run against the same
//! database during the cutover. The `SESSION_TABLE`, `DB_CACHE_TABLE`, `DB_CACHE_LOCK_TABLE`,
//! `DB_QUEUE_TABLE`, and `DB_QUEUE_FAILED_TABLE` variables still override them.
//!
//! Sessions and the cache default to the database, as the PHP app's `SESSION_DRIVER` and
//! `CACHE_STORE` do, so every instance shares sessions, rate-limit counters, and scheduler locks
//! unless the environment picks another driver. The framework's own defaults, a cookie and each
//! process's memory, would not share them.

use laravel::config::cache::{Cache, DatabaseStore};
use laravel::config::queue::{DatabaseBatches, DatabaseFailedJobs, DatabaseQueue, Queue};
use laravel::config::session::{Driver, Session};
use laravel::config::{self, Env};

#[config::section]
fn session(env: &Env) -> Session {
    let mut session = Session::from_env(env);
    if env.get::<String>("SESSION_DRIVER").is_none() {
        session.driver = Driver::Database;
    }
    if env.get::<String>("SESSION_TABLE").is_none() {
        session.table = "rust_sessions".into();
    }
    session
}

#[config::section]
fn cache(env: &Env) -> Cache {
    let mut cache = Cache::from_env(env);
    if env.get::<String>("CACHE_STORE").is_none() {
        cache.default = "database".into();
    }
    let mut store = DatabaseStore::from_env(env);
    if env.get::<String>("DB_CACHE_TABLE").is_none() {
        store = store.table("rust_cache");
    }
    if env.get::<String>("DB_CACHE_LOCK_TABLE").is_none() {
        store = store.lock_table("rust_cache_locks");
    }
    cache.add_store("database", store);
    cache
}

#[config::section]
fn queue(env: &Env) -> Queue {
    let mut queue = Queue::from_env(env);
    if env.get::<String>("DB_QUEUE_TABLE").is_none() {
        queue.add_connection("database", DatabaseQueue::from_env(env).table("rust_jobs"));
    }
    if env.get::<String>("DB_QUEUE_FAILED_TABLE").is_none() {
        queue.failed = DatabaseFailedJobs::from_env(env).table("rust_failed_jobs").into();
    }
    queue.batches = DatabaseBatches::new()
        .table("rust_job_batches")
        .jobs_table("rust_job_batch_jobs");
    queue
}
