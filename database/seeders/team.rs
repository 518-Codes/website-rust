use laravel::db::seeder;
use laravel::model::{create, update};

use crate::models::User;

/// The PHP app's `TeamSeeder`: the organizers, as admins. A new account gets the password
/// `password`, so run it only against a development database; an existing account keeps its own.
#[seeder(without_events)]
pub async fn team() -> laravel::Result<()> {
    let members = [
        ("Luigi Battaglioli", "him@theluigi.com", "luigi"),
        ("Garret Premo", "garret@518.codes", "garret"),
        ("Frank Matranga", "frank@518.codes", "frank"),
    ];

    for (name, email, username) in members {
        let mut member = User::first_or_create(
            User::email.eq(email),
            create!(User {
                name,
                username,
                password: "password",
                is_admin: true,
                ..
            }),
        )
        .await?;

        update!(member {
            is_admin: true,
            username,
        })
        .await?;
    }

    Ok(())
}
