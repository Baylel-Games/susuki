//! A live menu in two languages, using the same button names for both.
use super::*;
use ui::{BitmapFont, Did, Item, Menu, Translations, TURKISH_GLYPHS};

struct Language {
    font: BitmapFont,
    menu: Menu,
    focus: [f32; 2],
    sharp: bool,
    frame: u32,
    english_seen: bool,
}

impl Language {
    fn weather(&self, scene: &mut Scene) {
        if let Item::Switch(_, rain) = self.menu.items[1] {
            scene.weather.rain = if rain { 0.8 } else { 0.0 };
        }
        if let Item::Slider(_, fog) = self.menu.items[2] {
            scene.weather.fog = fog;
        }
    }
}

impl Play for Language {
    fn update(&mut self, scene: &mut Scene, _: &Assets, _: &Keys, _: f32, _: f32) {
        self.weather(scene);
    }

    fn auto(&mut self, scene: &mut Scene, _: &Assets, _: f32, _: f32) {
        self.frame += 1;
        self.weather(scene);
    }

    fn done(&self) -> bool {
        self.frame >= 150
    }

    fn report(&self, cut: bool) -> bool {
        if cut {
            return true;
        }
        let ok = self.english_seen && self.menu.label(1) == "Yağmur" && self.menu.name(1) == "rain";
        println!("{}  Turkish to English and back, same menu actions", if ok { "PASS" } else { "FAIL" });
        ok
    }

    fn focus(&self) -> [f32; 2] {
        self.focus
    }

    fn hud_scale(&self, window: [f32; 2], _: f32) -> Option<f32> {
        self.sharp.then(|| (window[1] / 270.0).floor().max(1.0))
    }

    fn ui(&mut self, ui: &mut Ui, input: &UiInput) -> Ask {
        ui.font = self.font.clone();
        let mut input = *input;
        // The script activates the first button twice. In a window the player chooses.
        input.accept |= matches!(self.frame, 61 | 121);
        if self.menu.step(&input, ui.size) == Some(Did::Took(0)) {
            let tr = &mut self.menu.translations;
            tr.select(if tr.language() == "tr" { "en" } else { "tr" });
        }
        self.english_seen |= self.menu.label(1) == "Rain";

        let [w, h] = ui.size;
        let pw = (w - 8.0).clamp(0.0, 316.0);
        let left = ((w - pw) * 0.5).floor();
        let top = (h * 0.5).floor() - 92.0;
        ui.dim(0.26);
        ui.panel(left, top, pw, 184.0);
        ui.rect(left + 1.0, top + 1.0, pw - 2.0, 1.0, ui::GOLD);
        self.menu.draw(ui);
        let hint = ui::fit(self.menu.translations.get("hint"), 1.0, pw - 8.0);
        ui.centred(top + 149.0, 1.0, ui::DIM, &hint);
        // The font does not contain a bullet. Both languages show the fallback diamond here.
        ui.centred(top + 14.0, if pw >= 208.0 { 2.0 } else { 1.0 }, ui::TEAL, "ÇĞİıÖŞÜ • çğiIöşü");
        Ask::Nothing
    }
}

pub fn build(args: &Args, assets: &Assets) -> Result<Setup, String> {
    let mut font = BitmapFont::default();
    for (c, rows) in TURKISH_GLYPHS {
        font.insert(c, rows)?;
    }
    font.insert('◇', [0, 4, 10, 17, 10, 4, 0])?;
    font.set_fallback('◇')?;
    let mut words = Translations::new("en");
    words.add("en", [
        ("title", "WEATHER"),
        ("language", "Switch language  /  Türkçe"),
        ("rain", "Rain"),
        ("fog", "Fog density"),
        ("hint", "Use the arrows and Enter or click a row"),
    ]);
    words.add("tr", [
        ("title", "HAVA DURUMU"),
        ("language", "Dili değiştir  /  English"),
        ("rain", "Yağmur"),
        ("fog", "Sis yoğunluğu"),
        ("On", "Açık"),
        ("Off", "Kapalı"),
        ("hint", "Ok tuşları ve Enter ile seç ya da tıkla"),
    ]);
    words.select("tr");
    let mut menu = Menu::new("title", vec![
        Item::Button("language".into()),
        Item::Switch("rain".into(), false),
        Item::Slider("fog".into(), 0.15),
    ]);
    menu.translations = words;
    let mut scene = Level::load(Path::new("levels/tiles.json"))?.scene(assets)?;
    scene.day = Some(0.77);
    let play = Language {
        menu,
        font,
        focus: scene.focus,
        sharp: args.ui.as_deref() == Some("sharp"),
        frame: 0,
        english_seen: false,
    };
    Ok(Setup { play: Some(Box::new(play)), size: Some((560, 315)), ..Setup::new(scene) })
}
