use laravel::db::Condition;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, MorphMany, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

use super::{Image, LocalDateTime, Rsvp, Tag};

/// A community event. Times are Capital Region wall-clock times (see [`LocalDateTime`]).
#[model(morph = "App\\Models\\Meetup")]
pub struct Meetup {
    pub id: u64,
    pub title: String,
    pub slug: String,
    /// Trusted HTML from the admin's rich editor.
    pub description: String,
    /// Trusted HTML from the admin's rich editor.
    pub what_to_expect: Option<String>,
    pub location: String,
    pub latitude: Option<Decimal>,
    pub longitude: Option<Decimal>,
    pub starts_at: LocalDateTime,
    pub ends_at: Option<LocalDateTime>,
    #[default]
    pub status: MeetupStatus,
    pub contact_email: Option<String>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to_many]
    pub tags: BelongsToMany<Tag>,
    #[has_many]
    pub rsvps: HasMany<Rsvp>,
    #[has_many]
    pub schedule_items: HasMany<MeetupScheduleItem>,
    #[morph_many(Image::imageable)]
    pub images: MorphMany<Image>,
}

impl Meetup {
    /// How long a meetup without an explicit end time is assumed to run.
    pub const DEFAULT_DURATION_HOURS: i64 = 3;

    pub fn is_published() -> Condition {
        Meetup::status.eq(MeetupStatus::Published)
    }

    /// Meetups that haven't finished yet, including ones in progress. One without an end time is
    /// active for [`Self::DEFAULT_DURATION_HOURS`] after it starts.
    pub fn is_upcoming() -> Condition {
        let now = LocalDateTime::now();
        Meetup::ends_at.ge(Some(now)) | (Meetup::ends_at.is_null() & Meetup::starts_at.ge(Self::default_start_cutoff()))
    }

    /// Meetups that have finished.
    pub fn is_past() -> Condition {
        let now = LocalDateTime::now();
        Meetup::ends_at.lt(Some(now)) | (Meetup::ends_at.is_null() & Meetup::starts_at.lt(Self::default_start_cutoff()))
    }

    fn default_start_cutoff() -> LocalDateTime {
        laravel::now()
            .checked_sub(Self::DEFAULT_DURATION_HOURS.hours())
            .expect("now minus a few hours is in range")
            .into()
    }

    /// When the meetup ends, or [`Self::DEFAULT_DURATION_HOURS`] after it starts.
    pub fn effective_end(&self) -> laravel::time::Timestamp {
        match self.ends_at {
            Some(ends_at) => ends_at.timestamp(),
            None => self
                .starts_at
                .zoned()
                .checked_add(Self::DEFAULT_DURATION_HOURS.hours())
                .expect("a meetup's default end is in range")
                .timestamp(),
        }
    }

    pub fn has_ended(&self) -> bool {
        self.effective_end() < laravel::now().timestamp()
    }

    pub fn is_in_progress(&self) -> bool {
        self.starts_at.timestamp() < laravel::now().timestamp() && !self.has_ended()
    }

    /// The description as plain text: tags stripped and entities decoded, as PHP's
    /// `plainDescription` does for meta tags, calendar files, and the API.
    pub fn plain_description(&self) -> String {
        plain_text(&self.description)
    }

    /// The "what to expect" copy as plain text, or `""` when there is none.
    pub fn plain_what_to_expect(&self) -> String {
        plain_text(self.what_to_expect.as_deref().unwrap_or_default())
    }

    pub fn latitude_f64(&self) -> Option<f64> {
        self.latitude.as_ref().and_then(|value| value.to_string().parse().ok())
    }

    pub fn longitude_f64(&self) -> Option<f64> {
        self.longitude.as_ref().and_then(|value| value.to_string().parse().ok())
    }
}

/// `meetups.status`. The strings are the PHP app's `MeetupStatus` enum values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MeetupStatus {
    #[default]
    Draft,
    Published,
    Cancelled,
}

impl MeetupStatus {
    pub const ALL: [Self; 3] = [Self::Draft, Self::Published, Self::Cancelled];

