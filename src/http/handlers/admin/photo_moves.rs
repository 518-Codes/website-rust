//! Moving a photo one place up or down among the photos of its album (or the ones in no album).

use laravel::model::update;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::photos::in_album;
use crate::models::{AdminPolicy, GalleryPhoto};

#[derive(Clone, Copy, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
}

#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct Move {
    direction: Direction,
}

/// Swaps the photo with its neighbor, numbering the whole group from 1 so ties can't undo the move.
pub async fn store(photo: GalleryPhoto, Valid(input): Valid<Move>) -> laravel::Result<Redirect> {
    let mut group = GalleryPhoto::query()
        .filter(in_album(photo.album_id))
        .order_by(GalleryPhoto::sort_order)
        .order_by(GalleryPhoto::id)
        .get()
        .await?;
    let position = group.iter().position(|other| other.id == photo.id).unwrap_or_default();
    let neighbor = match input.direction {
        Direction::Up => position.checked_sub(1),
        Direction::Down => Some(position + 1).filter(|neighbor| *neighbor < group.len()),
    };
    if let Some(neighbor) = neighbor {
        group.swap(position, neighbor);
    }

    for (index, mut photo) in group.into_iter().enumerate() {
        let sort_order = i32::try_from(index + 1).unwrap_or(i32::MAX);
        if photo.sort_order != sort_order {
            update!(photo { sort_order }).await?;
        }
    }

    Ok(Redirect::back())
}
