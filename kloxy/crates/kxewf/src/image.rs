//! Raster images embedded the way EWF stores pictures: as a small PDF
//! in an `Ext` record (`image pdf` / `data N`), shown by `Obj Pict_lck`.
//!
//! kloxy.ai writes PDFs with one RGB image (FlateDecode) and an alpha mask and
//! can read such PDFs back for display. Other PDFs (EWF's own vector
//! pictures) are not decoded and are shown as a frame.

use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use std::sync::Arc;

pub use kxmodel::draw::{Raster, SharedRaster};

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

/// One page PDF showing the image at `w × h` points; `subject` is stored in
/// the document info (kloxy.ai uses it as marker, e.g. the original logo rect).
pub fn raster_to_pdf(r: &Raster, w: f64, h: f64, subject: &str) -> Vec<u8> {
    let rgb: Vec<u8> = r.rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
    let alpha: Vec<u8> = r.rgba.chunks(4).map(|c| c[3]).collect();
    let z = |d: &[u8]| miniz_oxide::deflate::compress_to_vec_zlib(d, 6);
    let mut pdf = Pdf::new();
    let (catalog, tree, page, content, img, mask, info) = (Ref::new(1), Ref::new(2), Ref::new(3), Ref::new(4), Ref::new(5), Ref::new(6), Ref::new(7));
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).kids([page]).count(1);
    {
        let mut p = pdf.page(page);
        p.media_box(Rect::new(0.0, 0.0, w as f32, h as f32));
        p.parent(tree);
        p.contents(content);
        p.resources().x_objects().pair(Name(b"Im1"), img);
        p.finish();
    }
    let rgb_z = z(&rgb);
    {
        let mut x = pdf.image_xobject(img, &rgb_z);
        x.filter(Filter::FlateDecode);
        x.width(r.w as i32);
        x.height(r.h as i32);
        x.color_space().device_rgb();
        x.bits_per_component(8);
        x.s_mask(mask);
        x.finish();
    }
    let a_z = z(&alpha);
    {
        let mut x = pdf.image_xobject(mask, &a_z);
        x.filter(Filter::FlateDecode);
        x.width(r.w as i32);
        x.height(r.h as i32);
        x.color_space().device_gray();
        x.bits_per_component(8);
        x.finish();
    }
    let mut c = Content::new();
    c.save_state();
    c.transform([w as f32, 0.0, 0.0, h as f32, 0.0, 0.0]);
    c.x_object(Name(b"Im1"));
    c.restore_state();
    pdf.stream(content, &c.finish());
    pdf.document_info(info).producer(TextStr("kloxy.ai")).subject(TextStr(subject));
    let _ = Str(b"");
    pdf.finish()
}

fn num_after(dict: &[u8], key: &[u8]) -> Option<i64> {
    let i = find(dict, key)? + key.len();
    let rest = &dict[i..];
    let s: String = rest.iter().skip_while(|b| b.is_ascii_whitespace()).take_while(|b| b.is_ascii_digit()).map(|b| *b as char).collect();
    s.parse().ok()
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

/// Image streams of a PDF written by [`raster_to_pdf`]: (dict, data).
fn image_streams(pdf: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(i) = find(&pdf[pos..], b"/Subtype /Image") {
        let at = pos + i;
        let start = pdf[..at].windows(2).rposition(|w| w == b"<<").unwrap_or(at);
        let Some(se) = find(&pdf[at..], b"stream") else { break };
        let dict = pdf[start..at + se].to_vec();
        let mut ds = at + se + 6;
        if pdf.get(ds) == Some(&b'\r') {
            ds += 1;
        }
        if pdf.get(ds) == Some(&b'\n') {
            ds += 1;
        }
        let len = num_after(&dict, b"/Length").and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        // a length past the end of the file ends the search
        let Some(end) = ds.checked_add(len).filter(|e| *e <= pdf.len()) else { break };
        out.push((dict, pdf[ds..end].to_vec()));
        pos = end;
    }
    out
}

/// Decodes the image of a kloxy.ai picture PDF (RGB + optional alpha mask).
pub fn pdf_raster(pdf: &[u8]) -> Option<Raster> {
    let streams = image_streams(pdf);
    let (rgb_dict, rgb_data) = streams.iter().find(|(d, _)| find(d, b"/DeviceRGB").is_some() && find(d, b"/FlateDecode").is_some())?;
    let w = u32::try_from(num_after(rgb_dict, b"/Width")?).ok()?;
    let h = u32::try_from(num_after(rgb_dict, b"/Height")?).ok()?;
    // the size the file announces is checked before the stream is unpacked
    let px = (w as usize).checked_mul(h as usize).filter(|p| *p <= MAX_IMAGE_PIXELS)?;
    let rgb = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(rgb_data, px * 3).ok()?;
    if rgb.len() < px * 3 {
        return None;
    }
    let alpha = streams.iter().find(|(d, _)| find(d, b"/DeviceGray").is_some()).and_then(|(_, d)| miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(d, px).ok()).filter(|a| a.len() >= px);
    let rgba = (0..px).flat_map(|i| [rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2], alpha.as_ref().map(|a| a[i]).unwrap_or(255)]).collect();
    Some(Raster { w, h, rgba })
}

