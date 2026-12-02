//! command_icons: the ribbon icons of the add-ins - one white vector glyph (Phosphor, the same
//! icon font as the application) on the ManageBIM blue tile, 16 and 32 px:
//!
//!   cargo run --example command_icons -- <folder>
//!
//! -> <folder>/mb_<name>_16.png and mb_<name>_32.png for every command below.
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use egui_phosphor::regular as P;

/// (file name, glyph): the commands of the Navisworks ribbon tab and the AutoCAD / Plant 3D panel
const ICONS: [(&str, &str); 14] = [
    ("send", P::PAPER_PLANE_TILT),
    ("sendsel", P::SELECTION_PLUS),
    ("export", P::EXPORT),
    ("issues", P::WARNING_CIRCLE),
    ("issuesback", P::ARROW_BEND_UP_LEFT),
    ("coordination", P::CUBE_TRANSPARENT),
    ("levels", P::STACK),
    ("walk", P::PERSON_SIMPLE_WALK),
    ("livelink", P::LINK),
    ("zoom", P::MAGNIFYING_GLASS_PLUS),
    ("hub", P::SQUARES_FOUR),
    // AutoCAD / Plant 3D: the ManageBIM reference (attach / reload / detach)
    ("ref_attach", P::FILE_PLUS),
    ("ref_reload", P::ARROWS_CLOCKWISE),
    ("ref_detach", P::MINUS_SQUARE),
];

/// rounded-square tile with a top-to-bottom blue gradient, then the glyph in white
fn render(glyph: &str, n: u32, font: &FontRef) -> Vec<u8> {
    let nf = n as f32;
    let mut rgba = vec![0u8; (n * n * 4) as usize];
    // the tile: 4x supersampled coverage of a rounded rectangle
    let (inset, radius) = (nf * 0.03, nf * 0.22);
    let ss = 4;
    for y in 0..n {
        for x in 0..n {
            let mut cov = 0.0f32;
            for sy in 0..ss {
                for sx in 0..ss {
                    let px = x as f32 + (sx as f32 + 0.5) / ss as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / ss as f32;
                    let (cx, cy) = (
                        (px - nf / 2.0).abs() - (nf / 2.0 - inset - radius),
                        (py - nf / 2.0).abs() - (nf / 2.0 - inset - radius),
                    );
                    let d = (cx.max(0.0).powi(2) + cy.max(0.0).powi(2)).sqrt()
                        + cx.max(cy).min(0.0)
                        - radius;
                    if d <= 0.0 {
                        cov += 1.0;
                    }
                }
            }
            let a = cov / (ss * ss) as f32;
            let t = y as f32 / nf;
            let (r, g, b) = (
                59.0 + (37.0 - 59.0) * t,
                130.0 + (99.0 - 130.0) * t,
                246.0 + (222.0 - 246.0) * t,
            );
            let i = ((y * n + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[r as u8, g as u8, b as u8, (a * 255.0).round() as u8]);
        }
    }
    // the glyph, centred, about 66 % of the tile
    let ch = glyph.chars().next().unwrap_or(' ');
    let scale = PxScale::from(nf * 0.70);
    let sf = font.as_scaled(scale);
    let gid = font.glyph_id(ch);
    let g = gid.with_scale_and_position(scale, ab_glyph::point(0.0, 0.0));
    if let Some(outline) = font.outline_glyph(g) {
        let bb = outline.px_bounds();
        let (ox, oy) = (
            (nf - bb.width()) / 2.0 - bb.min.x,
            (nf - bb.height()) / 2.0 - bb.min.y,
        );
        let _ = sf.ascent();
        outline.draw(|gx, gy, c| {
            let (x, y) = (
                (gx as f32 + bb.min.x + ox).round() as i32,
                (gy as f32 + bb.min.y + oy).round() as i32,
            );
            if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 {
                return;
            }
            let i = ((y as u32 * n + x as u32) * 4) as usize;
            let c = c.clamp(0.0, 1.0);
            for k in 0..3 {
                rgba[i + k] = (rgba[i + k] as f32 * (1.0 - c) + 255.0 * c).round() as u8;
            }
        });
    }
    rgba
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&dir).expect("output folder");
    let font = FontRef::try_from_slice(egui_phosphor::Variant::Regular.font_bytes())
        .expect("Phosphor font");
    for (name, glyph) in ICONS {
        for n in [16u32, 32] {
            let path = dir.join(format!("mb_{name}_{n}.png"));
            let f = std::io::BufWriter::new(std::fs::File::create(&path).expect("create png"));
            let mut enc = png::Encoder::new(f, n, n);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()
                .and_then(|mut w| w.write_image_data(&render(glyph, n, &font)))
                .expect("write png");
            println!("{}", path.display());
        }
    }
}
