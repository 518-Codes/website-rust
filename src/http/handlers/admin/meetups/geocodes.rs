//! The meetup form's "Geocode from location" action: the form asks for the location's
//! coordinates and fills in latitude and longitude, leaving them alone when nothing matches.

use laravel::prelude::*;

use crate::models::AdminPolicy;
use crate::services::geocoding::{self, Coordinates};

#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct Geocode {
    #[serde(default)]
    #[validate(max_length(255))]
    location: String,
}

pub async fn store(Valid(form): Valid<Geocode>) -> Json<Option<Coordinates>> {
    Json(geocoding::geocode(&form.location).await)
}
