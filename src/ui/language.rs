//! Game-owned strings and a fixed-grid bitmap font for the UI.

use super::{font_picture, FONT_SIZE};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// Keys that have no translation in the selected language use the base language,
/// then the key itself. A game can use its existing button text as its keys.
#[derive(Clone, Default)]
pub struct Translations {
    base: String,
    current: String,
    tables: Arc<BTreeMap<String, BTreeMap<String, String>>>,
}

impl Translations {
    pub fn new(base: &str) -> Self {
        Self { base: base.into(), current: base.into(), ..Self::default() }
    }

    /// Add or replace entries. Accepts borrowed pairs or an owned map, e.g. from JSON.
    pub fn add<K: Into<String>, V: Into<String>>(&mut self, language: &str, entries: impl IntoIterator<Item = (K, V)>) {
        let table = Arc::make_mut(&mut self.tables).entry(language.into()).or_default();
        table.extend(entries.into_iter().map(|(key, text)| (key.into(), text.into())));
    }

    pub fn select(&mut self, language: &str) {
        language.clone_into(&mut self.current);
    }

    pub fn language(&self) -> &str {
        &self.current
    }

    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        let lookup = |language: &str| self.tables.get(language)?.get(key).map(String::as_str);
        lookup(&self.current).or_else(|| lookup(&self.base)).unwrap_or(key)
    }
}

const COLUMNS: usize = FONT_SIZE.0 as usize / 6;
const ROW_BYTES: usize = FONT_SIZE.0 as usize * FONT_SIZE.1 as usize;

#[derive(Clone)]
struct Sheet {
    extra: BTreeMap<char, usize>,
    pixels: Vec<u8>,
}

/// The built-in ASCII font plus additional 5 by 7 glyphs. Clones share their
/// picture until edited. Every scalar value occupies one cell, even a fallback.
#[derive(Clone)]
pub struct BitmapFont {
    sheet: Arc<Sheet>,
    fallback: usize,
}

impl Default for BitmapFont {
    fn default() -> Self {
        static ASCII: OnceLock<Arc<Sheet>> = OnceLock::new();
        let sheet = ASCII.get_or_init(|| Arc::new(Sheet { extra: BTreeMap::new(), pixels: font_picture() }));
        Self { sheet: sheet.clone(), fallback: ('?' as usize) - 32 }
    }
}

impl BitmapFont {
    fn index(&self, c: char) -> Option<usize> {
        if (' '..='~').contains(&c) {
            Some(c as usize - 32)
        } else {
            self.sheet.extra.get(&c).copied()
        }
    }

    /// Add or replace a non-ASCII glyph. The seven rows go top to bottom,
    /// with 0b10000 at the left and 0b00001 at the right.
    pub fn insert(&mut self, c: char, rows: [u8; 7]) -> Result<(), String> {
        if c.is_ascii() || c.is_control() || rows.iter().any(|&r| r > 31) {
            return Err(format!("expected a non-ASCII character and seven 5-bit rows for {c:?}"));
        }
        let index = self.index(c).unwrap_or(COLUMNS + self.sheet.extra.len());
        // Keep both dimensions within the default WebGPU texture limit.
        if index / COLUMNS >= 8192 / FONT_SIZE.1 as usize {
            return Err("bitmap font exceeds 8192 rows of pixels".into());
        }
        let sheet = Arc::make_mut(&mut self.sheet);
        sheet.extra.insert(c, index);
        let row = index / COLUMNS;
        if sheet.pixels.len() < (row + 1) * ROW_BYTES {
            sheet.pixels.resize((row + 1) * ROW_BYTES, 0);
        }
        for (y, bits) in rows.iter().enumerate() {
            let start = row * ROW_BYTES + y * FONT_SIZE.0 as usize + index % COLUMNS * 6;
            for x in 0..5 {
                sheet.pixels[start + x] = if bits & (16 >> x) != 0 { 255 } else { 0 };
            }
        }
        Ok(())
    }

    /// Missing characters use this glyph. It must already be in the font.
    pub fn set_fallback(&mut self, c: char) -> Result<(), String> {
        self.fallback = self.index(c).ok_or_else(|| format!("no fallback glyph for {c:?}"))?;
        Ok(())
    }

    pub fn contains(&self, c: char) -> bool {
        self.index(c).is_some()
    }

    pub(super) fn uv(&self, c: char) -> Option<[f32; 4]> {
        let i = self.index(c).unwrap_or(self.fallback);
        (i != 0).then_some([(i % COLUMNS * 6) as f32, (i / COLUMNS * 8) as f32, 5., 7.])
    }

