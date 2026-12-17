//! Write the company sheet form (band, paths 1-8) as an `.ewp` file.
//! `cargo run -p kxcore --example formtausch -- <output.ewp>`
use kxadapter::ewf::form_bytes as bytes;
use kxsdk::api::standard::forms::{Division, FormSpec, TitleStyle};
use std::path::PathBuf;

fn main() {
    let ewp = PathBuf::from(std::env::args().nth(1).expect("output .ewp"));
    let spec = FormSpec { title: TitleStyle::Band, division: Division::Eight };
    std::fs::write(&ewp, bytes(spec)).unwrap();
    eprintln!("{}", ewp.display());
}
