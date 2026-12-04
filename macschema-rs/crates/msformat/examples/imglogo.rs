//! Picture logo on all pages: imglogo <project.ewf> [logo.png]  (without png: generated test logo)
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let png = match a.get(2) {
        Some(f) => std::fs::read(f).unwrap(),
        None => {
            let (w, h) = (240u32, 80u32);
            let mut rgba = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let ring = ((x as i32 - 40).pow(2) + (y as i32 - 40).pow(2)) < 1300;
                    let bar = x > 90 && (y % 26) < 16;
                    let c = if ring {
                        [0, 90, 170, 255]
                    } else if bar {
                        [220, 60, 30, 255]
                    } else {
                        [0, 0, 0, 0]
                    };
                    rgba.extend_from_slice(&c);
                }
            }
            msformat::image::encode_png(&msformat::image::Raster { w, h, rgba })
        }
    };
    let mut s = msformat::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let n = s.set_image_logo(&png).unwrap();
    s.save().unwrap();
    println!("{n} Blätter mit Bild-Logo");
}
