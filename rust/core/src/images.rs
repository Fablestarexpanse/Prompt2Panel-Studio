//! Picture helpers: the file types the pickers take, a file's MIME type,
//! and a picture made small enough to send to a model.

/// The picture file types the open dialogs take.
pub const EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "gif", "bmp", "webp"];

/// A picture's MIME type, from its file name's extension.
pub fn mime_for(filename: &str) -> &'static str {
    let ext = filename.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "image/png",
    }
}

/// A picture as PNG bytes no larger than `max` on its longer side, for
/// sending to a model as a reference.
pub fn reference_png(bytes: &[u8], max: u32) -> Result<Vec<u8>, String> {
    let picture = image::load_from_memory(bytes).map_err(|e| format!("Not a picture this app can read: {e}"))?;
    let picture = if picture.width().max(picture.height()) > max {
        picture.resize(max, max, image::imageops::FilterType::Lanczos3)
    } else {
        picture
    };
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

#[cfg(test)]
mod reference_tests {
    #[test]
    fn reference_png_shrinks_to_fit_and_refuses_junk() {
        let mut big = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(2000, 500).write_to(&mut big, image::ImageFormat::Png).unwrap();
        let png = super::reference_png(big.get_ref(), 1024).unwrap();
        let out = image::load_from_memory(&png).unwrap();
        assert_eq!((out.width(), out.height()), (1024, 256));
        assert!(super::reference_png(b"not a picture", 1024).is_err());
    }
}
