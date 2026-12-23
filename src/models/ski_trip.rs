use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::civil::{Date, date};
use serde::{Deserialize, Serialize};

use super::{LocalDateTime, zone};

/// The Gore Mountain day trip: whether it's on, and who's coming. The row holds what the organizers
/// change; the dates and the copy are code, so next season's trip is a new slug, dates, and view.
#[model(table = "rust_ski_trips")]
pub struct SkiTrip {
    pub id: u64,
    pub slug: String,
    #[default]
    pub status: SkiTripStatus,
    /// Replaces the status's own banner message.
    pub banner_message: Option<String>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[has_many]
    pub signups: HasMany<SkiTripSignup>,
}

impl SkiTrip {
    pub const TITLE: &'static str = "518.codes × 1MC Ski Day Trip: Gore Mountain";
    pub const PATH: &'static str = "/events/gore-mountain-2027";
    const SLUG: &'static str = "gore-mountain-2027";

    /// This season's trip, which starts out collecting sign-ups.
    pub async fn current() -> laravel::Result<Self> {
        Self::first_or_create(
            Self::slug.eq(Self::SLUG),
            create!(SkiTrip {
                status: SkiTripStatus::Planning,
                ..
            }),
        )
        .await
    }

    pub fn banner(&self) -> &str {
        self.banner_message.as_deref().unwrap_or(self.status.message())
    }

    /// The date the trip is currently planned for.
    pub fn planned_date(&self) -> TripDate {
        match self.status {
            SkiTripStatus::Planning | SkiTripStatus::GoPrimary | SkiTripStatus::Cancelled => TripDate::Primary,
            SkiTripStatus::MovedBackup | SkiTripStatus::GoBackup => TripDate::Backup,
        }
    }

    /// The dates people can still sign up for. Sign-ups are closed when there are none.
    pub fn open_dates(&self) -> Vec<TripDate> {
        let dates: &[TripDate] = match self.status {
            SkiTripStatus::Planning | SkiTripStatus::GoPrimary => &TripDate::ALL,
            SkiTripStatus::MovedBackup | SkiTripStatus::GoBackup => &[TripDate::Backup],
            SkiTripStatus::Cancelled => &[],
        };
        let today = laravel::now().with_time_zone(zone()).date();

        dates.iter().copied().filter(|date| date.date() >= today).collect()
    }

    pub async fn headcount(&self) -> laravel::Result<Headcount> {
        let planned = || self.signups().filter(self.planned_date().is_attended());
        let open_seats: Option<i64> = planned()
            .filter(SkiTripSignup::carpool_role.eq(CarpoolRole::Driver))
            .sum(SkiTripSignup::carpool_seats)
            .await?;

        Ok(Headcount {
            primary: self.signups().filter(TripDate::Primary.is_attended()).count().await?,
            backup: self.signups().filter(TripDate::Backup.is_attended()).count().await?,
            open_seats: open_seats.unwrap_or(0),
            riders: planned()
                .filter(SkiTripSignup::carpool_role.eq(CarpoolRole::Rider))
                .count()
                .await?,
            first_timers: planned()
                .filter(SkiTripSignup::tier.eq(ParticipationTier::FirstTimer))
                .count()
                .await?,
        })
    }
}

/// The trip in numbers. The carpool and first-timer counts are for the date it's planned for, so a
/// driver who can't make that date doesn't add seats to it.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Headcount {
    pub primary: u64,
    pub backup: u64,
    pub open_seats: i64,
    pub riders: u64,
    pub first_timers: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SkiTripStatus {
    #[default]
    Planning,
    GoPrimary,
    MovedBackup,
    GoBackup,
    Cancelled,
}

impl SkiTripStatus {
    pub const ALL: [Self; 5] = [
        Self::Planning,
        Self::GoPrimary,
        Self::MovedBackup,
        Self::GoBackup,
        Self::Cancelled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Planning => "Planning: collecting RSVPs",
            Self::GoPrimary => "GO for Sat, Jan 30",
            Self::MovedBackup => "Moved to the backup date",
            Self::GoBackup => "GO for Sat, Feb 6",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::Planning => {
                "Collecting RSVPs. We'll email the weather go/no-go call Mon, Jan 25. Hold off on buying tickets until we call GO."
            }
            Self::GoPrimary => {
                "IT'S A GO for Saturday, Jan 30! Book your tickets, rentals & lessons on GoreMountain.com ASAP. Rentals and lessons can sell out."
            }
            Self::MovedBackup => {
                "Weather shift: we're moving to our backup date, Saturday, Feb 6. Weather call Mon, Feb 1. Hold off on buying tickets until then."
            }
            Self::GoBackup => {
                "IT'S A GO for Saturday, Feb 6! Book your tickets, rentals & lessons on GoreMountain.com ASAP. Rentals and lessons can sell out."
            }
            Self::Cancelled => "Trip cancelled for this season. Stay tuned in Discord for our next outing.",
        }
    }

    pub fn is_go(self) -> bool {
        matches!(self, Self::GoPrimary | Self::GoBackup)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TripDate {
    Primary,
    Backup,
}

impl TripDate {
    pub const ALL: [Self; 2] = [Self::Primary, Self::Backup];

    pub fn date(self) -> Date {
        match self {
            Self::Primary => date(2027, 1, 30),
            Self::Backup => date(2027, 2, 6),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Primary => "Sat, Jan 30",
            Self::Backup => "Sat, Feb 6",
        }
    }

    pub fn is_attended(self) -> Condition {
        match self {
            Self::Primary => SkiTripSignup::attends_primary.eq(true),
            Self::Backup => SkiTripSignup::attends_backup.eq(true),
        }
    }
}

/// Someone coming on the trip. Each email signs up once; signing up again replaces the answers.
#[model(table = "rust_ski_trip_signups")]
pub struct SkiTripSignup {
    pub id: u64,
    pub ski_trip_id: u64,
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub discord_handle: Option<String>,
    pub community: Option<Community>,
    pub attends_primary: bool,
    pub attends_backup: bool,
    pub tier: ParticipationTier,
    /// Only for tiers with a lesson.
    pub lesson_slot: Option<LessonSlot>,
    pub carpool_role: CarpoolRole,
    /// Passenger seats, only for drivers.
    pub carpool_seats: Option<u32>,
    /// Whether a driver's car fits skis and boards.
    #[default]
    pub carries_gear: bool,
    /// Only for drivers and riders.
    pub departure_area: Option<String>,
    pub notes: Option<String>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to]
    pub ski_trip: BelongsTo<SkiTrip>,
}