    pub(crate) fn same_sheet(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sheet, &other.sheet)
    }

    pub(crate) fn picture(&self) -> (&[u8], u32, u32) {
        let px = &self.sheet.pixels;
        (px, FONT_SIZE.0, px.len() as u32 / FONT_SIZE.0)
    }
}

/// Turkish additions to the shared ASCII font. Install once with [BitmapFont::insert].
pub const TURKISH_GLYPHS: [(char, [u8; 7]); 12] = [
    ('Ç', [14, 17, 16, 16, 17, 14, 4]),
    ('ç', [0, 0, 14, 16, 17, 14, 4]),
    ('Ğ', [10, 4, 14, 16, 23, 17, 14]),
    ('ğ', [10, 4, 15, 17, 15, 1, 14]),
    ('İ', [4, 0, 14, 4, 4, 4, 14]),
    ('ı', [0, 0, 12, 4, 4, 4, 14]),
    ('Ö', [10, 0, 14, 17, 17, 17, 14]),
    ('ö', [0, 10, 0, 14, 17, 17, 14]),
    ('Ş', [15, 16, 14, 1, 1, 30, 4]),
    ('ş', [0, 0, 15, 28, 3, 30, 4]),
    ('Ü', [10, 0, 17, 17, 17, 17, 14]),
    ('ü', [0, 10, 0, 17, 17, 19, 13]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{fit, width, Did, Item, Menu, Ui, UiInput, WHITE};

    fn turkish() -> BitmapFont {
        let mut font = BitmapFont::default();
        for (c, rows) in TURKISH_GLYPHS {
            font.insert(c, rows).unwrap();
        }
        font
    }

    #[test]
    fn extending_the_sheet_keeps_ascii_and_centres_turkish() {
        let mut ui = Ui { font: turkish(), ..Ui::default() };
        assert_eq!(&ui.font.picture().0[..ROW_BYTES], font_picture());
        assert_eq!(ui.font.uv('A'), Some([198., 0., 5., 7.]));
        assert_eq!(ui.font.uv(' '), None);
        assert_eq!(ui.font.uv('☺'), ui.font.uv('?'));
        assert!(ui.font.set_fallback('☺').is_err());
        ui.font.set_fallback('Ş').unwrap();
        assert_eq!(ui.font.uv('☺'), ui.font.uv('Ş'));
        let sample = "ÇĞİıÖŞÜ";
        ui.clear([200., 80.]);
        ui.centred(8., 2., WHITE, sample);
        assert_eq!(width(sample, 2.), 82.);
        assert_eq!(ui.quads.len(), 14); // seven shadow quads, then the foreground
        let line = &ui.quads[7..];
        assert_eq!(line[0].rect[0], 59.);
        assert_eq!(line[6].rect[0] + line[6].rect[2], 141.);
        for (i, q) in line.iter().enumerate() {
            assert_eq!(q.uv[1], 8.);
            assert!(line[..i].iter().all(|other| other.uv != q.uv));
        }
    }

    #[test]
    fn glyph_edits_are_local_and_can_span_multiple_rows() {
        let mut font = BitmapFont::default();
        assert!(font.insert('A', [8; 7]).is_err());
        assert!(font.insert('è', [32; 7]).is_err());
        for i in 0..=COLUMNS {
            font.insert(char::from_u32(0x0400 + i as u32).unwrap(), [1; 7]).unwrap();
        }
        let last = char::from_u32(0x0400 + COLUMNS as u32).unwrap();
        let copy = font.clone();
        assert!(copy.same_sheet(&font));
        assert_eq!(font.uv(last), Some([0., 16., 5., 7.]));
        font.insert(last, [16; 7]).unwrap();
        assert!(!copy.same_sheet(&font));
        assert_eq!(font.uv(last), copy.uv(last));
        assert_eq!(&copy.picture().0[ROW_BYTES * 2..][..5], &[0, 0, 0, 0, 255]);
        assert_eq!(&font.picture().0[ROW_BYTES * 2..][..5], &[255, 0, 0, 0, 0]);
    }

    #[test]
    fn switching_languages_changes_the_hit_box_and_keeps_actions_and_values() {
        let size = [360., 210.];
        let mut menu = Menu::new("weather", vec![
            Item::Button("go".into()),
            Item::Slider("fog".into(), 0.75),
            Item::Switch("rain".into(), true),
        ]);
        let mut words = Translations::new("en");
        words.add("en", [("weather", "Weather"), ("fog", "Fog"), ("rain", "Rain")]);
        words.add("tr", [("weather", "Hava durumu ayarları"), ("fog", "Sis yoğunluğunu ayarla")]);
        menu.translations = words;
        let en = menu.rows(size);
        menu.translations.select("tr");
        let tr = menu.rows(size);
        assert!(tr[0][2] > en[0][2]);
        assert_eq!(menu.scale(size), 2.);
        assert_eq!(menu.label(0), "go"); // no translation in either language
        assert_eq!(menu.label(2), "Rain"); // fall back to English
        assert_eq!(menu.name(1), "fog");
        let click = UiInput { click: true, pointer: Some([tr[0][0] + 1., tr[0][1] + 2.]), dt: 1.0, ..UiInput::default() };
        assert_eq!(menu.step(&click, size), Some(Did::Took(0)));
        menu.translations.select("en");
        assert_eq!(menu.step(&click, size), None);
        assert!(matches!(menu.items[1], Item::Slider(_, 0.75)));
        assert!(matches!(menu.items[2], Item::Switch(_, true)));
    }

    #[test]
    fn long_labels_fit_without_cutting_utf8_or_covering_the_slider() {
        assert_eq!(fit("İĞçşÜöı", 1., 29.), "İĞ...");
        assert_eq!(fit("ÖĞE", 2., 34.), "ÖĞE");
        assert_eq!(fit("ÖĞE", 1., 4.), "");
        let mut menu = Menu::new("ÖĞE", vec![Item::Slider("fog".into(), 0.25)]);
        menu.translations.add("tr", [("fog", "Sis yoğunluğu ve diğer ayarlar")]);
        menu.translations.select("tr");
        let mut ui = Ui { font: turkish(), ..Default::default() };
        ui.clear([190., 140.]);
        menu.step(&UiInput { dt: 1., ..UiInput::default() }, ui.size);
        menu.draw(&mut ui);
        let row = menu.rows(ui.size)[0];
        let track = Menu::track(&row);
        let quads = ui.quads.iter().filter(|q| q.uv[2] > 0.0 && q.rect[1] >= row[1] && q.rect[0] < track + 80.);
        assert!(quads.clone().count() > 2);
        assert!(quads.into_iter().all(|q| q.rect[0] + q.rect[2] < track));
    }

    #[test]
    #[ignore] // needs a GPU
    fn replacing_the_font_updates_picture_and_sharp_hud() {
        use crate::{app, assets, scene::{Camera, Scene}};
        use std::path::Path;
        let assets = assets::load(Path::new("assets"), None).unwrap();
        let mut renderer = app::headless(&assets, (128, 48)).unwrap();
        let view = [128., 48.];
        let scene = Scene::new(Vec::new(), view, None, Default::default());
        let cam = Camera { center: [64., 24.], angle: 0., view, squash: 1., shake: [0.; 2] };
        let globals = app::globals(&assets, &scene, &cam, false, false);
        let mut ui = Ui::default();
        // Create the HUD first to exercise both existing bind groups.
        ui.clear(view);
        ui.text(2., 2., 1., WHITE, "A");
        renderer.set_hud(&ui.quads, view);
        ui.font = turkish();
        for row in [31, 16] {
            ui.font.insert('◇', [row; 7]).unwrap();
            ui.font.set_fallback('◇').unwrap();
            renderer.set_font(&ui.font);
            ui.clear(view);
            ui.rect(0., 0., 128., 48., [0, 0, 0, 255]);
            ui.text(0., 0., 1., WHITE, "•ÇĞİıÖŞÜ");
            renderer.set_ui(&ui.quads);
            ui.clear([256., 96.]);
            ui.text(0., 32., 1., WHITE, "•ÇĞİıÖŞÜ");
            renderer.set_hud(&ui.quads, ui.size);
            renderer.draw(&globals, &[], &[], &[], None);
            let picture = renderer.read_picture();
            let (screen, w, _) = renderer.read_screen(2);
            for (i, c) in "•ÇĞİıÖŞÜ".chars().enumerate() {
                let rows = TURKISH_GLYPHS.iter().find(|(k, _)| *k == c).map_or([row; 7], |(_, r)| *r);
                for (y, bits) in rows.iter().enumerate() {
                    for x in 0..5 {
                        let expected = if bits & (16 >> x) != 0 { WHITE[0] } else { 0 };
                        let p = i * 6 + x;
                        assert_eq!(picture[(y * 128 + p) * 4], expected);
                        assert_eq!(screen[((y + 32) * w as usize + p) * 4], expected);
                    }
                }
            }
        }
    }
}
