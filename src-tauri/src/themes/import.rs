type Rgb = [u8; 3];

pub(crate) fn is_dark(c: Rgb) -> bool {
    (0.2126 * c[0] as f64 + 0.7152 * c[1] as f64 + 0.0722 * c[2] as f64) / 255.0 < 0.5
}

pub(crate) fn hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_matches(['"', '\'']);
    let s = s.strip_prefix('#').or_else(|| s.strip_prefix("0x")).unwrap_or(s);
    if s.len() == 3 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        let d = |i: usize| u8::from_str_radix(&s[i..=i], 16).ok().map(|v| v * 17);
        return Some([d(0)?, d(1)?, d(2)?]);
    }
    if s.len() < 6 || !s.is_char_boundary(6) {
        return None;
    }
    let ch = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some([ch(0)?, ch(2)?, ch(4)?])
}

#[derive(Default)]
struct Palette {
    bg: Option<Rgb>,
    fg: Option<Rgb>,
    sel: Option<Rgb>,
    cursor: Option<Rgb>,
    green: Option<Rgb>,
    blue: Option<Rgb>,
}

fn palette_of(text: &str) -> Palette {
    let mut p = Palette::default();
    if text.contains("<plist") {
        let real = |block: &str, k: &str| -> Option<u8> {
            let v = block.split(&format!("<key>{k} Component</key>")).nth(1)?.split("<real>").nth(1)?.split("</real>").next()?;
            Some((v.trim().parse::<f64>().ok()?.clamp(0.0, 1.0) * 255.0).round() as u8)
        };
        let color = |name: &str| -> Option<Rgb> {
            let block = text.split(&format!("<key>{name}</key>")).nth(1)?.split("</dict>").next()?;
            Some([real(block, "Red")?, real(block, "Green")?, real(block, "Blue")?])
        };
        (p.bg, p.fg, p.sel, p.cursor, p.green, p.blue) =
            (color("Background Color"), color("Foreground Color"), color("Selection Color"), color("Cursor Color"), color("Ansi 2 Color"), color("Ansi 4 Color"));
    } else if text.trim_start().starts_with('{') {
        let clean: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let clean = clean.split(',').enumerate().fold(String::new(), |mut out, (i, part)| {
            if i > 0 && !part.trim_start().starts_with(['}', ']']) {
                out.push(',');
            }
            out.push_str(part);
            out
        });
        let v: serde_json::Value = serde_json::from_str(&clean).unwrap_or_default();
        let c = |keys: &[&str]| keys.iter().find_map(|k| v["colors"][*k].as_str().and_then(hex));
        p.bg = c(&["terminal.background", "editor.background"]);
        p.fg = c(&["terminal.foreground", "editor.foreground"]);
        p.sel = c(&["terminal.selectionBackground", "editor.selectionBackground"]);
        p.cursor = c(&["terminalCursor.foreground", "editorCursor.foreground"]);
        p.green = c(&["terminal.ansiGreen"]);
        p.blue = c(&["terminal.ansiBlue"]);
    } else {
        let mut section = String::new();
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                section = line.trim_matches(['[', ']']).to_string();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let slot = match (section.as_str(), k) {
                ("" | "colors.primary", "background") => &mut p.bg,
                ("" | "colors.primary", "foreground") => &mut p.fg,
                ("", "selection-background") | ("colors.selection", "background") => &mut p.sel,
                ("", "cursor-color") | ("colors.cursor", "cursor") => &mut p.cursor,
                ("colors.normal", "green") => &mut p.green,
                ("colors.normal", "blue") => &mut p.blue,
                ("", "palette") => match v.split_once('=') {
                    Some(("2", c)) if p.green.is_none() => { p.green = hex(c); continue }
                    Some(("4", c)) if p.blue.is_none() => { p.blue = hex(c); continue }
                    _ => continue,
                },
                _ => continue,
            };
            if slot.is_none() {
                *slot = hex(v);
            }
        }
    }
    p
}

