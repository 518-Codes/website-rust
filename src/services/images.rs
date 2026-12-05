//! Uploaded images, decoded and encoded again before they're stored. That drops their metadata
//! (such as a photo's GPS position), applies the EXIF rotation the metadata would have carried, and
//! caps their width.

use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};

/// An image ready to store.
pub struct Encoded {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
    pub width: u32,
    pub height: u32,
}

/// The image without its metadata, no wider than `max_width`: JPEG stays JPEG, and PNG, GIF (its
/// first frame), and WebP become PNG, which keeps transparency.
pub fn reencode(bytes: &[u8], max_width: u32) -> Option<Encoded> {
    reencode_all(bytes, &[max_width])?.pop()
}

/// The same image once for each of the `max_widths`, decoding it only once.
pub fn reencode_all(bytes: &[u8], max_widths: &[u32]) -> Option<Vec<Encoded>> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let format = reader.format()?;
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);

    max_widths
        .iter()
        .map(|max_width| encode(&image, format, *max_width))
        .collect()
}

fn encode(image: &DynamicImage, format: ImageFormat, max_width: u32) -> Option<Encoded> {
    let resized;
    let image = if image.width() > max_width {
        resized = image.resize(max_width, u32::MAX, image::imageops::FilterType::Lanczos3);
        &resized
    } else {
        image
    };

    let mut encoded = Cursor::new(Vec::new());
    let extension = match format {
        ImageFormat::Jpeg => {
            image.to_rgb8().write_to(&mut encoded, ImageFormat::Jpeg).ok()?;
            "jpg"
        }
        _ => {
            image.write_to(&mut encoded, ImageFormat::Png).ok()?;
            "png"
        }
    };

    Some(Encoded {
        bytes: encoded.into_inner(),
        extension,
        width: image.width(),
        height: image.height(),
    })
}
