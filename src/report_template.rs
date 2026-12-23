//! Editable report templates for the Dashboard PDF / Word export: which sections appear and in what order,
//! the cover title, the company / author lines, an optional logo on every page and the accent colour.
//! Templates are saved in the user settings, so a company template is reused across projects.

use serde::{Deserialize, Serialize};

/// One block of the Dashboard report.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Section {
    /// the key indicators (cards in the PDF, a table in Word)
    Summary,
    Health,
    /// the clash tests overview: status bar and the table of tests
    Clashes,
    Priority,
    Breakdown,
    Issues,
    Checker,
    Models,
    Levels,
    /// each clash test on its own page: groups and every result
    ClashDetails,
    /// one sheet per viewpoint with its image and markups
    Viewpoints,
    /// one sheet per captured clash with its image
    ClashSheets,
}

impl Section {
    /// the standard report, in the order the Dashboard has always used
    pub const ALL: [Section; 12] = [
        Section::Summary,
        Section::Health,
        Section::Clashes,
        Section::Priority,
        Section::Breakdown,
        Section::Issues,
        Section::Checker,
        Section::Models,
        Section::Levels,
        Section::Viewpoints,
        Section::ClashDetails,
        Section::ClashSheets,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Summary => "Key indicators",
            Section::Health => "Model health",
            Section::Clashes => "Clash tests overview",
            Section::Priority => "Priority clashes",
            Section::Breakdown => "Open clashes by responsible / location",
            Section::Issues => "Viewpoints & issues summary",
            Section::Checker => "Model Checker",
            Section::Models => "Models and categories",
            Section::Levels => "Levels",
            Section::ClashDetails => "Clash test details (all results)",
            Section::Viewpoints => "Viewpoint sheets (images, markups)",
            Section::ClashSheets => "Clash sheets (images)",
        }
    }

    /// How many rows / sheets the section has when the template does not say (0 = all of them); None = the section
    /// has no such limit.
    pub fn usual_max(self) -> Option<usize> {
        match self {
            Section::Priority => Some(15),
            Section::Breakdown => Some(10),
            Section::Viewpoints | Section::ClashSheets => Some(60),
            Section::ClashDetails => Some(0),
            _ => None,
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Section::Summary => "Elements, open clashes, issues, health score ...",
            Section::Health => "Score and grade of every model, trend over time",
            Section::Clashes => "All tests by status, one row per test",
            Section::Priority => "The most severe open clashes",
            Section::Breakdown => "Who and where: open clashes per assignee, level and model pair",
            Section::Issues => "Viewpoints by status, priority and assignee",
            Section::Checker => "Rules, checked items and failures",
            Section::Models => "Every model with its size; the categories with the most items",
            Section::Levels => "Level names and elevations",
            Section::ClashDetails => "A page per test: groups and the full list of results",
            Section::Viewpoints => "A table of viewpoints, then a page per viewpoint",
            Section::ClashSheets => "A page per captured clash with the view image",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct SectionItem {
    pub section: Section,
    pub on: bool,
    /// at most this many rows / sheets; None = the usual number (`Section::usual_max`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<usize>,
    /// clash test details: only the results still open
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open_only: bool,
}

impl SectionItem {
    pub fn new(section: Section, on: bool) -> SectionItem {
        SectionItem {
            section,
            on,
            max: None,
            open_only: false,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportTemplate {
    pub name: String,
    /// the big title on the first page
    pub title: String,
    /// the line under the title; empty = "project · date · author"
    pub subtitle: String,
    /// printed in the page header instead of "ManageBIM"
    pub company: String,
    pub prepared_by: String,
    /// a small text in the footer of every page (confidentiality, contract number ...)
    pub footer: String,
    /// JPEG or PNG, shown in the header of every page; empty = no logo
    pub logo_path: String,
    pub accent: [u8; 3],
    pub sections: Vec<SectionItem>,
}

pub const DEFAULT_ACCENT: [u8; 3] = [37, 99, 222];

impl Default for ReportTemplate {
    fn default() -> Self {
        ReportTemplate {
            name: "Standard".into(),
            title: "Project dashboard".into(),
            subtitle: String::new(),
            company: String::new(),
            prepared_by: String::new(),
            footer: String::new(),
            logo_path: String::new(),
            accent: DEFAULT_ACCENT,
            sections: Section::ALL
                .iter()
                .map(|&section| SectionItem::new(section, true))
                .collect(),
        }
    }
}

impl ReportTemplate {
    /// The sections to print, in order. A template saved by an older version (a section missing) or edited
    /// by hand (a section twice) still gives every section exactly once: missing ones are added at the end, off.
    pub fn normalized(&self) -> Vec<SectionItem> {
        let mut out: Vec<SectionItem> = Vec::new();
        for it in &self.sections {
            if !out.iter().any(|o| o.section == it.section) {
                out.push(*it);
            }
        }
        for s in Section::ALL {
            if !out.iter().any(|o| o.section == s) {
                out.push(SectionItem::new(s, false));
            }
        }
        out
    }

    /// The enabled sections in print order.
    pub fn enabled(&self) -> Vec<Section> {
        self.normalized()
            .into_iter()
            .filter(|i| i.on)
            .map(|i| i.section)
            .collect()
    }

    fn item(&self, s: Section) -> Option<&SectionItem> {
        self.sections.iter().find(|i| i.section == s)
    }

    /// The number of rows / sheets asked for this section; None = the usual one.
    pub fn max(&self, s: Section) -> Option<usize> {
        self.item(s).and_then(|i| i.max)
    }

    pub fn open_only(&self, s: Section) -> bool {
        self.item(s).is_some_and(|i| i.open_only)
    }

    /// Moves the section at `from` to position `to` (drag and drop in the editor).
    pub fn move_section(&mut self, from: usize, to: usize) {
        self.sections = self.normalized();
        if from >= self.sections.len() {
            return;
        }
        let it = self.sections.remove(from);
        let to = to.min(self.sections.len());
        self.sections.insert(to, it);
    }

    /// The text under the title.
    pub fn subtitle_for(&self, project: &str, date: &str, author: &str) -> String {
        if !self.subtitle.trim().is_empty() {
            return self.subtitle.trim().to_string();
        }
        let who = if !self.prepared_by.trim().is_empty() {
            self.prepared_by.trim()
        } else if author.is_empty() {
            "ManageBIM"
        } else {
            author
        };
        format!("{project}  -  {date}  -  {who}")
    }

    /// The header text of every page.
    pub fn header_name(&self) -> &str {
        if self.company.trim().is_empty() {
            "ManageBIM"
        } else {
            self.company.trim()
        }
    }

    /// The logo as JPEG (PDF and Word take JPEG directly). None when there is no logo or it cannot be read.
    pub fn logo(&self) -> Option<crate::dashboard::Jpeg> {
        if self.logo_path.trim().is_empty() {
            return None;
        }
        load_logo(self.logo_path.trim()).ok()
    }
}

/// Reads a JPEG or PNG logo and returns it as JPEG (bytes, width, height). PNG transparency is flattened on white.
pub fn load_logo(path: &str) -> Result<crate::dashboard::Jpeg, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read the logo: {e}"))?;
    logo_from_bytes(&bytes)
}

pub fn logo_from_bytes(bytes: &[u8]) -> Result<crate::dashboard::Jpeg, String> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut d = jpeg_decoder::Decoder::new(bytes);
        d.read_info()
            .map_err(|e| format!("the logo is not a valid JPEG: {e}"))?;
        let info = d.info().ok_or("the logo is not a valid JPEG")?;
        // PDF DCTDecode with /DeviceRGB needs a 3-channel JPEG: re-encode greyscale / CMYK ones
        if info.pixel_format == jpeg_decoder::PixelFormat::RGB24 {
            return Ok((bytes.to_vec(), info.width as u32, info.height as u32));
        }
        let px = d
            .decode()
            .map_err(|e| format!("the logo is not a valid JPEG: {e}"))?;
        let rgb: Vec<u8> = match info.pixel_format {
            jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|&g| [g, g, g]).collect(),
            jpeg_decoder::PixelFormat::L16 => {
                px.chunks(2).flat_map(|c| [c[0], c[0], c[0]]).collect()
            }
            jpeg_decoder::PixelFormat::CMYK32 => px
                .chunks(4)
                .flat_map(|c| {
                    let k = 255 - c[3] as u16;
                    [
                        ((255 - c[0] as u16) * k / 255) as u8,
                        ((255 - c[1] as u16) * k / 255) as u8,
                        ((255 - c[2] as u16) * k / 255) as u8,
                    ]
                })
                .collect(),
            jpeg_decoder::PixelFormat::RGB24 => px,
        };
        return encode(&rgb, info.width as u32, info.height as u32);
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::normalize_to_color8());
        let mut r = dec
            .read_info()
            .map_err(|e| format!("the logo is not a valid PNG: {e}"))?;
        let mut buf = vec![0; r.output_buffer_size()];
        let fr = r
            .next_frame(&mut buf)
            .map_err(|e| format!("the logo is not a valid PNG: {e}"))?;
        let (w, h) = (fr.width, fr.height);
        let px = &buf[..fr.buffer_size()];
        let over_white =
            |c: u8, a: u8| ((c as u16 * a as u16 + 255 * (255 - a as u16)) / 255) as u8;
        let rgb: Vec<u8> = match fr.color_type {
            png::ColorType::Rgba => px
                .chunks(4)
                .flat_map(|p| {
                    [
                        over_white(p[0], p[3]),
                        over_white(p[1], p[3]),
                        over_white(p[2], p[3]),
                    ]
                })
                .collect(),
            png::ColorType::Rgb => px.to_vec(),
            png::ColorType::GrayscaleAlpha => px
                .chunks(2)
                .flat_map(|p| {
                    let g = over_white(p[0], p[1]);
                    [g, g, g]
                })
                .collect(),
            png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g]).collect(),
            png::ColorType::Indexed => return Err("unsupported PNG colour type".into()),
        };
        return encode(&rgb, w, h);
    }
    Err("the logo must be a JPEG or PNG image".into())
}

