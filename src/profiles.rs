//! A palette outside neosh: the terminal profiles setup offers (NSH-94),
//! drawn from the palette chosen (`brush_interactive::theme`).

use brush_interactive::theme::{Palette, Rgb, shared};

/// NSH-94: the terminals neosh has a profile for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    /// macOS's Terminal.
    Apple,
    /// iTerm2.
    ITerm,
    /// Ghostty.
    Ghostty,
}

/// NSH-94: which terminal this is: `TERM_PROGRAM`, or inside tmux, which
/// hides it, the terminal tmux's client says it is (`client_termtype`, as
/// `ghostty 1.4.0`), else the app that started tmux (`__CFBundleIdentifier`,
/// `LC_TERMINAL`). `None` when it cannot be told.
pub fn detect(var: impl Fn(&str) -> Option<String>, tmux_client: impl FnOnce() -> Option<String>) -> Option<Terminal> {
    match var("TERM_PROGRAM").as_deref() {
        Some("Apple_Terminal") => return Some(Terminal::Apple),
        Some("iTerm.app") => return Some(Terminal::ITerm),
        Some("ghostty") => return Some(Terminal::Ghostty),
        Some("tmux") => {}
        _ if var("TMUX").is_some() => {}
        _ => return None,
    }
    let client = tmux_client().unwrap_or_default().to_lowercase();
    if client.contains("ghostty") {
        return Some(Terminal::Ghostty);
    }
    if client.contains("iterm") || var("LC_TERMINAL").is_some_and(|t| t == "iTerm2") {
        return Some(Terminal::ITerm);
    }
    match var("__CFBundleIdentifier").as_deref() {
        Some("com.apple.Terminal") => Some(Terminal::Apple),
        Some("com.googlecode.iterm2") => Some(Terminal::ITerm),
        Some("com.mitchellh.ghostty") => Some(Terminal::Ghostty),
        _ => None,
    }
}

/// NSH-94: the 16 colours' names in a Terminal profile.
const APPLE_ANSI: [&str; 16] = [
    "ANSIBlackColor",
    "ANSIRedColor",
    "ANSIGreenColor",
    "ANSIYellowColor",
    "ANSIBlueColor",
    "ANSIMagentaColor",
    "ANSICyanColor",
    "ANSIWhiteColor",
    "ANSIBrightBlackColor",
    "ANSIBrightRedColor",
    "ANSIBrightGreenColor",
    "ANSIBrightYellowColor",
    "ANSIBrightBlueColor",
    "ANSIBrightMagentaColor",
    "ANSIBrightCyanColor",
    "ANSIBrightWhiteColor",
];

/// Each colour of a profile: background, text, bold text, cursor, the
/// text under it, selection, and the 16, as the terminals name them.
fn colors(p: &Palette) -> Vec<(&'static str, Rgb)> {
    let mut all = vec![
        ("background", shared::BACKGROUND),
        ("foreground", shared::FOREGROUND),
        ("bold", shared::FOREGROUND),
        // navi's colour: the signature, where you type.
        ("cursor", p.navi),
        ("cursor-text", shared::BACKGROUND),
        ("selection", shared::SELECTION),
        ("selection-text", shared::FOREGROUND),
    ];
    all.extend(p.ansi16().iter().enumerate().map(|(i, c)| (APPLE_ANSI[i], *c)));
    all
}

/// NSH-94: an `NSColor` as Terminal keeps it: a keyed archive (here its XML
/// form, which Terminal reads as it reads its own binary one) of calibrated RGB.
fn ns_color(c: Rgb) -> String {
    let unit = |v: u8| f64::from(v) / 255.0;
    let rgb = format!("{:.6} {:.6} {:.6}\0", unit(c.0), unit(c.1), unit(c.2));
    let archive = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>$archiver</key>
	<string>NSKeyedArchiver</string>
	<key>$objects</key>
	<array>
		<string>$null</string>
		<dict>
			<key>$class</key>
			<dict><key>CF$UID</key><integer>2</integer></dict>
			<key>NSColorSpace</key>
			<integer>1</integer>
			<key>NSRGB</key>
			<data>{}</data>
		</dict>
		<dict>
			<key>$classes</key>
			<array><string>NSColor</string><string>NSObject</string></array>
			<key>$classname</key>
			<string>NSColor</string>
		</dict>
	</array>
	<key>$top</key>
	<dict><key>root</key><dict><key>CF$UID</key><integer>1</integer></dict></dict>
	<key>$version</key>
	<integer>100000</integer>
</dict>
</plist>
"#,
        base64(rgb.as_bytes())
    );
    base64(archive.as_bytes())
}

