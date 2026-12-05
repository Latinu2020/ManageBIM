//! Export the application icon (the one embedded in the .exe / .ico) as a PNG,
//! so the README can show the real program icon instead of an older placeholder.
//! Run: cargo run --release --bin export_icon -- docs/images/managebim-icon.png
use std::path::PathBuf;

include!("../../tools/util/icon_gen.rs");

fn main() {
    let path = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "docs/images/managebim-icon.png".into()));
    let n = 256u32;
    let rgba = icon_rgba(n);
    let raw = rgba.clone();
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, n, n);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("PNG header");
        w.write_image_data(&raw).expect("PNG data");
    }
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).ok();
    }
    std::fs::write(&path, &out).expect("write icon");
    println!("wrote {} ({} bytes)", path.display(), out.len());
}
