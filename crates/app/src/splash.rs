//! The title picture: from the bytes of a JPEG file to the pixels the graphics
//! card can use. It takes bytes and not a file name, so it does not care where
//! they came from.

use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

// snippet: picture-struct
/// A decoded picture: four bytes per pixel (red, green, blue, opacity), row by
/// row from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
// end snippet: picture-struct

// snippet: decode-splash
pub fn decode_splash(bytes: &[u8]) -> Result<Picture, String> {
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        // Without this a file cut in half "decodes", with its lower part
        // made up. Better to say that it is broken.
        .set_strict_mode(true);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let rgba = decoder.decode().map_err(|e| e.to_string())?;
    let (width, height) = decoder.dimensions().ok_or("the picture has no size")?;
    if rgba.len() != width * height * 4 {
        return Err("the picture came out with the wrong size".into());
    }
    Ok(Picture {
        width: width as u32,
        height: height as u32,
        rgba,
    })
}
// end snippet: decode-splash
