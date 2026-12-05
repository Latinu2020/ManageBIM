//! icon_png: writes the ManageBIM icon (tools/icon_gen.rs - the same drawing as the exe, the
//! installer and the window) as PNG files, for the add-in ribbons:
//!
//!   cargo run --example icon_png -- <folder> [16 32 64 ...]
//!
//! -> <folder>/managebim16.png, managebim32.png, ...
include!("../tools/util/icon_gen.rs");

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| ".".into()));
    let mut sizes: Vec<u32> = args.filter_map(|a| a.parse().ok()).collect();
    if sizes.is_empty() {
        sizes = vec![16, 32, 64];
    }
    std::fs::create_dir_all(&dir).expect("output folder");
    for n in sizes {
        let path = dir.join(format!("managebim{n}.png"));
        let f = std::io::BufWriter::new(std::fs::File::create(&path).expect("create png"));
        let mut enc = png::Encoder::new(f, n, n);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .and_then(|mut w| w.write_image_data(&icon_rgba(n)))
            .expect("write png");
        println!("{}", path.display());
    }
}
