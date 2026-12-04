//! What every admin table shares, as Filament's tables did: the search box, the sortable column
//! headers, and the page size, all kept in the query string (`?search=…&sort=title:asc`).

use serde::Serialize;

use crate::models::{AdminPolicy, LocalDateTime};

/// A table's state from the query string. Bad values fall back to the defaults.
#[laravel::query]
#[derive(Serialize)]
pub struct TableQuery {
    #[default]
    #[validate(max_length(255))]
    pub search: String,
    /// `column:asc` or `column:desc`.
    pub sort: Option<String>,
    #[default = 10]
    pub per_page: u64,
}

impl TableQuery {
    pub const PAGE_SIZES: [u64; 4] = [5, 10, 25, 50];

    pub fn per_page(&self) -> u64 {
        if Self::PAGE_SIZES.contains(&self.per_page) {
            self.per_page
        } else {
            10
        }
    }

    pub fn search(&self) -> Option<&str> {
        Some(self.search.trim()).filter(|search| !search.is_empty())
    }

    /// The sort the table asks for, if it names one of the `sortable` columns: the column and
    /// whether it's descending.
    pub fn sort<'a>(&self, sortable: &[&'a str]) -> Option<(&'a str, bool)> {
        let (column, direction) = self.sort.as_deref()?.split_once(':')?;
        let column = sortable.iter().find(|sortable| **sortable == column)?;
        match direction {
            "asc" => Some((column, false)),
            "desc" => Some((column, true)),
            _ => None,
        }
    }
}

/// Filament's `dateTime('M j, Y g:i A')`, such as `Dec 4, 2026 6:30 PM`, in New York time.
pub fn date_time(value: LocalDateTime) -> String {
    value.0.strftime("%b %-d, %Y %-I:%M %p").to_string()
}

/// Filament's `since()` (Carbon's `diffForHumans`), such as `56 minutes ago`.
pub fn since(value: LocalDateTime) -> String {
    let seconds = laravel::now().timestamp().as_second() - value.timestamp().as_second();
    let (amount, suffix) = if seconds < 0 {
        (-seconds, "from now")
    } else {
        (seconds, "ago")
    };
    let (count, unit) = [
        (365 * 24 * 3600, "year"),
        (30 * 24 * 3600, "month"),
        (7 * 24 * 3600, "week"),
        (24 * 3600, "day"),
        (3600, "hour"),
        (60, "minute"),
    ]
    .into_iter()
    .find(|(length, _)| amount >= *length)
    .map_or((amount.max(1), "second"), |(length, unit)| (amount / length, unit));
    let plural = if count == 1 { "" } else { "s" };

    format!("{count} {unit}{plural} {suffix}")
}

/// A `datetime-local` input's value: `2026-12-04T18:30:00`.
pub fn input_date_time(value: LocalDateTime) -> String {
    value.0.strftime("%Y-%m-%dT%H:%M:%S").to_string()
}

/// The rows ticked for a bulk action.
#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct Selection {
    #[validate(bail, required, max_items(500))]
    pub ids: Vec<u64>,
}
