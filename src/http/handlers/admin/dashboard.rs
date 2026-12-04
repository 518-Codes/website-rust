use laravel::inertia::{self, Page, props};

/// A placeholder until the admin work ports Filament's dashboard and its widgets.
pub async fn show() -> Page {
    inertia::render("admin/Dashboard", props! {})
}
