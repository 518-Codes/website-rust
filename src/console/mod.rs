mod inspire;
mod preview_mail;
mod probe_storage;
mod prune_uploads;
mod send_meetup_reminders;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // Overlap and one-runner locks live in the cache, so they need a store every process shares...
    schedule.use_cache("database");

    for timing in ["24h", "1h"] {
        schedule
            .command(format!("notifications:send-reminders --timing={timing}"))
            .every_fifteen_minutes()
            .without_overlapping()
            .on_one_runner();
    }

    schedule
        .command("uploads:prune")
        .daily()
        .without_overlapping()
        .on_one_runner();
}
