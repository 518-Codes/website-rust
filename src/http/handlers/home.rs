use laravel::prelude::*;
use laravel::view::View;

/// A placeholder on the site shell until the public-site work ports the PHP welcome page.
pub async fn show() -> View {
    view("home", ())
}
