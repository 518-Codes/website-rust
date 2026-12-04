use laravel::prelude::*;
use laravel::view::View;

pub async fn show() -> View {
    view("code_of_conduct", ())
}
