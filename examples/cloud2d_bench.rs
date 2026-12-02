//! Slices a scan at a few heights and extracts the contour lines like the 2D section does:
//! `cargo run --release --example cloud2d_bench -- scan.laz [slab_cm] [tol_cm]`
//! Prints, per height, the cells, the lines found, their total length and the time.
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("path to a LAS / LAZ file");
    let slab_cm: f64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let tol_cm: f32 = std::env::args().nth(3).and_then(|s| s.parse().ok()).unwrap_or(3.0);
    let t = Instant::now();
    let (_raw, cloud) = bimrust::e57::read_las(&path, &|_, _| {}).expect("read");
    println!("read in {:.1}s: {} points", t.elapsed().as_secs_f64(), cloud.pos.len());
    // the z range of the points (the scan is already in local coordinates)
    let (mut zmin, mut zmax) = (f32::MAX, f32::MIN);
    for p in &cloud.pos {
        zmin = zmin.min(p[2]);
        zmax = zmax.max(p[2]);
    }
    println!("z from {zmin:.2} to {zmax:.2} m");
    let opts = bimrust::cloud2d::Opts::from_settings(tol_cm, 2);
    for k in 1..=5 {
        let z = zmin + (zmax - zmin) * k as f32 / 6.0;
        let half = (slab_cm / 200.0) as f32;
        let t = Instant::now();
        let mut grid = bimrust::cloud2d::Grid::new(0.01);
        for p in &cloud.pos {
            if (p[2] - z).abs() <= half {
                grid.add([p[0] as f64, p[1] as f64]);
            }
        }
        let tg = t.elapsed().as_secs_f64();
        println!("   cells with >=1 / >=2 / >=3 points: {} / {} / {}", grid.centroids(1).len(), grid.centroids(2).len(), grid.centroids(3).len());
        let t = Instant::now();
        let d = bimrust::cloud2d::draw(&grid, &opts, true, true, 400_000);
        let len: f64 = d.lines.iter().map(|l| ((l[2] - l[0]).powi(2) + (l[3] - l[1]).powi(2)).sqrt()).sum();
        if let Some(out) = std::env::args().nth(4) {
            if !d.lines.is_empty() && !std::path::Path::new(&out).exists() {
                picture(&out, &d);
            }
        }
        println!(
            "z = {z:6.2} m  slab {slab_cm} cm: {:>8} cells, {:>5} dots, {:>4} lines, {:>7.1} m of line   grid {tg:.2}s  lines {:.2}s",
            grid.len(),
            d.dots.len(),
            d.lines.len(),
            len,
            t.elapsed().as_secs_f64()
        );
    }
}

/// a PNG of the dots (grey) and the lines (blue) to look at the result
fn picture(path: &str, d: &bimrust::cloud2d::Drawing) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in &d.dots {
        x0 = x0.min(p[0]);
        y0 = y0.min(p[1]);
        x1 = x1.max(p[0]);
        y1 = y1.max(p[1]);
    }
    let w = 1800usize;
    let sc = (w as f64 - 20.0) / (x1 - x0).max(1e-6);
    let h = (((y1 - y0) * sc) as usize + 20).min(3000);
    let mut img = vec![255u8; w * h * 3];
    let mut put = |x: f64, y: f64, c: [u8; 3]| {
        let (px, py) = (((x - x0) * sc) as i64 + 10, h as i64 - 10 - ((y - y0) * sc) as i64);
        if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
            let i = (py as usize * w + px as usize) * 3;
            img[i..i + 3].copy_from_slice(&c);
        }
    };
    for p in &d.dots {
        put(p[0], p[1], [190, 190, 190]);
    }
    for l in &d.lines {
        let n = (((l[2] - l[0]).hypot(l[3] - l[1])) * sc * 2.0) as usize + 2;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            for (dx, dy) in [(0.0, 0.0), (1.0 / sc, 0.0), (0.0, 1.0 / sc)] {
                put(l[0] + (l[2] - l[0]) * t + dx, l[1] + (l[3] - l[1]) * t + dy, [20, 90, 200]);
            }
        }
    }
    let f = std::fs::File::create(path).expect("png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&img).unwrap();
}