/// Decodes a JPEG file into RGBA.
pub fn decode_jpeg(bytes: &[u8]) -> Option<Raster> {
    use zune_core::{colorspace::ColorSpace, options::DecoderOptions};
    let mut d = zune_jpeg::JpegDecoder::new_with_options(bytes, DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA));
    // the size the file announces is checked before the pixels are allocated
    d.decode_headers().ok()?;
    let info = d.info()?;
    let (w, h) = (info.width as u32, info.height as u32);
    let px = (w as usize).checked_mul(h as usize).filter(|p| *p <= MAX_IMAGE_PIXELS)?;
    let rgba = d.decode().ok()?;
    (rgba.len() >= px * 4).then_some(Raster { w, h, rgba })
}

/// Verkleinert auf höchstens `w × h` Pixel (Mittelwert der Flächen, Seitenverhältnis bleibt).
fn shrink(r: Raster, w: u32, h: u32) -> Raster {
    let f = (r.w as f64 / w.max(1) as f64).max(r.h as f64 / h.max(1) as f64);
    if f <= 1.0 {
        return r;
    }
    let (nw, nh) = (((r.w as f64 / f).round() as u32).max(1), ((r.h as f64 / f).round() as u32).max(1));
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        let (y0, y1) = ((y as f64 * f) as u32, (((y + 1) as f64 * f) as u32).min(r.h).max((y as f64 * f) as u32 + 1));
        for x in 0..nw {
            let (x0, x1) = ((x as f64 * f) as u32, (((x + 1) as f64 * f) as u32).min(r.w).max((x as f64 * f) as u32 + 1));
            let mut acc = [0u32; 4];
            let mut n = 0;
            for sy in y0..y1.min(r.h) {
                for sx in x0..x1.min(r.w) {
                    let i = ((sy * r.w + sx) * 4) as usize;
                    for (c, a) in acc.iter_mut().enumerate() {
                        *a += r.rgba[i + c] as u32;
                    }
                    n += 1;
                }
            }
            let o = ((y * nw + x) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (acc[c] / n.max(1)) as u8;
            }
        }
    }
    Raster { w: nw, h: nh, rgba: out }
}

/// Pixel für ein Bild von `w × h` Blatteinheiten (1 Einheit = 0,25 mm): bis 3 Pixel je Einheit (rund 300 dpi),
/// grosse Bilder weniger, damit ein Blatt nicht mehr als etwa 2 Millionen Bildpunkte trägt.
fn pixels_for(w: f64, h: f64) -> (u32, u32) {
    let (w, h) = (w.abs().max(1.0), h.abs().max(1.0));
    let d = (2.0e6 / (w * h)).sqrt().min(3.0);
    ((w * d).round().max(1.0) as u32, (h * d).round().max(1.0) as u32)
}

/// Bereits gelesene Bilder: dasselbe Logo steht auf jedem Blatt und wird nur einmal entpackt.
type PictureCache = std::collections::HashMap<(u64, u32, u32), Option<SharedRaster>>;
static PICTURES: std::sync::OnceLock<std::sync::Mutex<PictureCache>> = std::sync::OnceLock::new();