/// NSH-94: Terminal's profile named `neosh`, as a `.terminal` file, which
/// Terminal adds to its profiles when it opens it.
pub fn apple_terminal(p: &Palette) -> String {
    let key = |name: &'static str| match name {
        "background" => "BackgroundColor",
        "foreground" => "TextColor",
        "bold" => "TextBoldColor",
        "cursor" => "CursorColor",
        "selection" => "SelectionColor",
        other => other,
    };
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n",
    );
    for (name, rgb) in colors(p).into_iter().filter(|(n, _)| !["cursor-text", "selection-text"].contains(n)) {
        out.push_str(&format!("\t<key>{}</key>\n\t<data>{}</data>\n", key(name), ns_color(rgb)));
    }
    out.push_str("\t<key>ProfileCurrentVersion</key>\n\t<real>2.07</real>\n");
    out.push_str("\t<key>name</key>\n\t<string>neosh</string>\n\t<key>type</key>\n\t<string>Window Settings</string>\n</dict>\n</plist>\n");
    out
}

/// NSH-94: the AppleScript that makes Terminal's `neosh` profile the default
/// and the one new windows start with, once Terminal has added it; and sets
/// its font when one is given (NSH-84).
pub fn apple_default(font: Option<&str>) -> String {
    let font = font.map(|f| format!("\tset font name of settings set \"neosh\" to \"{f}\"\n")).unwrap_or_default();
    format!(
        "tell application \"Terminal\"\n\trepeat 50 times\n\t\tif exists settings set \"neosh\" then exit repeat\n\t\tdelay 0.1\n\tend repeat\n{font}\tset default settings to settings set \"neosh\"\n\tset startup settings to settings set \"neosh\"\nend tell\n"
    )
}

/// NSH-94: iTerm2's Dynamic Profile named `neosh`, with the font when one is given.
pub fn iterm(p: &Palette, font: Option<&str>) -> String {
    let key = |name: &str| match name {
        "background" => "Background Color".to_string(),
        "foreground" => "Foreground Color".to_string(),
        "bold" => "Bold Color".to_string(),
        "cursor" => "Cursor Color".to_string(),
        "cursor-text" => "Cursor Text Color".to_string(),
        "selection" => "Selection Color".to_string(),
        "selection-text" => "Selected Text Color".to_string(),
        other => format!("Ansi {} Color", APPLE_ANSI.iter().position(|n| *n == other).unwrap_or_default()),
    };
    let mut profile = serde_json::Map::new();
    profile.insert("Name".into(), "neosh".into());
    profile.insert("Guid".into(), "neosh".into());
    for (name, Rgb(r, g, b)) in colors(p) {
        let unit = |v: u8| serde_json::json!((f64::from(v) / 255.0 * 1e6).round() / 1e6);
        profile.insert(
            key(name),
            serde_json::json!({ "Color Space": "sRGB", "Red Component": unit(r), "Green Component": unit(g), "Blue Component": unit(b), "Alpha Component": 1 }),
        );
    }
    if let Some(font) = font {
        profile.insert("Normal Font".into(), format!("{font} 13").into());
    }
    let all = serde_json::json!({ "Profiles": [profile] });
    serde_json::to_string_pretty(&all).unwrap_or_default() + "\n"
}