pub fn theme_from(name: &str, text: &str) -> Option<String> {
    let p = palette_of(text);
    let (bg, fg) = (p.bg?, p.fg?);
    let mix = |a: Rgb, b: Rgb, t: f64| -> String {
        let c = |i: usize| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * t).round() as u8;
        format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
    };
    let h = |c: Rgb| mix(c, c, 0.0);
    let dark = is_dark(bg);
    let accent = p.blue.or(p.cursor).unwrap_or(fg);
    let sel = mix(bg, fg, 0.12);
    Some(format!(
        "/* {name}, imported. */\n:root {{\n  color-scheme: {};\n  --bg: {}; --side: {}; --line: {}; --text: {}; --dim: {};\n  --soft: {}; --sel: {}; --accent: {}; --onaccent: {}; --ok: {}; --shade: {};\n  --term-sel: {};\n}}\n",
        if dark { "dark" } else { "light" },
        h(bg), mix(bg, fg, 0.04), mix(bg, fg, 0.16), h(fg), mix(fg, bg, 0.45),
        mix(bg, fg, 0.07), sel, h(accent), h(bg), h(p.green.unwrap_or(accent)),
        if dark { "rgba(0, 0, 0, 0.6)" } else { "rgba(0, 0, 0, 0.25)" },
        p.sel.map(h).unwrap_or_else(|| sel.clone()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colors_parse_short_long_and_prefixed_and_tell_dark_from_light() {
        assert_eq!(hex("#fff"), Some([255, 255, 255]));
        assert_eq!(hex("0x1e1e2e"), Some([0x1e, 0x1e, 0x2e]));
        assert_eq!(hex("\"#336699ff\""), Some([0x33, 0x66, 0x99]));
        assert_eq!(hex("#12345"), None);
        assert_eq!(hex("#zzzzzz"), None);
        assert!(is_dark([0x1e, 0x1e, 0x2e]));
        assert!(!is_dark([0xf5, 0xf5, 0xf7]));
        assert!(is_dark([127, 127, 127]) && !is_dark([128, 128, 128]));
    }


    fn has_all(css: &str, want: &[&str]) {
        for w in want {
            assert!(css.contains(w), "missing {w} in\n{css}");
        }
    }

    #[test]
    fn theme_from_iterm() {
        let c = |name: &str, r: &str, g: &str, b: &str| format!("<key>{name}</key>\n<dict>\n<key>Blue Component</key><real>{b}</real>\n<key>Green Component</key><real>{g}</real>\n<key>Red Component</key><real>{r}</real>\n</dict>\n");
        let plist = format!("<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n{}{}{}{}</dict>\n</plist>",
            c("Ansi 2 Color", "0", "1", "0"), c("Ansi 4 Color", "0", "0", "1"), c("Background Color", "0.2", "0.2", "0.2"), c("Foreground Color", "1", "1", "1"));
        has_all(&theme_from("alpha", &plist).unwrap(), &["--bg: #333333", "--text: #ffffff", "--accent: #0000ff", "--ok: #00ff00", "color-scheme: dark"]);
    }

    #[test]
    fn theme_from_ghostty() {
        let t = "background = 1e1e2e\nforeground = cdd6f4\npalette = 2=#a6e3a1\npalette = 4=#89b4fa\nselection-background = 45475a\n";
        has_all(&theme_from("beta", t).unwrap(), &["--bg: #1e1e2e", "--text: #cdd6f4", "--accent: #89b4fa", "--ok: #a6e3a1", "--term-sel: #45475a", "color-scheme: dark"]);
    }

    #[test]
    fn theme_from_alacritty() {
        let t = "[colors.primary]\nbackground = \"#282c34\"\nforeground = \"#abb2bf\"\n[colors.normal]\ngreen = \"#98c379\"\nblue = \"#61afef\"\n[colors.bright]\ngreen = \"#ffffff\"\n";
        has_all(&theme_from("gamma", t).unwrap(), &["--bg: #282c34", "--text: #abb2bf", "--accent: #61afef", "--ok: #98c379"]);
    }

    #[test]
    fn theme_from_vscode() {
        let t = r##"{"name": "x", "colors": {"editor.background": "#ffffff", "terminal.background": "#1f1f1f", "terminal.foreground": "#ccccccff", "terminal.ansiGreen": "#0dbc79", "terminal.ansiBlue": "#2472c8", "terminal.selectionBackground": "#264f78"}}"##;
        has_all(&theme_from("delta", t).unwrap(), &["--bg: #1f1f1f", "--text: #cccccc", "--accent: #2472c8", "--ok: #0dbc79", "--term-sel: #264f78"]);
        let editor_only = r##"{"colors": {"editor.background": "#fafafa", "editor.foreground": "#111111"}}"##;
        has_all(&theme_from("epsilon", editor_only).unwrap(), &["--bg: #fafafa", "--text: #111111", "color-scheme: light"]);
    }

    #[test]
    fn theme_without_selection_still_complete() {
        let css = theme_from("zeta", "background = ffffff\nforeground = 000000\n").unwrap();
        has_all(&css, &["color-scheme: light", "--bg:", "--side:", "--line:", "--text:", "--dim:", "--soft:", "--sel:", "--accent:", "--onaccent:", "--ok:", "--shade:", "--term-sel:"]);
        assert_eq!(theme_from("x", "hello"), None);
    }

    #[test]
    fn themes_with_short_hex_and_trailing_commas() {
        assert_eq!(hex("#fff"), Some([255, 255, 255]));
        assert_eq!(hex("#0a0"), Some([0, 170, 0]));
        assert!(theme_from("x", "background = #000\nforeground = #fff\n").is_some());
        let jsonc = "{\n  // dark\n  \"colors\": {\n    \"editor.background\": \"#101010\",\n    \"editor.foreground\": \"#eeeeee\",\n  },\n}";
        assert!(theme_from("x", jsonc).is_some());
    }

}
