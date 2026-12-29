# Localised menus and bitmap text

The [language scene](../examples/lab/language.rs) starts in Turkish. Choose the first row with Enter or a click to switch languages. Use the other rows to change rain and fog. A diamond in the alphabet sample shows the configured fallback for a missing bullet.

## Strings

Use stable keys as the heading and item names. The original strings in an existing game can also serve as keys.

```rust
use susuki::ui::{Menu, Translations};

let mut menu = Menu::list("options", &["resume", "quit"]);
let mut words = Translations::new("en");
words.add("en", [("options", "Options"), ("resume", "Resume"), ("quit", "Quit")]);
words.add("tr", [("options", "Ayarlar"), ("resume", "Devam et"), ("quit", "Çık")]);
words.select("tr");
menu.translations = words;

assert_eq!(menu.name(1), "quit");
assert_eq!(menu.label(1), "Çık");
```

Call `menu.translations.select("en")` to switch back. Selection, slider values and switches stay in place. `Menu::step` and `Menu::draw` measure translated strings for the same row bounds. Include the keys `On` and `Off` to translate switch states. A missing key falls back to the base language, then to the key itself. The game chooses its language codes and stores the player's preference.

`Translations::add` also accepts an owned map of strings, such as a flat JSON object decoded with `serde_json`. Include the source with `include_str!` or use `susuki::files` if it is in your game's pack. Cloning the table shares the strings. Each clone keeps its own language selection.

For custom labels, look up the text first. Use `ui::width(text, scale)` to measure the line, `ui::key_width(text)` for a key prompt, or `ui::fit(text, scale, available_width)` to shorten a line with dots. These functions count characters, so a UTF-8 letter occupies exactly one cell.

## Font

Prepare the font once, for example in your game's setup function.

```rust
use susuki::ui::{BitmapFont, TURKISH_GLYPHS};

fn make_font() -> Result<BitmapFont, String> {
    let mut font = BitmapFont::default();
    for (letter, rows) in TURKISH_GLYPHS {
        font.insert(letter, rows)?;
    }
    font.insert('◇', [0, 4, 10, 17, 10, 4, 0])?;
    font.set_fallback('◇')?;
    Ok(font)
}
```

At the start of `Play::ui`, set `ui.font = self.font.clone();` before drawing the menu. The clone shares its pixel data and the renderer uploads only a changed sheet. `Ui::clear` and `Ui::clear_screen` preserve the font. A game with its own render loop calls `renderer.set_font(&ui.font)` before `set_ui` or `set_hud`. Both draw paths use the same font for the frame.

Each added glyph has seven rows of five bits. The top row comes first and bit 4 is the leftmost pixel. The original ASCII row and `ui::font_picture()` stay unchanged. Unsupported characters use `?` unless you choose another glyph with `set_fallback`. Use precomposed characters like `Ö`. The fixed grid draws one cell per Unicode scalar in order, without combining marks, shaping or bidirectional layout.

## Checks

```
cargo test --release --lib ui::language
cargo test --release --lib -- --ignored replacing_the_font
cargo run --release --example lab -- --bench --scene language --shot out/turkish.png --shot-frame 30
cargo run --release --example lab -- --bench --scene language --ui sharp --shot out/english.png --shot-frame 90
```

The second check uses a GPU to compare individual glyph pixels on the picture and window-sized HUD. The scripted scene switches to English at frame 61 and back to Turkish at frame 121.
