use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::PreventRequestForgery;
use laravel::{Application, model};

use crate::http::api_errors;
use crate::http::middleware::share_layout;
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

/// The PHP app's `config/community.php` and `config/cities.php`.
pub const DISCORD_URL: &str = "https://discord.gg/BRwqYghkgZ";
pub const CITIES: [&str; 4] = ["Albany", "Troy", "Schenectady", "Saratoga Springs"];

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_views(|views, _| {
            views
                .share("discord_url", DISCORD_URL)
                .share("cities", CITIES)
                .share("footer_rule", "─".repeat(400));
            views.minijinja(|environment| {
                environment.add_function("year", || laravel::now().year());
            });
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_errors(|errors, _| {
            errors.respond(api_errors::respond);
        })
        .with_middleware(|middleware, _| {
            // The layout data comes before CSRF protection, so a 419 page renders the site layout.
            middleware.append(api_errors::method_not_allowed);
            middleware.remove::<PreventRequestForgery>().web(|web| {
                web.append(share_layout);
                web.append(PreventRequestForgery::new());
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