/// NSH-94: Ghostty's theme `neosh`, used with `theme = neosh` in its config.
pub fn ghostty(p: &Palette) -> String {
    let mut out = format!("# neosh's {} palette: `theme = neosh` in Ghostty's config uses it.\n", p.name);
    for (name, rgb) in colors(p) {
        let line = match name {
            "background" | "foreground" => format!("{name} = {}", rgb.hex()),
            "cursor" => format!("cursor-color = {}", rgb.hex()),
            "cursor-text" => format!("cursor-text = {}", rgb.hex()),
            "selection" => format!("selection-background = {}", rgb.hex()),
            "selection-text" => format!("selection-foreground = {}", rgb.hex()),
            "bold" => continue,
            other => format!("palette = {}={}", APPLE_ANSI.iter().position(|n| *n == other).unwrap_or_default(), rgb.hex()),
        };
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Standard base64, for a plist's `<data>`.
fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use brush_interactive::theme::AURORA;

    #[test]
    fn base64_is_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"0 0.85000002\0"), "MCAwLjg1MDAwMDAyAA==");
    }

    // NSH-94
    #[test]
    fn the_terminal_is_told_even_inside_tmux() {
        let vars = |pairs: &'static [(&'static str, &'static str)]| move |n: &str| pairs.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string());
        let none = || None;
        assert_eq!(detect(vars(&[("TERM_PROGRAM", "Apple_Terminal")]), none), Some(Terminal::Apple));
        assert_eq!(detect(vars(&[("TERM_PROGRAM", "iTerm.app")]), none), Some(Terminal::ITerm));
        assert_eq!(detect(vars(&[("TERM_PROGRAM", "ghostty")]), none), Some(Terminal::Ghostty));
        assert_eq!(detect(vars(&[("TERM_PROGRAM", "vscode")]), none), None);
        assert_eq!(detect(vars(&[]), none), None);
        // tmux: its client's terminal, else the app that started it.
        let tmux = &[("TERM_PROGRAM", "tmux"), ("__CFBundleIdentifier", "com.apple.Terminal")];
        assert_eq!(detect(vars(tmux), || Some("ghostty 1.4.0 xterm-ghostty".into())), Some(Terminal::Ghostty));
        assert_eq!(detect(vars(tmux), || Some("iTerm2 3.5.0 xterm-256color".into())), Some(Terminal::ITerm));
        assert_eq!(detect(vars(tmux), || Some(" xterm-256color".into())), Some(Terminal::Apple));
        assert_eq!(detect(vars(&[("TERM_PROGRAM", "tmux"), ("LC_TERMINAL", "iTerm2")]), none), Some(Terminal::ITerm));
        assert_eq!(detect(vars(&[("TMUX", "/tmp/x"), ("__CFBundleIdentifier", "com.mitchellh.ghostty")]), none), Some(Terminal::Ghostty));
        assert_eq!(detect(vars(&[("TERM_PROGRAM", "tmux")]), none), None);
    }

    // NSH-94
    #[test]
    fn ghostty_s_theme_is_the_palette() {
        let theme = ghostty(AURORA);
        for line in [
            "background = #0d1016",
            "foreground = #d7dee9",
            "cursor-color = #9874d3",
            "cursor-text = #0d1016",
            "selection-background = #263045",
            "selection-foreground = #d7dee9",
            "palette = 0=#1c2230",
            "palette = 1=#d37485",
            "palette = 2=#74d39a",
            "palette = 4=#5c92cc",
            "palette = 5=#9874d3",
            "palette = 6=#4caf9e",
            "palette = 8=#5b6578",
            "palette = 3=#d7ad7f",
            "palette = 10=#90dcae",
            "palette = 15=#dfe5ed",
        ] {
            assert!(theme.lines().any(|l| l == line), "{line} in:\n{theme}");
        }
        assert_eq!(theme.lines().filter(|l| l.starts_with("palette = ")).count(), 16);
        let dusk = ghostty(Palette::named("dusk").unwrap());
        assert!(dusk.contains("palette = 6=#c98fa6\n") && dusk.contains("cursor-color = #a58bc4\n"), "{dusk}");
    }

    // NSH-94
    #[test]
    fn iterm_s_profile_is_the_palette() {
        let json: serde_json::Value = serde_json::from_str(&iterm(AURORA, Some("JetBrainsMonoNFM-Regular"))).unwrap();
        let p = &json["Profiles"][0];
        assert_eq!((p["Name"].as_str(), p["Guid"].as_str()), (Some("neosh"), Some("neosh")));
        assert_eq!(p["Normal Font"], "JetBrainsMonoNFM-Regular 13");
        let bg = &p["Background Color"];
        assert_eq!((bg["Red Component"].as_f64(), bg["Blue Component"].as_f64(), bg["Color Space"].as_str()), (Some(0.05098), Some(0.086275), Some("sRGB")));
        assert_eq!(p["Ansi 5 Color"]["Red Component"].as_f64(), Some(0.596078), "magenta is navi's violet");
        assert_eq!(p["Cursor Color"]["Green Component"].as_f64(), Some(0.454902));
        for i in 0..16 {
            assert!(p[format!("Ansi {i} Color")].is_object(), "Ansi {i}");
        }
        assert!(serde_json::from_str::<serde_json::Value>(&iterm(AURORA, None)).unwrap()["Profiles"][0].get("Normal Font").is_none());
    }

    // NSH-94
    #[test]
    fn terminal_s_profile_is_the_palette() {
        let file = apple_terminal(AURORA);
        assert!(file.contains("<key>name</key>\n\t<string>neosh</string>\n\t<key>type</key>\n\t<string>Window Settings</string>"), "{file}");
        for key in ["BackgroundColor", "TextColor", "TextBoldColor", "CursorColor", "SelectionColor", "ANSIBlackColor", "ANSIBrightWhiteColor", "ANSIBrightMagentaColor"] {
            assert!(file.contains(&format!("<key>{key}</key>")), "{key}");
        }
        assert_eq!(file.matches("<data>").count(), 21);
        // Each colour, an archived NSColor of calibrated RGB.
        let background = ns_color(shared::BACKGROUND);
        assert!(file.contains(&format!("<key>BackgroundColor</key>\n\t<data>{background}</data>")));
        let archive = decode(&background);
        assert!(archive.contains(&format!("<data>{}</data>", base64(b"0.050980 0.062745 0.086275\0"))), "{archive}");
        assert!(archive.contains("<key>NSColorSpace</key>\n\t\t\t<integer>1</integer>"), "{archive}");
        assert!(archive.contains("<string>NSKeyedArchiver</string>"), "{archive}");
        let script = apple_default(Some("JetBrainsMonoNFM-Regular"));
        assert!(script.contains("set font name of settings set \"neosh\" to \"JetBrainsMonoNFM-Regular\""), "{script}");
        assert!(script.contains("set default settings to settings set \"neosh\"\n\tset startup settings to settings set \"neosh\""), "{script}");
        assert!(!apple_default(None).contains("font"));
    }

    fn decode(s: &str) -> String {
        const ABC: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut bits = 0u32;
        let mut n = 0;
        let mut out = Vec::new();
        for c in s.chars().filter(|c| *c != '=') {
            bits = bits << 6 | ABC.find(c).unwrap() as u32;
            n += 6;
            if n >= 8 {
                n -= 8;
                out.push((bits >> n & 0xff) as u8);
            }
        }
        String::from_utf8(out).unwrap()
    }
}