fn encode(rgb: &[u8], w: u32, h: u32) -> Result<crate::dashboard::Jpeg, String> {
    if w == 0 || h == 0 || w > 65535 || h > 65535 {
        return Err("the logo size is not supported".into());
    }
    let mut jpg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpg, 92)
        .encode(rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| format!("cannot convert the logo: {e}"))?;
    Ok((jpg, w, h))
}

/// The logo box (width, height) in points: fits in `max_w` x `max_h`, keeping its proportions.
pub fn fit(w: u32, h: u32, max_w: f32, max_h: f32) -> (f32, f32) {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let k = (max_w / w).min(max_h / h);
    (w * k, h * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_template_prints_every_section_in_the_usual_order() {
        assert_eq!(ReportTemplate::default().enabled(), Section::ALL.to_vec());
    }

    #[test]
    fn an_old_or_hand_edited_template_still_has_every_section_once() {
        let t = ReportTemplate {
            sections: vec![
                SectionItem::new(Section::Models, true),
                SectionItem::new(Section::Models, false),
                SectionItem::new(Section::Summary, true),
            ],
            ..Default::default()
        };
        let n = t.normalized();
        assert_eq!(n.len(), Section::ALL.len());
        assert_eq!(
            n[0],
            SectionItem::new(Section::Models, true)
        );
        assert_eq!(n[1].section, Section::Summary);
        assert_eq!(t.enabled(), vec![Section::Models, Section::Summary]);
    }

    #[test]
    fn dragging_a_section_moves_it_and_keeps_the_others_in_order() {
        let mut t = ReportTemplate::default();
        t.move_section(11, 0);
        assert_eq!(t.enabled()[0], Section::ClashSheets);
        assert_eq!(t.enabled()[1], Section::Summary);
        t.move_section(0, 99);
        assert_eq!(t.enabled(), Section::ALL.to_vec());
        // out of range does nothing
        t.move_section(50, 0);
        assert_eq!(t.enabled(), Section::ALL.to_vec());
    }

    #[test]
    fn a_template_round_trips_and_an_empty_one_gets_the_defaults() {
        let mut t = ReportTemplate {
            name: "Client A".into(),
            company: "Acme".into(),
            accent: [10, 20, 30],
            ..Default::default()
        };
        t.sections[3].on = false;
        let back: ReportTemplate =
            serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(back, t);
        let empty: ReportTemplate = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, ReportTemplate::default());
    }

    #[test]
    fn subtitle_and_header_fall_back_to_the_project_data() {
        let mut t = ReportTemplate::default();
        assert_eq!(
            t.subtitle_for("P", "2026-12-08", ""),
            "P  -  2026-12-08  -  ManageBIM"
        );
        assert_eq!(t.header_name(), "ManageBIM");
        t.prepared_by = "BIM team".into();
        t.company = " Acme ".into();
        assert_eq!(t.subtitle_for("P", "D", "someone"), "P  -  D  -  BIM team");
        assert_eq!(t.header_name(), "Acme");
        t.subtitle = "Weekly coordination #12".into();
        assert_eq!(t.subtitle_for("P", "D", "x"), "Weekly coordination #12");
    }

    #[test]
    fn png_and_jpeg_logos_become_rgb_jpeg() {
        // a 2x1 PNG: red opaque, fully transparent (-> white)
        let mut png_bytes = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png_bytes, 2, 1);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header()
                .unwrap()
                .write_image_data(&[255, 0, 0, 255, 0, 0, 0, 0])
                .unwrap();
        }
        let (jpg, w, h) = logo_from_bytes(&png_bytes).unwrap();
        assert_eq!((w, h), (2, 1));
        assert!(jpg.starts_with(&[0xFF, 0xD8]));
        let px = jpeg_decoder::Decoder::new(&jpg[..]).decode().unwrap();
        assert!(
            px[3] > 200 && px[4] > 200 && px[5] > 200,
            "transparent pixel must be white, got {:?}",
            &px[3..6]
        );
        // an RGB JPEG is kept as it is
        let (again, _, _) = logo_from_bytes(&jpg).unwrap();
        assert_eq!(again, jpg);
        assert!(logo_from_bytes(b"GIF89a").is_err());
    }

    #[test]
    fn the_logo_keeps_its_proportions() {
        assert_eq!(fit(400, 100, 80.0, 24.0), (80.0, 20.0));
        assert_eq!(fit(100, 100, 80.0, 24.0), (24.0, 24.0));
    }

    #[test]
    fn a_section_keeps_its_own_limits() {
        // a template saved before the limits existed
        let mut t: ReportTemplate =
            serde_json::from_str(r#"{"sections":[{"section":"Priority","on":true}]}"#).unwrap();
        assert_eq!(t.max(Section::Priority), None);
        t.sections[0].max = Some(3);
        t.sections = t.normalized();
        t.move_section(0, 5);
        let back: ReportTemplate =
            serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(back.max(Section::Priority), Some(3));
        assert_eq!(back.max(Section::Breakdown), None);
        assert!(!back.open_only(Section::ClashDetails));
    }
}
