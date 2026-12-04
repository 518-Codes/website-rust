//! `users.notification_preferences`, ported from the PHP app's NotificationPreferencesDTOTest and
//! its `NotificationPreferencesCast`: the same defaults, and the same fallbacks for stored JSON.

use app::models::{NotificationPreferences, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

fn read(json: &str) -> NotificationPreferences {
    serde_json::from_str(json).unwrap()
}

#[test]
fn the_defaults_match_the_php_dto() {
    let preferences = NotificationPreferences::default();

    assert!(preferences.rsvp_confirmation && preferences.announcements && preferences.reminders_enabled);
    assert_eq!(preferences.reminder_timing, ["24h", "1h"]);
}

#[test]
fn stored_keys_win_and_missing_keys_fall_back_to_the_defaults() {
    let preferences = read(r#"{"announcements": false, "reminder_timing": ["1h"]}"#);

    assert_eq!(
        preferences,
        NotificationPreferences {
            rsvp_confirmation: true,
            announcements: false,
            reminders_enabled: true,
            reminder_timing: vec!["1h".into()],
        }
    );
}

#[test]
fn unusable_json_falls_back_to_the_defaults_like_the_cast_does() {
    assert_eq!(read("[]"), NotificationPreferences::default());
    assert_eq!(read("null"), NotificationPreferences::default());
    assert_eq!(
        read(r#"{"announcements": "nope", "reminder_timing": 3}"#),
        NotificationPreferences::default()
    );
}

#[laravel::test]
async fn a_member_who_never_saved_preferences_gets_the_defaults(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    assert_eq!(user.stored_notification_preferences, None);
    assert_eq!(user.notification_preferences(), NotificationPreferences::default());

    Ok(())
}

#[laravel::test]
async fn preferences_round_trip_through_the_database(_app: Application) -> laravel::Result<()> {
    let mut user = create!(User::factory() {}).await?;
    let preferences = NotificationPreferences {
        rsvp_confirmation: false,
        announcements: true,
        reminders_enabled: true,
        reminder_timing: vec!["24h".into()],
    };

    update!(user {
        stored_notification_preferences: Some(preferences.clone())
    })
    .await?;

    let fresh = User::find_or_fail(user.id).await?;
    assert_eq!(fresh.notification_preferences(), preferences);

    Ok(())
}