    pub fn value(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Published => "Published",
            Self::Cancelled => "Cancelled",
        }
    }

    /// The Filament badge color the admin panel used.
    pub fn color(self) -> &'static str {
        match self {
            Self::Draft => "gray",
            Self::Published => "success",
            Self::Cancelled => "danger",
        }
    }
}

/// One line of a meetup's "schedule" list, such as "7:00 PM · Talks & demos".
#[model]
pub struct MeetupScheduleItem {
    pub id: u64,
    pub meetup_id: u64,
    /// Free text such as "6:30 PM", up to 10 characters.
    pub time: String,
    pub title: String,
    pub note: Option<String>,
    #[default]
    pub order: u16,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to]
    pub meetup: BelongsTo<Meetup>,
}

/// PHP's `trim(html_entity_decode(strip_tags($html), ENT_QUOTES | ENT_HTML5, 'UTF-8'))`.
fn plain_text(html: &str) -> String {
    let text = strip_tags(html);
    let decoded = html_escape::decode_html_entities(&text);
    decoded.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']).to_owned()
}

/// PHP's `strip_tags`: drops tags and comments, keeping a `<` that a space follows.
fn strip_tags(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        let tag = &rest[start..];
        let next = tag[1..].chars().next();
        if next.is_none_or(|next| next.is_ascii_whitespace() || next == '\x0B') {
            text.push('<');
            rest = &tag[1..];
            continue;
        }
        let end = if let Some(comment) = tag.strip_prefix("<!--") {
            comment.find("-->").map(|end| end + "<!---->".len())
        } else {
            tag_end(tag)
        };
        rest = end.map_or("", |end| &tag[end..]);
    }
    text.push_str(rest);
    text
}

/// The byte after the `>` that closes the tag `tag` starts with, skipping quoted attribute values.
fn tag_end(tag: &str) -> Option<usize> {
    let mut quote = None;
    for (index, ch) in tag.char_indices().skip(1) {
        match quote {
            Some(open) if ch == open => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(index + 1),
            None => {}
        }
    }
    None
}

#[factory(Meetup)]
pub struct MeetupFactory;

impl MeetupFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Meetup> {
        let title = fake.sentence();
        let slug = format!("{}-{}", title.slug(), fake.unique().number(1..1_000_000));
        let starts_at: LocalDateTime = fake.future(30.days()).into();
        let ends_at: LocalDateTime = starts_at
            .zoned()
            .checked_add(2.hours())
            .expect("two hours later is in range")
            .into();

        create!(Meetup {
            title,
            slug,
            description: fake.paragraphs(3),
            location: "The Hollow Bar + Kitchen, 79 N Pearl St, Albany, NY",
            latitude: "42.6527000".parse::<Decimal>().ok(),
            longitude: "-73.7520000".parse::<Decimal>().ok(),
            starts_at,
            ends_at: Some(ends_at),
            status: MeetupStatus::Published,
        })
    }

    pub fn draft(self) -> Self {
        self.state(|meetup, _| meetup.status(MeetupStatus::Draft))
    }

    pub fn cancelled(self) -> Self {
        self.state(|meetup, _| meetup.status(MeetupStatus::Cancelled))
    }
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    /// Expected values from PHP 8.4's `trim(html_entity_decode(strip_tags(..), ENT_QUOTES | ENT_HTML5))`.
    #[test]
    fn plain_text_matches_php() {
        let cases = [
            ("<p>Hello &amp; welcome</p><p>Line two</p>", "Hello & welcomeLine two"),
            ("  <ul><li>Pizza &nbsp;</li></ul>\n", "Pizza \u{a0}"),
            ("a < b and c<d>e</d>", "a < b and ce"),
            (
                "<a href=\"x>y\">link</a> &lt;tag&gt; &#39;q&#39; &copy; &bogus; &amp",
                "link <tag> 'q' \u{a9} &bogus; &amp",
            ),
            ("<!-- note > here -->after", "after"),
            ("<p>caf&eacute; &mdash; ok</p>", "caf\u{e9} \u{2014} ok"),
        ];

        for (html, text) in cases {
            assert_eq!(plain_text(html), text, "{html}");
        }
    }
}
