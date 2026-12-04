use laravel::event::Event;

use crate::models::Meetup;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

/// Someone proposed an event on /host, which saved it as a draft meetup for the organizers to
/// review. The PHP app's `HostEventSubmitted`, which alerts the organizers on Discord.
#[derive(Event)]
pub struct HostEventSubmitted {
    pub meetup: Meetup,
}
