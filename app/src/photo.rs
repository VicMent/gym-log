//! Pictures of food, made small before they are kept or sent: a model gets no better from more pixels, only dearer.
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageDecoder, ImageReader};
use rune::Pixels;
use std::io::Cursor;
use std::path::Path;

const SIDE: u32 = 768;

pub struct Photo { pub jpeg: String, pub picture: Pixels, pub size: (f32, f32) }

fn read(bytes: &[u8]) -> Result<DynamicImage, String> {
    let bad = |e: &dyn std::fmt::Display| format!("That isn't a picture Gym can read. Use a JPEG, PNG or WebP. ({e})");
    let mut d = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| bad(&e))?.into_decoder().map_err(|e| bad(&e))?;
    // Phones save a turned picture with a note saying so.
    let turned = d.orientation().map_err(|e| bad(&e))?;
    let mut i = DynamicImage::from_decoder(d).map_err(|e| bad(&e))?;
    i.apply_orientation(turned);
    Ok(i)
}

/// Any picture to a small JPEG in base64.
pub fn shrink(bytes: &[u8]) -> Result<String, String> {
    let i = read(bytes)?;
    let i = if i.width().max(i.height()) > SIDE { i.resize(SIDE, SIDE, image::imageops::FilterType::Triangle) } else { i };
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80).encode_image(&i.to_rgb8()).map_err(|e| e.to_string())?;
    Ok(STANDARD.encode(out))
}

impl Photo {
    pub fn open(jpeg: &str) -> Result<Photo, String> {
        let i = read(&STANDARD.decode(jpeg).map_err(|e| e.to_string())?)?.thumbnail(320, 320).to_rgba8();
        let picture = Pixels::new();
        let (w, h) = i.dimensions();
        picture.set(w, h, i.into_raw());
        Ok(Photo { jpeg: jpeg.into(), picture, size: (w as f32, h as f32) })
    }
}

/// Phone: the picture GymActivity.kt left, or its reason why there is none.
pub fn collect(files: &Path) -> Option<Result<String, String>> {
    let (jpg, why) = (files.join("photo.jpg"), files.join("photo.txt"));
    if let Ok(b) = std::fs::read(&jpg) {
        let _ = std::fs::remove_file(jpg);
        return Some(shrink(&b));
    }
    let e = std::fs::read_to_string(&why).ok()?;
    let _ = std::fs::remove_file(why);
    Some(Err(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_gets_small_and_opens_again() {
        let mut png = vec![];
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(3000, 2000, |x, y| image::Rgb([(x / 12) as u8, (y / 8) as u8, 90]))).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let small = shrink(&png).unwrap();
        let back = read(&STANDARD.decode(&small).unwrap()).unwrap();
        assert_eq!((back.width(), back.height()), (768, 512));
        assert!(small.len() < 200_000);
        assert_eq!(Photo::open(&small).unwrap().size, (320.0, 213.0));
        assert!(shrink(b"not a picture").is_err() && Photo::open("???").is_err());
    }

    #[test]
    fn the_phone_leaves_a_picture_once() {
        let dir = std::env::temp_dir().join(format!("gym-photo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(collect(&dir).is_none());
        std::fs::write(dir.join("photo.txt"), "No camera").unwrap();
        assert_eq!(collect(&dir), Some(Err("No camera".into())));
        assert!(collect(&dir).is_none());
        std::fs::write(dir.join("photo.jpg"), b"junk").unwrap();
        assert!(collect(&dir).unwrap().is_err() && collect(&dir).is_none());
    }
}
