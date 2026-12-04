//! The PHP app's `GeocodingService`: free-text locations to coordinates through OpenStreetMap's
//! Nominatim.

use laravel::http::client;
use laravel::numeric::Decimal;
use serde::{Deserialize, Serialize};

const SEARCH_URL: &str = "https://nominatim.openstreetmap.org/search";
const USER_AGENT: &str = "518codes-map/1.0 (https://518.codes)";

/// A point, in the seven decimal places `meetups.latitude` and `meetups.longitude` keep.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Coordinates {
    pub lat: Decimal,
    pub lng: Decimal,
}

#[derive(Deserialize)]
struct Place {
    lat: String,
    lon: String,
}

/// The first match for `location`, or `None` when the location is blank, nothing matches, or
/// Nominatim can't be reached.
pub async fn geocode(location: &str) -> Option<Coordinates> {
    let location = location.trim();
    if location.is_empty() {
        return None;
    }

    let response = client::get(SEARCH_URL)
        .header("user-agent", USER_AGENT)
        .query([("q", location), ("format", "jsonv2"), ("limit", "1")])
        .await
        .ok()?;
    if !response.successful() {
        return None;
    }

    let place = response.json::<Vec<Place>>().ok()?.into_iter().next()?;

    Some(Coordinates {
        lat: place.lat.parse::<Decimal>().ok()?.round(7),
        lng: place.lon.parse::<Decimal>().ok()?.round(7),
    })
}