impl SkiTripSignup {
    pub fn dates(&self) -> Vec<TripDate> {
        TripDate::ALL
            .into_iter()
            .filter(|date| match date {
                TripDate::Primary => self.attends_primary,
                TripDate::Backup => self.attends_backup,
            })
            .collect()
    }

    /// The answers the confirmation page and email repeat. They leave out the notes, so the form
    /// can't send a stranger an email in someone else's words.
    pub fn answers(&self) -> Vec<Answer> {
        let dates: Vec<_> = self.dates().into_iter().map(TripDate::label).collect();
        let carpool = match self.carpool_seats {
            Some(1) => "I can drive others (1 open seat)".to_owned(),
            Some(seats) => format!("I can drive others ({seats} open seats)"),
            None => self.carpool_role.label().to_owned(),
        };

        [
            ("Dates", Some(dates.join(" and "))),
            ("Joining as", Some(self.tier.label().to_owned())),
            ("Lesson", self.lesson_slot.map(|slot| slot.label().to_owned())),
            ("Carpool", Some(carpool)),
            ("Leaving from", self.departure_area.clone()),
        ]
        .into_iter()
        .filter_map(|(question, answer)| {
            Some(Answer {
                question: question.to_owned(),
                answer: answer?,
            })
        })
        .collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Answer {
    pub question: String,
    pub answer: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ParticipationTier {
    FirstTimer,
    OwnGear,
    Rental,
    OwnGearLesson,
    NonSkier,
}

impl ParticipationTier {
    pub const ALL: [Self; 5] = [
        Self::FirstTimer,
        Self::OwnGear,
        Self::Rental,
        Self::OwnGearLesson,
        Self::NonSkier,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FirstTimer => "First-timer (lesson + rental)",
            Self::OwnGear => "Own gear (lift ticket only)",
            Self::Rental => "Need rental (no lesson)",
            Self::OwnGearLesson => "Own gear + want a lesson",
            Self::NonSkier => "Non-skier / Nordic / lodge",
        }
    }

    pub fn has_lesson(self) -> bool {
        matches!(self, Self::FirstTimer | Self::OwnGearLesson)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LessonSlot {
    Morning,
    Afternoon,
    Either,
}

impl LessonSlot {
    pub const ALL: [Self; 3] = [Self::Morning, Self::Afternoon, Self::Either];

    pub fn label(self) -> &'static str {
        match self {
            Self::Morning => "Morning (9:30–11:30 AM)",
            Self::Afternoon => "Afternoon (12:30–2:30 PM)",
            Self::Either => "Either",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CarpoolRole {
    Driver,
    Rider,
    Solo,
}

impl CarpoolRole {
    pub const ALL: [Self; 3] = [Self::Driver, Self::Rider, Self::Solo];

    pub fn label(self) -> &'static str {
        match self {
            Self::Driver => "I can drive others",
            Self::Rider => "I need a ride",
            Self::Solo => "Driving myself (no carpool needed)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum Community {
    #[serde(rename = "518_codes")]
    Codes518,
    #[serde(rename = "1mc")]
    OneMillionCups,
    #[serde(rename = "both")]
    Both,
    #[serde(rename = "other")]
    Other,
}

impl Community {
    pub const ALL: [Self; 4] = [Self::Codes518, Self::OneMillionCups, Self::Both, Self::Other];

    pub fn label(self) -> &'static str {
        match self {
            Self::Codes518 => "518.codes",
            Self::OneMillionCups => "1 Million Cups",
            Self::Both => "Both",
            Self::Other => "Friend / other",
        }
    }
}

#[factory(SkiTripSignup)]
pub struct SkiTripSignupFactory;

impl SkiTripSignupFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SkiTripSignup> {
        create!(SkiTripSignup {
            name: fake.name(),
            email: fake.unique().email(),
            attends_primary: true,
            attends_backup: true,
            tier: ParticipationTier::OwnGear,
            carpool_role: CarpoolRole::Solo,
            ..
        })
    }
}
