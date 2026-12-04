use std::fmt;
use std::sync::LazyLock;

use laravel::prelude::*;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, Unit, ZonedDateTime, civil};
use serde::{Serialize, Serializer};

/// The PHP app's `app.timezone`. It writes every date and time column in this zone.
pub const TIMEZONE: &str = "America/New_York";

static ZONE: LazyLock<TimeZone> =
    LazyLock::new(|| TimeZone::get(TIMEZONE).expect("Jiff bundles the IANA time zone database"));

/// The Capital Region's time zone, which meetups are entered and shown in.
pub fn zone() -> TimeZone {
    ZONE.clone()
}

/// A moment stored the way the PHP app stores it: as a wall-clock date and time in
/// `America/New_York`, without an offset, in every date and time column (`created_at`,
/// `starts_at`, `email_verified_at`, ...).
///
/// Use it instead of `Timestamp` for every column of a table the PHP app created: a `Timestamp`
/// would read these columns as UTC, four or five hours off, and on SQLite it would also write
/// `2026-12-04T06:00:00+00:00`, which doesn't compare as text with PHP's `2026-12-04 01:00:00`.
/// It binds as a `civil::DateTime`, which every engine writes as `YYYY-MM-DD HH:MM:SS` with
/// `DB_TIME_PRECISION=0`, and it converts from a `Timestamp`, so models stamp `created_at` and
/// `updated_at` with it automatically.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Newtype)]
pub struct LocalDateTime(pub civil::DateTime);

impl LocalDateTime {
    pub fn now() -> Self {
        laravel::now().timestamp().into()
    }

    /// The instant this wall-clock time names. In the hour that repeats when daylight saving time
    /// ends, it picks the earlier instant, as PHP's Carbon does.
    pub fn timestamp(&self) -> Timestamp {
        self.zoned().timestamp()
    }

    pub fn zoned(&self) -> ZonedDateTime {
        self.0
            .to_zoned_datetime(zone())
            .expect("a wall-clock time in America/New_York is in range")
    }

    /// Carbon's `toIso8601String`: New York time with its offset, such as `2026-12-04T18:30:00-05:00`.
    pub fn iso8601(&self) -> String {
        self.zoned().strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
    }
    /// The wall-clock time in a strftime format, such as `%-I:%M %P` for PHP's `g:i a`.
    pub fn format(&self, format: &str) -> String {
        self.zoned().strftime(format).to_string()
    }

    /// How long ago or from now this is, as Carbon's `diffForHumans()` says it.
    pub fn diff_for_humans(&self) -> String {
        diff_for_humans(&self.zoned(), &laravel::now().with_time_zone(zone()))
    }
}

/// Carbon's `diffForHumans()`: the largest whole calendar unit between the two moments, such as
/// "2 days from now" or "3 weeks ago". Carbon truncates rather than rounds, and counts the days
/// left over after whole months in weeks.
pub fn diff_for_humans(moment: &ZonedDateTime, now: &ZonedDateTime) -> String {
    let future = moment > now;
    let (earlier, later) = if future { (now, moment) } else { (moment, now) };
    let span = earlier
        .until((Unit::Year, later))
        .expect("the difference between two meetup times is in range");
    let days = i64::from(span.get_days());
    let units = [
        (i64::from(span.get_years()), "year"),
        (i64::from(span.get_months()), "month"),
        (days / 7, "week"),
        (days % 7, "day"),
        (i64::from(span.get_hours()), "hour"),
        (span.get_minutes(), "minute"),
        (span.get_seconds(), "second"),
    ];
    let (count, unit) = units.into_iter().find(|(count, _)| *count > 0).unwrap_or((0, "second"));
    let plural = if count == 1 { "" } else { "s" };
    let direction = if future { "from now" } else { "ago" };

    format!("{count} {unit}{plural} {direction}")
}