/// Bild eines Symbols oder Bild-Objekts (`type png|jpg|pdf …` und die Daten), für eine Fläche von `w × h`
/// Blatteinheiten. `None`: Art unbekannt oder Daten nicht lesbar (dann zeigt der Zeichner einen Rahmen).
pub fn picture(kind: &str, data: &[u8], w: f64, h: f64) -> Option<SharedRaster> {
    use std::hash::{Hash, Hasher};
    let (pw, ph) = pixels_for(w, h);
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hs);
    // `Hasher::finish` ausgeschrieben: `pdf_writer::Finish` hat eine gleichnamige Methode
    let key = (Hasher::finish(&hs), pw, ph);
    let cache = PICTURES.get_or_init(Default::default);
    if let Some(r) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return r;
    }
    let is = |sig: &[u8]| data.starts_with(sig);
    let kind = kind.trim().to_ascii_lowercase();
    let raster = if is(b"\x89PNG") {
        decode_png(data).ok()
    } else if is(b"\xff\xd8") {
        decode_jpeg(data)
    } else if is(b"%PDF") || kind == "pdf" {
        pdf_raster(data).or_else(|| pdf_render(data, pw, ph))
    } else {
        None
    };
    let raster = raster.map(|r| Arc::new(shrink(r, pw, ph)));
    if let Ok(mut c) = cache.lock() {
        c.insert(key, raster.clone());
    }
    raster
}

/// Erste Seite eines fremden PDF (Vektorbild aus EWF) als Rasterbild.
#[cfg(windows)]
fn pdf_render(pdf: &[u8], w: u32, h: u32) -> Option<Raster> {
    winpdf::render_png(pdf, w, h).and_then(|png| decode_png(&png).ok())
}

#[cfg(not(windows))]
fn pdf_render(_: &[u8], _: u32, _: u32) -> Option<Raster> {
    None
}

#[cfg(windows)]
mod winpdf {
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::Streams::{Buffer, DataReader, DataWriter, InMemoryRandomAccessStream, InputStreamOptions};

    /// Erste Seite als PNG in `w × h` Pixeln. Eigener Faden: die WinRT-Aufrufe warten dort, nie im Fenster-Faden.
    pub fn render_png(pdf: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
        let pdf = pdf.to_vec();
        std::thread::spawn(move || run(&pdf, w, h).ok()).join().ok().flatten()
    }

    fn run(pdf: &[u8], w: u32, h: u32) -> windows::core::Result<Vec<u8>> {
        let wr = DataWriter::new()?;
        wr.WriteBytes(pdf)?;
        let input = InMemoryRandomAccessStream::new()?;
        input.WriteAsync(&wr.DetachBuffer()?)?.join()?;
        input.Seek(0)?;
        let doc = PdfDocument::LoadFromStreamAsync(&input)?.join()?;
        let page = doc.GetPage(0)?;
        let opt = PdfPageRenderOptions::new()?;
        opt.SetDestinationWidth(w)?;
        opt.SetDestinationHeight(h)?;
        // durchsichtig wie in EWF: das Bild deckt Rahmen und Linien darunter nicht ab
        opt.SetBackgroundColor(windows::UI::Color { A: 0, R: 255, G: 255, B: 255 })?;
        let out = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&out, &opt)?.join()?;
        let n = out.Size()? as u32;
        out.Seek(0)?;
        let buf = out.ReadAsync(&Buffer::Create(n)?, n, InputStreamOptions::None)?.join()?;
        let mut bytes = vec![0u8; buf.Length()? as usize];
        DataReader::FromBuffer(&buf)?.ReadBytes(&mut bytes)?;
        Ok(bytes)
    }
}

/// Document info subject of a PDF (kloxy.ai marker), if present.
pub fn pdf_subject(pdf: &[u8]) -> Option<String> {
    let i = find(pdf, b"/Subject (")? + 10;
    let end = pdf[i..].iter().position(|b| *b == b')')?;
    Some(String::from_utf8_lossy(&pdf[i..i + end]).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pdf_round_trip() {
        let r = Raster { w: 3, h: 2, rgba: vec![255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255] };
        let pdf = raster_to_pdf(&r, 30.0, 20.0, "kloxy-logo 1 2 3 4");
        assert_eq!(pdf_raster(&pdf).unwrap(), r);
        assert_eq!(pdf_subject(&pdf).as_deref(), Some("kloxy-logo 1 2 3 4"));
        let png = encode_png(&r);
        assert_eq!(decode_png(&png).unwrap(), r);
    }
}
