//! PNG pictures as RGBA rasters.

use kxmodel::draw::Raster;

/// Most pixels of a picture the readers decode (32 million, 128 MB as RGBA). A logo or a scan on a sheet has a few
/// million; a file that announces more is refused before anything is allocated.
pub const MAX_IMAGE_PIXELS: usize = 32 * 1024 * 1024;

fn too_big() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, format!("Das Bild ist zu gross: erlaubt sind höchstens {} Millionen Bildpunkte.", MAX_IMAGE_PIXELS / (1024 * 1024)))
}

/// Decodes a PNG file into RGBA.
pub fn decode_png(bytes: &[u8]) -> std::io::Result<Raster> {
    let err = |e: png::DecodingError| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string());
    let mut dec = png::Decoder::new(bytes);
    dec.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    dec.set_limits(png::Limits { bytes: MAX_IMAGE_PIXELS * 4 });
    let mut reader = dec.read_info().map_err(err)?;
    if reader.output_buffer_size() > MAX_IMAGE_PIXELS * 8 {
        return Err(too_big());
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(err)?;
    let (w, h) = (info.width, info.height);
    let px = w as usize * h as usize;
    if px > MAX_IMAGE_PIXELS {
        return Err(too_big());
    }
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..px * 4].to_vec(),
        png::ColorType::Rgb => buf[..px * 3].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf[..px * 2].chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => buf[..px].iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::Indexed => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Palettenbild nicht unterstützt")),
    };
    Ok(Raster { w, h, rgba })
}

/// Encodes RGBA as PNG (for SVG export).
pub fn encode_png(r: &Raster) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, r.w, r.h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut wr) = enc.write_header() {
            let _ = wr.write_image_data(&r.rgba);
        }
    }
    out
}