impl From<Timestamp> for LocalDateTime {
    fn from(timestamp: Timestamp) -> Self {
        // The columns hold whole seconds, so drop the fraction the database would drop anyway.
        let seconds = Timestamp::from_second(timestamp.as_second()).expect("a truncated timestamp is in range");
        Self(seconds.to_zoned_datetime(zone()).datetime())
    }
}

impl From<ZonedDateTime> for LocalDateTime {
    fn from(zoned: ZonedDateTime) -> Self {
        zoned.timestamp().into()
    }
}

impl From<&ZonedDateTime> for LocalDateTime {
    fn from(zoned: &ZonedDateTime) -> Self {
        zoned.timestamp().into()
    }
}

impl fmt::Debug for LocalDateTime {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {TIMEZONE}", self.0)
    }
}

impl fmt::Display for LocalDateTime {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.strftime("%Y-%m-%d %H:%M:%S").fmt(formatter)
    }
}

/// Serializes as the PHP app's JSON does (Carbon's `toJSON`): UTC with microseconds, such as
/// `2026-12-04T06:00:00.000000Z`, so templates' `date` filter and API clients get the instant.
impl Serialize for LocalDateTime {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let utc = self.timestamp().strftime("%Y-%m-%dT%H:%M:%S.%6fZ").to_string();
        serializer.serialize_str(&utc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_wall_clock_time_in_new_york() {
        let winter = LocalDateTime("2026-12-04T18:30:00".parse().unwrap());
        let summer = LocalDateTime("2026-07-04T18:30:00".parse().unwrap());

        assert_eq!(winter.timestamp().to_string(), "2026-12-04T23:30:00Z");
        assert_eq!(summer.timestamp().to_string(), "2026-07-04T22:30:00Z");
    }

    #[test]
    fn it_writes_whole_seconds_in_new_york() {
        let instant: Timestamp = "2026-12-04T06:07:08.999Z".parse().unwrap();

        assert_eq!(LocalDateTime::from(instant).to_string(), "2026-12-04 01:07:08");
    }

    #[test]
    fn it_formats_iso8601_with_the_new_york_offset() {
        let winter = LocalDateTime("2026-12-04T18:30:00".parse().unwrap());
        let summer = LocalDateTime("2026-07-04T08:05:09".parse().unwrap());

        assert_eq!(winter.iso8601(), "2026-12-04T18:30:00-05:00");
        assert_eq!(summer.iso8601(), "2026-07-04T08:05:09-04:00");
    }

    #[test]
    fn it_says_how_far_away_a_moment_is_like_carbon() {
        let now = LocalDateTime("2026-12-04T01:00:00".parse().unwrap()).zoned();
        let at = |wall_clock: &str| LocalDateTime(wall_clock.parse().unwrap()).zoned();

        assert_eq!(diff_for_humans(&at("2026-12-06T18:30:00"), &now), "2 days from now");
        assert_eq!(diff_for_humans(&at("2026-12-05T18:30:00"), &now), "1 day from now");
        assert_eq!(diff_for_humans(&at("2026-12-20T18:30:00"), &now), "2 weeks from now");
        assert_eq!(diff_for_humans(&at("2027-01-18T18:30:00"), &now), "1 month from now");
        assert_eq!(diff_for_humans(&at("2026-12-04T00:00:00"), &now), "1 hour ago");
        assert_eq!(diff_for_humans(&at("2026-09-25T18:30:00"), &now), "2 months ago");
        assert_eq!(diff_for_humans(&at("2026-11-24T18:30:00"), &now), "1 week ago");
        assert_eq!(diff_for_humans(&at("2027-01-03T18:30:00"), &now), "4 weeks from now");
        assert_eq!(diff_for_humans(&now, &now), "0 seconds ago");
    }

    #[test]
    fn it_serializes_like_carbon() {
        let value = LocalDateTime("2026-12-04T01:00:00".parse().unwrap());

        assert_eq!(
            serde_json::to_string(&value).unwrap(),
            r#""2026-12-04T06:00:00.000000Z""#
        );
    }
}
