//! `/map`: the full-page region map with its tuning panel.

use laravel::prelude::*;
use laravel::view::View;

pub async fn show() -> View {
    view("region_map", ())
}
