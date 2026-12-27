#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Key,
    KeyboardShortcut, Modifiers, Sense, Stroke, Theme, Vec2, ViewportCommand,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const APP_NAME: &str = "Stillpad";
const PORTABLE: bool = cfg!(feature = "portable");
const SELF_UPDATE: bool = cfg!(windows);
const CURL: &str = if cfg!(windows) { "curl.exe" } else { "curl" };
const RELEASES_PAGE: &str = "https://github.com/Hoyle95/stillpad/releases/latest";
const TAB_BAR_HEIGHT: f32 = 40.0;
const ICON_GAP: f32 = 4.0;
const ICON_BOX: f32 = 32.0;
const ICON_SLOT: f32 = ICON_BOX + ICON_GAP * 2.0;
const NUMBER_LEFT: f32 = 9.0;
const NUMBER_RIGHT: f32 = 4.0;
const NUMBER_DIGITS: usize = 2;
const TAB_MIN_WIDTH: f32 = 90.0;
const TAB_MAX_WIDTH: f32 = 220.0;
const EDITOR_FONT_SIZE: u32 = 15;
const MIN_FONT_SIZE: u32 = 8;
const MAX_FONT_SIZE: u32 = 40;
const TAB_SIZE: u32 = 4;
const MIN_TAB_SIZE: u32 = 1;
const MAX_TAB_SIZE: u32 = 8;
const WINDOW_BUTTON_WIDTH: f32 = 46.0;
const AUTO_SAVE_DELAY: f64 = 1.0;
const SESSION_DELAY: f64 = 1.0;
const KEEP_RATE: f64 = 25_000_000.0;
const FIND_LIMIT: usize = 100_000;
const ZOOM_STEP: f32 = 0.2;
const STATUS_HEIGHT: f32 = 26.0;
const TAB_WHEEL_STEP: f32 = 40.0;
const FLOAT_GAP: f32 = 20.0;
const FLOAT_ROW: f32 = 28.0;
const FLOAT_EDGE: f32 = 6.0;
const WRAP_END: f32 = 3.0;
const FIND_WIDTH: f32 = 200.0;
const FIND_NARROW: f32 = 100.0;
const FIND_LONGEST: usize = 10_000;
const FILE_CHECK: f64 = 1.0;
const PLACE_DELAY: f64 = 1.0;
const PLACE_RETRY: f64 = 30.0;
const FILE_CHECK_MAX: f64 = 30.0;
const STAMP_SLOT: i128 = 3_000_000_000;
const MAX_WINDOW_SIZE: f32 = 16384.0;
const MIN_WIDTH: f32 = 420.0;
const MIN_HEIGHT: f32 = 260.0;
const MESSAGE_KEY_DELAY: f64 = 0.5;
const TAB_OPEN_TIME: f64 = 0.24;
const TAB_RISE: f32 = 10.0;
const TAB_CLOSE_TIME: f64 = 0.14;
const BAR_DOUBLE_CLICK: f64 = 0.5;
const LEFTOVER_AGE: std::time::Duration = std::time::Duration::from_secs(60);

fn main() -> eframe::Result {
    let mut args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--version" || a == "-v") {
        print_to_console(&format!("{APP_NAME} {}{}", env!("CARGO_PKG_VERSION"), if PORTABLE { " (portable)" } else { "" }));
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--remove-old") {
        if let Some(old) = args.get(1) {
            let old = PathBuf::from(old);
            for _ in 0..20 {
                if std::fs::remove_file(&old).is_ok() || !old.exists() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
        args.drain(..args.len().min(2));
    }
    if args.first().is_some_and(|a| a == "--replacing-notepad") {
        args.drain(..args.len().min(2));
        args.retain(|a| !a.to_string_lossy().starts_with('/'));
        if args.len() > 1 {
            let joined = args.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ");
            if Path::new(&joined).exists() {
                args = vec![joined.into()];
            }
        }
    }
    let files: Vec<PathBuf> = args
        .into_iter()
        .filter(|a| !a.is_empty())
        .map(PathBuf::from)
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .collect();
    let (use_session, server, notice) = match claim_instance(&files) {
        Instance::Forwarded => return Ok(()),
        Instance::Alone(reason) => (false, None, Some(reason)),
        Instance::Primary(lock, server) => {
            std::mem::forget(lock);
            (true, server, None)
        }
    };
    let incoming: Incoming = Arc::new(std::sync::Mutex::new(Some(Vec::new())));
    let start = Settings::load();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(start.window.map_or([960.0, 640.0], |p| [p.width, p.height]))
        .with_maximized(start.maximized);
    if let Some(p) = start.window.filter(|_| cfg!(windows)) {
        viewport = viewport.with_position(egui::pos2(p.x as f32, p.y as f32) / p.scale);
    }
    let viewport = viewport
        .with_title(APP_NAME)
        .with_min_inner_size([MIN_WIDTH, MIN_HEIGHT])
        .with_drag_and_drop(true)
        .with_decorations(false)
        .with_icon(Arc::new(if cfg!(windows) { egui::IconData::default() } else { app_icon() }));
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let started = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let has_started = started.clone();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            APP_NAME,
            options,
            Box::new(move |cc| {
                has_started.store(true, std::sync::atomic::Ordering::SeqCst);
                cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
                if let Some((listener, token)) = server {
                    listen(listener, token, incoming.clone(), cc.egui_ctx.clone());
                }
                #[cfg(windows)]
                SLOW_RESIZE.store(intel_opengl(cc.gl.as_deref()), std::sync::atomic::Ordering::Relaxed);
                let app = Stillpad::new(files, use_session, incoming, notice);
                app.settings.scheme.make_current();
                setup_fonts(&cc.egui_ctx, app.settings.tab_size);
                setup_style(&cc.egui_ctx);
                cc.egui_ctx.set_theme(theme_preference(&app.settings));
                Ok(Box::new(Shell::new(app)))
            }),
        )
    }));
    if !matches!(result, Ok(Ok(()))) && !started.load(std::sync::atomic::Ordering::SeqCst) {
        let needs = if cfg!(target_os = "macos") { "Metal" } else { "OpenGL" };
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(APP_NAME)
            .set_description(format!(
                "Stillpad couldn't open its window. It draws with {needs}, which didn't start on this computer. Updating the graphics driver may help.\n\nYour tabs and unsaved text are still saved."
            ))
            .show();
    }
    match result {
        Ok(result) => result,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

struct Palette {
    bar: Color32,
    editor: Color32,
    tab_hover: Color32,
    text: Color32,
    text_dim: Color32,
    button_hover: Color32,
    accent: Color32,
    selection: Color32,
    outline: Color32,
}

#[derive(Clone, Copy, PartialEq)]
enum Scheme {
    Windows,
    Solarized,
    Gruvbox,
    Catppuccin,
    RosePine,
    Everforest,
    Nord,
    Dracula,
    PinkCandy,
    FairyFloss,
    SoftEra,
    HelloKathy,
}

const SCHEMES: [(Scheme, &str, &str); 12] = [
    (Scheme::Windows, "windows", "Windows"),
    (Scheme::Solarized, "solarized", "Solarized"),
    (Scheme::Gruvbox, "gruvbox", "Gruvbox"),
    (Scheme::Catppuccin, "catppuccin", "Catppuccin"),
    (Scheme::RosePine, "rose-pine", "Rosé Pine"),
    (Scheme::Everforest, "everforest", "Everforest"),
    (Scheme::Nord, "nord", "Nord"),
    (Scheme::Dracula, "dracula", "Dracula"),
    (Scheme::PinkCandy, "pink-candy", "Pink Candy"),
    (Scheme::FairyFloss, "fairy-floss", "Fairy Floss"),
    (Scheme::SoftEra, "soft-era", "Soft Era"),
    (Scheme::HelloKathy, "hello-kathy", "Hello Kathy"),
];

static SCHEME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Scheme {
    fn dark_only(self) -> bool {
        matches!(self, Scheme::Nord | Scheme::Dracula | Scheme::FairyFloss)
    }

    fn light_only(self) -> bool {
        matches!(self, Scheme::SoftEra)
    }

    fn key(self) -> &'static str {
        SCHEMES.iter().find(|(s, _, _)| *s == self).map_or("everforest", |(_, k, _)| k)
    }

    fn from_key(key: &str) -> Self {
        SCHEMES.iter().find(|(_, k, _)| *k == key).map_or(Scheme::Everforest, |(s, _, _)| *s)
    }

    fn current() -> Self {
        SCHEMES[SCHEME.load(std::sync::atomic::Ordering::Relaxed)].0
    }

    fn make_current(self) {
        let index = SCHEMES.iter().position(|(s, _, _)| *s == self).unwrap_or(0);
        SCHEME.store(index, std::sync::atomic::Ordering::Relaxed);
    }
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn on_accent(accent: Color32) -> Color32 {
    let light = 0.299 * accent.r() as f32 + 0.587 * accent.g() as f32 + 0.114 * accent.b() as f32;
    if light > 150.0 { rgb(0x1A1A1A) } else { Color32::WHITE }
}

fn theme_preference(settings: &Settings) -> egui::ThemePreference {
    if settings.scheme.dark_only() {
        egui::ThemePreference::Dark
    } else if settings.scheme.light_only() {
        egui::ThemePreference::Light
    } else {
        settings.theme
    }
}

fn palette(theme: Theme) -> Palette {
    match (Scheme::current(), theme) {
        (Scheme::Windows, Theme::Light) => Palette {
            bar: rgb(0xEEEEEE),
            editor: rgb(0xFBFBFB),
            tab_hover: rgb(0xF5F5F5),
            text: rgb(0x1A1A1A),
            text_dim: rgb(0x5F5F5F),
            button_hover: rgb(0xE0E0E0),
            accent: rgb(0x2F6FD0),
            selection: rgb(0xB4D5FE),
            outline: rgb(0xC8C8C8),
        },
        (Scheme::Windows, Theme::Dark) => Palette {
            bar: rgb(0x202020),
            editor: rgb(0x2B2B2B),
            tab_hover: rgb(0x272727),
            text: rgb(0xF0F0F0),
            text_dim: rgb(0xA8A8A8),
            button_hover: rgb(0x333333),
            accent: rgb(0x5B8FE0),
            selection: rgb(0x264F78),
            outline: rgb(0x3C3C3C),
        },
        (Scheme::Solarized, Theme::Light) => Palette {
            bar: rgb(0xEEE8D5),
            editor: rgb(0xFDF6E3),
            tab_hover: rgb(0xF6F0DD),
            text: rgb(0x586E75),
            text_dim: rgb(0x93A1A1),
            button_hover: rgb(0xE4DDC8),
            accent: rgb(0x268BD2),
            selection: rgb(0xE2DBC5),
            outline: rgb(0xD9D2BD),
        },
        (Scheme::Solarized, Theme::Dark) => Palette {
            bar: rgb(0x00212B),
            editor: rgb(0x002B36),
            tab_hover: rgb(0x002630),
            text: rgb(0x93A1A1),
            text_dim: rgb(0x657B83),
            button_hover: rgb(0x073642),
            accent: rgb(0x268BD2),
            selection: rgb(0x0B4050),
            outline: rgb(0x0A3A46),
        },
        (Scheme::Gruvbox, Theme::Light) => Palette {
            bar: rgb(0xEBDBB2),
            editor: rgb(0xFBF1C7),
            tab_hover: rgb(0xF3E7BE),
            text: rgb(0x3C3836),
            text_dim: rgb(0x7C6F64),
            button_hover: rgb(0xD5C4A1),
            accent: rgb(0x076678),
            selection: rgb(0xD5C4A1),
            outline: rgb(0xD5C4A1),
        },
        (Scheme::Gruvbox, Theme::Dark) => Palette {
            bar: rgb(0x1D2021),
            editor: rgb(0x282828),
            tab_hover: rgb(0x242424),
            text: rgb(0xEBDBB2),
            text_dim: rgb(0xA89984),
            button_hover: rgb(0x3C3836),
            accent: rgb(0x83A598),
            selection: rgb(0x504945),
            outline: rgb(0x3C3836),
        },
        (Scheme::Catppuccin, Theme::Light) => Palette {
            bar: rgb(0xE6E9EF),
            editor: rgb(0xEFF1F5),
            tab_hover: rgb(0xEAEDF2),
            text: rgb(0x4C4F69),
            text_dim: rgb(0x6C6F85),
            button_hover: rgb(0xDCE0E8),
            accent: rgb(0x1E66F5),
            selection: rgb(0xCCD0DA),
            outline: rgb(0xCCD0DA),
        },
        (Scheme::Catppuccin, Theme::Dark) => Palette {
            bar: rgb(0x181825),
            editor: rgb(0x1E1E2E),
            tab_hover: rgb(0x1B1B2A),
            text: rgb(0xCDD6F4),
            text_dim: rgb(0xA6ADC8),
            button_hover: rgb(0x313244),
            accent: rgb(0x89B4FA),
            selection: rgb(0x45475A),
            outline: rgb(0x313244),
        },
        (Scheme::RosePine, Theme::Light) => Palette {
            bar: rgb(0xF2E9E1),
            editor: rgb(0xFAF4ED),
            tab_hover: rgb(0xF6EFE7),
            text: rgb(0x575279),
            text_dim: rgb(0x797593),
            button_hover: rgb(0xDFDAD9),
            accent: rgb(0x286983),
            selection: rgb(0xDFDAD9),
            outline: rgb(0xDFDAD9),
        },
        (Scheme::RosePine, Theme::Dark) => Palette {
            bar: rgb(0x191724),
            editor: rgb(0x1F1D2E),
            tab_hover: rgb(0x1C1A29),
            text: rgb(0xE0DEF4),
            text_dim: rgb(0x908CAA),
            button_hover: rgb(0x26233A),
            accent: rgb(0xC4A7E7),
            selection: rgb(0x403D52),
            outline: rgb(0x26233A),
        },
        (Scheme::Everforest, Theme::Light) => Palette {
            bar: rgb(0xEFEBD4),
            editor: rgb(0xFDF6E3),
            tab_hover: rgb(0xF6F1DC),
            text: rgb(0x5C6A72),
            text_dim: rgb(0x939F91),
            button_hover: rgb(0xE6E2CC),
            accent: rgb(0x8DA101),
            selection: rgb(0xE6E2CC),
            outline: rgb(0xE0DCC7),
        },
        (Scheme::Everforest, Theme::Dark) => Palette {
            bar: rgb(0x232A2E),
            editor: rgb(0x2D353B),
            tab_hover: rgb(0x283035),
            text: rgb(0xD3C6AA),
            text_dim: rgb(0x859289),
            button_hover: rgb(0x343F44),
            accent: rgb(0xA7C080),
            selection: rgb(0x475258),
            outline: rgb(0x3D484D),
        },
        (Scheme::Nord, _) => Palette {
            bar: rgb(0x272C36),
            editor: rgb(0x2E3440),
            tab_hover: rgb(0x2A2F3A),
            text: rgb(0xD8DEE9),
            text_dim: rgb(0x7B88A1),
            button_hover: rgb(0x3B4252),
            accent: rgb(0x88C0D0),
            selection: rgb(0x434C5E),
            outline: rgb(0x3B4252),
        },
        (Scheme::Dracula, _) => Palette {
            bar: rgb(0x21222C),
            editor: rgb(0x282A36),
            tab_hover: rgb(0x242530),
            text: rgb(0xF8F8F2),
            text_dim: rgb(0x7B86B8),
            button_hover: rgb(0x343746),
            accent: rgb(0xBD93F9),
            selection: rgb(0x44475A),
            outline: rgb(0x343746),
        },
        (Scheme::PinkCandy, Theme::Light) => Palette {
            bar: rgb(0xF3F3F3),
            editor: rgb(0xFAFBFC),
            tab_hover: rgb(0xF7F7F8),
            text: rgb(0x565869),
            text_dim: rgb(0x777777),
            button_hover: rgb(0xE5E5E5),
            accent: rgb(0xFF1277),
            selection: rgb(0xFBCEE2),
            outline: rgb(0xCECECE),
        },
        (Scheme::PinkCandy, Theme::Dark) => Palette {
            bar: rgb(0x1E1D24),
            editor: rgb(0x22222A),
            tab_hover: rgb(0x202027),
            text: rgb(0xB9BFCA),
            text_dim: rgb(0x828DA0),
            button_hover: rgb(0x2E2D37),
            accent: rgb(0xFF2884),
            selection: rgb(0x5C3A55),
            outline: rgb(0x3D434F),
        },
        (Scheme::FairyFloss, _) => Palette {
            bar: rgb(0x4A4463),
            editor: rgb(0x5A5475),
            tab_hover: rgb(0x524C6C),
            text: rgb(0xF8F8F2),
            text_dim: rgb(0xC5BDE6),
            button_hover: rgb(0x716799),
            accent: rgb(0xFFB8D1),
            selection: rgb(0x8077A8),
            outline: rgb(0x6B6390),
        },
        (Scheme::SoftEra, _) => Palette {
            bar: rgb(0xF2EAEA),
            editor: rgb(0xF9F5F5),
            tab_hover: rgb(0xF5EDED),
            text: rgb(0x8D6868),
            text_dim: rgb(0xBA989C),
            button_hover: rgb(0xE9E1E1),
            accent: rgb(0xEC57B4),
            selection: rgb(0xCFC9F4),
            outline: rgb(0xE9E4E1),
        },
        (Scheme::HelloKathy, Theme::Light) => Palette {
            bar: rgb(0xFFE4EE),
            editor: rgb(0xFFF6F9),
            tab_hover: rgb(0xFFEEF4),
            text: rgb(0x5A3A4A),
            text_dim: rgb(0xA86F88),
            button_hover: rgb(0xFFD3E2),
            accent: rgb(0xE8336D),
            selection: rgb(0xFFC2D6),
            outline: rgb(0xF3C4D5),
        },
        (Scheme::HelloKathy, Theme::Dark) => Palette {
            bar: rgb(0x301B29),
            editor: rgb(0x3B2233),
            tab_hover: rgb(0x361E2E),
            text: rgb(0xFFE6EF),
            text_dim: rgb(0xE2A6C0),
            button_hover: rgb(0x4E2D42),
            accent: rgb(0xFF7AA8),
            selection: rgb(0x7A3A5E),
            outline: rgb(0x5A3A4E),
        },
    }
}

fn setup_fonts(ctx: &egui::Context, tab_size: u32) {
    let mut fonts = FontDefinitions::default();
    let bundled: [(&str, &'static [u8], FontFamily); 2] = [
        ("selawik", include_bytes!("../assets/fonts/Selawik-Regular.ttf"), FontFamily::Proportional),
        ("cascadia-mono", include_bytes!("../assets/fonts/CascadiaMono-SemiLight.ttf"), FontFamily::Monospace),
    ];
    for (name, bytes, family) in bundled {
        let tweak = egui::FontTweak { tab_size: tab_size as f32, ..Default::default() };
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes).tweak(tweak)));
        fonts.families.entry(family).or_default().insert(0, name.to_owned());
    }
    ctx.set_fonts(fonts);
}

fn setup_style(ctx: &egui::Context) {
    for theme in [Theme::Light, Theme::Dark] {
        let p = palette(theme);
        ctx.style_mut_of(theme, |style| {
            let v = &mut style.visuals;
            v.panel_fill = p.editor;
            v.window_fill = p.editor;
            v.extreme_bg_color = p.editor;
            v.override_text_color = Some(p.text);
            v.selection.bg_fill = p.selection;
            v.selection.stroke = Stroke::new(1.0, p.text);
            v.text_cursor.stroke = Stroke::new(1.5, p.text);
            v.window_corner_radius = CornerRadius::same(8);
            v.window_stroke = Stroke::new(1.0, p.outline);
            v.faint_bg_color = p.tab_hover;
            let w = &mut v.widgets;
            w.noninteractive.bg_fill = p.editor;
            w.noninteractive.weak_bg_fill = p.editor;
            w.noninteractive.bg_stroke = Stroke::new(1.0, p.outline);
            w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
            for (look, fill, edge) in [
                (&mut w.inactive, p.bar, p.outline),
                (&mut w.hovered, p.button_hover, p.outline),
                (&mut w.active, p.selection, p.outline),
                (&mut w.open, p.button_hover, p.outline),
            ] {
                look.bg_fill = fill;
                look.weak_bg_fill = fill;
                look.bg_stroke = Stroke::new(1.0, edge);
                look.fg_stroke = Stroke::new(look.fg_stroke.width, p.text);
            }
            style.spacing.scroll.floating = true;
            style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Ansi,
}

impl Encoding {
    fn key(self) -> &'static str {
        match self {
            Encoding::Utf8 => "utf8",
            Encoding::Utf8Bom => "utf8bom",
            Encoding::Utf16Le => "utf16le",
            Encoding::Utf16Be => "utf16be",
            Encoding::Ansi => "ansi",
        }
    }

    fn from_key(key: &str) -> Self {
        match key {
            "utf8bom" => Encoding::Utf8Bom,
            "utf16le" => Encoding::Utf16Le,
            "utf16be" => Encoding::Utf16Be,
            "ansi" => Encoding::Ansi,
            _ => Encoding::Utf8,
        }
    }
}

const CP1252: [u16; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F,
    0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
];

fn cp1252_char(b: u8) -> char {
    if (0x80..0xA0).contains(&b) {
        char::from_u32(CP1252[(b - 0x80) as usize] as u32).unwrap_or('\u{FFFD}')
    } else {
        b as char
    }
}

fn cp1252_byte(c: char) -> Option<u8> {
    let u = c as u32;
    if u < 0x80 || (0xA0..=0xFF).contains(&u) {
        return Some(u as u8);
    }
    CP1252.iter().position(|&x| x as u32 == u).map(|i| 0x80 + i as u8)
}

const NOT_TEXT: &str = "It doesn't look like a text file, so Stillpad didn't open it. Saving it from a text editor could damage it.";

fn too_big(len: u64) -> String {
    format!("It is {} MB, and there isn't enough free memory to open it.", len.div_ceil(1024 * 1024))
}

fn read_all(path: &Path, len: Option<u64>) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let len = match len {
        Some(len) => len,
        None => file.metadata().map_err(|e| e.to_string())?.len(),
    };
    let want = usize::try_from(len).map_err(|_| too_big(len))?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(want.saturating_add(1)).map_err(|_| too_big(len))?;
    file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn try_copy(s: &str) -> Option<String> {
    let mut out = String::new();
    out.try_reserve_exact(s.len()).ok()?;
    out.push_str(s);
    Some(out)
}

fn decode(mut bytes: Vec<u8>) -> Result<(String, Encoding), String> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes.drain(..3);
        return String::from_utf8(bytes).map(|t| (t, Encoding::Utf8Bom)).map_err(|_| NOT_TEXT.to_owned());
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        let le = bytes[0] == 0xFF;
        let body = &bytes[2..];
        if body.len() % 2 != 0 {
            return Err(NOT_TEXT.to_owned());
        }
        let units = body.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) });
        let text: Result<String, _> = char::decode_utf16(units).collect();
        return text
            .map(|t| (t, if le { Encoding::Utf16Le } else { Encoding::Utf16Be }))
            .map_err(|_| NOT_TEXT.to_owned());
    }
    if bytes.contains(&0) {
        return Err(NOT_TEXT.to_owned());
    }
    match String::from_utf8(bytes) {
        Ok(t) => Ok((t, Encoding::Utf8)),
        Err(e) => Ok((e.as_bytes().iter().map(|&b| cp1252_char(b)).collect(), Encoding::Ansi)),
    }
}

fn crlf_to_lf(text: String) -> String {
    if !text.contains('\r') {
        return text;
    }
    let mut bytes = text.into_bytes();
    let mut w = 0;
    for r in 0..bytes.len() {
        if bytes[r] == b'\r' && bytes.get(r + 1) == Some(&b'\n') {
            continue;
        }
        bytes[w] = bytes[r];
        w += 1;
    }
    bytes.truncate(w);
    String::from_utf8(bytes).unwrap_or_default()
}

trait Content {
    fn feed(&self, sink: &mut dyn FnMut(&[u8]) -> std::io::Result<()>) -> std::io::Result<()>;
}

impl Content for [u8] {
    fn feed(&self, sink: &mut dyn FnMut(&[u8]) -> std::io::Result<()>) -> std::io::Result<()> {
        sink(self)
    }
}

impl<const N: usize> Content for [u8; N] {
    fn feed(&self, sink: &mut dyn FnMut(&[u8]) -> std::io::Result<()>) -> std::io::Result<()> {
        sink(self)
    }
}

const FEED_BYTES: usize = 256 * 1024;

struct Body<'a> {
    text: &'a str,
    crlf: bool,
    encoding: Encoding,
}

impl Body<'_> {
    fn fits(&self) -> bool {
        if self.encoding != Encoding::Ansi || self.text.is_ascii() {
            return true;
        }
        let Some(bytes) = self.text.chars().map(cp1252_byte).collect::<Option<Vec<u8>>>() else { return false };
        let marked = [&[0xEF, 0xBB, 0xBF][..], &[0xFF, 0xFE], &[0xFE, 0xFF]].iter().any(|m| bytes.starts_with(m));
        !marked && std::str::from_utf8(&bytes).is_err()
    }
}

impl Content for Body<'_> {
    fn feed(&self, sink: &mut dyn FnMut(&[u8]) -> std::io::Result<()>) -> std::io::Result<()> {
        match self.encoding {
            Encoding::Utf8Bom => sink(&[0xEF, 0xBB, 0xBF])?,
            Encoding::Utf16Le => sink(&[0xFF, 0xFE])?,
            Encoding::Utf16Be => sink(&[0xFE, 0xFF])?,
            Encoding::Utf8 | Encoding::Ansi => {}
        }
        let plain = matches!(self.encoding, Encoding::Utf8 | Encoding::Utf8Bom);
        let mut out = Vec::new();
        let mut at = 0;
        while at < self.text.len() {
            let end = floor_boundary(self.text, at + FEED_BYTES);
            let piece = &self.text[at..end];
            at = end;
            if plain && !self.crlf {
                sink(piece.as_bytes())?;
                continue;
            }
            out.clear();
            if plain {
                for part in piece.split_inclusive('\n') {
                    match part.strip_suffix('\n') {
                        Some(line) => {
                            out.extend_from_slice(line.as_bytes());
                            out.extend_from_slice(b"\r\n");
                        }
                        None => out.extend_from_slice(part.as_bytes()),
                    }
                }
            } else {
                for c in piece.chars() {
                    if c == '\n' && self.crlf {
                        self.push(&mut out, '\r')?;
                    }
                    self.push(&mut out, c)?;
                }
            }
            sink(&out)?;
        }
        Ok(())
    }
}

impl Body<'_> {
    fn push(&self, out: &mut Vec<u8>, c: char) -> std::io::Result<()> {
        let mut units = [0u16; 2];
        match self.encoding {
            Encoding::Utf16Le => c.encode_utf16(&mut units).iter().for_each(|u| out.extend_from_slice(&u.to_le_bytes())),
            Encoding::Utf16Be => c.encode_utf16(&mut units).iter().for_each(|u| out.extend_from_slice(&u.to_be_bytes())),
            Encoding::Ansi => out.push(cp1252_byte(c).ok_or_else(|| std::io::Error::other("a character doesn't fit the file's encoding"))?),
            Encoding::Utf8 | Encoding::Utf8Bom => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
        Ok(())
    }
}

type Stamp = (i128, u64);

fn stamp_of(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = match meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH) {
        Ok(after) => after.as_nanos() as i128,
        Err(before) => -(before.duration().as_nanos() as i128),
    };
    Some((modified, meta.len()))
}

fn just_written(stamp: Stamp) -> bool {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i128);
    (now - stamp.0).abs() < STAMP_SLOT
}

fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn open_in_place(target: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    if target.exists() {
        options.write(true).truncate(true);
    } else {
        options.write(true).create_new(true);
    }
    options.open(target)
}

#[cfg(windows)]
fn replace_file(target: &Path, tmp: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    if !target.exists() {
        return std::fs::rename(tmp, target);
    }
    let wide = |p: &Path| p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (t, r) = (wide(target), wide(tmp));
    let ok = unsafe {
        ReplaceFileW(
            t.as_ptr(),
            r.as_ptr(),
            std::ptr::null(),
            REPLACEFILE_IGNORE_MERGE_ERRORS | REPLACEFILE_IGNORE_ACL_ERRORS,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok != 0 {
        return Ok(());
    }
    let err = std::io::Error::last_os_error();
    if !target.exists() && tmp.exists() {
        return std::fs::rename(tmp, target);
    }
    Err(err)
}

#[cfg(not(windows))]
fn replace_file(target: &Path, tmp: &Path) -> std::io::Result<()> {
    if let Ok(meta) = std::fs::metadata(target) {
        let _ = std::fs::set_permissions(tmp, meta.permissions());
    }
    std::fs::rename(tmp, target)
}

#[cfg(not(windows))]
fn sync_folder(path: &Path) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::File::open(dir).and_then(|d| d.sync_all());
    }
}

#[cfg(windows)]
fn sync_folder(_path: &Path) {}

#[cfg(unix)]
fn must_write_in_place(target: &Path) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = std::fs::metadata(target) else { return Ok(false) };
    std::fs::OpenOptions::new().write(true).open(target)?;
    Ok(meta.nlink() > 1)
}

#[cfg(windows)]
fn must_write_in_place(target: &Path) -> std::io::Result<bool> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    let Ok(file) = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_ALL)
        .open(target)
    else {
        return Ok(false);
    };
    let mut info = [0u32; 13];
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) };
    Ok(ok != 0 && info[10] > 1)
}

#[cfg(unix)]
fn owned_by_someone_else(target: &Path, tmp: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(target), std::fs::metadata(tmp)) {
        (Ok(t), Ok(m)) => t.uid() != m.uid() || t.gid() != m.gid(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn owned_by_someone_else(_target: &Path, _tmp: &Path) -> bool {
    false
}

fn compare_written(target: &Path, content: &(impl Content + ?Sized)) -> std::io::Result<bool> {
    use std::io::Read;
    let mut file = std::fs::File::open(target)?;
    let mut buffer = vec![0u8; FEED_BYTES];
    let mut same = true;
    content.feed(&mut |bytes| {
        for part in bytes.chunks(FEED_BYTES) {
            if !same {
                return Ok(());
            }
            let on_disk = &mut buffer[..part.len()];
            match file.read_exact(on_disk) {
                Ok(()) => same = on_disk == part,
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => same = false,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    })?;
    if !same {
        return Ok(false);
    }
    loop {
        match file.read(&mut buffer[..1]) {
            Ok(n) => return Ok(n == 0),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

fn check_written(target: &Path, content: &(impl Content + ?Sized)) -> std::io::Result<()> {
    let mut tries = 0;
    let same = loop {
        match compare_written(target, content) {
            Ok(same) => break same,
            Err(_) if tries < 5 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => return Err(e),
        }
    };
    if !same {
        return Err(std::io::Error::other("the file on disk doesn't match what was saved"));
    }
    Ok(())
}

fn private_options() -> std::fs::OpenOptions {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

fn stage(file: std::fs::File, path: &Path, content: &(impl Content + ?Sized)) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = file;
    if let Err(e) = content.feed(&mut |bytes| file.write_all(bytes)).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

fn write_in_place_safely(target: &Path, content: &(impl Content + ?Sized), copy: Option<PathBuf>) -> std::io::Result<()> {
    use std::io::Write;
    let copy = match copy {
        Some(c) => c,
        None => {
            let dir = data_dir();
            std::fs::create_dir_all(&dir)?;
            static COPIES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let n = COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let c = dir.join(format!("saving-{}-{n}.tmp", std::process::id()));
            stage(private_options().open(&c)?, &c, content)?;
            c
        }
    };
    let mut file = match open_in_place(target) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::fs::remove_file(&copy);
            return Err(e);
        }
    };
    static LEFT: std::sync::Mutex<Vec<(PathBuf, PathBuf)>> = std::sync::Mutex::new(Vec::new());
    let kept = |e: std::io::Error| {
        if let Ok(mut left) = LEFT.lock() {
            left.push((target.to_path_buf(), copy.clone()));
        }
        std::io::Error::other(format!("{e}. Your text is safe in {}", copy.display()))
    };
    content.feed(&mut |bytes| file.write_all(bytes)).and_then(|_| file.sync_all()).map_err(kept)?;
    drop(file);
    sync_folder(target);
    check_written(target, content).map_err(kept)?;
    let _ = std::fs::remove_file(&copy);
    if let Ok(mut left) = LEFT.lock() {
        left.retain(|(t, c)| {
            if t == target {
                let _ = std::fs::remove_file(c);
                false
            } else {
                true
            }
        });
    }
    Ok(())
}

fn write_file(path: &Path, content: &(impl Content + ?Sized)) -> std::io::Result<()> {
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if must_write_in_place(&target)? {
        return write_in_place_safely(&target, content, None);
    }
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = target.with_file_name(format!(".{name}.stillpad-{}.tmp", std::process::id()));
    let created = if target.exists() {
        private_options().open(&tmp)
    } else {
        std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)
    };
    let file = match created {
        Ok(f) => f,
        Err(_) => return write_in_place_safely(&target, content, None),
    };
    stage(file, &tmp, content)?;
    if target.exists() && owned_by_someone_else(&target, &tmp) {
        return write_in_place_safely(&target, content, Some(tmp));
    }
    let note = note_swap(&target, &tmp);
    let swapped = replace_file(&target, &tmp);
    if let Some(note) = note.filter(|_| target.exists()) {
        let _ = std::fs::remove_file(note);
    }
    if let Err(e) = swapped {
        if !target.exists() {
            if tmp.exists() {
                return Err(std::io::Error::other(format!("{e}. Your text is safe in {}", tmp.display())));
            }
            return Err(e);
        }
        return write_in_place_safely(&target, content, Some(tmp));
    }
    sync_folder(&target);
    check_written(&target, content)
}

const SWAP_NOTE: &str = "swap-";

fn note_swap(target: &Path, tmp: &Path) -> Option<PathBuf> {
    if !cfg!(windows) || !target.exists() {
        return None;
    }
    let mut out = Vec::new();
    push_field(&mut out, "target", &path_to_bytes(target));
    push_field(&mut out, "new", &path_to_bytes(tmp));
    push_field(&mut out, "end", b"");
    let note = data_dir().join(format!("{SWAP_NOTE}{}", std::process::id()));
    write_private(&note, &out).ok().map(|_| note)
}

fn read_swap(note: &Path) -> Option<(PathBuf, PathBuf)> {
    let fields = read_fields(&std::fs::read(note).ok()?)?;
    let [(a, target), (b, new), (c, _)] = &fields[..] else { return None };
    (a == "target" && b == "new" && c == "end").then(|| (path_from_bytes(target), path_from_bytes(new)))
}

fn finish_swaps() {
    let Ok(entries) = std::fs::read_dir(data_dir()) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.strip_prefix(SWAP_NOTE).is_some_and(|id| id.bytes().all(|b| b.is_ascii_digit())) {
            continue;
        }
        let note = entry.path();
        let Some((target, new)) = read_swap(&note) else { continue };
        let missing = || matches!(target.try_exists(), Ok(false)) && new.exists();
        if missing() {
            std::thread::sleep(std::time::Duration::from_millis(300));
            if missing() && std::fs::hard_link(&new, &target).or_else(|_| std::fs::rename(&new, &target)).is_ok() {
                let _ = std::fs::remove_file(&new);
                let _ = std::fs::remove_file(&note);
            }
            continue;
        }
        let old = entry.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|age| age >= LEFTOVER_AGE);
        if !old || !target.exists() {
            continue;
        }
        if new.exists() && std::fs::create_dir_all(recovered_dir()).is_ok() {
            let title = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let to = (1..1000).map(|n| recovered_dir().join(format!("interrupted save {n} of {title}"))).find(|p| !p.exists());
            let Some(to) = to else { continue };
            if std::fs::copy(&new, &to).is_err() {
                let _ = std::fs::remove_file(&to);
                continue;
            }
            let _ = std::fs::remove_file(&new);
        }
        let _ = std::fs::remove_file(&note);
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let written = private_options().open(&tmp).and_then(|file| stage(file, &tmp, bytes));
    let renamed = written.and_then(|_| {
        let mut tries = 0;
        loop {
            match std::fs::rename(&tmp, path) {
                Ok(()) => break Ok(()),
                Err(_) if tries < 5 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(e) => break Err(e),
            }
        }
    });
    if let Err(e) = renamed {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    sync_folder(path);
    Ok(())
}

#[cfg(unix)]
fn path_to_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(unix)]
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
}

#[cfg(windows)]
const WIDE_PATH: &[u8] = b"\0wide:";

#[cfg(windows)]
fn path_to_bytes(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    match path.to_str() {
        Some(s) => s.as_bytes().to_vec(),
        None => {
            let mut out = WIDE_PATH.to_vec();
            for unit in path.as_os_str().encode_wide() {
                out.extend_from_slice(format!("{unit:04x}").as_bytes());
            }
            out
        }
    }
}

#[cfg(windows)]
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    if let Some(hex) = bytes.strip_prefix(WIDE_PATH) {
        let units: Vec<u16> = hex
            .chunks(4)
            .filter_map(|c| std::str::from_utf8(c).ok().and_then(|h| u16::from_str_radix(h, 16).ok()))
            .collect();
        return PathBuf::from(std::ffi::OsString::from_wide(&units));
    }
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    use std::hash::Hasher;
    let mut h = std::hash::DefaultHasher::new();
    h.write(bytes);
    h.finish()
}

fn hash_content(content: &(impl Content + ?Sized)) -> u64 {
    use std::hash::Hasher;
    let mut h = std::hash::DefaultHasher::new();
    let _ = content.feed(&mut |bytes| {
        h.write(bytes);
        Ok(())
    });
    h.finish()
}

fn digest(s: &str) -> (u64, u64) {
    use std::hash::Hasher;
    let salted = |salt: u64| {
        let mut h = std::hash::DefaultHasher::new();
        h.write_u64(salt);
        h.write(s.as_bytes());
        h.finish()
    };
    together(s.len(), || salted(1), || salted(2))
}

const TOGETHER_BYTES: usize = 1024 * 1024;

fn together<A: Send, B: Send>(len: usize, a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B + Send) -> (A, B) {
    if len < TOGETHER_BYTES {
        return (a(), b());
    }
    let waiting = std::sync::Mutex::new(Some(a));
    let run = || waiting.lock().ok().and_then(|mut w| w.take()).map(|a| a());
    std::thread::scope(|scope| {
        let helper = std::thread::Builder::new().spawn_scoped(scope, run);
        let b = b();
        let a = match helper.map(|h| h.join()) {
            Ok(Ok(a)) => a,
            Ok(Err(panic)) => std::panic::resume_unwind(panic),
            Err(_) => run(),
        };
        (a.expect("the work runs once"), b)
    })
}

fn read_disk(path: &Path, crlf: bool) -> Option<(String, Encoding, u64)> {
    let bytes = read_all(path, None).ok()?;
    let hash = hash_bytes(&bytes);
    let (raw, encoding) = decode(bytes).ok()?;
    let text = if crlf { crlf_to_lf(raw) } else { raw };
    Some((text, encoding, hash))
}

#[derive(Clone, Copy, PartialEq)]
enum SaveHow {
    Manual,
    Auto,
    AsUtf8,
}

enum WriteError {
    NeedsUtf8,
    Failed(String),
}

#[cfg_attr(test, derive(Clone))]
struct Doc {
    path: Option<PathBuf>,
    text: Text,
    saved_text: Saved,
    view: View,
    undo: Undo,
    same: std::cell::Cell<((u64, u64), bool)>,
    crlf: bool,
    encoding: Encoding,
    stamp: Option<Stamp>,
    gone: bool,
    emptied: bool,
    no_room: bool,
    disk_unknown: bool,
    disk_hash: Option<u64>,
    mixed_eol: bool,
    unreadable_at: Option<Stamp>,
    unsettled: bool,
    win: u64,
    pane: u64,
    number: u32,
    alone: bool,
    id: u64,
}

impl Doc {
    fn new(id: u64) -> Self {
        Self {
            path: None,
            text: Text::default(),
            saved_text: Saved::default(),
            view: View::new(),
            undo: Undo::default(),
            same: std::cell::Cell::new(((0, 0), false)),
            crlf: cfg!(windows),
            encoding: Encoding::Utf8,
            stamp: None,
            gone: false,
            emptied: false,
            no_room: false,
            disk_unknown: false,
            disk_hash: None,
            mixed_eol: false,
            unreadable_at: None,
            unsettled: false,
            win: 0,
            pane: 0,
            number: 0,
            alone: true,
            id,
        }
    }

    fn open(path: &Path, id: u64) -> Result<Self, String> {
        let stamp = stamp_of(path);
        let bytes = read_all(path, stamp.map(|s| s.1))?;
        let hash = hash_bytes(&bytes);
        Self::from_bytes(path, id, stamp, bytes, hash)
    }

    fn from_bytes(path: &Path, id: u64, stamp: Option<Stamp>, bytes: Vec<u8>, hash: u64) -> Result<Self, String> {
        let (raw, encoding) = decode(bytes)?;
        let crlf_count = raw.as_bytes().windows(2).filter(|w| w == b"\r\n").count();
        let lf_count = raw.bytes().filter(|&b| b == b'\n').count();
        let crlf = if crlf_count > 0 {
            true
        } else if lf_count > 0 {
            false
        } else {
            cfg!(windows)
        };
        let mixed_eol = crlf_count > 0 && crlf_count != lf_count;
        let text = if crlf { crlf_to_lf(raw) } else { raw };
        let (saved_text, counts) = together(text.len(), || Saved::from(text.as_str()), || Counts::of(&text));
        let text = Text::counted(text, counts);
        let same = std::cell::Cell::new(((text.version(), saved_text.version), true));
        Ok(Self {
            path: Some(path.to_owned()),
            saved_text,
            text,
            same,
            crlf,
            encoding,
            stamp,
            disk_hash: Some(hash),
            mixed_eol,
            unsettled: stamp.is_some_and(just_written),
            ..Self::new(id)
        })
    }

    fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| if self.alone || self.number == 0 { "Untitled".to_owned() } else { format!("Untitled {}", self.number) })
    }

    fn dirty(&self) -> bool {
        self.gone || self.emptied || self.edited()
    }

    fn edited(&self) -> bool {
        if self.text.len() != self.saved_text.len {
            return true;
        }
        let key = (self.text.version(), self.saved_text.version);
        let (known, same) = self.same.get();
        if known == key {
            return !same;
        }
        let same = self.saved_text == self.text.as_str();
        self.same.set((key, same));
        !same
    }

    fn clamp_view(&mut self) {
        let s = self.text.as_str();
        let v = &mut self.view;
        v.cursor = floor_boundary(s, v.cursor);
        v.anchor = floor_boundary(s, v.anchor);
        v.top = floor_boundary(s, v.top);
        if v.ime.is_some_and(|(a, b, version)| version != self.text.version() || a > b || b > s.len()) {
            v.ime = None;
        }
        if !v.dy.is_finite() {
            v.dy = 0.0;
        }
        if !v.left.is_finite() {
            v.left = 0.0;
        }
    }

    fn edit(&mut self, range: std::ops::Range<usize>, with: &str, kind: EditKind, now: f64) -> bool {
        let s = self.text.as_str();
        let start = floor_boundary(s, range.start);
        let end = floor_boundary(s, range.end).max(start);
        if start == end && with.is_empty() {
            return true;
        }
        if self.undo.version != self.text.version() {
            self.undo.clear();
        }
        let before = (self.view.cursor, self.view.anchor);
        let (Some(removed), Some(inserted)) = (try_copy(&s[start..end]), try_copy(with)) else {
            self.no_room = true;
            return false;
        };
        if !self.text.splice(start..end, with) {
            self.no_room = true;
            return false;
        }
        let after = start + with.len();
        self.view.cursor = after;
        self.view.anchor = after;
        self.view.next_row = true;
        self.view.h_pos = None;
        self.view.want(Reveal::Near);
        self.undo.push(Edit { at: start, removed, inserted, before, after: (after, after) }, kind, now);
        self.undo.version = self.text.version();
        true
    }

    fn undo_step(&mut self, redo: bool) -> bool {
        self.drop_preedit();
        if self.undo.version != self.text.version() {
            self.undo.clear();
            return false;
        }
        let group = if redo { self.undo.undone.pop() } else { self.undo.done.pop_back() };
        let Some(group) = group else { return false };
        let size = edit_size(&group);
        let grows = group.iter().map(|e| if redo { e.inserted.len() } else { e.removed.len() }).sum();
        if !self.text.make_room(grows) {
            self.no_room = true;
            if redo {
                self.undo.undone.push(group);
            } else {
                self.undo.done.push_back(group);
            }
            return false;
        }
        if redo {
            for e in &group {
                self.text.splice(e.at..e.at + e.removed.len(), &e.inserted);
            }
            let (c, a) = group.last().map_or((0, 0), |e| e.after);
            self.view.cursor = c;
            self.view.anchor = a;
            self.undo.bytes += size;
            self.undo.done.push_back(group);
        } else {
            for e in group.iter().rev() {
                self.text.splice(e.at..e.at + e.inserted.len(), &e.removed);
            }
            let (c, a) = group.first().map_or((0, 0), |e| e.before);
            self.view.cursor = c;
            self.view.anchor = a;
            self.undo.bytes = self.undo.bytes.saturating_sub(size);
            self.undo.undone.push(group);
        }
        self.undo.version = self.text.version();
        self.undo.last = None;
        self.clamp_view();
        self.view.next_row = true;
        self.view.h_pos = None;
        self.view.want(Reveal::Near);
        true
    }

    fn drop_preedit(&mut self) {
        if let Some((a, b, version)) = self.view.ime.take() {
            if version == self.text.version() && a <= b && b <= self.text.len() {
                let keep = self.undo.version == self.text.version();
                self.text.splice(a..b, "");
                if keep {
                    self.undo.version = self.text.version();
                }
                self.view.put(a, false);
            }
        }
    }

    fn is_blank(&self) -> bool {
        self.path.is_none() && self.text.is_empty()
    }

    fn findable(&self) -> Option<&str> {
        let (start, end) = self.view.range();
        (end > start && end - start <= FIND_LONGEST).then(|| &self.text[start..end])
    }

    fn check_gone(&mut self) {
        let Some(p) = self.path.clone() else { return };
        if self.stamp.is_none() && !self.gone {
            return;
        }
        let meta = std::fs::metadata(&p);
        let empty = meta.as_ref().is_ok_and(|m| m.is_file() && m.len() == 0);
        let missing = meta.map_or_else(|_| !p.exists(), |m| m.is_dir());
        if !self.gone {
            self.gone = missing;
            self.emptied = empty && !self.text.is_empty() && !self.edited();
            return;
        }
        if missing {
            return;
        }
        let Some((text, encoding, hash)) = read_disk(&p, self.crlf) else { return };
        if self.text != text && self.saved_text != text.as_str() {
            return;
        }
        self.gone = false;
        self.saved_text = Saved::from(text.as_str());
        self.encoding = encoding;
        self.stamp = stamp_of(&p);
        self.unsettled = self.stamp.is_some_and(just_written);
        self.disk_hash = Some(hash);
        self.disk_unknown = false;
    }

    fn changed_on_disk(&mut self) -> bool {
        let Some(p) = &self.path else { return false };
        let Some(now) = stamp_of(p) else { return false };
        let Some(stamp) = self.stamp else {
            return read_disk(p, self.crlf).is_none_or(|(text, _, _)| self.saved_text != text.as_str() && self.text != text);
        };
        if now == stamp && !self.unsettled {
            return false;
        }
        if self.disk_unknown {
            return true;
        }
        let same = match self.disk_hash {
            Some(h) => match std::fs::read(p) {
                Ok(b) => hash_bytes(&b) == h,
                Err(_) => return now != stamp,
            },
            None => match read_disk(p, self.crlf) {
                Some((text, encoding, _)) => encoding == self.encoding && self.saved_text == text.as_str(),
                None => return now != stamp,
            },
        };
        if same {
            self.stamp = Some(now);
            self.unsettled = just_written(now);
        }
        !same
    }

    fn reload_if_changed(&mut self) -> bool {
        let Some(path) = self.path.clone() else { return false };
        if self.gone || self.stamp.is_none() || self.edited() {
            return false;
        }
        let Some(now) = stamp_of(&path) else { return false };
        if now.1 == 0 && !self.text.is_empty() {
            self.emptied = true;
            return false;
        }
        if Some(now) == self.stamp {
            self.emptied = false;
        }
        if Some(now) == self.unreadable_at || (Some(now) == self.stamp && !self.unsettled) {
            return false;
        }
        let bytes = match read_all(&path, Some(now.1)) {
            Ok(bytes) => bytes,
            Err(e) => {
                if e == too_big(now.1) {
                    self.unreadable_at = Some(now);
                }
                return false;
            }
        };
        let hash = hash_bytes(&bytes);
        if !self.disk_unknown && self.disk_hash == Some(hash) {
            self.stamp = Some(now);
            self.unsettled = just_written(now);
            self.emptied = false;
            return false;
        }
        match Doc::from_bytes(&path, self.id, Some(now), bytes, hash) {
            Ok(fresh) => {
                *self = Doc { view: self.view, win: self.win, pane: self.pane, ..fresh };
                self.view.ime = None;
                self.clamp_view();
                true
            }
            Err(_) => {
                self.unreadable_at = Some(now);
                false
            }
        }
    }

    fn write(&mut self, path: PathBuf, allow_utf8: bool) -> Result<(), WriteError> {
        let mut body = Body { text: self.text.as_str(), crlf: self.crlf, encoding: self.encoding };
        if !body.fits() {
            if !allow_utf8 {
                return Err(WriteError::NeedsUtf8);
            }
            body.encoding = Encoding::Utf8;
        }
        write_file(&path, &body).map_err(|e| WriteError::Failed(e.to_string()))?;
        let encoding = body.encoding;
        let (disk_hash, saved_text) = together(body.text.len(), || hash_content(&body), || Saved::from(body.text));
        self.encoding = encoding;
        self.stamp = stamp_of(&path);
        self.unsettled = self.stamp.is_some_and(just_written);
        self.path = Some(path);
        self.saved_text = saved_text;
        self.gone = false;
        self.emptied = false;
        self.disk_unknown = false;
        self.disk_hash = Some(disk_hash);
        self.mixed_eol = false;
        self.unreadable_at = None;
        Ok(())
    }
}

type Incoming = Arc<std::sync::Mutex<Option<Vec<Vec<PathBuf>>>>>;

enum FileAction {
    Open,
    SaveAs { id: u64, close_after: bool },
}

const PLUS_WIDTH: f32 = 36.0;
const TAB_ARROW: f32 = 26.0;
const TEXT_ROUND: u8 = 8;
const TAB_SLIDE: f32 = 18.0;
const TAB_DRAG_SLIDE: f32 = 500.0;
const PANE_LEAST: f32 = 60.0;
const TAB_TOP: f32 = ICON_GAP;
const TAB_ROUND: u8 = 7;
const RESIZE_FRAME: std::time::Duration = std::time::Duration::from_millis(50);
const RESIZE_BURST: std::time::Duration = std::time::Duration::from_millis(100);
const PANE_WIDE: f32 = 120.0;
const PANE_TALL: f32 = 80.0;
const PANE_DEPTH: usize = 64;
const DRAG_SLACK: f32 = 24.0;
const FLOAT_WIDE: f32 = 470.0;
const HIDE_FIRST: bool = !cfg!(target_os = "linux");

#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Drop {
    Tabs(u64, Option<u64>),
    Pane(u64, Side),
    NewWindow,
    Nothing,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Drag {
    id: u64,
    win: u64,
    to: Drop,
}

#[derive(Clone, PartialEq, Debug)]
enum Split {
    Pane(u64),
    Pair { down: bool, at: f32, a: Box<Split>, b: Box<Split> },
}

struct Bar {
    path: Vec<bool>,
    down: bool,
    area: egui::Rect,
    line: f32,
}

fn halves(area: egui::Rect, down: bool, at: f32, gap: f32) -> (egui::Rect, egui::Rect) {
    let len = if down { area.height() } else { area.width() }.max(0.0);
    let least = PANE_LEAST.min(len / 2.0);
    let cut = (len * at).round().clamp(least, len - least);
    if down {
        area.split_top_bottom_at_y(area.top() + cut)
    } else {
        let (mut a, mut b) = area.split_left_right_at_x(area.left() + cut);
        let gap = (gap / 2.0).min(len / 4.0);
        a.max.x -= gap;
        b.min.x += gap;
        (a, b)
    }
}

fn half_of(area: egui::Rect, side: Side) -> egui::Rect {
    let (a, b) = halves(area, matches!(side, Side::Up | Side::Down), 0.5, 0.0);
    if matches!(side, Side::Left | Side::Up) { a } else { b }
}

fn nearest_side(area: egui::Rect, pos: egui::Pos2) -> Side {
    let x = (pos.x - area.left()) / area.width().max(1.0);
    let y = (pos.y - area.top()) / area.height().max(1.0);
    let mut best = (x, Side::Left);
    for other in [(1.0 - x, Side::Right), (y, Side::Up), (1.0 - y, Side::Down)] {
        if other.0 < best.0 {
            best = other;
        }
    }
    best.1
}

impl Split {
    fn collect(&self, out: &mut Vec<u64>) {
        match self {
            Split::Pane(id) => out.push(*id),
            Split::Pair { a, b, .. } => {
                a.collect(out);
                b.collect(out);
            }
        }
    }

    fn ids(&self) -> Vec<u64> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn is_split(&self) -> bool {
        matches!(self, Split::Pair { .. })
    }

    fn without(self, id: u64) -> (Option<Split>, Option<u64>) {
        match self {
            Split::Pane(p) if p == id => (None, None),
            Split::Pane(p) => (Some(Split::Pane(p)), None),
            Split::Pair { down, at, a, b } => {
                let (left, near_a) = a.without(id);
                let (right, near_b) = b.without(id);
                match (left, right) {
                    (Some(a), Some(b)) => (Some(Split::Pair { down, at, a: Box::new(a), b: Box::new(b) }), near_a.or(near_b)),
                    (None, Some(rest)) => {
                        let near = rest.ids().first().copied();
                        (Some(rest), near)
                    }
                    (Some(rest), None) => {
                        let near = rest.ids().last().copied();
                        (Some(rest), near)
                    }
                    (None, None) => (None, None),
                }
            }
        }
    }

    fn put(&mut self, target: u64, id: u64, side: Side) -> bool {
        match self {
            Split::Pane(p) if *p == target => {
                let (old, new) = (Box::new(Split::Pane(target)), Box::new(Split::Pane(id)));
                let first = matches!(side, Side::Left | Side::Up);
                let (a, b) = if first { (new, old) } else { (old, new) };
                *self = Split::Pair { down: matches!(side, Side::Up | Side::Down), at: 0.5, a, b };
                true
            }
            Split::Pane(_) => false,
            Split::Pair { a, b, .. } => a.put(target, id, side) || b.put(target, id, side),
        }
    }

    fn rects(&self, area: egui::Rect, gap: f32, out: &mut Vec<(u64, egui::Rect)>) {
        match self {
            Split::Pane(id) => out.push((*id, area)),
            Split::Pair { down, at, a, b } => {
                let (first, second) = halves(area, *down, *at, gap);
                a.rects(first, gap, out);
                b.rects(second, gap, out);
            }
        }
    }

    fn bars(&self, area: egui::Rect, gap: f32, path: &mut Vec<bool>, out: &mut Vec<Bar>) {
        if let Split::Pair { down, at, a, b } = self {
            let (first, second) = halves(area, *down, *at, gap);
            out.push(Bar { path: path.clone(), down: *down, area, line: if *down { first.bottom() } else { (first.right() + second.left()) / 2.0 } });
            path.push(false);
            a.bars(first, gap, path, out);
            path.pop();
            path.push(true);
            b.bars(second, gap, path, out);
            path.pop();
        }
    }

    fn at_mut(&mut self, path: &[bool]) -> Option<&mut f32> {
        match (self, path.split_first()) {
            (Split::Pair { at, .. }, None) => Some(at),
            (Split::Pair { a, b, .. }, Some((second, rest))) => if *second { b } else { a }.at_mut(rest),
            (Split::Pane(_), _) => None,
        }
    }

    fn write(&self, index: &dyn Fn(u64) -> Option<usize>, out: &mut String) {
        match self {
            Split::Pane(id) => out.push_str(&index(*id).map_or_else(|| "x".to_owned(), |i| i.to_string())),
            Split::Pair { down, at, a, b } => {
                out.push_str(&format!("{}{at:.4}(", if *down { 'v' } else { 'h' }));
                a.write(index, out);
                out.push(',');
                b.write(index, out);
                out.push(')');
            }
        }
    }

    fn read(text: &str, leaf: &mut dyn FnMut(usize) -> u64) -> Option<Split> {
        let mut rest = text;
        let split = Self::read_part(&mut rest, leaf, 0)?;
        rest.is_empty().then_some(split)
    }

    fn read_part(rest: &mut &str, leaf: &mut dyn FnMut(usize) -> u64, depth: usize) -> Option<Split> {
        if depth > PANE_DEPTH {
            return None;
        }
        let expect = |rest: &mut &str, c: char| -> Option<()> {
            *rest = rest.strip_prefix(c)?;
            Some(())
        };
        let down = match rest.chars().next()? {
            'h' => false,
            'v' => true,
            _ => {
                let end = rest.find([',', ')', '(']).unwrap_or(rest.len());
                let (word, after) = rest.split_at(end);
                *rest = after;
                return Some(Split::Pane(leaf(word.parse().unwrap_or(usize::MAX))));
            }
        };
        *rest = &rest[1..];
        let open = rest.find('(')?;
        let at = rest[..open].parse::<f32>().ok().filter(|n| n.is_finite())?.clamp(0.02, 0.98);
        *rest = &rest[open..];
        expect(rest, '(')?;
        let a = Self::read_part(rest, leaf, depth + 1)?;
        expect(rest, ',')?;
        let b = Self::read_part(rest, leaf, depth + 1)?;
        expect(rest, ')')?;
        Some(Split::Pair { down, at, a: Box::new(a), b: Box::new(b) })
    }
}

static SLOW_RESIZE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
fn intel_opengl(gl: Option<&eframe::glow::Context>) -> bool {
    use eframe::glow::HasContext;
    gl.is_some_and(|gl| unsafe { gl.get_parameter_string(eframe::glow::VENDOR) }.to_lowercase().contains("intel"))
}

struct Pace {
    size: Vec2,
    drawn: std::time::Instant,
    resized: Option<std::time::Instant>,
}

impl Pace {
    fn wait(&mut self, size: Vec2, now: std::time::Instant) -> std::time::Duration {
        if size != self.size && self.size != Vec2::ZERO {
            self.resized = Some(now);
        }
        self.size = size;
        let resizing = self.resized.is_some_and(|at| now.saturating_duration_since(at) < RESIZE_BURST);
        let wait = if resizing { RESIZE_FRAME.saturating_sub(now.saturating_duration_since(self.drawn)) } else { std::time::Duration::ZERO };
        self.drawn = now + wait;
        wait
    }
}

struct Pane {
    id: u64,
    active: u64,
    rect: egui::Rect,
    strip: egui::Rect,
    body: egui::Rect,
    in_bar: bool,
    numbers: f32,
    tab_rects: Vec<(u64, egui::Rect)>,
    tab_wheel: f32,
    tab_seen: u64,
    tab_off: f32,
    tab_to: f32,
    tab_view: egui::Rect,
    tabs_before: Option<Vec<(u64, String)>>,
    tab_born: std::collections::HashMap<u64, f64>,
    tab_ghosts: Vec<TabGhost>,
}

impl Pane {
    fn new(id: u64) -> Self {
        Self {
            id,
            active: 0,
            rect: egui::Rect::ZERO,
            strip: egui::Rect::ZERO,
            body: egui::Rect::ZERO,
            in_bar: false,
            numbers: 0.0,
            tab_rects: Vec::new(),
            tab_wheel: 0.0,
            tab_seen: u64::MAX,
            tab_off: 0.0,
            tab_to: 0.0,
            tab_view: egui::Rect::ZERO,
            tabs_before: None,
            tab_born: std::collections::HashMap::new(),
            tab_ghosts: Vec::new(),
        }
    }

    fn corners(&self, text: egui::Rect, window: egui::Rect) -> CornerRadius {
        let mut round = CornerRadius::same(TEXT_ROUND);
        if let Some((_, tab)) = self.tab_rects.iter().find(|(id, _)| *id == self.active) {
            let tab = tab.intersect(self.tab_view);
            let under = |from: f32| tab.width() > 0.0 && tab.left() < from + f32::from(TEXT_ROUND) && tab.right() > from;
            if under(text.left()) {
                round.nw = 0;
            }
            if under(text.right() - f32::from(TEXT_ROUND)) {
                round.ne = 0;
            }
        }
        if text.left() <= window.left() + 0.5 {
            (round.nw, round.sw) = (0, 0);
        }
        if text.right() >= window.right() - 0.5 {
            (round.ne, round.se) = (0, 0);
        }
        if text.bottom() >= window.bottom() - 0.5 {
            (round.sw, round.se) = (0, 0);
        }
        round
    }
}

fn viewport_of(win: u64) -> egui::ViewportId {
    if win == 0 { egui::ViewportId::ROOT } else { egui::ViewportId::from_hash_of(("stillpad-window", win)) }
}

struct Shell(Arc<std::sync::Mutex<Stillpad>>);

impl Shell {
    fn new(app: Stillpad) -> Self {
        let shared = Arc::new(std::sync::Mutex::new(app));
        Self::with(&shared, |app| app.me = Some(Arc::downgrade(&shared)));
        Self(shared)
    }

    fn with(app: &std::sync::Mutex<Stillpad>, work: impl FnOnce(&mut Stillpad)) -> bool {
        match app.try_lock() {
            Ok(mut app) => work(&mut app),
            Err(std::sync::TryLockError::Poisoned(e)) => work(&mut e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => return false,
        }
        true
    }
}

impl eframe::App for Shell {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !Self::with(&self.0, |app| app.logic(ctx, frame)) {
            ctx.request_repaint();
        }
    }

    fn on_exit(&mut self, #[cfg(not(target_os = "macos"))] _gl: Option<&eframe::glow::Context>) {
        Self::with(&self.0, |app| app.leaving());
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if !Self::with(&self.0, |app| eframe::App::ui(app, ui, frame)) {
            ui.ctx().request_repaint();
        }
    }
}

impl Stillpad {
    fn tabs(&self) -> Vec<usize> {
        self.tabs_of(self.w.id)
    }

    fn tabs_of(&self, win: u64) -> Vec<usize> {
        self.docs.iter().enumerate().filter(|(_, d)| d.win == win).map(|(i, _)| i).collect()
    }

    fn pane_tabs(&self, pane: u64) -> Vec<usize> {
        let win = self.w.id;
        self.docs.iter().enumerate().filter(|(_, d)| d.win == win && d.pane == pane).map(|(i, _)| i).collect()
    }

    fn pane_here(&self) -> u64 {
        self.docs.get(self.active).filter(|d| d.win == self.w.id).map_or(self.w.focus, |d| d.pane)
    }

    fn new_pane(&mut self) -> u64 {
        self.last_pane += 1;
        self.last_pane
    }

    fn windows(&self) -> Vec<&Win> {
        let mut all: Vec<&Win> = std::iter::once(&self.w).chain(&self.others).collect();
        all.sort_by_key(|w| w.id);
        all
    }

    fn first_window(&self) -> u64 {
        self.others.iter().map(|w| w.id).fold(self.w.id, u64::min)
    }

    fn settle_active(&mut self) {
        let win = self.w.id;
        self.active = self
            .index_of(self.w.active_id)
            .filter(|i| self.docs[*i].win == win)
            .or_else(|| self.tabs().first().copied())
            .unwrap_or(0);
    }

    fn enter(&mut self, win: u64) -> bool {
        if self.w.id == win {
            return true;
        }
        let Some(k) = self.others.iter().position(|w| w.id == win) else { return false };
        if let Some(id) = self.docs.get(self.active).filter(|d| d.win == self.w.id).map(|d| d.id) {
            self.w.active_id = id;
            self.sync_panes();
        }
        std::mem::swap(&mut self.w, &mut self.others[k]);
        self.settle_active();
        true
    }

    fn go_to(&mut self, i: usize) {
        let (id, win) = (self.docs[i].id, self.docs[i].win);
        if win == self.w.id {
            self.active = i;
        } else if let Some(w) = self.others.iter_mut().find(|w| w.id == win) {
            w.active_id = id;
            w.focus_editor = true;
            self.raise = Some(win);
        }
    }

    fn number_untitled(&mut self) {
        let before: Vec<(u32, bool)> = self.docs.iter().map(|d| (d.number, d.alone)).collect();
        let alone = self.docs.iter().filter(|d| d.path.is_none()).count() == 1;
        let mut used = std::collections::HashSet::new();
        for doc in &mut self.docs {
            doc.alone = alone;
            if doc.path.is_some() || alone || !used.insert(doc.number) {
                doc.number = 0;
            }
        }
        let mut next = 1;
        for doc in self.docs.iter_mut().filter(|d| d.path.is_none() && d.number == 0) {
            while used.contains(&next) {
                next += 1;
            }
            doc.number = next;
            used.insert(next);
        }
        if self.docs.iter().map(|d| (d.number, d.alone)).ne(before) {
            self.repaint_all = true;
        }
    }

    fn sync_panes(&mut self) {
        self.number_untitled();
        let win = self.w.id;
        let mut leaves = self.w.shown.ids();
        if !leaves.contains(&self.w.focus) {
            self.w.focus = leaves[0];
        }
        let home = self.w.focus;
        for doc in self.docs.iter_mut().filter(|d| d.win == win) {
            if !leaves.contains(&doc.pane) {
                doc.pane = home;
            }
        }
        leaves.retain(|pane| {
            let empty = self.pane_tabs(*pane).is_empty();
            if empty {
                self.close_pane(*pane);
            }
            !empty
        });
        self.w.panes.retain(|p| leaves.contains(&p.id));
        for id in leaves {
            if !self.w.panes.iter().any(|p| p.id == id) {
                self.w.panes.push(Pane::new(id));
            }
        }
        self.w.focus = self.pane_here();
        let (focus, active) = (self.w.focus, self.docs[self.active].id);
        for k in 0..self.w.panes.len() {
            let id = self.w.panes[k].id;
            if id == focus {
                self.w.panes[k].active = active;
                continue;
            }
            let mine: Vec<u64> = self.pane_tabs(id).iter().map(|i| self.docs[*i].id).collect();
            if !mine.contains(&self.w.panes[k].active) {
                self.w.panes[k].active = mine.first().copied().unwrap_or(0);
            }
        }
    }

    fn close_pane(&mut self, pane: u64) {
        if self.w.shown.is_split() {
            let shown = std::mem::replace(&mut self.w.shown, Split::Pane(pane));
            if let Some(rest) = shown.without(pane).0 {
                self.w.shown = rest;
            }
        }
    }

    fn leave(&mut self, i: usize) -> Option<u64> {
        let (id, pane) = (self.docs[i].id, self.docs[i].pane);
        let mine = self.pane_tabs(pane);
        let k = mine.iter().position(|j| *j == i)?;
        let beside = mine.get(k + 1).or_else(|| k.checked_sub(1).and_then(|k| mine.get(k))).map(|j| self.docs[*j].id);
        if let Some(p) = self.w.panes.iter_mut().find(|p| p.id == pane && p.active == id) {
            p.active = beside.unwrap_or(0);
        }
        if i != self.active {
            return self.docs.get(self.active).map(|d| d.id);
        }
        beside
            .or_else(|| {
                let near = self.w.shown.clone().without(pane).1?;
                self.w.panes.iter().find(|p| p.id == near).map(|p| p.active).filter(|id| self.index_of(*id).is_some())
            })
            .or_else(|| self.tabs().into_iter().find(|j| *j != i).map(|j| self.docs[j].id))
    }

    fn drop_window(&mut self) {
        let Some(k) = (0..self.others.len()).max_by_key(|k| self.others[*k].focused_at) else { return };
        let first = self.first_window();
        let next = self.others.remove(k);
        let mut gone = std::mem::replace(&mut self.w, next);
        if gone.id == 0 && HIDE_FIRST {
            self.root_gone = true;
        } else if gone.id == 0 {
            let from = self.w.id;
            for doc in self.docs.iter_mut().filter(|d| d.win == from) {
                doc.win = 0;
            }
            gone.shown = self.w.shown.clone();
            gone.panes = std::mem::take(&mut self.w.panes);
            gone.active_id = self.w.active_id;
            gone.focus = self.w.focus;
            gone.dragging = None;
            gone.press = None;
            self.w = gone;
        }
        self.settle_active();
        self.sync_panes();
        if !self.windows().iter().any(|w| w.id == self.front) {
            self.front = self.w.id;
        }
        if self.first_window() != first {
            let (at, maximized) = self.windows().first().map_or((None, false), |w| (w.at, w.maximized));
            self.settings.window = at.or(self.settings.window);
            self.settings.maximized = maximized;
            self.place_changed_at = Some(self.now());
        }
        self.w.focus_editor = true;
        self.raise = Some(self.w.id);
        self.windows_changed = true;
        self.touch();
    }

    fn move_tab(&mut self, id: u64, to_win: u64, to: Drop) {
        let Some(i) = self.index_of(id) else { return };
        let back = self.w.id;
        let (from_win, from_pane) = (self.docs[i].win, self.docs[i].pane);
        let next = self.leave(i);
        let pane = match to {
            Drop::Tabs(pane, _) => pane,
            _ => self.new_pane(),
        };
        self.docs[i].win = to_win;
        self.docs[i].pane = pane;
        let doc = self.docs.remove(i);
        let at = match to {
            Drop::Tabs(_, Some(before)) => self.index_of(before).unwrap_or(self.docs.len()),
            _ => self.docs.len(),
        };
        self.docs.insert(at, doc);
        match next.and_then(|n| self.index_of(n)).filter(|n| self.docs[*n].win == from_win) {
            Some(n) => self.active = n,
            None if to_win == from_win => self.active = self.index_of(id).unwrap_or(0),
            None => self.drop_window(),
        }
        if to_win != from_win && self.w.id == from_win {
            self.sync_panes();
        }
        let Some(i) = self.index_of(id) else { return };
        let win = self.docs[i].win;
        if self.enter(win) {
            self.active = self.index_of(id).unwrap_or(0);
            self.docs[i].pane = pane;
            if let Drop::Pane(target, side) = to {
                if !self.w.shown.put(target, pane, side) {
                    self.docs[i].pane = if win == from_win { from_pane } else { self.w.focus };
                }
            }
            self.sync_panes();
            self.w.focus_editor = true;
        }
        if win != back {
            self.raise = Some(win);
            self.windows_changed = true;
        }
        self.enter(back);
        self.repaint_all = true;
        self.touch();
    }

    fn tear_out(&mut self, id: u64, ctx: &egui::Context, pos: egui::Pos2) {
        let (inner, native) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().native_pixels_per_point));
        let native = native.unwrap_or(1.0);
        let px = native * ctx.zoom_factor();
        let size = self.w.at.map_or_else(|| ctx.content_rect().size(), |p| Vec2::new(p.width, p.height));
        let corner = inner.map_or(egui::Pos2::ZERO, |r| r.min + pos.to_vec2() - Vec2::new(ICON_SLOT + 60.0, TAB_BAR_HEIGHT / 2.0));
        self.last_win += 1;
        let mut win = Win::new(self.last_win);
        win.born = Some(Place {
            x: (corner.x * px).round() as i32,
            y: (corner.y * px).round() as i32,
            width: size.x.max(MIN_WIDTH),
            height: size.y.max(MIN_HEIGHT),
            scale: native,
        });
        win.at = win.born;
        win.born_from_drag = inner.is_some();
        let pane = self.new_pane();
        win.shown = Split::Pane(pane);
        win.focus = pane;
        win.active_id = id;
        let new = win.id;
        self.others.push(win);
        self.move_tab(id, new, Drop::Tabs(pane, None));
        self.raise = None;
    }

    fn drop_at(&self, w: &Win, pos: egui::Pos2, id: u64) -> Drop {
        let before = |p: &Pane| p.tab_rects.iter().find(|(_, r)| pos.x < r.center().x).map(|(id, _)| *id);
        if pos.y < TAB_BAR_HEIGHT {
            let away = |p: &Pane| (p.strip.left() - pos.x).max(pos.x - p.strip.right()).max(0.0);
            let near = w.panes.iter().filter(|p| p.in_bar).min_by(|a, b| away(a).total_cmp(&away(b)));
            return near.map_or(Drop::Nothing, |p| Drop::Tabs(p.id, before(p)));
        }
        let Some(p) = w.panes.iter().find(|p| p.rect.expand2(Vec2::new(TAB_TOP / 2.0, 0.0)).contains(pos)) else { return Drop::Nothing };
        if pos.y < p.body.top() {
            return Drop::Tabs(p.id, before(p));
        }
        let side = nearest_side(p.body, pos);
        let half = half_of(p.body, side);
        let alone = !self.docs.iter().any(|d| d.win == w.id && d.pane == p.id && d.id != id);
        if half.width() < PANE_WIDE || half.height() < PANE_TALL || alone {
            return Drop::Nothing;
        }
        Drop::Pane(p.id, side)
    }

    fn window_under(&self, ctx: &egui::Context, pos: egui::Pos2, id: u64) -> Option<(u64, Drop)> {
        let at = self.w.screen?.min + pos.to_vec2() * self.w.px;
        if !ours_at(at) {
            return None;
        }
        let mut others: Vec<&Win> = self.others.iter().filter(|w| w.screen.is_some_and(|s| s.contains(at))).collect();
        others.sort_by_key(|w| std::cmp::Reverse(w.focused_at));
        let hidden = |w: &Win| ctx.input(|i| i.raw.viewports.get(&viewport_of(w.id)).and_then(|v| v.minimized).unwrap_or(false));
        let w = others.into_iter().find(|w| !hidden(w))?;
        let local = ((at - w.screen?.min) / w.px).to_pos2();
        Some((w.id, self.drop_at(w, local, id)))
    }

    fn drop_for(&self, ctx: &egui::Context, pos: egui::Pos2, id: u64) -> (u64, Drop) {
        let me = self.w.id;
        let own = ctx.content_rect();
        if own.contains(pos) {
            return (me, self.drop_at(&self.w, pos, id));
        }
        if let Some(hit) = self.window_under(ctx, pos, id) {
            return hit;
        }
        if own.expand(DRAG_SLACK).contains(pos) {
            let inside = own.shrink2((own.size() / 2.0).clamp(Vec2::ZERO, Vec2::splat(1.0))).clamp(pos);
            return (me, if pos.y < TAB_BAR_HEIGHT { self.drop_at(&self.w, inside, id) } else { Drop::Nothing });
        }
        (me, if self.tabs().len() > 1 { Drop::NewWindow } else { Drop::Nothing })
    }

    fn before_press(&mut self) {
        let Some(active) = self.w.press else { return };
        if let Some(i) = self.index_of(active).filter(|i| self.docs[*i].win == self.w.id) {
            self.active = i;
            self.sync_panes();
        }
    }

    fn reorder(&mut self, id: u64, pane: u64, x: f32) {
        let ids: Vec<u64> = self.pane_tabs(pane).iter().map(|i| self.docs[*i].id).collect();
        let Some(rects) = self.w.panes.iter().find(|p| p.id == pane).map(|p| &p.tab_rects) else { return };
        let Some(target) = rects.iter().find(|(_, r)| x < r.right()).or(rects.last()).map(|r| r.0) else { return };
        let (Some(from), Some(to)) = (ids.iter().position(|i| *i == id), ids.iter().position(|i| *i == target)) else { return };
        if from == to {
            return;
        }
        let active_id = self.docs[self.active].id;
        let Some(i) = self.index_of(id) else { return };
        let doc = self.docs.remove(i);
        let at = self.index_of(target).map_or(self.docs.len(), |j| j + usize::from(to > from));
        self.docs.insert(at, doc);
        self.active = self.index_of(active_id).unwrap_or(at);
        self.touch();
    }

    fn handle_drag(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.w.press = None;
            self.w.drag_off = false;
        }
        let me = self.w.id;
        let Some((id, dropped)) = self.w.dragging.take() else {
            if !self.w.drag_off && self.drag.is_some_and(|d| self.docs.iter().any(|doc| doc.id == d.id && doc.win == me)) {
                self.before_press();
                self.w.drag_off = true;
                self.end_drag();
            }
            return;
        };
        let here = self.index_of(id).is_some();
        let Some(pos) = ctx.pointer_interact_pos().filter(|_| here && !self.w.drag_off && !self.has_dialog()) else {
            self.end_drag();
            return;
        };
        let (win, to) = self.drop_for(ctx, pos, id);
        let home = self.index_of(id).map(|i| self.docs[i].pane);
        let own_strip = win == me && matches!(to, Drop::Tabs(pane, _) if Some(pane) == home);
        if own_strip {
            if let Some(i) = self.index_of(id) {
                self.active = i;
                self.w.focus_editor = true;
            }
            self.reorder(id, home.unwrap_or(0), pos.x);
        } else {
            self.before_press();
        }
        if !dropped {
            let drag = Some(Drag { id, win, to });
            if self.drag != drag {
                self.drag = drag;
                self.repaint_all = !self.others.is_empty();
                ctx.request_repaint();
            }
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            return;
        }
        self.end_drag();
        self.w.press = None;
        match to {
            Drop::Nothing => {}
            Drop::NewWindow => self.tear_out(id, ctx, pos),
            _ if own_strip => {}
            _ => self.move_tab(id, win, to),
        }
        ctx.request_repaint();
    }

    fn end_drag(&mut self) {
        if self.drag.take().is_some() {
            self.repaint_all = true;
        }
    }

    fn paint_drop(&self, ctx: &egui::Context) {
        let Some(drag) = self.drag else { return };
        let p = palette(ctx.theme());
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
        if drag.win == self.w.id {
            match drag.to {
                Drop::Pane(target, side) => {
                    if let Some(pane) = self.w.panes.iter().find(|p| p.id == target) {
                        let half = half_of(pane.body, side).shrink(4.0);
                        painter.rect_filled(half, 8.0, p.accent.gamma_multiply(0.22));
                        painter.rect_stroke(half, 8.0, Stroke::new(1.5, p.accent), egui::StrokeKind::Inside);
                    }
                }
                Drop::Tabs(target, before) if !self.docs.iter().any(|d| d.id == drag.id && d.win == self.w.id && d.pane == target) => {
                    if let Some(pane) = self.w.panes.iter().find(|p| p.id == target) {
                        let x = before
                            .and_then(|id| pane.tab_rects.iter().find(|r| r.0 == id).map(|r| r.1.left()))
                            .or(pane.tab_rects.last().map(|r| r.1.right()))
                            .unwrap_or(pane.strip.left())
                            .clamp(pane.strip.left(), pane.strip.right().max(pane.strip.left()));
                        let line = [egui::pos2(x, pane.strip.top() + 8.0), egui::pos2(x, pane.strip.bottom())];
                        painter.line_segment(line, Stroke::new(2.0, p.accent));
                    }
                }
                _ => {}
            }
        }
        let Some(doc) = self.docs.iter().find(|d| d.id == drag.id && d.win == self.w.id) else { return };
        let on_strip = drag.win == self.w.id && matches!(drag.to, Drop::Tabs(pane, _) if pane == doc.pane);
        let Some(pos) = ctx.pointer_interact_pos().filter(|_| !on_strip) else { return };
        let mut name = doc.name();
        if name.chars().count() > 32 {
            name = name.chars().take(31).chain(['…']).collect();
        }
        let galley = painter.layout_no_wrap(name, FontId::proportional(13.0), p.text);
        let rect = egui::Rect::from_min_size(pos + Vec2::new(12.0, 10.0), galley.size() + Vec2::new(20.0, 12.0));
        painter.rect_filled(rect, 6.0, p.bar);
        painter.rect_stroke(rect, 6.0, Stroke::new(1.0, p.outline), egui::StrokeKind::Inside);
        painter.galley(rect.min + Vec2::new(10.0, 6.0), galley, p.text);
    }

    fn side_gap(&self) -> f32 {
        if self.settings.line_numbers { 0.0 } else { TAB_TOP }
    }

    fn number_width(&self, doc: usize, digit: f32) -> f32 {
        if !self.settings.line_numbers {
            return 0.0;
        }
        let digits = self.docs[doc].text.line_count().to_string().len().max(NUMBER_DIGITS);
        (NUMBER_LEFT + digits as f32 * digit + NUMBER_RIGHT).ceil()
    }

    fn digit_size(&self, ui: &egui::Ui) -> Vec2 {
        ui.painter().layout_no_wrap("0".into(), FontId::monospace(self.settings.font_size as f32), Color32::WHITE).size()
    }

    fn lay_panes(&mut self, area: egui::Rect, bar: egui::Rect, digit: f32) {
        let mut rects = Vec::new();
        self.w.shown.rects(area, self.side_gap(), &mut rects);
        let least = TAB_MIN_WIDTH + PLUS_WIDTH;
        let needed = |app: &Self, id: u64| {
            let pane = app.w.panes.iter().find(|p| p.id == id);
            pane.and_then(|p| app.index_of(p.active)).map_or(0.0, |i| app.number_width(i, digit))
        };
        let at_left = |rect: &egui::Rect| rect.left() <= area.left();
        let widest = rects.iter().filter(|(_, rect)| at_left(rect)).map(|(id, _)| needed(self, *id)).fold(bar.left() - area.left(), f32::max);
        for (id, rect) in rects {
            let Some(at) = self.w.panes.iter().position(|p| p.id == id) else { continue };
            let numbers = if self.settings.line_numbers && at_left(&rect) { widest } else { needed(self, id) }.min((rect.width() / 2.0).floor().max(0.0));
            let p = &mut self.w.panes[at];
            let start = if at_left(&rect) { bar.left() } else { rect.left() };
            let right = if rect.right() >= area.right() { bar.right() } else { rect.right() - 4.0 };
            p.rect = rect;
            p.in_bar = rect.top() <= area.top() && (!self.w.shown.is_split() || right - start >= least);
            p.numbers = numbers;
            if p.in_bar {
                let left = (rect.left() + numbers).min(right - least).max(start);
                p.strip = egui::Rect::from_min_max(egui::pos2(left, bar.top()), egui::pos2(right.max(left + PLUS_WIDTH), bar.bottom()));
                p.body = rect;
            } else {
                (p.strip, p.body) = rect.split_top_bottom_at_y(rect.top() + TAB_BAR_HEIGHT.min(rect.height()));
                p.strip.min.x += numbers.min((rect.width() - least).max(0.0));
            }
        }
    }

    fn panes(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = palette(ctx.theme());
        let area = ui.max_rect();
        let digit = self.digit_size(ui).x;
        let starts = |app: &Self| app.w.panes.iter().map(|p| (p.id, p.strip.left())).collect::<Vec<_>>();
        let drawn = starts(self);
        self.sync_panes();
        self.lay_panes(area, self.w.bar, digit);
        if starts(self) != drawn {
            ctx.request_repaint();
        }
        if !self.w.shown.is_split() {
            self.w.float_shift = Vec2::ZERO;
            self.w.float_room = ui.max_rect().size();
            self.editor(ui, self.active, true);
            return;
        }
        let me = self.w.id;
        let lower: Vec<u64> = self.w.panes.iter().filter(|p| !p.in_bar).map(|p| p.id).collect();
        for id in lower {
            let Some(row) = self.w.panes.iter().find(|p| p.id == id).map(|p| p.rect.with_max_y(p.body.top())) else { continue };
            ui.painter().rect_filled(row, 0.0, p.bar);
            self.move_window(ui, row, ("drag", id));
            self.tab_strip(ui, id);
            if self.w.id != me {
                return;
            }
        }
        let drawn = starts(self);
        self.sync_panes();
        self.lay_panes(area, self.w.bar, digit);
        if starts(self) != drawn {
            ctx.request_repaint();
        }
        if self.w.find_open {
            self.refresh_find();
        }
        let focus = self.w.focus;
        let mut pressed = None;
        let parts: Vec<(u64, egui::Rect, egui::Rect)> = self.w.panes.iter().map(|p| (p.active, p.rect, p.body)).collect();
        for (doc, rect, body) in parts {
            let Some(i) = self.index_of(doc) else { continue };
            let live = self.docs[i].pane == focus;
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt(("pane", self.docs[i].pane)));
            inner.set_clip_rect(body.intersect(ui.clip_rect()));
            if body.height() > 1.0 && self.editor(&mut inner, i, live) {
                pressed = Some(doc);
            }
            if live {
                self.w.float_room = body.size();
                let shift = area.max - rect.max;
                self.w.float_shift = Vec2::new(shift.x.min((area.width() - FLOAT_WIDE).max(0.0)), shift.y);
            }
        }
        let mut bars = Vec::new();
        self.w.shown.bars(area, self.side_gap(), &mut Vec::new(), &mut bars);
        for bar in bars {
            let line = if bar.down {
                egui::Rect::from_min_max(egui::pos2(bar.area.left(), bar.line), egui::pos2(bar.area.right(), bar.line))
            } else {
                egui::Rect::from_min_max(egui::pos2(bar.line, bar.area.top()), egui::pos2(bar.line, bar.area.bottom()))
            };
            let grip = line.expand2(if bar.down { Vec2::new(0.0, 3.0) } else { Vec2::new(4.0, 0.0) });
            let sense = if self.has_dialog() { Sense::hover() } else { Sense::click_and_drag() };
            let icon = if bar.down { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::ResizeHorizontal };
            let resp = ui.interact(grip, egui::Id::unique(("pane-bar", self.w.id, &bar.path)), sense).on_hover_cursor(icon);
            if resp.hovered() || resp.dragged() {
                ui.painter().line_segment([line.min, line.max], Stroke::new(3.0, p.accent));
            }
            let len = if bar.down { bar.area.height() } else { bar.area.width() }.max(1.0);
            let wanted = if resp.double_clicked() {
                Some(0.5)
            } else if resp.dragged() {
                resp.interact_pointer_pos().map(|pos| {
                    let along = if bar.down { pos.y - bar.area.top() } else { pos.x - bar.area.left() };
                    let least = (PANE_LEAST / len).min(0.5);
                    (along / len).clamp(least, 1.0 - least).clamp(0.02, 0.98)
                })
            } else {
                None
            };
            if let (Some(wanted), Some(at)) = (wanted, self.w.shown.at_mut(&bar.path)) {
                if *at != wanted {
                    *at = wanted;
                    self.touch();
                    ctx.request_repaint();
                }
            }
        }
        if let Some(i) = pressed.and_then(|id| self.index_of(id)).filter(|i| *i != self.active) {
            self.active = i;
            self.sync_panes();
            ctx.request_repaint();
        }
    }

    fn child(&mut self, ui: &mut egui::Ui, win: u64) {
        self.guarded(|app| {
            if app.enter(win) {
                let ctx = ui.ctx().clone();
                app.track_window(&ctx);
                app.handle_close(&ctx);
                app.note_focus(&ctx);
                app.draw_window(ui, None);
            }
        });
    }

    fn show_others(&self, ctx: &egui::Context) {
        let Some(me) = &self.me else { return };
        for w in std::iter::once(&self.w).chain(&self.others).filter(|w| w.id != 0) {
            let mut builder = egui::ViewportBuilder::default()
                .with_title(APP_NAME)
                .with_inner_size(w.born.map_or([960.0, 640.0], |p| [p.width, p.height]))
                .with_min_inner_size([MIN_WIDTH, MIN_HEIGHT])
                .with_maximized(w.born_maximized)
                .with_drag_and_drop(true)
                .with_decorations(false)
                .with_active(w.born_from_drag);
            if let Some(p) = w.born.filter(|_| cfg!(windows) || w.born_from_drag) {
                builder = builder.with_position(egui::pos2(p.x as f32, p.y as f32) / p.scale);
            }
            let (me, win) = (me.clone(), w.id);
            ctx.show_viewport_deferred(viewport_of(win), builder, move |ui, _| {
                if let Some(app) = me.upgrade() {
                    if !Shell::with(&app, |app| app.child(ui, win)) {
                        ui.ctx().request_repaint();
                    }
                }
            });
        }
    }

    fn note_focus(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if focused && self.front != self.w.id {
            self.front = self.w.id;
        }
        if focused && !self.w.was_focused {
            self.focus_count += 1;
            self.w.focused_at = self.focus_count;
            let reloaded = self.reload_changed();
            self.after_reload(reloaded);
        }
        if !focused && self.w.was_focused {
            self.flush_session();
        }
        self.w.was_focused = focused;
    }

    fn after_frame(&mut self, ctx: &egui::Context) {
        let s = &self.settings;
        let look = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (self.has_dialog(), self.front, s.line_numbers, s.line_wrap, s.show_whitespace, s.status_bar, s.font_size, s.tab_size).hash(&mut h);
            (s.scheme.key(), s.auto_save, s.spell_check, s.close_with_last_tab, s.match_case, s.update_asked, self.downloading, &s.latest_release).hash(&mut h);
            h.finish()
        };
        let changed = std::mem::replace(&mut self.look, look) != look;
        if (changed || std::mem::take(&mut self.repaint_all)) && !self.others.is_empty() {
            for w in std::iter::once(&self.w).chain(&self.others) {
                ctx.request_repaint_of(viewport_of(w.id));
            }
        }
        if std::mem::take(&mut self.windows_changed) {
            ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
        if let Some(win) = self.raise.take().filter(|win| self.windows().iter().any(|w| w.id == *win)) {
            ctx.send_viewport_cmd_to(viewport_of(win), ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(viewport_of(win), ViewportCommand::Focus);
            ctx.request_repaint_of(viewport_of(win));
        }
    }

    fn saved_windows(&self) -> Vec<SavedWin> {
        let all = self.windows();
        if all.len() == 1 && !self.w.shown.is_split() {
            return Vec::new();
        }
        all.into_iter()
            .map(|w| {
                let here = w.id == self.w.id;
                let active = if here { self.docs.get(self.active).map_or(0, |d| d.id) } else { w.active_id };
                let top = |pane: u64| {
                    let focused = self.index_of(active).filter(|i| self.docs[*i].win == w.id && self.docs[*i].pane == pane);
                    focused.or_else(|| w.panes.iter().find(|p| p.id == pane).and_then(|p| self.index_of(p.active)))
                };
                let mut layout = String::new();
                w.shown.write(&top, &mut layout);
                SavedWin { id: w.id, at: w.at, maximized: w.maximized, active: self.index_of(active).unwrap_or(0), layout, panes: w.shown.ids() }
            })
            .collect()
    }

    fn session(&self) -> std::io::Result<Vec<u8>> {
        let windows = self.saved_windows();
        let active = windows.first().map_or(self.active, |w| w.active);
        session_bytes(&self.docs, active, &windows)
    }

    fn save_tabs(&self) -> std::io::Result<()> {
        write_session(&session_path(), &self.session()?)
    }

    fn restore_windows(&mut self, saved: Vec<SavedWin>, first_id: u64) {
        let id_at = |tab: usize| u64::try_from(tab).ok().and_then(|t| first_id.checked_add(t)).and_then(|t| t.checked_add(1));
        for doc in &mut self.docs {
            if doc.win as usize >= saved.len() {
                doc.win = 0;
            }
        }
        let mut wins = Vec::new();
        for (n, s) in saved.into_iter().enumerate() {
            let n = n as u64;
            let mine: Vec<u64> = self.docs.iter().filter(|d| d.win == n).map(|d| d.id).collect();
            let Some(first) = mine.first().copied() else { continue };
            let id = wins.len() as u64;
            for doc in self.docs.iter_mut().filter(|d| d.win == n) {
                doc.win = id;
            }
            let mut w = Win::new(id);
            let mut leaves: Vec<(u64, Option<u64>)> = Vec::new();
            let mut last = self.last_pane;
            let shown = Split::read(&s.layout, &mut |tab| {
                last += 1;
                leaves.push((last, id_at(tab).filter(|id| mine.contains(id))));
                last
            });
            if shown.is_none() {
                leaves.truncate(1);
            }
            if leaves.is_empty() {
                last += 1;
                leaves.push((last, None));
            }
            self.last_pane = last;
            w.shown = shown.unwrap_or(Split::Pane(leaves[0].0));
            for doc in self.docs.iter_mut().filter(|d| d.win == id) {
                let told = usize::try_from(doc.pane).ok().and_then(|n| leaves.get(n));
                let top = leaves.iter().find(|l| l.1 == Some(doc.id));
                doc.pane = told.or(top).unwrap_or(&leaves[0]).0;
            }
            w.active_id = id_at(s.active).filter(|id| mine.contains(id)).unwrap_or(first);
            w.focus = leaves[0].0;
            for (pane, active) in leaves {
                let mut p = Pane::new(pane);
                p.active = active.unwrap_or(0);
                w.panes.push(p);
            }
            w.at = s.at;
            w.maximized = s.maximized;
            if id == 0 {
                w.at = self.settings.window;
                w.maximized = self.settings.maximized;
            }
            w.born = w.at;
            w.born_maximized = w.maximized;
            wins.push(w);
        }
        if wins.is_empty() {
            for doc in &mut self.docs {
                doc.pane = 0;
            }
            return;
        }
        self.last_win = wins.len() as u64 - 1;
        self.w = wins.remove(0);
        self.others = wins;
        self.settle_active();
        self.sync_panes();
        for win in 1..=self.last_win {
            if self.enter(win) {
                self.sync_panes();
            }
        }
        self.enter(0);
    }
}

#[cfg(windows)]
struct ParentWindow(std::num::NonZeroIsize);

#[cfg(windows)]
impl winit::raw_window_handle::HasWindowHandle for ParentWindow {
    fn window_handle(&self) -> Result<winit::raw_window_handle::WindowHandle<'_>, winit::raw_window_handle::HandleError> {
        let raw = winit::raw_window_handle::Win32WindowHandle::new(self.0);
        Ok(unsafe { winit::raw_window_handle::WindowHandle::borrow_raw(raw.into()) })
    }
}

#[cfg(windows)]
impl winit::raw_window_handle::HasDisplayHandle for ParentWindow {
    fn display_handle(&self) -> Result<winit::raw_window_handle::DisplayHandle<'_>, winit::raw_window_handle::HandleError> {
        Ok(winit::raw_window_handle::DisplayHandle::windows())
    }
}

fn file_box(frame: Option<&eframe::Frame>) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new();
    if let Some(frame) = frame {
        return dialog.set_parent(frame);
    }
    #[cfg(windows)]
    if let Some(window) = std::num::NonZeroIsize::new(unsafe { GetActiveWindow() }) {
        return dialog.set_parent(&ParentWindow(window));
    }
    dialog
}

#[cfg(all(windows, not(test)))]
#[repr(C)]
struct WinPoint {
    x: i32,
    y: i32,
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    #[cfg(not(test))]
    fn WindowFromPoint(at: WinPoint) -> isize;
    #[cfg(not(test))]
    fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
    fn EnumThreadWindows(thread: u32, each: unsafe extern "system" fn(isize, isize) -> i32, extra: isize) -> i32;
    fn IsWindowVisible(window: isize) -> i32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}

#[cfg(all(windows, not(test)))]
fn ours_at(at: egui::Pos2) -> bool {
    let mut process = 0;
    let found = unsafe {
        let window = WindowFromPoint(WinPoint { x: at.x as i32, y: at.y as i32 });
        window != 0 && GetWindowThreadProcessId(window, &mut process) != 0
    };
    found && process == std::process::id()
}

#[cfg(any(not(windows), test))]
fn ours_at(_at: egui::Pos2) -> bool {
    true
}

#[cfg(windows)]
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(window: isize, attribute: u32, value: *const u32, size: u32) -> i32;
}

#[cfg(windows)]
const DWMWA_BORDER_COLOR: u32 = 34;
#[cfg(windows)]
const DWMWA_CAPTION_COLOR: u32 = 35;
#[cfg(windows)]
const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;

#[cfg(windows)]
fn flatten_edges(bar: Color32) {
    unsafe extern "system" fn each(window: isize, color: isize) -> i32 {
        unsafe {
            if GetWindow(window, 4) == 0 {
                DwmSetWindowAttribute(window, DWMWA_BORDER_COLOR, &DWMWA_COLOR_NONE, 4);
                DwmSetWindowAttribute(window, DWMWA_CAPTION_COLOR, &(color as u32), 4);
            }
        }
        1
    }
    let color = u32::from_le_bytes([bar.r(), bar.g(), bar.b(), 0]);
    unsafe { EnumThreadWindows(GetCurrentThreadId(), each, color as isize) };
}

#[cfg(not(windows))]
fn flatten_edges(_bar: Color32) {}

#[cfg(windows)]
fn set_all_window_icons() {
    unsafe extern "system" fn each(window: isize, _: isize) -> i32 {
        unsafe {
            if IsWindowVisible(window) != 0 && GetWindow(window, 4) == 0 {
                give_icons(window);
            }
        }
        1
    }
    unsafe { EnumThreadWindows(GetCurrentThreadId(), each, 0) };
}

#[cfg(not(windows))]
fn set_all_window_icons() {}

struct Win {
    id: u64,
    shown: Split,
    active_id: u64,
    focus: u64,
    at: Option<Place>,
    maximized: bool,
    born: Option<Place>,
    born_maximized: bool,
    born_from_drag: bool,
    screen: Option<egui::Rect>,
    px: f32,
    panes: Vec<Pane>,
    bar: egui::Rect,
    pace: Pace,
    float_shift: Vec2,
    float_room: Vec2,
    find_size: [Option<f32>; 2],
    find_grab: Vec2,
    focused_at: u64,
    press: Option<u64>,
    dragging: Option<(u64, bool)>,
    drag_off: bool,
    theme_open: bool,
    scheme_open: bool,
    languages_open: bool,
    focus_editor: bool,
    was_focused: bool,
    placed: bool,
    last_title: String,
    icon: Option<(usize, egui::TextureHandle)>,
    on_edge: bool,
    icons_set: bool,
    find_open: bool,
    find_text: String,
    find_matches: Vec<(usize, usize)>,
    find_index: Option<usize>,
    find_anchor: usize,
    find_last: (u64, String),
    find_select: bool,
    find_focus: bool,
    find_select_all: bool,
    find_cache: (u64, String, bool, usize, u64),
    goto_open: bool,
    goto_text: String,
    goto_focus: bool,
    goto_select_all: bool,
    reveal: Option<(u64, usize)>,
    zoom_acc: f32,
    bar_clicked_at: f64,
    place_key: (u64, usize, usize, usize),
    place: (usize, usize, usize),
    editor_select: Option<(u64, usize, usize)>,
    held: Vec<egui::Event>,
    edge: Option<(Color32, bool)>,
    text_menu: Option<TextMenu>,
}

impl Win {
    fn new(id: u64) -> Self {
        Self {
            id,
            shown: Split::Pane(0),
            active_id: 0,
            focus: 0,
            at: None,
            maximized: false,
            born: None,
            born_maximized: false,
            born_from_drag: false,
            screen: None,
            px: 1.0,
            panes: Vec::new(),
            bar: egui::Rect::ZERO,
            pace: Pace { size: Vec2::ZERO, drawn: std::time::Instant::now(), resized: None },
            float_shift: Vec2::ZERO,
            float_room: Vec2::ZERO,
            find_size: [None; 2],
            find_grab: Vec2::ZERO,
            focused_at: 0,
            press: None,
            dragging: None,
            drag_off: false,
            theme_open: false,
            scheme_open: false,
            languages_open: false,
            focus_editor: true,
            was_focused: true,
            placed: false,
            last_title: String::new(),
            icon: None,
            on_edge: false,
            icons_set: !cfg!(windows),
            find_open: false,
            find_text: String::new(),
            find_matches: Vec::new(),
            find_index: None,
            find_anchor: 0,
            find_last: (u64::MAX, String::new()),
            find_select: false,
            find_focus: false,
            find_select_all: false,
            find_cache: (u64::MAX, String::new(), false, 0, 0),
            goto_open: false,
            goto_text: String::new(),
            goto_focus: false,
            goto_select_all: false,
            reveal: None,
            zoom_acc: 0.0,
            bar_clicked_at: f64::NEG_INFINITY,
            place_key: (0, 0, 0, 0),
            place: (1, 1, 0),
            editor_select: None,
            held: Vec::new(),
            edge: None,
            text_menu: None,
        }
    }
}

struct Stillpad {
    docs: Vec<Doc>,
    active: usize,
    next_id: u64,
    asking: Option<u64>,
    quit: bool,
    settings: Settings,
    update_result: Arc<std::sync::Mutex<Option<String>>>,
    update_started: bool,
    update_download: Arc<std::sync::Mutex<Option<Result<PathBuf, String>>>>,
    downloading: bool,
    allow_close: bool,
    errors: Vec<String>,
    started: std::time::Instant,
    edited_at: std::collections::HashMap<u64, f64>,
    auto_paused: std::collections::HashSet<u64>,
    conflict: Option<u64>,
    convert: Option<(u64, PathBuf, bool)>,
    pending: Option<FileAction>,
    use_session: bool,
    recovery_files: Vec<PathBuf>,
    keeping: Option<(std::thread::JoinHandle<std::io::Result<Vec<PathBuf>>>, bool)>,
    keep_bytes: usize,
    session_changed: bool,
    session_saved_at: f64,
    session_failed: bool,
    incoming: Incoming,
    place_changed_at: Option<f64>,
    files_checked_at: f64,
    conflict_close: bool,
    message_since: Option<f64>,
    crashed: bool,
    w: Win,
    others: Vec<Win>,
    last_win: u64,
    last_pane: u64,
    front: u64,
    focus_count: u64,
    root_gone: bool,
    root_hidden: bool,
    me: Option<std::sync::Weak<std::sync::Mutex<Stillpad>>>,
    drag: Option<Drag>,
    raise: Option<u64>,
    windows_changed: bool,
    repaint_all: bool,
    look: u64,
    speller: Option<Speller>,
    spell_asked: bool,
    languages: Vec<(String, String)>,
    newer_speller: Option<Speller>,
    languages_sought: bool,
}

impl Stillpad {
    fn new(files: Vec<PathBuf>, use_session: bool, incoming: Incoming, notice: Option<String>) -> Self {
        let settings = Settings::load();
        let mut first = Win::new(0);
        first.at = settings.window;
        first.maximized = settings.maximized;
        first.born = first.at;
        first.born_maximized = first.maximized;
        let mut app = Self {
            docs: Vec::new(),
            active: 0,
            next_id: 0,
            asking: None,
            quit: false,
            settings,
            update_result: Arc::default(),
            update_started: false,
            update_download: Arc::default(),
            downloading: false,
            allow_close: false,
            errors: Vec::new(),
            started: std::time::Instant::now(),
            edited_at: std::collections::HashMap::new(),
            auto_paused: std::collections::HashSet::new(),
            conflict: None,
            convert: None,
            pending: None,
            use_session,
            recovery_files: Vec::new(),
            keeping: None,
            keep_bytes: 0,
            session_changed: false,
            session_saved_at: f64::NEG_INFINITY,
            session_failed: false,
            incoming,
            place_changed_at: None,
            files_checked_at: f64::NEG_INFINITY,
            conflict_close: false,
            message_since: None,
            crashed: false,
            w: first,
            others: Vec::new(),
            last_win: 0,
            last_pane: 0,
            front: 0,
            focus_count: 0,
            root_gone: false,
            root_hidden: false,
            me: None,
            drag: None,
            raise: None,
            windows_changed: false,
            repaint_all: false,
            look: 0,
            speller: None,
            spell_asked: false,
            languages: Vec::new(),
            newer_speller: None,
            languages_sought: false,
        };
        if let Some(n) = notice {
            app.say(n);
        }
        if use_session {
            finish_swaps();
            tidy_leftovers();
        }
        if use_session && std::fs::read_dir(recovered_dir()).is_ok_and(|mut d| d.next().is_some()) {
            app.say(format!(
                "Unsaved text from a Stillpad window that closed unexpectedly was kept in this folder. Open it from there, then delete the files you don't need:\n\n{}",
                recovered_dir().display()
            ));
        }
        if use_session {
            let mut note = None;
            let loaded = load_session_noting(&mut app.next_id, &mut note);
            if let Some(n) = note {
                app.say(n);
            }
            match loaded {
                Ok(Some(Loaded { docs, active, missing, windows })) => {
                    app.docs = docs;
                    app.active = active;
                    app.restore_windows(windows, 0);
                    if !missing.is_empty() {
                        app.say(format!(
                            "These files were open last time but couldn't be opened again:\n\n{}",
                            missing.join("\n")
                        ));
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    if e.keep_off {
                        app.use_session = false;
                    }
                    app.say(e.message);
                }
            }
        }
        app.after_stops();
        for f in files {
            app.open_path(&f);
        }
        if app.docs.is_empty() {
            app.new_tab();
        }
        app.sync_panes();
        app
    }

    fn say(&mut self, message: String) {
        if !self.errors.contains(&message) {
            self.errors.push(message);
        }
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn update_available(&self) -> Option<String> {
        let tag = &self.settings.latest_release;
        (self.settings.update_asked && self.settings.update_check && version_newer(tag, env!("CARGO_PKG_VERSION"))).then(|| tag.clone())
    }

    fn start_update(&mut self, tag: &str, ctx: &egui::Context) {
        if !SELF_UPDATE {
            let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
            if let Err(e) = std::process::Command::new(opener).arg(RELEASES_PAGE).spawn() {
                self.say(format!("Couldn't open the download page.\n\n{RELEASES_PAGE}\n\n{e}"));
            }
            return;
        }
        if !self.use_session {
            self.say(
                "This window doesn't keep your tabs, so it can't update safely. Close it, then update from the other Stillpad window."
                    .to_owned(),
            );
            return;
        }
        self.downloading = true;
        let result = self.update_download.clone();
        let tag = tag.to_owned();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let outcome = download_installer(&tag);
            if let Ok(mut r) = result.lock() {
                *r = Some(outcome);
            }
            ctx.request_repaint();
        });
    }

    fn finish_update(&mut self, ctx: &egui::Context) {
        let done = self.update_download.lock().ok().and_then(|mut r| r.take());
        let Some(outcome) = done else { return };
        self.downloading = false;
        let installer = match outcome {
            Ok(path) => path,
            Err(e) => {
                self.say(format!("Couldn't download the update.\n\n{e}"));
                return;
            }
        };
        if !self.use_session {
            return;
        }
        if let Err(e) = self.keep_before_exit() {
            self.unseal_incoming();
            self.say(format!("Couldn't save the open tabs, so the update didn't start.\n\n{e}"));
            return;
        }
        let started = if PORTABLE {
            swap_portable(&installer)
        } else {
            let setup = installer.with_extension("");
            std::fs::rename(&installer, &setup)
                .and_then(|_| {
                    std::process::Command::new(&setup)
                        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/UPDATE=1"])
                        .spawn()
                })
                .map(|_| ())
        };
        match started {
            Ok(_) => {
                self.save_place();
                self.session_changed = false;
                self.allow_close = true;
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, ViewportCommand::Close);
                exit_soon();
            }
            Err(e) => {
                self.unseal_incoming();
                self.say(format!("Couldn't start the update.\n\n{e}"));
            }
        }
    }

    fn check_for_updates(&mut self, ctx: &egui::Context) {
        let found = self.update_result.lock().ok().and_then(|mut r| r.take());
        if let Some(tag) = found {
            self.settings.latest_release = tag;
            let _ = self.settings.save();
        }
        let today = days_since_epoch();
        if !self.settings.update_asked || !self.settings.update_check || self.update_started || self.settings.last_update_check >= today {
            return;
        }
        self.update_started = true;
        self.settings.last_update_check = today;
        let _ = self.settings.save();
        let result = self.update_result.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let Some(tag) = fetch_latest_tag() {
                if let Ok(mut r) = result.lock() {
                    *r = Some(tag);
                }
                ctx.request_repaint();
            }
        });
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn index_of(&self, id: u64) -> Option<usize> {
        self.docs.iter().position(|d| d.id == id)
    }

    fn touch(&mut self) {
        self.session_changed = true;
    }

    fn has_dialog(&self) -> bool {
        !self.errors.is_empty() || self.asking.is_some() || self.conflict.is_some() || self.convert.is_some()
    }

    fn keep_before_exit(&mut self) -> std::io::Result<()> {
        self.finish_keeping(true);
        self.save_place();
        self.seal_incoming();
        self.mark_gone();
        self.save_tabs()
    }

    fn keep_recovery(&mut self) -> std::io::Result<()> {
        self.finish_keeping(true);
        let written = recover(&self.docs)?;
        self.recovery_written(written);
        Ok(())
    }

    fn recovery_written(&mut self, written: Vec<PathBuf>) {
        for old in &self.recovery_files {
            if !written.contains(old) {
                let _ = std::fs::remove_file(old);
            }
        }
        self.recovery_files = written;
    }

    fn finish_keeping(&mut self, wait: bool) -> bool {
        let Some((handle, session)) = self.keeping.take() else { return true };
        if !wait && !handle.is_finished() {
            self.keeping = Some((handle, session));
            return false;
        }
        let result = handle.join().unwrap_or_else(|_| Err(std::io::Error::other("the copy stopped part way")));
        match result {
            Ok(written) => {
                if !session {
                    self.recovery_written(written);
                }
                self.session_failed = false;
            }
            Err(e) => self.keeping_failed(e),
        }
        true
    }

    fn keeping_failed(&mut self, e: std::io::Error) {
        self.session_changed = true;
        if !self.session_failed {
            self.session_failed = true;
            self.say(format!(
                "Couldn't keep a copy of your open tabs, so unsaved text could be lost if Stillpad stops suddenly. It will keep trying.\n\n{e}"
            ));
        }
    }

    fn start_keeping(&mut self) -> std::io::Result<()> {
        let session = self.use_session;
        let job: Box<dyn FnOnce() -> std::io::Result<Vec<PathBuf>> + Send> = if session {
            let bytes = self.session()?;
            self.keep_bytes = bytes.len();
            let path = session_path();
            Box::new(move || write_session(&path, &bytes).map(|_| Vec::new()))
        } else {
            let copies = recovery_copies(&self.docs)?;
            self.keep_bytes = copies.iter().map(|c| c.1.len()).sum();
            Box::new(move || write_copies(&copies))
        };
        self.session_changed = false;
        self.session_saved_at = self.now();
        self.keeping = Some((std::thread::Builder::new().spawn(job)?, session));
        if cfg!(test) {
            self.finish_keeping(true);
        }
        Ok(())
    }

    fn keep_delay(&self) -> f64 {
        SESSION_DELAY.max(self.keep_bytes as f64 / KEEP_RATE)
    }

    fn clear_recovery(&mut self) {
        self.finish_keeping(true);
        for old in self.recovery_files.drain(..) {
            let _ = std::fs::remove_file(old);
        }
    }

    fn flush_session(&mut self) {
        if !self.session_changed || self.allow_close || self.quit {
            return;
        }
        if !self.finish_keeping(false) {
            return;
        }
        if let Err(e) = self.start_keeping() {
            self.session_saved_at = self.now();
            self.keeping_failed(e);
        }
    }

    fn save_session_now(&mut self) {
        if !self.use_session || self.allow_close {
            return;
        }
        self.session_changed = true;
        self.session_saved_at = f64::NEG_INFINITY;
        self.flush_session();
    }

    fn keep_session(&mut self, ctx: &egui::Context) {
        if self.quit || self.allow_close {
            return;
        }
        if !self.finish_keeping(false) {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        if !self.session_changed {
            return;
        }
        let now = self.now();
        let wait = self.keep_delay() - (now - self.session_saved_at);
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        if let Err(e) = self.start_keeping() {
            self.session_saved_at = now;
            self.keeping_failed(e);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(SESSION_DELAY));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    fn open_batches(&mut self, batches: Vec<Vec<PathBuf>>) {
        for batch in batches {
            for p in batch {
                self.open_path(&p);
            }
        }
    }

    fn take_incoming(&mut self, ctx: &egui::Context) {
        let batches = match self.incoming.lock() {
            Ok(mut q) => q.as_mut().map(std::mem::take).unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        if batches.is_empty() {
            return;
        }
        let back = self.w.id;
        self.enter(self.front);
        self.raise = Some(self.w.id);
        self.open_batches(batches);
        self.enter(back);
        self.repaint_all = true;
        ctx.request_repaint();
    }

    fn seal_incoming(&mut self) {
        let queue = self.incoming.clone();
        let Ok(mut q) = queue.lock() else { return };
        let batches = q.take().unwrap_or_default();
        self.open_batches(batches);
    }

    fn unseal_incoming(&self) {
        if let Ok(mut q) = self.incoming.lock() {
            if q.is_none() {
                *q = Some(Vec::new());
            }
        }
    }

    fn mark_gone(&mut self) {
        let before: Vec<bool> = self.docs.iter().map(|d| d.gone || d.emptied).collect();
        for doc in &mut self.docs {
            doc.check_gone();
        }
        if self.docs.iter().map(|d| d.gone || d.emptied).ne(before) {
            self.repaint_all = true;
            self.touch();
        }
    }

    fn watch_files(&mut self, ctx: &egui::Context) {
        let now = self.now();
        if now - self.files_checked_at < FILE_CHECK {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(FILE_CHECK - (now - self.files_checked_at)));
            return;
        }
        self.files_checked_at = now;
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(FILE_CHECK));
        if self.allow_close || self.quit {
            return;
        }
        let mut gone = false;
        let mut reloaded = Vec::new();
        for doc in &mut self.docs {
            if doc.gone || doc.edited() {
                continue;
            }
            let was_emptied = doc.emptied;
            doc.check_gone();
            let was_mixed = doc.mixed_eol;
            if doc.gone {
                gone = true;
            } else if doc.reload_if_changed() {
                reloaded.push((doc.id, was_mixed));
            }
            gone |= doc.emptied != was_emptied;
        }
        if gone {
            self.repaint_all = true;
            self.touch();
        }
        self.after_reload(reloaded);
        let took = self.now() - now;
        self.files_checked_at = now + took + (took * 9.0).min(FILE_CHECK_MAX - FILE_CHECK);
    }

    fn after_reload(&mut self, reloaded: Vec<(u64, bool)>) {
        self.repaint_all |= !reloaded.is_empty();
        for (id, was_mixed) in reloaded {
            self.edited_at.remove(&id);
            self.auto_paused.remove(&id);
            let Some(i) = self.index_of(id) else { continue };
            if self.docs[i].mixed_eol && !was_mixed {
                let note = mixed_eol_note(&self.docs[i]);
                self.say(note);
            }
        }
    }

    fn track_window(&mut self, ctx: &egui::Context) {
        if self.allow_close || self.quit {
            return;
        }
        let (outer, inner, ppp, maximized, minimized) = ctx.input(|i| {
            let v = i.viewport();
            (v.outer_rect, v.inner_rect, v.native_pixels_per_point, v.maximized.unwrap_or(false), v.minimized.unwrap_or(false))
        });
        let (Some(outer), Some(inner), Some(ppp)) = (outer, inner, ppp) else { return };
        let px = ppp * ctx.zoom_factor();
        self.w.screen = Some(egui::Rect::from_min_max(inner.min * px, inner.max * px));
        self.w.px = px;
        if minimized || outer.min.x * px <= -32000.0 || outer.min.y * px <= -32000.0 {
            return;
        }
        if !self.use_session {
            return;
        }
        if !std::mem::replace(&mut self.w.placed, true) {
            self.fix_start_place(ctx, outer.min * px, px, maximized);
            return;
        }
        let first = self.w.id == self.first_window();
        let mut window = if first { self.settings.window } else { self.w.at };
        if !maximized {
            window = Some(Place {
                x: (outer.min.x * px).round() as i32,
                y: (outer.min.y * px).round() as i32,
                width: (inner.width() * ctx.zoom_factor()).round(),
                height: (inner.height() * ctx.zoom_factor()).round(),
                scale: ppp,
            });
        }
        if !first && (window != self.w.at || maximized != self.w.maximized) {
            self.touch();
        }
        self.w.at = window;
        self.w.maximized = maximized;
        if first && (window != self.settings.window || maximized != self.settings.maximized) {
            self.settings.window = window;
            self.settings.maximized = maximized;
            self.place_changed_at = Some(self.now());
        }
        if let Some(at) = self.place_changed_at {
            let wait = PLACE_DELAY - (self.now() - at);
            if wait <= 0.0 {
                self.save_place();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            }
        }
    }

    fn fix_start_place(&mut self, ctx: &egui::Context, now_px: egui::Pos2, px: f32, maximized: bool) {
        let Some(saved) = self.w.born.filter(|_| cfg!(windows)) else { return };
        let fitted = fit_on_screen(saved);
        let want = egui::pos2(fitted.x as f32, fitted.y as f32);
        if self.w.born_maximized {
            if fitted == saved && maximized {
                return;
            }
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(want / px));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        } else if (now_px - want).length() > 1.0 {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(want / px));
        }
    }

    fn save_place(&mut self) {
        if self.place_changed_at.is_some() {
            self.place_changed_at = if self.settings.save().is_ok() { None } else { Some(self.now() + PLACE_RETRY - PLACE_DELAY) };
        }
    }

    fn reload_changed(&mut self) -> Vec<(u64, bool)> {
        self.mark_gone();
        let mut reloaded = Vec::new();
        for doc in &mut self.docs {
            let was_mixed = doc.mixed_eol;
            if doc.reload_if_changed() {
                reloaded.push((doc.id, was_mixed));
            }
        }
        reloaded
    }

    fn new_tab(&mut self) {
        self.touch();
        let id = self.take_id();
        let mut doc = Doc::new(id);
        doc.win = self.w.id;
        doc.pane = self.pane_here();
        self.docs.push(doc);
        self.active = self.docs.len() - 1;
        self.w.focus_editor = true;
    }

    fn open_path(&mut self, path: &Path) {
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref().is_some_and(|p| same_file(p, path))) {
            self.go_to(i);
            return;
        }
        let id = self.take_id();
        match Doc::open(path, id) {
            Ok(mut doc) => {
                self.touch();
                doc.win = self.w.id;
                doc.pane = self.pane_here();
                if doc.mixed_eol {
                    self.say(mixed_eol_note(&doc));
                }
                let mine = self.pane_tabs(self.pane_here());
                if mine.len() == 1 && self.docs[mine[0]].is_blank() {
                    self.docs[mine[0]] = doc;
                    self.active = mine[0];
                } else {
                    self.docs.push(doc);
                    self.active = self.docs.len() - 1;
                }
                self.w.focus_editor = true;
            }
            Err(e) => self.say(format!("Couldn't open {}\n\n{e}", path.display())),
        }
    }

    fn run_file_action(&mut self, action: FileAction, frame: Option<&eframe::Frame>) {
        self.finish_keeping(true);
        self.flush_session();
        if cfg!(test) {
            self.pending = Some(action);
            return;
        }
        match action {
            FileAction::Open => {
                if let Some(paths) = file_box(frame)
                    .add_filter("Text files", &["txt"])
                    .add_filter("All files", &["*"])
                    .pick_files()
                {
                    for p in paths {
                        self.open_path(&p);
                    }
                }
            }
            FileAction::SaveAs { id, close_after } => {
                let Some(i) = self.index_of(id) else { return };
                let doc = &self.docs[i];
                let mut dialog = file_box(frame)
                    .add_filter("Text files", &["txt"])
                    .add_filter("All files", &["*"]);
                dialog = match &doc.path {
                    Some(p) => {
                        let d = match p.parent() {
                            Some(parent) => dialog.set_directory(parent),
                            None => dialog,
                        };
                        d.set_file_name(doc.name())
                    }
                    None => dialog.set_file_name(format!("{}.txt", doc.name())),
                };
                if let Some(path) = dialog.save_file() {
                    if let Some(i) = self.index_of(id) {
                        self.write_doc(i, path, SaveHow::Manual, close_after);
                    }
                }
            }
        }
        self.w.focus_editor = true;
    }

    fn save(&mut self, i: usize, save_as: bool, close_after: bool) -> bool {
        let id = self.docs[i].id;
        match (self.docs[i].path.clone(), save_as) {
            (Some(path), false) => {
                if self.docs[i].changed_on_disk() {
                    self.conflict = Some(id);
                    self.conflict_close = close_after;
                    return false;
                }
                self.write_doc(i, path, SaveHow::Manual, close_after)
            }
            _ => {
                self.pending = Some(FileAction::SaveAs { id, close_after });
                false
            }
        }
    }

    fn write_doc(&mut self, i: usize, path: PathBuf, how: SaveHow, close_after: bool) -> bool {
        let auto = how == SaveHow::Auto;
        let id = self.docs[i].id;
        let other = self.docs.iter().find(|d| d.id != id && d.path.as_deref().is_some_and(|p| same_file(p, &path))).map(|d| (d.id, d.dirty()));
        if let Some((_, true)) = other {
            self.say(format!("{} is already open in another tab with unsaved changes. Save or close that tab first.", path.display()));
            if auto {
                self.auto_paused.insert(id);
            }
            return false;
        }
        match self.docs[i].write(path.clone(), how == SaveHow::AsUtf8) {
            Ok(()) => {
                self.auto_paused.remove(&id);
                self.edited_at.remove(&id);
                self.touch();
                if let Some((other_id, _)) = other {
                    if let Some(j) = self.index_of(other_id) {
                        self.remove_tab(j);
                    }
                }
                if close_after {
                    if let Some(k) = self.index_of(id) {
                        self.remove_tab(k);
                    }
                } else if let Some(k) = self.index_of(id).filter(|k| !auto && self.docs[*k].win == self.w.id) {
                    self.active = k;
                }
                self.save_session_now();
                true
            }
            Err(WriteError::NeedsUtf8) => {
                if auto {
                    self.auto_paused.insert(id);
                    self.say(format!(
                        "{} now has characters its encoding (ANSI) can't hold, so auto save stopped for it. Press Ctrl+S to choose what to do.",
                        self.docs[i].name()
                    ));
                } else {
                    self.convert = Some((id, path, close_after));
                }
                false
            }
            Err(WriteError::Failed(e)) => {
                if auto {
                    self.auto_paused.insert(id);
                    self.say(format!(
                        "Couldn't save {}, so auto save stopped for it. Your text is still in the tab. Press Ctrl+S to try again.\n\n{e}",
                        path.display()
                    ));
                } else {
                    self.say(format!("Couldn't save {}\n\n{e}", path.display()));
                }
                false
            }
        }
    }

    fn auto_save(&mut self, ctx: &egui::Context) {
        if !self.settings.auto_save {
            self.edited_at.clear();
            return;
        }
        if self.has_dialog() || self.allow_close || self.quit {
            return;
        }
        let now = self.now();
        let due: Vec<u64> = self.edited_at.iter().filter(|(_, at)| now - **at >= AUTO_SAVE_DELAY).map(|(id, _)| *id).collect();
        if let Some(soonest) = self.edited_at.values().map(|at| AUTO_SAVE_DELAY - (now - at)).filter(|w| *w > 0.0).reduce(f64::min) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(soonest));
        }
        for id in due {
            self.edited_at.remove(&id);
            if self.auto_paused.contains(&id) {
                continue;
            }
            let Some(i) = self.index_of(id) else { continue };
            let Some(path) = self.docs[i].path.clone() else { continue };
            if !self.docs[i].dirty() {
                continue;
            }
            if self.docs[i].changed_on_disk() {
                self.auto_paused.insert(id);
                self.conflict = Some(id);
                self.conflict_close = false;
                return;
            }
            if !self.write_doc(i, path, SaveHow::Auto, false) {
                return;
            }
        }
    }

    fn request_close_tab(&mut self, i: usize) {
        if !self.docs[i].dirty() {
            self.docs[i].check_gone();
            if self.docs[i].dirty() {
                self.touch();
            }
        }
        if self.docs[i].dirty() {
            self.active = i;
            self.asking = Some(self.docs[i].id);
        } else {
            self.remove_tab(i);
        }
    }

    fn remove_tab(&mut self, i: usize) {
        let (id, win, back) = (self.docs[i].id, self.docs[i].win, self.w.id);
        if win != back && self.enter(win) {
            if let Some(i) = self.index_of(id) {
                self.remove_tab(i);
            }
            self.enter(back);
            return;
        }
        if self.docs.len() == 1 && !self.settings.close_with_last_tab {
            let old = self.docs[i].id;
            self.edited_at.remove(&old);
            self.auto_paused.remove(&old);
            let id = self.take_id();
            let pane = self.docs[i].pane;
            self.docs[i] = Doc::new(id);
            self.docs[i].win = win;
            self.docs[i].pane = pane;
            self.active = i;
            self.sync_panes();
            self.touch();
            self.w.focus_editor = true;
            return;
        }
        if self.docs.len() == 1 {
            let id = self.docs[i].id;
            self.seal_incoming();
            let Some(i) = self.index_of(id) else {
                self.unseal_incoming();
                return;
            };
            if self.docs.len() == 1 {
                self.save_place();
                self.finish_keeping(true);
                if self.use_session {
                    let _ = std::fs::remove_file(session_path().with_extension("bak"));
                    let _ = std::fs::remove_file(session_path());
                } else {
                    self.clear_recovery();
                }
                self.allow_close = true;
                self.quit = true;
                return;
            }
            self.unseal_incoming();
            return self.remove_tab(i);
        }
        self.touch();
        self.edited_at.remove(&self.docs[i].id);
        self.auto_paused.remove(&self.docs[i].id);
        let next = self.leave(i);
        self.docs.remove(i);
        match next.and_then(|n| self.index_of(n)) {
            Some(n) => {
                self.active = n;
                self.sync_panes();
            }
            None => self.drop_window(),
        }
        self.w.focus_editor = true;
    }

    fn open_find(&mut self) {
        let doc = &self.docs[self.active];
        self.w.find_anchor = doc.view.range().0;
        if let Some(picked) = doc.findable() {
            self.w.find_text = picked.to_owned();
        }
        self.w.find_last = (u64::MAX, String::new());
        self.w.goto_open = false;
        self.w.find_open = true;
        self.w.find_focus = true;
        self.w.find_select_all = true;
    }

    fn close_find(&mut self) {
        if let Some(&(start, end)) = self.w.find_index.and_then(|i| self.w.find_matches.get(i)) {
            self.w.editor_select = Some((self.docs[self.active].id, start, end));
        }
        self.w.find_open = false;
        self.w.focus_editor = true;
    }

    fn refresh_find(&mut self) {
        let doc = &self.docs[self.active];
        let case = self.settings.match_case;
        let cache = (doc.id, self.w.find_text.clone(), case, doc.text.len(), doc.text.version());
        if self.w.find_cache != cache {
            self.w.find_matches = find_matches(&doc.text, &self.w.find_text, case);
            self.w.find_cache = cache;
        }
        let key = (doc.id, self.w.find_text.clone());
        if self.w.find_last != key {
            if self.w.find_last.0 != doc.id && self.w.find_last.0 != u64::MAX {
                self.w.find_anchor = 0;
            }
            self.w.find_last = key;
            self.w.find_index = if self.w.find_matches.is_empty() {
                None
            } else {
                Some(self.w.find_matches.iter().position(|m| m.0 >= self.w.find_anchor).unwrap_or(0))
            };
            self.w.find_select = self.w.find_index.is_some();
        } else if let Some(i) = self.w.find_index {
            if i >= self.w.find_matches.len() {
                self.w.find_index = if self.w.find_matches.is_empty() { None } else { Some(0) };
            }
        } else if !self.w.find_matches.is_empty() {
            self.w.find_index = Some(0);
        }
    }

    fn find_step(&mut self, step: i64) {
        if self.w.find_text.is_empty() {
            self.open_find();
            return;
        }
        if !self.w.find_open {
            self.w.find_open = true;
        }
        self.refresh_find();
        let n = self.w.find_matches.len() as i64;
        if n == 0 {
            return;
        }
        let i = match self.w.find_index {
            Some(i) => (i as i64 + step).rem_euclid(n) as usize,
            None => 0,
        };
        self.w.find_index = Some(i);
        self.w.find_anchor = self.w.find_matches[i].0;
        self.w.find_select = true;
    }

    fn find_bar(&mut self, ctx: &egui::Context) {
        if !self.w.find_open {
            return;
        }
        self.refresh_find();
        if self.has_dialog() {
            return;
        }
        let p = palette(ctx.theme());
        let field_id = egui::Id::unique("find-field");
        if self.w.find_select_all && ctx.memory(|m| m.has_focus(field_id)) {
            self.w.find_select_all = false;
            select_all_in(ctx, field_id, &self.w.find_text);
        }
        let count = match (self.w.find_index, self.w.find_matches.len(), self.w.find_text.is_empty()) {
            (_, _, true) => String::new(),
            (_, 0, false) => "No results".to_owned(),
            (Some(i), n, false) if n >= FIND_LIMIT => format!("{} of {}+", i + 1, n),
            (Some(i), n, false) => format!("{} of {}", i + 1, n),
            (None, n, false) => format!("{n} found"),
        };
        let mut step = 0;
        let mut close = false;
        let mut case_clicked = false;
        let case_on = self.settings.match_case;
        let focus = std::mem::take(&mut self.w.find_focus);
        let bottom = self.float_bottom();
        let shift = self.w.float_shift;
        let room = self.w.float_room - Vec2::splat(FLOAT_GAP * 2.0);
        let size = &mut self.w.find_size;
        let grab = &mut self.w.find_grab;
        let chosen = *size;
        let field = std::cell::Cell::new(Vec2::ZERO);
        let mut let_go = false;
        let corner = ctx.content_rect().max - shift - Vec2::new(FLOAT_GAP, bottom);
        let text = &mut self.w.find_text;
        let field_focused = ctx.memory(|m| m.has_focus(field_id));
        float_box(ctx, "find-bar", bottom, shift, &p, |ui| {
            let resp = find_field(ui, text, field_id, room, chosen, &count, &p, field_focused);
            field.set(resp.rect.size());
            if focus {
                resp.request_focus();
                ui.ctx().request_repaint();
            }
            let enter = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.command);
            if enter && (resp.lost_focus() || resp.has_focus()) {
                step = if ui.input(|i| i.modifiers.shift) { -1 } else { 1 };
                resp.request_focus();
            }
            let case = icon_button(ui, "Match case");
            if case_on {
                ui.painter().rect_filled(case.rect, 5.0, p.accent.gamma_multiply(0.35));
            }
            ui.painter().text(
                case.rect.center(),
                Align2::CENTER_CENTER,
                "Aa",
                FontId::proportional(13.0),
                if case_on { p.text } else { p.text_dim },
            );
            if case.clicked() {
                case_clicked = true;
            }
            box_label(ui, &count, 56.0, &p);
            let up = icon_button(ui, "Previous (Shift+F3)");
            draw_chevron(ui.painter(), up.rect.center(), 4.5, true, p.text_dim);
            if up.clicked() {
                step = -1;
            }
            let down = icon_button(ui, "Next (F3)");
            draw_chevron(ui.painter(), down.rect.center(), 4.5, false, p.text_dim);
            if down.clicked() {
                step = 1;
            }
            let shut = icon_button(ui, "Close (Esc)");
            draw_cross(ui.painter(), shut.rect.center(), 4.5, p.text_dim);
            if shut.clicked() {
                close = true;
            }
        }, |ui, rect| {
            let around = rect.size();
            let field = field.get();
            let top = rect.with_max_y(rect.top() + FLOAT_EDGE);
            let left = rect.with_max_x(rect.left() + FLOAT_EDGE);
            let both = egui::Rect::from_min_size(rect.min, Vec2::splat(FLOAT_EDGE * 2.0));
            for (name, grip, wide, tall, icon) in [
                ("left", left, true, false, egui::CursorIcon::ResizeHorizontal),
                ("top", top, false, true, egui::CursorIcon::ResizeVertical),
                ("corner", both, true, true, egui::CursorIcon::ResizeNwSe),
            ] {
                let resp = ui.interact(grip, egui::Id::unique(("find-edge", name)), Sense::click_and_drag()).on_hover_and_drag_cursor(icon);
                if resp.hovered() || resp.dragged() {
                    let line = Stroke::new(2.0, p.accent);
                    if wide {
                        ui.painter().line_segment([rect.left_top() + Vec2::new(1.0, 10.0), rect.left_bottom() + Vec2::new(1.0, -10.0)], line);
                    }
                    if tall {
                        ui.painter().line_segment([rect.left_top() + Vec2::new(10.0, 1.0), rect.right_top() + Vec2::new(-10.0, 1.0)], line);
                    }
                }
                if resp.drag_started() {
                    *grab = ui.input(|i| i.pointer.press_origin()).map_or(Vec2::ZERO, |at| at - (corner - around));
                }
                if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.dragged()) {
                    let wanted = field + (corner - (at - *grab)) - around;
                    if wide {
                        size[0] = Some(wanted.x.max(FIND_NARROW).min((room.x - (around.x - field.x)).max(FIND_NARROW)));
                    }
                    if tall {
                        size[1] = Some(wanted.y.max(FLOAT_ROW - 2.0).min((room.y - (around.y - field.y)).max(FLOAT_ROW - 2.0)));
                    }
                    ui.ctx().request_repaint();
                }
                if resp.double_clicked() {
                    if wide {
                        size[0] = None;
                    }
                    if tall {
                        size[1] = None;
                    }
                }
                let_go |= resp.drag_stopped() || resp.clicked();
            }
        });
        if let_go {
            self.w.find_focus = true;
        }
        if case_clicked {
            self.settings.match_case = !self.settings.match_case;
            self.w.find_last = (u64::MAX, String::new());
            self.w.find_focus = true;
            if let Err(e) = self.settings.save() {
                self.say(format!("Couldn't save the settings.\n\n{e}"));
            }
        }
        if step != 0 {
            self.find_step(step);
        }
        if close {
            self.close_find();
        }
    }

    fn float_bottom(&self) -> f32 {
        if self.settings.status_bar { STATUS_HEIGHT + FLOAT_GAP } else { FLOAT_GAP }
    }

    fn line_count(&self) -> usize {
        self.docs[self.active].text.line_count()
    }

    fn cursor_of(&self) -> (usize, usize, usize) {
        let view = &self.docs[self.active].view;
        let (a, b) = view.range();
        (view.cursor, a, b)
    }

    fn open_goto(&mut self) {
        let (at, _, _) = self.cursor_of();
        let line = self.docs[self.active].text.line_of(at) + 1;
        self.w.goto_text = line.to_string();
        self.w.find_open = false;
        self.w.goto_open = true;
        self.w.goto_focus = true;
        self.w.goto_select_all = true;
    }

    fn close_goto(&mut self) {
        self.w.goto_open = false;
        self.w.focus_editor = true;
    }

    fn go_to_line(&mut self) {
        let Ok(wanted) = self.w.goto_text.trim().parse::<usize>() else {
            return;
        };
        let line = wanted.clamp(1, self.line_count());
        let doc = &self.docs[self.active];
        let at = doc.text.line_start(line - 1);
        self.w.editor_select = Some((doc.id, at, at));
        self.w.reveal = Some((doc.id, at));
        self.close_goto();
    }

    fn goto_bar(&mut self, ctx: &egui::Context) {
        if !self.w.goto_open || self.has_dialog() {
            return;
        }
        let p = palette(ctx.theme());
        let field_id = egui::Id::unique("goto-field");
        if self.w.goto_select_all && ctx.memory(|m| m.has_focus(field_id)) {
            self.w.goto_select_all = false;
            select_all_in(ctx, field_id, &self.w.goto_text);
        }
        let of = format!("of {}", group_digits(self.line_count()));
        let focus = std::mem::take(&mut self.w.goto_focus);
        let mut go = false;
        let mut close = false;
        let bottom = self.float_bottom();
        let shift = self.w.float_shift;
        let text = &mut self.w.goto_text;
        let field_focused = ctx.memory(|m| m.has_focus(field_id));
        float_box(ctx, "goto-bar", bottom, shift, &p, |ui| {
            box_label(ui, "Line", 0.0, &p);
            let resp = ui.add(box_field(ui, text, field_id, 80.0, &p, field_focused));
            if resp.changed() {
                text.retain(|c| c.is_ascii_digit());
                text.truncate(12);
            }
            if focus {
                resp.request_focus();
                ui.ctx().request_repaint();
            }
            if ui.input(|i| i.key_pressed(Key::Enter)) && (resp.lost_focus() || resp.has_focus()) {
                go = true;
            }
            box_label(ui, &of, 0.0, &p);
            let go_button = icon_button(ui, "Go (Enter)");
            draw_arrow(ui.painter(), go_button.rect.center(), 5.0, p.text_dim);
            if go_button.clicked() {
                go = true;
            }
            let shut = icon_button(ui, "Close (Esc)");
            draw_cross(ui.painter(), shut.rect.center(), 4.5, p.text_dim);
            if shut.clicked() {
                close = true;
            }
        }, |_, _| {});
        if go {
            self.go_to_line();
        } else if close {
            self.close_goto();
        }
    }

    fn set_font_size(&mut self, size: u32) {
        let size = size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        if size != self.settings.font_size {
            self.settings.font_size = size;
            if let Err(e) = self.settings.save() {
                self.say(format!("Couldn't save the settings.\n\n{e}"));
            }
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx().theme());
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, p.bar);
        self.move_window(ui, rect, "status-drag");
        let (at, start, end) = self.cursor_of();
        let doc = &self.docs[self.active];
        let version = doc.text.version();
        let place_key = (version, at, start, end);
        if self.w.place_key != place_key {
            let line = doc.text.line_of(at);
            let col = count_chars(&doc.text[doc.text.line_start(line)..at]) + 1;
            let selected = if end > start { count_chars(&doc.text[start..end]) } else { 0 };
            self.w.place = (line + 1, col, selected);
            self.w.place_key = place_key;
        }
        let (line, col, selected) = self.w.place;
        let (words, chars) = (doc.text.words, doc.text.chars);
        let font = FontId::proportional(12.0);
        let mut place = format!("Ln {}, Col {}", group_digits(line), group_digits(col));
        if selected > 0 {
            place.push_str(&format!("  ({} selected)", group_digits(selected)));
        }
        let place_w = ui.painter().layout_no_wrap(place.clone(), font.clone(), p.text_dim).size().x;
        let place_rect = egui::Rect::from_min_size(egui::pos2(rect.left() + 8.0, rect.top()), Vec2::new(place_w + 12.0, rect.height()));
        let key = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
        let place_resp = ui
            .interact(place_rect, ui.scope_id().with("place"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("Go to line ({key}+G)"));
        self.drag_window(&place_resp);
        if place_resp.hovered() {
            ui.painter().rect_filled(place_rect.shrink2(Vec2::new(0.0, 3.0)), 4.0, p.button_hover);
        }
        ui.painter().text(place_rect.center(), Align2::CENTER_CENTER, &place, font.clone(), p.text_dim);
        let parts = [
            format!("{} {}, {} {}", group_digits(words), if words == 1 { "word" } else { "words" }, group_digits(chars), if chars == 1 { "character" } else { "characters" }),
            format!("{}%", (self.settings.font_size * 100 + EDITOR_FONT_SIZE / 2) / EDITOR_FONT_SIZE),
            if doc.crlf { "Windows (CRLF)".to_owned() } else { "Unix (LF)".to_owned() },
            match doc.encoding {
                Encoding::Utf8 => "UTF-8",
                Encoding::Utf8Bom => "UTF-8 with BOM",
                Encoding::Utf16Le => "UTF-16 LE",
                Encoding::Utf16Be => "UTF-16 BE",
                Encoding::Ansi => "ANSI",
            }
            .to_owned(),
        ];
        let mut x = rect.right() - 16.0;
        for (n, part) in parts.iter().rev().enumerate() {
            let w = ui.painter().layout_no_wrap(part.clone(), font.clone(), p.text_dim).size().x;
            if x - w < place_rect.right() + 12.0 {
                break;
            }
            ui.painter().text(egui::pos2(x, rect.center().y), Align2::RIGHT_CENTER, part, font.clone(), p.text_dim);
            x -= w;
            if n + 1 < parts.len() {
                x -= 14.0;
                ui.painter().line_segment(
                    [egui::pos2(x, rect.top() + 8.0), egui::pos2(x, rect.bottom() - 8.0)],
                    Stroke::new(1.0, p.outline),
                );
                x -= 14.0;
            }
        }
        if place_resp.clicked() {
            self.open_goto();
        }
    }

    fn step_tab(&mut self, forward: bool) {
        let mine = self.pane_tabs(self.pane_here());
        let k = mine.iter().position(|i| *i == self.active).unwrap_or(0);
        let next = if forward { k + 1 } else { k + mine.len().max(1) - 1 } % mine.len().max(1);
        if let Some(i) = mine.get(next) {
            self.active = *i;
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let ctrl = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        let ctrl_shift = |k| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k);
        let pressed = |s: KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(&s));
        if !cfg!(target_os = "macos") {
            for key in [Key::H, Key::K, Key::U] {
                ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, key));
            }
        }

        if pressed(ctrl_shift(Key::S)) {
            self.save(self.active, true, false);
        }
        if pressed(KeyboardShortcut::new(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab)) {
            self.step_tab(false);
            self.w.focus_editor = true;
        }
        if pressed(KeyboardShortcut::new(Modifiers::CTRL, Key::Tab)) {
            self.step_tab(true);
            self.w.focus_editor = true;
        }
        if cfg!(target_os = "macos") {
            for m in [Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT] {
                ctx.input_mut(|i| i.consume_key(m, Key::Tab));
            }
        }
        if pressed(ctrl(Key::S)) {
            self.save(self.active, false, false);
        }
        if pressed(ctrl(Key::N)) || pressed(ctrl(Key::T)) {
            self.new_tab();
        }
        if pressed(ctrl(Key::F)) {
            self.open_find();
        }
        if pressed(KeyboardShortcut::new(Modifiers::SHIFT, Key::F3)) {
            self.find_step(-1);
        } else if pressed(KeyboardShortcut::new(Modifiers::NONE, Key::F3)) {
            self.find_step(1);
        }
        if pressed(KeyboardShortcut::new(Modifiers::SHIFT, Key::F7)) {
            self.settings.spell_check = !self.settings.spell_check;
            self.spell_check_changed();
            if let Err(e) = self.settings.save() {
                self.say(format!("Couldn't save the settings.\n\n{e}"));
            }
        }
        if pressed(ctrl(Key::G)) {
            self.open_goto();
        }
        if !egui::Popup::is_any_open(ctx) && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::Escape)) {
            if self.w.goto_open {
                self.close_goto();
            } else if self.w.find_open {
                self.close_find();
            }
        }
        let zoom = ctx.input(|i| i.zoom_delta());
        if zoom == 1.0 {
            self.w.zoom_acc = 0.0;
        } else {
            self.w.zoom_acc += zoom.ln();
            if self.w.zoom_acc >= ZOOM_STEP * 0.75 {
                self.w.zoom_acc -= ZOOM_STEP;
                self.set_font_size(self.settings.font_size + 1);
            } else if self.w.zoom_acc <= -ZOOM_STEP * 0.75 {
                self.w.zoom_acc += ZOOM_STEP;
                self.set_font_size(self.settings.font_size.saturating_sub(1));
            }
        }
        if pressed(ctrl(Key::O)) {
            self.pending = Some(FileAction::Open);
        }
        if pressed(ctrl(Key::W)) {
            self.request_close_tab(self.active);
        }
        let bigger = pressed(ctrl(Key::Plus)) || pressed(ctrl(Key::Equals)) || pressed(ctrl_shift(Key::Plus)) || pressed(ctrl_shift(Key::Equals));
        let smaller = pressed(ctrl(Key::Minus));
        let reset = pressed(ctrl(Key::Num0));
        let size = self.settings.font_size;
        if reset {
            self.set_font_size(EDITOR_FONT_SIZE);
        } else if bigger {
            self.set_font_size(size + 1);
        } else if smaller {
            self.set_font_size(size.saturating_sub(1));
        }
    }

    fn spell_check_changed(&mut self) {
        self.speller = None;
        self.newer_speller = None;
        self.spell_asked = self.settings.spell_check;
    }

    fn new_speller(&self, ctx: &egui::Context) -> Speller {
        let chosen = self.settings.spell_languages.clone();
        Speller::start(ctx, own_words().unwrap_or_default(), move || system_dictionary(&chosen))
    }

    fn look_for_languages(&mut self, ctx: &egui::Context) {
        if self.newer_speller.is_none() {
            self.newer_speller = Some(self.new_speller(ctx));
            ctx.request_repaint();
        }
    }

    fn take_newer_speller(&mut self, ctx: &egui::Context) {
        let Some(newer) = &mut self.newer_speller else { return };
        newer.collect();
        let Some(found) = &newer.languages else {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        };
        let same = found.len() == self.languages.len() && found.iter().all(|l| self.languages.contains(l));
        let newer = self.newer_speller.take();
        if !same {
            self.languages.clear();
            self.speller = newer;
            self.repaint_all = true;
        }
    }

    fn more_languages(&mut self) {
        self.languages_sought = true;
        if cfg!(test) {
            return;
        }
        let opened = if cfg!(windows) {
            let explorer = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from("explorer.exe"), |w| PathBuf::from(w).join("explorer.exe"));
            std::process::Command::new(explorer).arg("ms-settings:regionlanguage").spawn().map(drop)
        } else if cfg!(target_os = "macos") {
            std::process::Command::new("open").arg("x-apple.systempreferences:com.apple.preference.keyboard").spawn().map(drop)
        } else {
            return self.say(MORE_LANGUAGES.to_owned());
        };
        if let Err(e) = opened {
            self.say(format!("{MORE_LANGUAGES}\n\n{e}"));
        }
    }

    fn update_speller(&mut self, ctx: &egui::Context) {
        for w in std::iter::once(&mut self.w).chain(&mut self.others) {
            if w.text_menu.as_ref().is_some_and(|m| !w.panes.iter().any(|p| p.active == m.doc)) {
                w.text_menu = None;
            }
        }
        if !self.settings.spell_check {
            self.speller = None;
            self.newer_speller = None;
            return;
        }
        if self.languages_sought && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true)))) {
            self.look_for_languages(ctx);
        }
        self.take_newer_speller(ctx);
        if self.speller.is_none() {
            self.speller = Some(self.new_speller(ctx));
        }
        let Some(speller) = &mut self.speller else { return };
        let (marks, missing, guesses) = speller.collect();
        if let Some(found) = guesses {
            for w in std::iter::once(&mut self.w).chain(&mut self.others) {
                let Some(menu) = w.text_menu.as_mut().filter(|m| m.guesses.is_none() && m.word.as_ref().is_some_and(|(_, word)| *word == found.word)) else {
                    continue;
                };
                if found.good {
                    menu.without_word();
                } else {
                    menu.guesses = Some(found.list.clone());
                    menu.opening = true;
                }
                self.repaint_all = true;
            }
        }
        self.repaint_all |= marks;
        if let Some(languages) = speller.languages.take() {
            if self.languages.is_empty() {
                self.languages = languages;
                self.languages.sort_by_key(|(tag, _)| !self.settings.spell_languages.iter().any(|c| same_language(c, tag)));
            }
        }
        if missing && std::mem::take(&mut self.spell_asked) {
            self.say(NO_DICTIONARY.to_owned());
        }
    }

    fn add_to_dictionary(&mut self, word: &str, window: egui::ViewportId) {
        let word = plain_word(word);
        if let Err(e) = keep_own_word(&word) {
            self.say(format!("Couldn't add {word} to the dictionary.\n\n{e}"));
            return;
        }
        if let Some(speller) = &self.speller {
            let _ = speller.ask.send((SpellAsk::Add(word), window));
        }
    }

    fn drag_window(&self, resp: &egui::Response) {
        if resp.drag_started_by(egui::PointerButton::Primary) && !self.w.on_edge {
            resp.ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }

    fn move_window(&mut self, ui: &egui::Ui, rect: egui::Rect, id: impl std::hash::Hash + std::fmt::Debug) -> Option<egui::Pos2> {
        let ctx = ui.ctx();
        let drag = ui.interact(rect, ui.scope_id().with(id), Sense::click_and_drag());
        let now = ctx.input(|i| i.time);
        let twice = drag.double_clicked() && now - self.w.bar_clicked_at < BAR_DOUBLE_CLICK;
        if drag.clicked() {
            self.w.bar_clicked_at = if twice { f64::NEG_INFINITY } else { now };
        }
        if twice {
            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else {
            self.drag_window(&drag);
        }
        drag.interact_pointer_pos().filter(|_| drag.clicked() && !twice)
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx().theme());
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, p.bar);
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        self.move_window(ui, rect, "drag");

        let icon_w = ICON_SLOT;
        let buttons_w = WINDOW_BUTTON_WIDTH * 3.0;

        let icon_rect = egui::Rect::from_min_max(
            rect.left_top() + Vec2::splat(ICON_GAP),
            egui::pos2(rect.left() + icon_w - ICON_GAP, rect.top() + TAB_BAR_HEIGHT - ICON_GAP),
        );
        let ppp = ctx.pixels_per_point();
        let icon_px = ((26.0 * ppp).round() as usize).max(1);
        if self.w.icon.as_ref().is_none_or(|(px, _)| *px != icon_px) {
            let icon = app_icon();
            let image = shrink_icon(&icon.rgba, icon.width as usize, icon.height as usize, icon_px);
            self.w.icon = Some((icon_px, ctx.load_texture("app-icon", image, egui::TextureOptions::NEAREST)));
        }
        let tex = &self.w.icon.as_ref().expect("icon texture").1;
        let icon_resp = ui.interact(icon_rect, ui.scope_id().with("icon"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let icon_size = icon_px as f32 / ppp;
        let icon_min = ((icon_rect.center() - Vec2::splat(icon_size / 2.0)) * ppp).round() / ppp;
        let icon_draw = egui::Rect::from_min_size(icon_min, Vec2::splat(icon_size));
        self.drag_window(&icon_resp);
        if icon_resp.hovered() {
            ui.painter().rect_filled(icon_rect, CornerRadius::same(TAB_ROUND), p.editor);
        }
        ui.painter().image(
            tex.id(),
            icon_draw,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let update = self.update_available();
        if update.is_some() {
            ui.painter().circle_filled(icon_rect.right_top() + Vec2::new(-5.0, 6.0), 3.5, p.accent);
        }
        let downloading = self.downloading;
        let mut install = None;
        let settings = &mut self.settings;
        let theme_open = &mut self.w.theme_open;
        let scheme_open = &mut self.w.scheme_open;
        let languages_open = &mut self.w.languages_open;
        let languages = &self.languages;
        let mut changed = false;
        let mut theme_changed = false;
        let mut tab_changed = false;
        let mut spell_changed = false;
        let mut more_languages = false;
        let mut list_opened = false;
        let mut file_action = None;
        egui::Popup::menu(&icon_resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(210.0);
                let room = (ui.ctx().content_rect().height() - TAB_BAR_HEIGHT - 24.0).max(160.0);
                egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).show(ui, |ui| {
                    ui.set_width(210.0);
                    if let Some(tag) = &update {
                        let text = if downloading {
                            "Downloading…".to_owned()
                        } else {
                            format!("{} update {}", if SELF_UPDATE { "Install" } else { "Get" }, tag.trim_start_matches('v'))
                        };
                        let label = egui::RichText::new(text)
                            .size(15.0)
                            .strong()
                            .color(on_accent(p.accent));
                        let button = egui::Button::new(label)
                            .fill(p.accent)
                            .corner_radius(6.0);
                        ui.add_space(2.0);
                        if ui.add_enabled_ui(!downloading, |ui| ui.add_sized([210.0, 36.0], button)).inner.clicked() {
                            install = Some(tag.clone());
                        }
                        ui.add_space(4.0);
                        ui.separator();
                    }
                    let key = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
                    let items = [
                        (MenuFile::New, "New tab", format!("{key}+N")),
                        (MenuFile::Open, "Open…", format!("{key}+O")),
                        (MenuFile::Save, "Save", format!("{key}+S")),
                        (MenuFile::SaveAs, "Save as…", format!("{key}+Shift+S")),
                        (MenuFile::Find, "Find…", format!("{key}+F")),
                        (MenuFile::GoTo, "Go to line…", format!("{key}+G")),
                    ];
                    for (action, label, shortcut) in items {
                        if menu_item(ui, label, &shortcut).clicked() {
                            file_action = Some(action);
                            ui.close();
                        }
                    }
                    ui.separator();
                    for (on, label) in [
                        (&mut settings.line_numbers, "Line numbers"),
                        (&mut settings.line_wrap, "Line wrap"),
                        (&mut settings.show_whitespace, "Show whitespace"),
                        (&mut settings.status_bar, "Status bar"),
                        (&mut settings.auto_save, "Auto save"),
                        (&mut settings.close_with_last_tab, "Last tab closes Stillpad"),
                    ] {
                        changed |= ui.checkbox(on, label).on_hover_cursor(egui::CursorIcon::PointingHand).changed();
                    }
                    let spell = ui.checkbox(&mut settings.spell_check, "Spell check").on_hover_cursor(egui::CursorIcon::PointingHand);
                    ui.painter().text(
                        egui::pos2(ui.max_rect().right() - 6.0, spell.rect.center().y),
                        Align2::RIGHT_CENTER,
                        "Shift+F7",
                        FontId::proportional(12.0),
                        p.text_dim,
                    );
                    if spell.changed() {
                        changed = true;
                        spell_changed = true;
                    }
                    let was_open = *languages_open;
                    if settings.spell_check && language_picker(ui, languages_open, &mut settings.spell_languages, languages, &mut more_languages) {
                        changed = true;
                        spell_changed = true;
                    }
                    if more_languages {
                        ui.close();
                    }
                    if *languages_open && !was_open {
                        list_opened = true;
                        *scheme_open = false;
                        *theme_open = false;
                    }
                    ui.separator();
                    let schemes: Vec<(Scheme, &str)> = SCHEMES.iter().map(|(s, _, n)| (*s, *n)).collect();
                    if dropdown(ui, "Theme", scheme_open, &mut settings.scheme, &schemes, None) {
                        changed = true;
                        theme_changed = true;
                    }
                    if *scheme_open {
                        *theme_open = false;
                    }
                    let modes = [
                        (egui::ThemePreference::System, if cfg!(windows) { "Match Windows" } else { "Match system" }),
                        (egui::ThemePreference::Light, "Light"),
                        (egui::ThemePreference::Dark, "Dark"),
                    ];
                    let fixed = if settings.scheme.dark_only() {
                        Some("Dark only")
                    } else if settings.scheme.light_only() {
                        Some("Light only")
                    } else {
                        None
                    };
                    if dropdown(ui, "Mode", theme_open, &mut settings.theme, &modes, fixed) {
                        changed = true;
                        theme_changed = true;
                    }
                    if *theme_open {
                        *scheme_open = false;
                    }
                    if *theme_open || *scheme_open {
                        *languages_open = false;
                    }
                    if stepper(ui, "Text size", &mut settings.font_size, MIN_FONT_SIZE, MAX_FONT_SIZE) {
                        changed = true;
                    }
                    if stepper(ui, "Tab size", &mut settings.tab_size, MIN_TAB_SIZE, MAX_TAB_SIZE) {
                        changed = true;
                        tab_changed = true;
                    }
                    ui.separator();
                    changed |= ui.checkbox(&mut settings.update_check, "Check for updates daily").on_hover_cursor(egui::CursorIcon::PointingHand).changed();
                    ui.label(egui::RichText::new("Asks GitHub once a day").small().weak());
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION"))).size(12.0).weak());
                    });
                    ui.add_space(2.0);
                });
            });
        if let Some(tag) = install {
            self.start_update(&tag, &ctx);
        }
        if file_action.is_some() {
            self.w.focus_editor = true;
        }
        match file_action {
            Some(MenuFile::New) => self.new_tab(),
            Some(MenuFile::Open) => self.pending = Some(FileAction::Open),
            Some(MenuFile::Save) => {
                self.save(self.active, false, false);
            }
            Some(MenuFile::SaveAs) => {
                self.save(self.active, true, false);
            }
            Some(MenuFile::Find) => {
                self.open_find();
                self.w.focus_editor = false;
            }
            Some(MenuFile::GoTo) => {
                self.open_goto();
                self.w.focus_editor = false;
            }
            None => {}
        }
        if theme_changed {
            self.settings.scheme.make_current();
            setup_style(&ctx);
            ctx.set_theme(theme_preference(&self.settings));
        }
        if tab_changed {
            setup_fonts(&ctx, self.settings.tab_size);
        }
        if spell_changed {
            self.spell_check_changed();
        }
        if list_opened {
            self.look_for_languages(&ctx);
        }
        if more_languages {
            self.w.languages_open = false;
            self.more_languages();
        }
        if changed {
            if let Err(e) = self.settings.save() {
                self.say(format!("Couldn't save the settings.\n\n{e}"));
            }
            self.w.focus_editor = true;
        }

        self.window_buttons(ui, rect, maximized, &p);

        self.w.bar = egui::Rect::from_min_max(
            egui::pos2(rect.left() + icon_w, rect.top()),
            egui::pos2((rect.right() - buttons_w).max(rect.left() + icon_w + PLUS_WIDTH), rect.bottom()),
        );
        self.sync_panes();
        let mut area = ctx.content_rect();
        area.min.y = rect.bottom();
        if self.settings.status_bar {
            area.max.y = (area.max.y - STATUS_HEIGHT).max(area.min.y);
        }
        let digit = self.digit_size(ui).x;
        self.lay_panes(area, self.w.bar, digit);
        let me = self.w.id;
        let tops: Vec<u64> = self.w.panes.iter().filter(|p| p.in_bar).map(|p| p.id).collect();
        for id in tops {
            if self.w.id == me && self.w.panes.iter().any(|p| p.id == id && p.in_bar) {
                self.tab_strip(ui, id);
            }
        }
    }

    fn tab_strip(&mut self, ui: &mut egui::Ui, id: u64) {
        let ctx = ui.ctx().clone();
        let p = palette(ctx.theme());
        let plus_w = PLUS_WIDTH;
        let Some(at) = self.w.panes.iter().position(|p| p.id == id) else { return };
        let mut pane = std::mem::replace(&mut self.w.panes[at], Pane::new(id));
        let tabs_rect = pane.strip;
        let split = self.w.shown.is_split();
        let live = self.pane_here() == id;
        let available = (tabs_rect.width() - plus_w).max(0.0);
        let tab_h = TAB_BAR_HEIGHT - TAB_TOP;

        let mut switch_to = None;
        let mut close = None;
        let mut tab_rects = Vec::new();
        let mut dragged = None;
        let mut add = false;
        let mine = self.pane_tabs(id);
        let place = mine.iter().position(|i| self.docs[*i].id == pane.active).unwrap_or(0);

        let wheel = if ctx.pointer_hover_pos().is_some_and(|pos| tabs_rect.contains(pos)) {
            ctx.input(|i| i.smooth_scroll_delta)
        } else {
            Vec2::ZERO
        };
        if wheel == Vec2::ZERO {
            pane.tab_wheel = 0.0;
        } else {
            pane.tab_wheel -= wheel.x + wheel.y;
            if pane.tab_wheel >= TAB_WHEEL_STEP * 0.75 {
                pane.tab_wheel -= TAB_WHEEL_STEP;
                if let Some(next) = mine.get(place + 1) {
                    switch_to = Some(*next);
                }
            } else if pane.tab_wheel <= -TAB_WHEEL_STEP * 0.75 {
                pane.tab_wheel += TAB_WHEEL_STEP;
                if place > 0 {
                    switch_to = Some(mine[place - 1]);
                }
            }
        }
        let active_id = pane.active;

        let now = ctx.input(|i| i.time);
        let ids: Vec<u64> = mine.iter().map(|i| self.docs[*i].id).collect();
        if let Some(before) = pane.tabs_before.take() {
            if animations_wanted() {
                for (k, (id, name)) in before.iter().enumerate() {
                    if !ids.contains(id) {
                        let after = k.checked_sub(1).map(|j| before[j].0);
                        pane.tab_ghosts.push(TabGhost { id: *id, after, name: name.clone(), start: now });
                    }
                }
                for id in &ids {
                    if !before.iter().any(|(b, _)| b == id) {
                        pane.tab_born.insert(*id, now);
                    }
                }
            }
        }
        pane.tab_ghosts.retain(|g| now - g.start < TAB_CLOSE_TIME);
        pane.tab_born.retain(|id, born| now - *born < TAB_OPEN_TIME && ids.contains(id));
        if !pane.tab_ghosts.is_empty() || !pane.tab_born.is_empty() {
            ctx.request_repaint();
        }
        let reveal_tab = pane.tab_seen != active_id;
        if !pane.tab_born.contains_key(&active_id) {
            pane.tab_seen = active_id;
        }
        let slots = tab_slots(&ids, &pane.tab_ghosts);
        let born_at = pane.tab_born.clone();
        let grown_of = |id: &u64| born_at.get(id).map_or(1.0, |born| ease_in_out((now - born) / TAB_OPEN_TIME));
        let left_of = |g: &TabGhost| 1.0 - ease_out((now - g.start) / TAB_CLOSE_TIME);
        let n = (ids.iter().map(grown_of).sum::<f32>() + pane.tab_ghosts.iter().map(left_of).sum::<f32>()).max(1.0);
        let tab_w = (available / n - 2.0).clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH);

        let full = (TAB_MIN_WIDTH + 2.0) * n > available + 0.5;
        let arrow_w = if full && available >= TAB_ARROW * 2.0 + TAB_MIN_WIDTH / 2.0 { TAB_ARROW } else { 0.0 };
        let view = if full {
            egui::Rect::from_min_max(
                egui::pos2(tabs_rect.left() + arrow_w, tabs_rect.top()),
                egui::pos2(tabs_rect.left() + (available - arrow_w).max(arrow_w), tabs_rect.bottom()),
            )
        } else {
            tabs_rect
        };
        let fit = ((view.width() + 2.0) / (TAB_MIN_WIDTH + 2.0)).floor();
        let tab_w = if full && fit >= 1.0 { (view.width() + 2.0) / fit - 2.0 } else { tab_w };
        let step = tab_w + 2.0;
        let mut total = 0.0;
        let mut active_at = 0.0;
        for slot in &slots {
            total += 2.0 + match *slot {
                TabSlot::Tab(k) => {
                    if ids[k] == active_id {
                        active_at = total;
                    }
                    tab_w * grown_of(&ids[k])
                }
                TabSlot::Ghost(g) => tab_w * left_of(&pane.tab_ghosts[g]),
            };
        }
        let most = if full { (total - 2.0 - view.width()).max(0.0) } else { 0.0 };
        if reveal_tab || pane.tab_view.width() != view.width() {
            pane.tab_to = pane.tab_to.min(active_at).max(active_at + tab_w - view.width());
        }
        let fresh = pane.tab_view == egui::Rect::ZERO;
        pane.tab_view = view;
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        if full && arrow_w > 0.0 {
            let ends = [
                (tabs_rect.with_max_x(view.left()), -1.0, pane.tab_to > 0.5),
                (egui::Rect::from_min_size(view.right_top(), Vec2::new(arrow_w, view.height())), 1.0, pane.tab_to < most - 0.5),
            ];
            let held = ctx.pointer_interact_pos().filter(|_| self.drag.is_some_and(|d| d.win == self.w.id));
            for (rect, way, more) in ends {
                let sense = if more { Sense::click_and_drag() } else { Sense::drag() };
                let resp = ui.interact(rect, ui.scope_id().with(("slide", id, way > 0.0)), sense);
                self.drag_window(&resp);
                let r = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.bottom() - tab_h / 2.0), Vec2::new(arrow_w - 4.0, 28.0));
                if more && resp.hovered() {
                    ui.painter().rect_filled(r, 5.0, p.button_hover);
                }
                draw_side_chevron(ui.painter(), r.center(), 4.5, way, if more { p.text_dim } else { p.text_dim.gamma_multiply(0.35) });
                if more && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    pane.tab_to += way * step;
                    self.w.focus_editor = true;
                } else if more && held.is_some_and(|pos| rect.contains(pos)) {
                    pane.tab_to += way * TAB_DRAG_SLIDE * dt;
                    pane.tab_off = pane.tab_to;
                    ctx.request_repaint();
                }
            }
        }
        if !self.drag.is_some_and(|d| d.win == self.w.id) {
            pane.tab_to = (pane.tab_to / step).round() * step;
        }
        pane.tab_to = pane.tab_to.clamp(0.0, most);
        if (pane.tab_to - pane.tab_off).abs() < 0.5 || fresh || !animations_wanted() {
            pane.tab_off = pane.tab_to;
        } else {
            pane.tab_off += (pane.tab_to - pane.tab_off) * (1.0 - (-dt * TAB_SLIDE).exp());
            ctx.request_repaint();
        }
        pane.tab_off = pane.tab_off.clamp(0.0, most);

        let row = view.translate(Vec2::new(-pane.tab_off, 0.0));
        let mut tabs_ui = ui.new_child(egui::UiBuilder::new().max_rect(row).id_salt(("strip", id)));
        tabs_ui.set_clip_rect(view.intersect(ui.clip_rect()));
        tabs_ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for slot in &slots {
                let i = match *slot {
                    TabSlot::Tab(k) => mine[k],
                    TabSlot::Ghost(g) => {
                        let ghost = &pane.tab_ghosts[g];
                        let left = left_of(ghost);
                        let (ghost_rect, _) = ui.allocate_exact_size(Vec2::new(tab_w * left, TAB_BAR_HEIGHT), Sense::hover());
                        let painter = ui.painter().with_clip_rect(ghost_rect.intersect(ui.clip_rect()));
                        let body = egui::Rect::from_min_max(egui::pos2(ghost_rect.left(), ghost_rect.bottom() - tab_h), ghost_rect.max);
                        let font = FontId::proportional(13.0);
                        let title = fit_text(ui, &ghost.name, &font, tab_w - 50.0);
                        painter.text(
                            egui::pos2(body.left() + 12.0, body.center().y),
                            Align2::LEFT_CENTER,
                            title,
                            font,
                            p.text_dim.gamma_multiply(left),
                        );
                        continue;
                    }
                };
                let doc = &self.docs[i];
                let active = doc.id == active_id;
                let grown = grown_of(&doc.id);
                let (tab_rect, _) = ui.allocate_exact_size(Vec2::new(tab_w * grown, TAB_BAR_HEIGHT), Sense::hover());
                let clip = tab_rect.intersect(ui.clip_rect());
                let full = egui::Rect::from_min_size(tab_rect.min, Vec2::new(tab_w, TAB_BAR_HEIGHT));
                let resp = ui.interact(tab_rect, ui.scope_id().with(("tab", doc.id)), Sense::click_and_drag());
                tab_rects.push((doc.id, tab_rect));
                if resp.dragged_by(egui::PointerButton::Primary) || resp.drag_stopped_by(egui::PointerButton::Primary) {
                    dragged = Some((doc.id, resp.drag_stopped()));
                }
                let resp = if resp.dragged() {
                    resp.on_hover_cursor(egui::CursorIcon::Grabbing)
                } else {
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                };
                let body = egui::Rect::from_min_max(
                    egui::pos2(tab_rect.left(), tab_rect.bottom() - tab_h),
                    tab_rect.max,
                )
                .translate(Vec2::new(0.0, (1.0 - grown) * TAB_RISE));
                let painter = ui.painter().with_clip_rect(clip);
                if active {
                    painter.rect_filled(
                        body,
                        CornerRadius { nw: TAB_ROUND, ne: TAB_ROUND, sw: 0, se: 0 },
                        p.editor,
                    );
                } else if resp.hovered() {
                    painter.rect_filled(body.shrink2(Vec2::new(0.0, 3.0)), 6.0, p.tab_hover);
                }

                let close_rect = egui::Rect::from_center_size(
                    egui::pos2(full.right() - 18.0, body.center().y),
                    Vec2::splat(22.0),
                );
                let close_resp = ui.interact(
                    close_rect,
                    ui.scope_id().with(("close", doc.id)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
                let close_drawn = close_rect.right() <= tab_rect.right();
                let show_close = active || resp.hovered() || close_resp.hovered();
                if close_resp.hovered() {
                    painter.rect_filled(close_rect, 4.0, p.button_hover);
                }
                let fade = |c: Color32| c.gamma_multiply(grown * grown);
                if show_close && !(doc.dirty() && !close_resp.hovered()) {
                    draw_cross(&painter, close_rect.center(), 4.5, fade(p.text_dim));
                } else if doc.dirty() {
                    painter.circle_filled(close_rect.center(), 3.5, fade(p.text_dim));
                }

                let font = FontId::proportional(13.0);
                let max_w = close_rect.left() - body.left() - 14.0;
                let title = fit_text(ui, &doc.name(), &font, max_w);
                painter.text(
                    egui::pos2(body.left() + 12.0, body.center().y),
                    Align2::LEFT_CENTER,
                    title,
                    font,
                    fade(if active && (live || !split) { p.text } else { p.text_dim }),
                );

                let resp = resp.on_hover_text(
                    doc.path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| doc.name()),
                );
                if (close_resp.clicked() && close_drawn) || resp.middle_clicked() {
                    close = Some(i);
                } else if resp.clicked() || (resp.is_pointer_button_down_on() && !resp.dragged() && !self.w.drag_off) {
                    switch_to = Some(i);
                }
            }
        });

        let plus_x = if full { tabs_rect.right() - plus_w } else { tabs_rect.left() + total };
        let plus_rect = egui::Rect::from_min_size(egui::pos2(plus_x, tabs_rect.top()), Vec2::new(plus_w, TAB_BAR_HEIGHT));
        let plus_resp = ui.interact(plus_rect, ui.scope_id().with(("plus", id)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        self.drag_window(&plus_resp);
        let r = egui::Rect::from_center_size(egui::pos2(plus_rect.center().x, plus_rect.bottom() - tab_h / 2.0), Vec2::splat(28.0));
        if plus_resp.hovered() {
            ui.painter().rect_filled(r, 5.0, p.button_hover);
        }
        draw_plus(ui.painter(), r.center(), 6.0, p.text_dim);
        if plus_resp.on_hover_text(if cfg!(target_os = "macos") { "New tab (Cmd+N)" } else { "New tab (Ctrl+N)" }).clicked() {
            add = true;
        }

        pane.tabs_before = Some(mine.iter().map(|i| (self.docs[*i].id, self.docs[*i].name())).collect());
        pane.tab_rects = tab_rects;
        self.w.panes[at] = pane;
        let close = close.map(|i| self.docs[i].id);
        if let Some(i) = switch_to {
            if self.active != i {
                self.active = i;
                self.w.focus_editor = true;
                self.sync_panes();
            }
        }
        if dragged.is_some() {
            self.w.dragging = dragged;
        }
        if add {
            if let Some(i) = self.index_of(active_id) {
                self.active = i;
            }
            self.new_tab();
            self.sync_panes();
        }
        if let Some(i) = close.and_then(|id| self.index_of(id)) {
            self.request_close_tab(i);
        }
    }

    fn window_buttons(&mut self, ui: &mut egui::Ui, bar: egui::Rect, maximized: bool, p: &Palette) {
        let ctx = ui.ctx().clone();
        let s = Stroke::new(1.0, p.text);
        for (n, kind) in ["min", "max", "close"].into_iter().enumerate() {
            let left = bar.right() - WINDOW_BUTTON_WIDTH * (3 - n) as f32;
            let r = egui::Rect::from_min_size(
                egui::pos2(left, bar.top()),
                Vec2::new(WINDOW_BUTTON_WIDTH, TAB_BAR_HEIGHT),
            );
            let resp = ui.interact(r, ui.scope_id().with(kind), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let close = kind == "close";
            let mut color = p.text;
            if resp.hovered() {
                let fill = if close { Color32::from_rgb(0xC4, 0x2B, 0x1C) } else { p.button_hover };
                ui.painter().rect_filled(r, 0.0, fill);
                if close {
                    color = Color32::WHITE;
                }
            }
            let s = Stroke::new(s.width, color);
            let c = r.center();
            let painter = ui.painter();
            match kind {
                "min" => {
                    painter.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], s);
                }
                "max" if maximized => {
                    painter.rect_stroke(
                        egui::Rect::from_center_size(c + Vec2::new(-1.0, 1.0), Vec2::splat(8.0)),
                        1.0,
                        s,
                        egui::StrokeKind::Middle,
                    );
                    painter.line_segment([c + Vec2::new(-3.0, -5.0), c + Vec2::new(5.0, -5.0)], s);
                    painter.line_segment([c + Vec2::new(5.0, -5.0), c + Vec2::new(5.0, 3.0)], s);
                }
                "max" => _ = painter.rect_stroke(
                    egui::Rect::from_center_size(c, Vec2::splat(10.0)),
                    1.0,
                    s,
                    egui::StrokeKind::Middle,
                ),
                _ => draw_cross(painter, c, 5.0, color),
            }
            if resp.clicked() {
                match kind {
                    "min" => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    "max" => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                    _ => ctx.send_viewport_cmd(ViewportCommand::Close),
                }
            }
        }
    }

    fn resize_edges(&mut self, ctx: &egui::Context) {
        use egui::{CursorIcon as C, ResizeDirection as D};
        self.w.on_edge = false;
        if self.drag.is_some() {
            return;
        }
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let r = ctx.content_rect();
        let m = 5.0;
        let (l, rt, t, b) =
            (pos.x < r.left() + m, pos.x > r.right() - m, pos.y < r.top() + m, pos.y > r.bottom() - m);
        let dir = match (l, rt, t, b) {
            (true, _, true, _) => (D::NorthWest, C::ResizeNorthWest),
            (_, true, true, _) => (D::NorthEast, C::ResizeNorthEast),
            (true, _, _, true) => (D::SouthWest, C::ResizeSouthWest),
            (_, true, _, true) => (D::SouthEast, C::ResizeSouthEast),
            (true, ..) => (D::West, C::ResizeWest),
            (_, true, ..) => (D::East, C::ResizeEast),
            (_, _, true, _) => (D::North, C::ResizeNorth),
            (.., true) => (D::South, C::ResizeSouth),
            _ => return,
        };
        self.w.on_edge = true;
        ctx.set_cursor_icon(dir.1);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir.0));
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, active: usize, live: bool) -> bool {
        let ctx = ui.ctx().clone();
        self.update_speller(&ctx);
        let p = palette(ctx.theme());
        let line_numbers = self.settings.line_numbers;
        let line_wrap = self.settings.line_wrap;
        let show_whitespace = self.settings.show_whitespace;
        let tab_size = self.settings.tab_size as usize;
        let dialog = self.has_dialog();
        let find_open = self.w.find_open && live;
        let find_current = self.w.find_index.and_then(|i| self.w.find_matches.get(i).copied());
        let now = ctx.input(|i| i.time);
        let font = FontId::monospace(self.settings.font_size as f32);
        let zero = self.digit_size(ui);
        let area = ui.max_rect();
        let needed = self.number_width(active, zero.x);
        let gutter_w = self.w.panes.iter().find(|p| p.id == self.docs[active].pane).map_or(needed, |p| p.numbers);
        let gutter = egui::Rect::from_min_max(area.min, egui::pos2(area.left() + gutter_w, area.bottom()));
        let text_rect = egui::Rect::from_min_max(egui::pos2(gutter.right(), area.top()), area.max);
        let round = self.w.panes.iter().find(|p| p.id == self.docs[active].pane).map_or(CornerRadius::same(TEXT_ROUND), |p| p.corners(text_rect, ctx.content_rect()));
        ui.painter().rect_filled(text_rect, round, p.editor);
        let pad_left = if line_numbers { 12.0 } else { 16.0 };
        let view_h = text_rect.height().max(zero.y);
        let view_w = (text_rect.width() - pad_left - RIGHT_PAD).max(zero.x * 4.0);
        let lay = Lay { font: font.clone(), color: p.text, line_h: zero.y + 2.0, char_w: zero.x, wrap: if line_wrap { view_w } else { f32::INFINITY } };
        let doc_id = self.docs[active].id;
        let id = egui::Id::unique(("editor", doc_id));

        let jump = if find_open && std::mem::take(&mut self.w.find_select) { find_current } else { None };
        let select = match (jump, self.w.editor_select.take_if(|(d, _, _)| *d == doc_id || live)) {
            (Some((a, b)), _) => Some((a, b, Reveal::Center)),
            (None, Some((d, a, b))) if d == doc_id => Some((a, b, Reveal::Near)),
            _ => None,
        };
        let centre = matches!(self.w.reveal.take_if(|(d, _)| *d == doc_id || live), Some((d, _)) if d == doc_id);
        let want_focus = self.w.focus_editor && !dialog && live;
        if want_focus {
            self.w.focus_editor = false;
        }
        let widest = if line_wrap {
            0
        } else {
            let version = self.docs[active].text.version();
            if self.docs[active].view.widest.0 != version {
                self.docs[active].view.widest = (version, self.docs[active].text.longest_line());
            }
            self.docs[active].view.widest.1
        };
        let on_number = if line_numbers && !dialog { self.move_window(ui, gutter, ("numbers", doc_id)) } else { None };
        let doc = &mut self.docs[active];
        doc.clamp_view();
        if let Some((a, b, how)) = select {
            doc.view.anchor = floor_boundary(&doc.text, a);
            doc.view.cursor = floor_boundary(&doc.text, b);
            doc.view.next_row = false;
            doc.view.h_pos = None;
            doc.view.want(how);
        }
        if centre {
            doc.view.want(Reveal::Center);
        }

        let focused = ctx.memory(|m| m.has_focus(id));
        let resp = ui.interact(text_rect, id, if dialog { Sense::hover() } else { Sense::click_and_drag() });
        settle(ui, &lay, &doc.text, &mut doc.view, view_h);
        let mut shown = visible(ui, &lay, &doc.text, &doc.view, view_h);
        let version = doc.text.version();
        let origin_x = text_rect.left() + pad_left;

        let pressed = on_number.is_some() || (!dialog && resp.hovered() && ctx.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed()));
        if let Some(pos) = on_number {
            let (at, _) = byte_at(&doc.text, &shown, Vec2::new(0.0, pos.y - text_rect.top()));
            doc.drop_preedit();
            doc.view.put(doc.text.line_start(doc.text.line_of(at)), false);
            doc.view.next_row = true;
            doc.view.h_pos = None;
            doc.view.touched = now;
            doc.undo.last = None;
            ctx.memory_mut(|m| m.request_focus(id));
        }
        if !dialog {
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::Text);
            }
            if let Some(pos) = resp.interact_pointer_pos() {
                let rel = pos - egui::pos2(origin_x - doc.view.left, text_rect.top());
                let (at, next_row) = byte_at(&doc.text, &shown, rel);
                let shift = ctx.input(|i| i.modifiers.shift);
                let primary = ctx.input(|i| i.pointer.primary_pressed());
                if resp.triple_clicked() && !shift {
                    let line = doc.text.line_of(at);
                    let end = (doc.text.line_end(line) + 1).min(doc.text.len());
                    doc.view.anchor = doc.text.line_start(line);
                    doc.view.cursor = end;
                    doc.view.next_row = false;
                } else if resp.double_clicked() && !shift {
                    let (a, b) = word_at(&doc.text, at);
                    doc.view.anchor = a;
                    doc.view.cursor = b;
                    doc.view.next_row = false;
                } else if primary && resp.hovered() {
                    doc.drop_preedit();
                    doc.view.put(at, shift);
                    doc.view.next_row = next_row;
                    ctx.memory_mut(|m| {
                        m.request_focus(id);
                        m.interrupt_ime();
                    });
                } else if resp.secondary_clicked() {
                    let (a, b) = doc.view.range();
                    doc.drop_preedit();
                    if a == b || at < a || at > b {
                        doc.view.put(at, false);
                        doc.view.next_row = next_row;
                    }
                    ctx.memory_mut(|m| {
                        m.request_focus(id);
                        m.interrupt_ime();
                    });
                } else if resp.dragged_by(egui::PointerButton::Primary) {
                    doc.view.cursor = at;
                    doc.view.next_row = next_row;
                    let above = text_rect.top() - pos.y;
                    let below = pos.y - text_rect.bottom();
                    if above > 0.0 {
                        doc.view.dy -= (above * 0.3).clamp(2.0, 60.0);
                    } else if below > 0.0 {
                        doc.view.dy += (below * 0.3).clamp(2.0, 60.0);
                    }
                    if !line_wrap {
                        let left = origin_x - pos.x;
                        let right = pos.x - text_rect.right();
                        if left > 0.0 {
                            doc.view.left = (doc.view.left - (left * 0.3).clamp(2.0, 60.0)).max(0.0);
                        } else if right > 0.0 {
                            doc.view.left += (right * 0.3).clamp(2.0, 60.0);
                        }
                    }
                    if above > 0.0 || below > 0.0 || (!line_wrap && (pos.x < origin_x || pos.x > text_rect.right())) {
                        ctx.request_repaint();
                    }
                }
                doc.view.h_pos = None;
                doc.view.touched = now;
                doc.undo.last = None;
            }
            if ui.rect_contains_pointer(area) {
                let d = ctx.input(|i| i.smooth_scroll_delta);
                if d != Vec2::ZERO {
                    doc.view.dy -= d.y;
                    if !line_wrap {
                        doc.view.left -= d.x;
                    }
                }
            }
        }

        if focused && !dialog {
            let filter = egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
            ctx.memory_mut(|m| m.set_focus_lock_filter(id, filter));
            let events = ctx.input(|i| i.filtered_events(&filter));
            for event in &events {
                editor_event(ui, &lay, doc, event, now, tab_size, view_h);
            }
            if !events.is_empty() {
                doc.view.touched = now;
            }
        }
        if want_focus {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        reveal_cursor(ui, &lay, &doc.text, &mut doc.view, view_h, view_w);

        let content_w = if line_wrap {
            0.0
        } else {
            let seen = shown.iter().map(|(_, g, _)| g.size().x).fold(0.0, f32::max);
            (widest as f32 * lay.char_w).max(seen) + RIGHT_PAD
        };
        doc.view.left = if line_wrap { 0.0 } else { doc.view.left.clamp(0.0, (content_w - view_w).max(0.0)) };
        if !doc.view.left.is_finite() {
            doc.view.left = 0.0;
        }
        settle(ui, &lay, &doc.text, &mut doc.view, view_h);
        shown = visible(ui, &lay, &doc.text, &doc.view, view_h);

        let fits = shown.first().is_some_and(|f| doc.text.prev_block(f.0).is_none() && f.2 >= 0.0)
            && shown.last().is_some_and(|l| doc.text.next_block(l.0).is_none() && l.2 + lay.block(ui, &doc.text, l.0).1 <= view_h);
        let wide = !line_wrap && content_w > view_w + 0.5;
        let bar_h = if wide { BAR_WIDE + 4.0 } else { 0.0 };
        if !fits {
            let len = doc.text.len().max(1) as f64;
            let seen = shown.last().map_or(0, |l| l.0.end).saturating_sub(doc.view.top).max(1) as f64;
            let max_top = (len - seen).max(1.0);
            let track = egui::Rect::from_min_max(
                egui::pos2(text_rect.right() - BAR_WIDE - 3.0, text_rect.top() + 3.0),
                egui::pos2(text_rect.right() - 3.0, text_rect.bottom() - 3.0 - bar_h),
            );
            let thumb = (track.height() * (seen / len) as f32).clamp(BAR_MIN.min(track.height()), track.height());
            let at = (doc.view.top as f64 / max_top).clamp(0.0, 1.0) as f32;
            let mut grab = doc.view.bar_grab;
            if let Some(f) = scroll_bar(ui, id.with("vbar"), track, track.height(), thumb, at, &mut grab, &p, true) {
                let byte = (f as f64 * max_top).round() as usize;
                let b = doc.text.block_at(byte.min(doc.text.len()));
                doc.view.top = if f >= 1.0 { doc.text.len() } else { b.start };
                doc.view.dy = if b.start == 0 { -TOP_PAD } else { 0.0 };
                settle(ui, &lay, &doc.text, &mut doc.view, view_h);
                shown = visible(ui, &lay, &doc.text, &doc.view, view_h);
            }
            doc.view.bar_grab = grab;
        }
        if wide {
            let track = egui::Rect::from_min_max(
                egui::pos2(origin_x, text_rect.bottom() - BAR_WIDE - 3.0),
                egui::pos2(text_rect.right() - 3.0 - if fits { 0.0 } else { BAR_WIDE + 4.0 }, text_rect.bottom() - 3.0),
            );
            let span = (content_w - view_w).max(1.0);
            let thumb = (track.width() * view_w / content_w).clamp(BAR_MIN.min(track.width()), track.width());
            let mut grab = doc.view.hbar_grab;
            if let Some(f) = scroll_bar(ui, id.with("hbar"), track, track.width(), thumb, (doc.view.left / span).clamp(0.0, 1.0), &mut grab, &p, false) {
                doc.view.left = f * span;
            }
            doc.view.hbar_grab = grab;
        }

        if line_numbers {
            ui.painter().rect_filled(gutter, 0.0, p.bar);
        }
        let painter = ui.painter_at(text_rect);
        let numbers = ui.painter_at(gutter);
        let number_color = p.text_dim.gamma_multiply(0.7);
        let mark = p.text_dim.gamma_multiply(0.45);
        let (s0, s1) = doc.view.range();
        let tail = lay.char_w * 0.6;
        let matches: &[(usize, usize)] = if find_open { &self.w.find_matches } else { &[] };
        let mut cursor_rect = None;
        let mut new_words = Vec::new();
        let right_click = if !dialog && resp.secondary_clicked() { resp.interact_pointer_pos().or(ctx.input(|i| i.pointer.latest_pos())) } else { None };
        let mut aimed_at = None;
        let typing = if focused && doc.undo.last.is_some() { Some((doc.view.cursor, doc.view.cursor)) } else { None };
        let composing = doc.view.ime.filter(|i| i.2 == doc.text.version()).map(|(a, b, _)| (a, b));
        let squiggle = if ctx.theme() == Theme::Dark { Color32::from_rgb(255, 99, 97) } else { Color32::from_rgb(209, 36, 47) };
        for (b, g, y) in &shown {
            let origin = egui::pos2(origin_x - doc.view.left, text_rect.top() + y);
            let seg = &doc.text[b.start..b.end];
            let ends_line = doc.text.last_in_line(*b);
            if s0 < s1 && s0 <= b.end && s1 >= b.start {
                let a = char_of(seg, s0.max(b.start) - b.start);
                let z = char_of(seg, s1.min(b.end) - b.start);
                let extra = if s1 > b.end && ends_line { tail } else { 0.0 };
                paint_span(&painter, g, origin, a, z, extra, p.selection);
            }
            let first = matches.partition_point(|m| m.1 <= b.start);
            for m in matches[first..].iter().take_while(|m| m.0 < b.end.max(b.start + 1)) {
                let a = char_of(seg, m.0.max(b.start) - b.start);
                let z = char_of(seg, m.1.min(b.end) - b.start);
                let current = find_current == Some(*m);
                let fill = if current { p.accent.gamma_multiply(0.55) } else { p.accent.gamma_multiply(0.22) };
                paint_span(&painter, g, origin, a, z, 0.0, fill);
            }
            painter.galley(origin, g.clone(), p.text);
            if let Some(speller) = &mut self.speller {
                let spaced = |at: usize| doc.text.as_bytes()[at - 1].is_ascii_whitespace();
                let cut_start = !doc.text.first_in_line(*b) && !spaced(b.start);
                let cut_end = !ends_line && !spaced(b.end);
                let mut counted = (0, 0);
                words_to_check(seg, cut_start, cut_end, |a, z| {
                    let busy = |r: Option<(usize, usize)>| r.is_some_and(|(from, to)| from <= b.start + z && to >= b.start + a);
                    if let Some(pos) = right_click {
                        each_span(g, char_of(seg, a), char_of(seg, z), 0.0, |rect| {
                            let rect = rect.translate(origin.to_vec2());
                            if rect.contains(pos) {
                                aimed_at = Some((b.start + a, seg[a..z].to_owned(), rect.left_bottom() + Vec2::new(-6.0, 3.0)));
                            }
                        });
                    }
                    if !busy(typing) && !busy(composing) && speller.wrong(&seg[a..z], &mut new_words) {
                        let from = counted.1 + char_of(&seg[counted.0..], a - counted.0);
                        let to = from + char_of(&seg[a..], z - a);
                        counted = (z, to);
                        paint_squiggle(&painter, g, origin, from, to, squiggle);
                    }
                });
            }
            if show_whitespace {
                for row in &g.rows {
                    let rect = row.rect().translate(origin.to_vec2());
                    for glyph in &row.glyphs {
                        let left = rect.left() + glyph.pos.x;
                        let cy = rect.center().y;
                        match glyph.chr {
                            ' ' => {
                                painter.circle_filled(egui::pos2(left + glyph.advance_width / 2.0, cy), 1.3, mark);
                            }
                            '\t' => {
                                let start = left + 2.0;
                                let end = left + glyph.advance_width - 3.0;
                                let stroke = Stroke::new(1.0, mark);
                                painter.line_segment([egui::pos2(start, cy), egui::pos2(end, cy)], stroke);
                                painter.line_segment([egui::pos2(end - 3.5, cy - 3.5), egui::pos2(end, cy)], stroke);
                                painter.line_segment([egui::pos2(end - 3.5, cy + 3.5), egui::pos2(end, cy)], stroke);
                            }
                            _ => {}
                        }
                    }
                }
            }
            if line_numbers {
                let x = gutter.right() - NUMBER_RIGHT - lay.char_w / 2.0;
                if let Some((from, to)) = wrapped_rows(g, doc.text.first_in_line(*b), ends_line) {
                    let line = Stroke::new(1.0, number_color);
                    let (from, to) = (egui::pos2(x, origin.y + from), egui::pos2(x, origin.y + to));
                    numbers.line_segment([from, to], line);
                    if ends_line {
                        numbers.line_segment([to, egui::pos2(gutter.right() - WRAP_END, to.y)], line);
                    }
                }
            }
            if line_numbers && doc.text.first_in_line(*b) {
                numbers.text(
                    egui::pos2(gutter.right() - NUMBER_RIGHT, origin.y + lay.line_h / 2.0),
                    Align2::RIGHT_CENTER,
                    (b.line + 1).to_string(),
                    font.clone(),
                    number_color,
                );
            }
            if doc.text.block_at(doc.view.cursor).start == b.start {
                let r = g.pos_from_cursor(lay.cursor_in(&doc.text, *b, doc.view.cursor, doc.view.next_row));
                cursor_rect = Some(r.translate(origin.to_vec2()));
            }
        }
        if let Some(r) = cursor_rect {
            if focused && !dialog && ctx.input(|i| i.focused) {
                egui::text_selection::visuals::paint_text_cursor(ui, &painter, r, now - doc.view.touched);
            }
            if focused && !dialog {
                let to_global = ctx.layer_transform_to_global(ui.layer_id()).unwrap_or_default();
                ctx.output_mut(|o| {
                    o.ime = Some(egui::output::IMEOutput {
                        purpose: egui::IMEPurpose::Normal,
                        rect: to_global * text_rect,
                        cursor_rect: to_global * r,
                        should_interrupt_composition: false,
                    });
                });
            }
        }
        if let Some(speller) = &self.speller {
            speller.send(new_words, ctx.viewport_id());
        }
        let clock = self.started.elapsed().as_secs_f64();
        if let Some(pos) = right_click {
            let word = aimed_at.filter(|(_, word, _)| self.speller.as_ref().is_some_and(|s| s.known.get(word) != Some(&Some(true))));
            let mut menu = TextMenu { doc: doc_id, version: doc.text.version(), pos, word: None, guesses: None, asked: clock, opening: true };
            if let (Some((start, word, under)), Some(speller)) = (word, &self.speller) {
                let _ = speller.ask.send((SpellAsk::Suggest(word.clone()), ctx.viewport_id()));
                menu = TextMenu { pos: under, word: Some((start, word)), opening: false, ..menu };
            }
            self.w.text_menu = Some(menu);
            ctx.request_repaint();
        }
        let mut add = None;
        let mut find = false;
        if self.w.text_menu.as_ref().is_some_and(|m| m.doc == doc_id && (m.version != doc.text.version() || dialog || (self.speller.is_none() && m.word.is_some()))) {
            self.w.text_menu = None;
        }
        if let Some(menu) = self.w.text_menu.as_mut().filter(|m| m.doc == doc_id && !m.ready()) {
            let left = menu.asked + GUESS_WAIT - clock;
            if left <= 0.0 {
                menu.without_word();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
        }
        if let Some(menu) = self.w.text_menu.as_mut().filter(|m| m.doc == doc_id && m.ready() && right_click.is_none()) {
            let popup = id.with("spelling");
            let (from, to) = doc.view.range();
            let findable = doc.findable().is_some();
            let pick = text_menu(&ctx, popup, ui.layer_id(), menu, from < to, findable);
            let word = menu.word.clone();
            if pick.is_some() || !egui::Popup::is_id_open(&ctx, popup) {
                egui::Popup::close_id(&ctx, popup);
                self.w.text_menu = None;
                self.w.focus_editor = live;
                ctx.request_repaint();
            }
            if pick.is_some() && !matches!(pick, Some(TextPick::Find)) {
                ctx.memory_mut(|m| m.request_focus(id));
            }
            match (pick, word) {
                (Some(TextPick::Replace(with)), Some((start, word))) if doc.text.get(start..start + word.len()) == Some(word.as_str()) => {
                    doc.edit(start..start + word.len(), &with, EditKind::Other, now);
                    doc.view.touched = now;
                }
                (Some(TextPick::Add), Some((_, word))) => add = Some(word),
                (Some(TextPick::Cut), _) => {
                    editor_event(ui, &lay, doc, &egui::Event::Cut, now, tab_size, view_h);
                    doc.view.touched = now;
                }
                (Some(TextPick::Copy), _) => editor_event(ui, &lay, doc, &egui::Event::Copy, now, tab_size, view_h),
                (Some(TextPick::Find), _) => find = true,
                (Some(TextPick::Paste), _) => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
                _ => {}
            }
        }
        let no_room = std::mem::take(&mut doc.no_room);
        if doc.text.version() != version {
            self.edited_at.insert(doc_id, self.started.elapsed().as_secs_f64());
            self.session_changed = true;
            if self.number_width(active, zero.x) != needed {
                ctx.request_repaint();
            }
        }
        if find {
            self.active = active;
            self.open_find();
            self.w.focus_editor = false;
        }
        if let Some(word) = add {
            self.add_to_dictionary(&word, ctx.viewport_id());
        }
        if no_room {
            self.say("There isn't enough free memory for that change, so it wasn't made. Your text is as it was. Close other programs or tabs, then try again.".to_owned());
        }
        pressed
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.errors.is_empty() {
            self.message_since = None;
        }
        if let Some(msg) = self.errors.first().cloned() {
            let now = ctx.input(|i| i.time);
            let since = *self.message_since.get_or_insert(now);
            let keys = now - since >= MESSAGE_KEY_DELAY && ctx.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape));
            egui::Modal::new(egui::Id::unique("error")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(msg);
                ui.add_space(14.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(dialog_button("OK")).clicked() || keys {
                        self.errors.remove(0);
                        self.message_since = None;
                        self.w.focus_editor = true;
                    }
                });
            });
            return;
        }

        if let Some(doc_id) = self.asking {
            let Some(i) = self.index_of(doc_id) else {
                self.asking = None;
                return;
            };
            let name = self.docs[i].name();
            let answers = [
                ("Cancel", Some(Key::Escape), CloseAnswer::Cancel),
                ("Don't save", None, CloseAnswer::Discard),
                ("Save", Some(Key::Enter), CloseAnswer::Save),
            ];
            let answer = ask(ctx, "save_changes", &format!("Do you want to save changes to {name}?"), None, &answers);
            if let Some(answer) = answer {
                self.asking = None;
                self.w.focus_editor = true;
                match answer {
                    CloseAnswer::Cancel => {}
                    CloseAnswer::Discard => self.remove_tab(i),
                    CloseAnswer::Save => {
                        self.save(i, false, true);
                    }
                }
            }
            return;
        }

        if let Some(doc_id) = self.conflict {
            let Some(i) = self.index_of(doc_id) else {
                self.conflict = None;
                return;
            };
            let name = self.docs[i].name();
            let answer = ask(
                ctx,
                "changed_on_disk",
                &format!("{name} was changed by another program since Stillpad opened it. Saving now would replace those changes with yours."),
                Some("Not sure? Cancel, then use Save As (Ctrl+Shift+S) to keep both."),
                &[("Cancel", Some(Key::Escape), false), ("Overwrite", None, true)],
            );
            if let Some(overwrite) = answer {
                self.conflict = None;
                self.w.focus_editor = true;
                let close_after = std::mem::take(&mut self.conflict_close);
                if overwrite {
                    if let Some(path) = self.docs[i].path.clone() {
                        self.write_doc(i, path, SaveHow::Manual, close_after);
                    }
                } else {
                    self.auto_paused.insert(doc_id);
                }
            }
            return;
        }

        if let Some((doc_id, path, close_after)) = self.convert.clone() {
            let Some(i) = self.index_of(doc_id) else {
                self.convert = None;
                return;
            };
            let name = self.docs[i].name();
            let answer = ask(
                ctx,
                "convert_encoding",
                &format!("{name} now has characters its encoding (ANSI) can't hold. Save it as UTF-8 to keep every one of them?"),
                Some("If the file isn't really ANSI, some of its letters may already look wrong. Cancel to leave it as it is."),
                &[("Cancel", Some(Key::Escape), false), ("Save as UTF-8", None, true)],
            );
            if let Some(convert) = answer {
                self.convert = None;
                self.w.focus_editor = true;
                if convert {
                    self.write_doc(i, path, SaveHow::AsUtf8, close_after);
                } else {
                    self.auto_paused.insert(doc_id);
                }
            }
            return;
        }

        if !self.settings.update_asked {
            let mut answer = None;
            egui::Modal::new(egui::Id::unique("ask_updates")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Hello, welcome to Stillpad.").size(17.0).strong());
                ui.add_space(10.0);
                ui.label("Would you like Stillpad to do a daily check for new versions?");
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(
                        "You can change this, and many more settings, any time by clicking the stones at the top left.",
                    )
                    .weak(),
                );
                ui.add_space(16.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(dialog_button("No thanks")).clicked() {
                        answer = Some(false);
                    }
                    if ui.add(dialog_button("Yes, check daily")).clicked() {
                        answer = Some(true);
                    }
                });
            });
            if let Some(on) = answer {
                self.settings.update_asked = true;
                self.settings.update_check = on;
                if let Err(e) = self.settings.save() {
                    self.say(format!("Couldn't save the settings.\n\n{e}"));
                }
                self.w.focus_editor = true;
            }
        }
    }

    fn close_all(&self, ctx: &egui::Context) {
        if ctx.viewport_id() != egui::ViewportId::ROOT {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, ViewportCommand::Close);
            ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.allow_close {
            return;
        }
        if !self.use_session {
            if self.docs.iter().any(|d| d.dirty()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                self.say(
                    "Another Stillpad window is keeping the saved tabs, so this one can't keep unsaved changes. Save or close its tabs first."
                        .to_owned(),
                );
            } else {
                self.allow_close = true;
                self.clear_recovery();
                self.close_all(ctx);
                exit_soon();
            }
            return;
        }
        match self.keep_before_exit() {
            Ok(()) => {
                self.session_changed = false;
                self.allow_close = true;
                self.close_all(ctx);
                exit_soon();
            }
            Err(e) => {
                self.unseal_incoming();
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                self.say(format!("Couldn't save the open tabs, so Stillpad stayed open.\n\n{e}"));
            }
        }
    }
}

#[derive(Clone, Copy)]
enum CloseAnswer {
    Cancel,
    Discard,
    Save,
}
impl Stillpad {
    fn leaving(&mut self) {
        if !self.allow_close {
            self.allow_close = true;
            if !self.use_session || self.keep_before_exit().is_err() {
                let _ = self.keep_recovery();
            }
        }
        self.keep_last_words();
        if self.crashed {
            let _ = std::fs::remove_file(stops_path());
        }
        exit_soon();
    }
}

impl eframe::App for Stillpad {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.guarded(|app| app.run_logic(ctx));
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.guarded(|app| app.draw_root(ui, frame));
    }
}

impl Stillpad {
    fn guarded(&mut self, work: impl FnOnce(&mut Self)) {
        if cfg!(test) {
            return work(self);
        }
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(self))).is_ok() {
            return;
        }
        let again = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.rescue())).unwrap_or_else(|_| {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| recover(&self.docs)));
            false
        });
        if again {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).spawn();
            }
        }
        std::process::exit(1);
    }

    fn keep_last_words(&mut self) {
        if !self.allow_close || self.quit || !std::mem::take(&mut self.session_changed) {
            return;
        }
        if !self.use_session || self.save_tabs().is_err() {
            let _ = recover(&self.docs);
        }
    }

    fn one_shortcut_at_a_time(&mut self, ctx: &egui::Context) {
        ctx.input_mut(|i| {
            if !self.w.held.is_empty() {
                let mut events = std::mem::take(&mut self.w.held);
                events.append(&mut i.events);
                i.events = events;
            }
            if !self.allow_close {
                if let Some(at) = split_point(&i.events) {
                    self.w.held = i.events.split_off(at);
                }
            }
        });
        if !self.w.held.is_empty() {
            ctx.request_repaint();
        }
    }

    fn rescue(&mut self) -> bool {
        if self.allow_close || self.quit {
            return false;
        }
        self.finish_keeping(true);
        let kept = self.use_session && self.save_tabs().is_ok();
        if !kept {
            let _ = recover(&self.docs);
        }
        let stops = if self.now() > STEADY_TIME { 1 } else { stops_in_a_row() + 1 };
        self.use_session && write_private(&stops_path(), stops.to_string().as_bytes()).is_ok() && stops <= STOPS_LIMIT
    }

    fn after_stops(&mut self) {
        let stops = stops_in_a_row();
        if stops == 0 || !self.use_session {
            return;
        }
        self.crashed = true;
        if stops < STOPS_LIMIT || self.docs.is_empty() {
            self.say("Something went wrong and Stillpad had to restart. Your tabs were kept.".to_owned());
            return;
        }
        if recover(&self.docs).is_err() {
            return;
        }
        let aside = (1..1000)
            .map(|n| session_path().with_extension(if n == 1 { "set-aside".to_owned() } else { format!("set-aside-{n}") }))
            .find(|p| !p.exists());
        let Some(aside) = aside else { return };
        if std::fs::copy(session_path(), &aside).is_err() {
            return;
        }
        let files: Vec<String> = self.docs.iter().filter_map(|d| d.path.as_ref()).map(|p| p.display().to_string()).collect();
        let dirty = self.docs.iter().any(|d| d.dirty() && !d.text.is_empty());
        self.docs.clear();
        self.active = 0;
        self.others.clear();
        self.w.shown = Split::Pane(0);
        self.w.focus = 0;
        let mut message = "Stillpad stopped several times in a row, so it opened without your last tabs.".to_owned();
        if dirty {
            message.push_str(&format!(" Nothing is lost: the unsaved text is in this folder:\n\n{}", recovered_dir().display()));
        }
        if !files.is_empty() {
            message.push_str(&format!("\n\nThese files were open:\n\n{}", files.join("\n")));
        }
        self.say(message);
    }

    fn run_logic(&mut self, ctx: &egui::Context) {
        if self.crashed && self.now() > STEADY_TIME && std::fs::remove_file(stops_path()).is_ok() {
            self.crashed = false;
        }
        self.enter(0);
        self.take_incoming(ctx);
        if !self.root_gone {
            self.track_window(ctx);
        }
        self.handle_close(ctx);
        if !self.root_gone {
            self.note_focus(ctx);
        }
        self.check_for_updates(ctx);
        self.finish_update(ctx);
        self.watch_files(ctx);
        self.auto_save(ctx);
        self.keep_session(ctx);
        self.after_frame(ctx);
    }

    fn draw_root(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let minimized = !self.others.is_empty() && ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if !self.root_gone && !minimized && self.enter(0) {
            self.draw_window(ui, Some(frame));
        } else {
            self.close_if_done(&ctx);
        }
        if self.root_gone && !std::mem::replace(&mut self.root_hidden, true) {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        self.show_others(&ctx);
    }

    fn close_if_done(&mut self, ctx: &egui::Context) {
        self.keep_last_words();
        if self.quit {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, ViewportCommand::Close);
            exit_soon();
        }
    }

    fn draw_window(&mut self, ui: &mut egui::Ui, frame: Option<&eframe::Frame>) {
        let ctx = ui.ctx().clone();
        if SLOW_RESIZE.load(std::sync::atomic::Ordering::Relaxed) {
            let size = ctx.content_rect().size() * ctx.pixels_per_point();
            let wait = self.w.pace.wait(size, std::time::Instant::now());
            if !wait.is_zero() {
                std::thread::sleep(wait);
            }
        }
        let me = self.w.id;
        self.draw_parts(ui, frame, me);
        self.auto_save(&ctx);
        self.keep_session(&ctx);
        self.close_if_done(&ctx);
        self.after_frame(&ctx);
        if self.w.id == me {
            self.resize_edges(&ctx);
        }
        let edge = (palette(ctx.theme()).bar, ctx.input(|i| i.viewport().focused.unwrap_or(true)));
        if self.w.edge != Some(edge) {
            self.w.edge = Some(edge);
            flatten_edges(edge.0);
        }
    }

    fn draw_parts(&mut self, ui: &mut egui::Ui, frame: Option<&eframe::Frame>, me: u64) {
        let ctx = ui.ctx().clone();
        if !self.w.icons_set && me == 0 {
            self.w.icons_set = set_window_icons();
        } else if !self.w.icons_set {
            set_all_window_icons();
            self.w.icons_set = true;
        }
        if ctx.input(|i| i.pointer.primary_pressed()) {
            self.w.press = Some(self.docs[self.active].id);
        }

        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for p in dropped {
            self.open_path(&p);
        }

        self.one_shortcut_at_a_time(&ctx);
        if !self.has_dialog() {
            self.shortcuts(&ctx);
            if self.w.id != me {
                return;
            }
        }

        self.number_untitled();
        let doc = &self.docs[self.active];
        let title = format!("{}{} - {APP_NAME}", if doc.dirty() { "*" } else { "" }, doc.name());
        if title != self.w.last_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.w.last_title = title;
        }

        egui::Panel::top("tabs")
            .exact_size(TAB_BAR_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.tab_bar(ui));
        if self.w.id != me {
            return;
        }

        self.find_bar(&ctx);
        self.goto_bar(&ctx);

        if self.settings.status_bar {
            egui::Panel::bottom("status")
                .exact_size(STATUS_HEIGHT)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::NONE)
                .show(ui, |ui| self.status_bar(ui));
        }

        egui::CentralPanel::no_frame()
            .frame(egui::Frame::NONE.fill(palette(ctx.theme()).bar))
            .show(ui, |ui| self.panes(ui));

        self.handle_drag(&ctx);
        if self.w.id != me {
            return;
        }
        self.paint_drop(&ctx);

        if self.front == me {
            self.dialogs(&ctx);
        }
        if self.w.id != me {
            return;
        }
        if let Some(action) = self.pending.take().filter(|_| !self.allow_close) {
            self.run_file_action(action, frame);
        }
    }
}

const SEG_BYTES: usize = 2048;
const SEG_SLACK: usize = 256;
const TOP_PAD: f32 = 12.0;
const BOTTOM_PAD: f32 = 12.0;
const RIGHT_PAD: f32 = 16.0;
const UNDO_KEEP: usize = 32 * 1024 * 1024;
const UNDO_JOIN: f64 = 1.0;
const BAR_THIN: f32 = 6.0;
const BAR_WIDE: f32 = 10.0;
const BAR_MIN: f32 = 24.0;
const WALK_LIMIT: usize = 100_000;

static VERSIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn fresh_version() -> u64 {
    VERSIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn floor_boundary(s: &str, at: usize) -> usize {
    let mut at = at.min(s.len());
    while !s.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn line_starts(s: &str) -> Vec<usize> {
    let mut starts = vec![0];
    let mut from = 0;
    while let Some(k) = s[from..].find('\n') {
        from += k + 1;
        starts.push(from);
    }
    starts.shrink_to_fit();
    starts
}

fn count_chars(s: &str) -> usize {
    s.bytes().filter(|&b| (b as i8) >= -0x40).count()
}

fn count_words(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut n = 0;
    let mut in_word = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let space = if b < 0x80 {
            i += 1;
            b == b' ' || (b'\t'..=b'\r').contains(&b)
        } else {
            let c = s[i..].chars().next().unwrap_or(' ');
            i += c.len_utf8();
            c.is_whitespace()
        };
        if !space && !in_word {
            n += 1;
        }
        in_word = !space;
    }
    n
}

fn word_starts(s: &str, before: Option<char>, after: Option<char>) -> usize {
    let blank = |c: char| c.is_whitespace();
    let joined = before.is_some_and(|c| !blank(c)) && s.chars().next().is_some_and(|c| !blank(c));
    let next = after.is_some_and(|c| !blank(c)) && s.chars().next_back().or(before).is_none_or(blank);
    (count_words(s) + usize::from(next)).saturating_sub(usize::from(joined))
}

struct Counts {
    lines: Vec<usize>,
    chars: usize,
    words: usize,
}

impl Counts {
    fn of(s: &str) -> Self {
        let (lines, (chars, words)) = together(s.len(), || line_starts(s), || together(s.len(), || count_chars(s), || count_words(s)));
        Self { lines, chars, words }
    }
}

const ROOM_MIN: usize = 1024;
const ROOM_MAX: usize = 8 * 1024 * 1024;

#[derive(Clone)]
struct Text {
    s: String,
    lines: Vec<usize>,
    version: u64,
    chars: usize,
    words: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Block {
    line: usize,
    start: usize,
    end: usize,
}

impl Default for Text {
    fn default() -> Self {
        Self::new(String::new())
    }
}

impl Text {
    fn new(s: String) -> Self {
        let counts = Counts::of(&s);
        Self::counted(s, counts)
    }

    fn counted(s: String, counts: Counts) -> Self {
        Self { s, lines: counts.lines, version: fresh_version(), chars: counts.chars, words: counts.words }
    }

    fn make_room(&mut self, extra: usize) -> bool {
        if self.s.capacity() - self.s.len() >= extra {
            return true;
        }
        let spare = (self.s.len() / 16).clamp(ROOM_MIN, ROOM_MAX);
        self.s.try_reserve_exact(extra.saturating_add(spare)).is_ok() || self.s.try_reserve_exact(extra).is_ok()
    }

    fn as_str(&self) -> &str {
        &self.s
    }

    fn version(&self) -> u64 {
        self.version
    }

    fn line_count(&self) -> usize {
        self.lines.len()
    }

    fn line_start(&self, line: usize) -> usize {
        self.lines[line.min(self.lines.len() - 1)]
    }

    fn line_end(&self, line: usize) -> usize {
        match self.lines.get(line + 1) {
            Some(&next) => next - 1,
            None => self.s.len(),
        }
    }

    fn line_of(&self, at: usize) -> usize {
        self.lines.partition_point(|&p| p <= at).saturating_sub(1)
    }

    fn splice(&mut self, range: std::ops::Range<usize>, with: &str) -> bool {
        let start = floor_boundary(&self.s, range.start);
        let end = floor_boundary(&self.s, range.end).max(start);
        if !self.make_room(with.len().saturating_sub(end - start)) {
            return false;
        }
        let before = self.s[..start].chars().next_back();
        let after = self.s[end..].chars().next();
        let words_before = word_starts(&self.s[start..end], before, after);
        let chars_before = count_chars(&self.s[start..end]);
        self.s.replace_range(start..end, with);
        let words_after = word_starts(with, before, after);
        self.words = (self.words + words_after).saturating_sub(words_before);
        self.chars = (self.chars + count_chars(with)).saturating_sub(chars_before);
        let first = self.lines.partition_point(|&p| p <= start);
        let last = self.lines.partition_point(|&p| p <= end);
        let removed = end - start;
        if with.len() != removed {
            for p in &mut self.lines[last..] {
                *p = *p + with.len() - removed;
            }
        }
        let added: Vec<usize> = with.match_indices('\n').map(|(k, _)| start + k + 1).collect();
        self.lines.splice(first..last, added);
        self.version = fresh_version();
        true
    }

    fn cut(&self, ls: usize, le: usize, k: usize) -> usize {
        let n = ls + k * SEG_BYTES;
        if k == 0 || n >= le {
            return n.min(le);
        }
        let bytes = self.s.as_bytes();
        let low = n - SEG_SLACK;
        match bytes[low..n].iter().rposition(|&c| c == b' ' || c == b'\t') {
            Some(i) => low + i + 1,
            None => floor_boundary(&self.s, n),
        }
    }

    fn block_from(&self, line: usize, start: usize) -> Block {
        let b = self.block_at(start);
        if b.line == line { b } else { Block { line, start, end: start } }
    }

    fn block_at(&self, at: usize) -> Block {
        let at = floor_boundary(&self.s, at);
        let line = self.line_of(at);
        let ls = self.line_start(line);
        let le = self.line_end(line);
        let mut k = (at - ls) / SEG_BYTES;
        if self.cut(ls, le, k + 1) <= at && self.cut(ls, le, k + 1) < le {
            k += 1;
        } else if k > 0 && (self.cut(ls, le, k) > at || self.cut(ls, le, k) >= le) {
            k -= 1;
        }
        Block { line, start: self.cut(ls, le, k), end: self.cut(ls, le, k + 1) }
    }

    fn next_block(&self, b: Block) -> Option<Block> {
        if b.end < self.line_end(b.line) {
            Some(self.block_from(b.line, b.end))
        } else if b.line + 1 < self.line_count() {
            Some(self.block_from(b.line + 1, self.line_start(b.line + 1)))
        } else {
            None
        }
    }

    fn prev_block(&self, b: Block) -> Option<Block> {
        if b.start > self.line_start(b.line) {
            Some(self.block_at(b.start - 1))
        } else if b.line > 0 {
            Some(self.block_at(self.line_end(b.line - 1)))
        } else {
            None
        }
    }

    fn first_in_line(&self, b: Block) -> bool {
        b.start == self.line_start(b.line)
    }

    fn last_in_line(&self, b: Block) -> bool {
        b.end == self.line_end(b.line)
    }

    fn longest_line(&self) -> usize {
        let mut longest = 0;
        for (i, &start) in self.lines.iter().enumerate() {
            let end = self.lines.get(i + 1).map_or(self.s.len(), |&n| n - 1);
            longest = longest.max(end - start);
            if longest >= SEG_BYTES {
                return SEG_BYTES;
            }
        }
        longest
    }
}

impl std::ops::Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        &self.s
    }
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.s, f)
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.s, f)
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        self.s == other.s
    }
}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.s == other
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.s == *other
    }
}

impl PartialEq<String> for Text {
    fn eq(&self, other: &String) -> bool {
        self.s == *other
    }
}

impl PartialEq<Saved> for Text {
    fn eq(&self, other: &Saved) -> bool {
        *other == self.s.as_str()
    }
}

impl From<String> for Text {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Self {
        Self::new(s.to_owned())
    }
}

#[derive(Clone, Debug)]
struct Saved {
    len: usize,
    digest: (u64, u64),
    version: u64,
}

impl Default for Saved {
    fn default() -> Self {
        Self::from("")
    }
}

impl From<&str> for Saved {
    fn from(s: &str) -> Self {
        Self { len: s.len(), digest: digest(s), version: fresh_version() }
    }
}

impl PartialEq<str> for Saved {
    fn eq(&self, other: &str) -> bool {
        self.len == other.len() && self.digest == digest(other)
    }
}

impl PartialEq<&str> for Saved {
    fn eq(&self, other: &&str) -> bool {
        *self == **other
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Reveal {
    No,
    Near,
    Center,
}

#[derive(Clone, Copy, Debug)]
struct View {
    cursor: usize,
    anchor: usize,
    next_row: bool,
    h_pos: Option<f32>,
    top: usize,
    dy: f32,
    left: f32,
    touched: f64,
    reveal: Reveal,
    ime: Option<(usize, usize, u64)>,
    bar_grab: Option<f32>,
    hbar_grab: Option<f32>,
    widest: (u64, usize),
}

impl View {
    fn new() -> Self {
        Self {
            cursor: 0,
            anchor: 0,
            next_row: false,
            h_pos: None,
            top: 0,
            dy: -TOP_PAD,
            left: 0.0,
            touched: 0.0,
            reveal: Reveal::No,
            ime: None,
            bar_grab: None,
            hbar_grab: None,
            widest: (0, 0),
        }
    }

    fn range(&self) -> (usize, usize) {
        (self.cursor.min(self.anchor), self.cursor.max(self.anchor))
    }

    fn put(&mut self, at: usize, keep_anchor: bool) {
        self.cursor = at;
        if !keep_anchor {
            self.anchor = at;
        }
    }

    fn want(&mut self, reveal: Reveal) {
        if reveal == Reveal::Center || self.reveal == Reveal::No {
            self.reveal = reveal;
        }
    }
}

#[derive(Clone, Debug)]
struct Edit {
    at: usize,
    removed: String,
    inserted: String,
    before: (usize, usize),
    after: (usize, usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum EditKind {
    Type,
    Erase,
    Other,
}

#[derive(Clone, Default)]
struct Undo {
    done: std::collections::VecDeque<Vec<Edit>>,
    undone: Vec<Vec<Edit>>,
    version: u64,
    bytes: usize,
    last: Option<(EditKind, f64)>,
}

fn edit_size(group: &[Edit]) -> usize {
    group.iter().map(|e| e.removed.len() + e.inserted.len()).sum()
}

impl Undo {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn push(&mut self, edit: Edit, kind: EditKind, now: f64) {
        self.undone.clear();
        self.bytes += edit.removed.len() + edit.inserted.len();
        let join = matches!(self.last, Some((k, t)) if k == kind && kind != EditKind::Other && now - t < UNDO_JOIN);
        self.last = Some((kind, now));
        let mut edit = Some(edit);
        if join {
            if let Some(group) = self.done.back_mut() {
                if let Some(prev) = group.last_mut() {
                    let e = edit.as_ref().expect("edit");
                    if prev.after == e.before {
                        if kind == EditKind::Type && prev.removed.is_empty() && e.removed.is_empty() && e.at == prev.at + prev.inserted.len() {
                            prev.inserted.push_str(&e.inserted);
                            prev.after = e.after;
                            edit = None;
                        } else if kind == EditKind::Erase && prev.inserted.is_empty() && e.inserted.is_empty() && e.at + e.removed.len() == prev.at {
                            prev.removed.insert_str(0, &e.removed);
                            prev.at = e.at;
                            prev.after = e.after;
                            edit = None;
                        } else if kind == EditKind::Erase && prev.inserted.is_empty() && e.inserted.is_empty() && e.at == prev.at {
                            prev.removed.push_str(&e.removed);
                            prev.after = e.after;
                            edit = None;
                        }
                    }
                    if let Some(e) = edit.take() {
                        if prev.after == e.before {
                            group.push(e);
                        } else {
                            edit = Some(e);
                        }
                    }
                }
            }
        }
        if let Some(e) = edit {
            self.done.push_back(vec![e]);
        }
        while self.bytes > UNDO_KEEP && self.done.len() > 1 {
            if let Some(old) = self.done.pop_front() {
                self.bytes = self.bytes.saturating_sub(edit_size(&old));
            }
        }
    }
}

fn prev_char(s: &str, at: usize) -> usize {
    s[..at].chars().next_back().map_or(0, |c| at - c.len_utf8())
}

fn next_char(s: &str, at: usize) -> usize {
    s[at..].chars().next().map_or(s.len(), |c| at + c.len_utf8())
}

fn char_class(c: char) -> u8 {
    if c == '\n' {
        3
    } else if c.is_whitespace() {
        0
    } else if c.is_alphanumeric() || c == '_' {
        1
    } else {
        2
    }
}

fn next_word(s: &str, at: usize) -> usize {
    let mut i = at;
    let Some(c) = s[i..].chars().next() else { return i };
    if c == '\n' {
        return i + 1;
    }
    let skip_space = |i: &mut usize| {
        while let Some(c) = s[*i..].chars().next() {
            if char_class(c) != 0 {
                break;
            }
            *i += c.len_utf8();
        }
    };
    if cfg!(target_os = "macos") {
        skip_space(&mut i);
    }
    let k = s[i..].chars().next().map_or(0, char_class);
    if k != 0 && k != 3 {
        while let Some(c) = s[i..].chars().next() {
            if char_class(c) != k {
                break;
            }
            i += c.len_utf8();
        }
    }
    if !cfg!(target_os = "macos") {
        skip_space(&mut i);
    }
    i
}

fn prev_word(s: &str, at: usize) -> usize {
    let mut i = at;
    while let Some(c) = s[..i].chars().next_back() {
        if char_class(c) != 0 {
            break;
        }
        i -= c.len_utf8();
    }
    let Some(c) = s[..i].chars().next_back() else { return i };
    if c == '\n' {
        return if i == at { i - 1 } else { i };
    }
    let k = char_class(c);
    while let Some(c) = s[..i].chars().next_back() {
        if char_class(c) != k {
            break;
        }
        i -= c.len_utf8();
    }
    i
}

fn word_at(s: &str, at: usize) -> (usize, usize) {
    let after = s[at..].chars().next().filter(|&c| c != '\n');
    let before = s[..at].chars().next_back().filter(|&c| c != '\n');
    let c = match (before, after) {
        (Some(b), Some(a)) if char_class(a) == 0 && char_class(b) != 0 => b,
        (_, Some(a)) => a,
        (Some(b), None) => b,
        (None, None) => return (at, at),
    };
    let k = char_class(c);
    let mut a = at;
    while let Some(c) = s[..a].chars().next_back() {
        if char_class(c) != k {
            break;
        }
        a -= c.len_utf8();
    }
    let mut b = at;
    while let Some(c) = s[b..].chars().next() {
        if char_class(c) != k {
            break;
        }
        b += c.len_utf8();
    }
    (a, b)
}

fn char_of(seg: &str, byte: usize) -> usize {
    count_chars(&seg[..floor_boundary(seg, byte)])
}

fn byte_of(seg: &str, chars: usize) -> usize {
    seg.char_indices().nth(chars).map_or(seg.len(), |(i, _)| i)
}

fn unindent(line: &str, tab_size: usize) -> &str {
    if let Some(rest) = line.strip_prefix('\t') {
        return rest;
    }
    let spaces = line.bytes().take(tab_size.max(1)).take_while(|&b| b == b' ').count();
    &line[spaces..]
}

struct Lay {
    font: FontId,
    color: Color32,
    line_h: f32,
    char_w: f32,
    wrap: f32,
}

type Shown = Vec<(Block, Arc<egui::Galley>, f32)>;

impl Lay {
    fn galley(&self, ui: &egui::Ui, text: &str) -> Arc<egui::Galley> {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), self.font.clone(), self.color, self.wrap);
        job.keep_trailing_whitespace = true;
        for section in &mut job.sections {
            section.format.line_height = Some(self.line_h);
        }
        ui.painter().layout_job(job)
    }

    fn block(&self, ui: &egui::Ui, text: &Text, b: Block) -> (Arc<egui::Galley>, f32) {
        let g = self.galley(ui, &text[b.start..b.end]);
        let h = g.size().y.max(self.line_h);
        (g, h)
    }

    fn cursor_in(&self, text: &Text, b: Block, at: usize, next_row: bool) -> egui::text::CCursor {
        let seg = &text[b.start..b.end];
        egui::text::CCursor { index: egui::text::CharIndex(char_of(seg, at.saturating_sub(b.start))), prefer_next_row: next_row }
    }
}

fn settle(ui: &egui::Ui, lay: &Lay, text: &Text, view: &mut View, view_h: f32) {
    if !view.dy.is_finite() {
        view.dy = 0.0;
    }
    let mut b = text.block_at(view.top);
    let mut steps = 0;
    while steps < WALK_LIMIT {
        steps += 1;
        if view.dy < 0.0 {
            match text.prev_block(b) {
                Some(p) => {
                    view.dy += lay.block(ui, text, p).1;
                    b = p;
                }
                None => {
                    view.dy = view.dy.max(-TOP_PAD);
                    break;
                }
            }
        } else {
            let h = lay.block(ui, text, b).1;
            if view.dy < h {
                break;
            }
            match text.next_block(b) {
                Some(n) => {
                    view.dy -= h;
                    b = n;
                }
                None => break,
            }
        }
    }
    view.top = b.start;
    let mut y = -view.dy;
    let mut e = b;
    let mut steps = 0;
    loop {
        y += lay.block(ui, text, e).1;
        steps += 1;
        if y + BOTTOM_PAD >= view_h || steps > WALK_LIMIT {
            return;
        }
        match text.next_block(e) {
            Some(n) => e = n,
            None => break,
        }
    }
    view.dy -= view_h - (y + BOTTOM_PAD);
    let mut steps = 0;
    while view.dy < 0.0 && steps < WALK_LIMIT {
        steps += 1;
        match text.prev_block(b) {
            Some(p) => {
                view.dy += lay.block(ui, text, p).1;
                b = p;
            }
            None => {
                view.dy = view.dy.max(-TOP_PAD);
                break;
            }
        }
    }
    view.top = b.start;
}

fn visible(ui: &egui::Ui, lay: &Lay, text: &Text, view: &View, view_h: f32) -> Shown {
    let mut out = Vec::new();
    let mut b = text.block_at(view.top);
    let mut y = -view.dy;
    loop {
        let (g, h) = lay.block(ui, text, b);
        out.push((b, g, y));
        y += h;
        if y >= view_h || out.len() > WALK_LIMIT {
            break;
        }
        match text.next_block(b) {
            Some(n) => b = n,
            None => break,
        }
    }
    out
}

fn byte_at(text: &Text, shown: &Shown, pos: Vec2) -> (usize, bool) {
    let Some(first) = shown.first() else { return (0, false) };
    let (b, g, y) = shown.iter().rev().find(|e| e.2 <= pos.y).unwrap_or(first);
    let c = g.cursor_from_pos(Vec2::new(pos.x, pos.y - y));
    (b.start + byte_of(&text[b.start..b.end], c.index.0), c.prefer_next_row)
}

fn step_row(ui: &egui::Ui, lay: &Lay, text: &Text, at: usize, next_row: bool, h_pos: Option<f32>, down: bool) -> (usize, bool, Option<f32>) {
    let b = text.block_at(at);
    let (g, _) = lay.block(ui, text, b);
    let c = lay.cursor_in(text, b, at, next_row);
    let row = g.layout_from_cursor(c).row;
    let x = h_pos.unwrap_or_else(|| g.pos_from_cursor(c).center().x);
    let seg = &text[b.start..b.end];
    if down && row + 1 < g.rows.len() {
        let (n, _) = g.cursor_down_one_row(&c, Some(x));
        return (b.start + byte_of(seg, n.index.0), n.prefer_next_row, Some(x));
    }
    if !down && row > 0 {
        let (n, _) = g.cursor_up_one_row(&c, Some(x));
        return (b.start + byte_of(seg, n.index.0), n.prefer_next_row, Some(x));
    }
    let other = if down { text.next_block(b) } else { text.prev_block(b) };
    let Some(o) = other else {
        return if down { (text.len(), false, None) } else { (0, false, None) };
    };
    let (g2, _) = lay.block(ui, text, o);
    let r = if down { 0 } else { g2.rows.len().saturating_sub(1) };
    let Some(placed) = g2.rows.get(r) else { return (o.start, false, Some(x)) };
    let before: usize = g2.rows[..r].iter().map(|row| row.char_count_including_newline().0).sum();
    let col = placed.char_at(x - placed.pos.x).0;
    let next_row = col < placed.char_count_excluding_newline().0;
    (o.start + byte_of(&text[o.start..o.end], before + col), next_row, Some(x))
}

fn row_edge(ui: &egui::Ui, lay: &Lay, text: &Text, at: usize, next_row: bool, end: bool) -> (usize, bool) {
    let b = text.block_at(at);
    let (g, _) = lay.block(ui, text, b);
    let c = lay.cursor_in(text, b, at, next_row);
    let seg = &text[b.start..b.end];
    if !end && text.first_in_line(b) && g.layout_from_cursor(c).row == 0 {
        let line_end = text.line_end(b.line);
        let indent = b.start + text[b.start..line_end].bytes().take_while(|&ch| ch == b' ' || ch == b'\t').count();
        return (if at == indent { b.start } else { indent }, true);
    }
    let n = if end { g.cursor_end_of_row(&c) } else { g.cursor_begin_of_row(&c) };
    (b.start + byte_of(seg, n.index.0), n.prefer_next_row)
}

fn reveal_cursor(ui: &egui::Ui, lay: &Lay, text: &Text, view: &mut View, view_h: f32, view_w: f32) {
    let how = std::mem::replace(&mut view.reveal, Reveal::No);
    if how == Reveal::No {
        return;
    }
    settle(ui, lay, text, view, view_h);
    let b = text.block_at(view.cursor);
    let (g, _) = lay.block(ui, text, b);
    let r = g.pos_from_cursor(lay.cursor_in(text, b, view.cursor, view.next_row));
    let top = text.block_at(view.top);
    let mut found = None;
    if b.start >= top.start {
        let mut y = -view.dy;
        let mut e = top;
        let mut steps = 0;
        loop {
            if e.start == b.start {
                found = Some(y);
                break;
            }
            y += lay.block(ui, text, e).1;
            steps += 1;
            if y > view_h || steps > 1000 {
                break;
            }
            match text.next_block(e) {
                Some(n) => e = n,
                None => break,
            }
        }
    }
    let margin = (lay.line_h * 0.5).min(view_h * 0.25);
    let top_margin = if text.prev_block(b).is_none() && r.min.y <= 0.5 { TOP_PAD } else { margin };
    let bottom_margin = if text.next_block(b).is_none() && r.max.y >= g.size().y - 0.5 { BOTTOM_PAD } else { margin };
    match found {
        Some(y) => {
            let row_top = y + r.min.y;
            let row_bottom = y + r.max.y;
            let outside = row_top < 0.0 || row_bottom > view_h;
            if how == Reveal::Center && outside {
                view.dy += (row_top + row_bottom) / 2.0 - view_h / 2.0;
            } else if row_top < 0.0 {
                view.dy += row_top - top_margin;
            } else if row_bottom > view_h {
                view.dy += row_bottom - view_h + bottom_margin;
            }
        }
        None => {
            let above = b.start < top.start;
            view.top = b.start;
            view.dy = if how == Reveal::Center {
                (r.min.y + r.max.y) / 2.0 - view_h / 2.0
            } else if above {
                r.min.y - top_margin
            } else {
                r.max.y - view_h + bottom_margin
            };
        }
    }
    settle(ui, lay, text, view, view_h);
    if lay.wrap.is_infinite() {
        let x = r.min.x;
        let room = lay.char_w * 4.0;
        if x < view.left + room {
            view.left = (x - room).max(0.0);
        } else if x > view.left + view_w - room {
            view.left = x - view_w + room;
        }
    }
}

trait Spelling {
    fn right(&self, word: &str) -> bool;
    fn suggest(&self, word: &str) -> Vec<String>;
    fn reads(&self, _alphabet: Alphabet) -> bool {
        true
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Alphabet {
    Latin,
    Greek,
    Cyrillic,
    Armenian,
    Other,
}

fn alphabet(c: char) -> Alphabet {
    match c {
        'A'..='Z' | 'a'..='z' | '\u{c0}'..='\u{2af}' | '\u{1e00}'..='\u{1eff}' => Alphabet::Latin,
        '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}' => Alphabet::Greek,
        '\u{400}'..='\u{52f}' | '\u{1c80}'..='\u{1c8f}' => Alphabet::Cyrillic,
        '\u{530}'..='\u{58f}' => Alphabet::Armenian,
        _ => Alphabet::Other,
    }
}

fn alphabet_of_language(tag: &str) -> Alphabet {
    let tag = tag.to_lowercase().replace('_', "-");
    if tag.contains("-latn") {
        return Alphabet::Latin;
    }
    if tag.contains("-cyrl") {
        return Alphabet::Cyrillic;
    }
    match tag.split('-').next().unwrap_or_default() {
        "ru" | "uk" | "be" | "bg" | "mk" | "sr" | "kk" | "ky" | "tg" | "mn" | "tt" | "ba" | "cv" | "ce" | "os" => Alphabet::Cyrillic,
        "el" => Alphabet::Greek,
        "hy" => Alphabet::Armenian,
        "he" | "yi" | "ar" | "fa" | "ur" | "hi" | "bn" | "as" | "ta" | "te" | "ml" | "kn" | "gu" | "pa" | "or" | "mr" | "ne" | "si" | "th" | "lo" | "km" | "my"
        | "ka" | "am" | "zh" | "ja" | "ko" => Alphabet::Other,
        _ => Alphabet::Latin,
    }
}

type Dictionary = Box<dyn Spelling>;

#[derive(Default)]
struct Opened {
    dictionary: Option<Dictionary>,
    languages: Vec<(String, String)>,
}

const SUGGESTIONS: usize = 6;

enum SpellAsk {
    Check(Vec<String>),
    Suggest(String),
    Add(String),
}

struct Guesses {
    word: String,
    good: bool,
    list: Vec<String>,
}

struct TextMenu {
    doc: u64,
    version: u64,
    pos: egui::Pos2,
    word: Option<(usize, String)>,
    guesses: Option<Vec<String>>,
    asked: f64,
    opening: bool,
}

impl TextMenu {
    fn without_word(&mut self) {
        self.word = None;
        self.guesses = None;
        self.opening = true;
    }

    fn ready(&self) -> bool {
        self.word.is_none() || self.guesses.is_some()
    }
}

enum TextPick {
    Cut,
    Copy,
    Paste,
    Find,
    Replace(String),
    Add,
}

const SPELL_CACHE: usize = 100_000;
const LONGEST_WORD: usize = 60;
const GUESS_WAIT: f64 = if cfg!(test) { 30.0 } else { 0.5 };
const LANGUAGES_HEIGHT: f32 = 108.0;
const WORDS_WAITING: usize = 4000;
const MORE_LANGUAGES: &str = if cfg!(windows) {
    "Couldn't open Windows Settings.\n\nTo add a language, open Windows Settings, then Time & language, then Language & region."
} else if cfg!(target_os = "macos") {
    "Couldn't open System Settings.\n\nTo choose spelling languages, open System Settings, then Keyboard. Under Text Input, click Edit, then Spelling, then Set Up."
} else {
    "Spelling dictionaries come from your package manager. Their names usually start with hunspell, such as hunspell-fr for French.\n\nOnce one is installed, it appears in the Spelling list."
};

const NO_DICTIONARY: &str = if cfg!(windows) {
    "Windows has no spelling dictionary for your language, so spell check can't mark anything.\n\nTo add one, open Windows Settings, then Time & language, then Language & region, and add your language with its basic typing. Then turn spell check off and on again."
} else if cfg!(target_os = "macos") {
    "This Mac's spelling dictionary didn't open, so spell check can't mark anything."
} else {
    "Stillpad found no spelling dictionary for your language, so spell check can't mark anything.\n\nInstall one from your package manager, such as hunspell-en-gb or hunspell-en_gb. Then turn spell check off and on again."
};

#[derive(Default)]
struct SpellAnswers {
    words: Vec<(String, bool)>,
    missing: bool,
    guesses: Option<Guesses>,
    added: Vec<String>,
    languages: Option<Vec<(String, String)>>,
}

struct Speller {
    known: std::collections::HashMap<String, Option<bool>>,
    ask: std::sync::mpsc::Sender<(SpellAsk, egui::ViewportId)>,
    answers: Arc<std::sync::Mutex<SpellAnswers>>,
    waiting: usize,
    held_back: bool,
    languages: Option<Vec<(String, String)>>,
}

impl Speller {
    fn start(ctx: &egui::Context, mut own: std::collections::HashSet<String>, open: impl FnOnce() -> Opened + Send + 'static) -> Self {
        let (ask, asked) = std::sync::mpsc::channel::<(SpellAsk, egui::ViewportId)>();
        let answers: Arc<std::sync::Mutex<SpellAnswers>> = Arc::default();
        let out = answers.clone();
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("spelling".to_owned()).spawn(move || {
            let Opened { dictionary, languages } = unbroken(open).unwrap_or_default();
            if let Ok(mut out) = out.lock() {
                out.languages = Some(languages);
            }
            while let Ok((ask, window)) = asked.recv() {
                let mut found = SpellAnswers::default();
                match (&dictionary, ask) {
                    (Some(d), SpellAsk::Check(words)) => found.words = words.into_iter().map(|w| {
                        let good = unbroken(|| spelled_right(&w, &own, d.as_ref())).unwrap_or(true);
                        (w, good)
                    }).collect(),
                    (Some(d), SpellAsk::Suggest(word)) => {
                        let good = unbroken(|| spelled_right(&word, &own, d.as_ref())).unwrap_or(true);
                        let list = if good { Vec::new() } else { unbroken(|| suggestions(&word, d.as_ref())).unwrap_or_default() };
                        found.guesses = Some(Guesses { word, good, list });
                    }
                    (Some(_), SpellAsk::Add(word)) => {
                        own.insert(word.clone());
                        found.added.push(word);
                    }
                    (None, _) => found.missing = true,
                }
                if let Ok(mut out) = out.lock() {
                    out.words.append(&mut found.words);
                    out.added.append(&mut found.added);
                    out.missing |= found.missing;
                    if found.guesses.is_some() {
                        out.guesses = found.guesses;
                    }
                }
                ctx.request_repaint_of(window);
                if dictionary.is_none() {
                    return;
                }
            }
        });
        Self { known: std::collections::HashMap::new(), ask, answers, waiting: 0, held_back: false, languages: None }
    }

    fn collect(&mut self) -> (bool, bool, Option<Guesses>) {
        let Ok(mut answers) = self.answers.lock() else { return (false, false, None) };
        let SpellAnswers { words, missing, guesses, added, languages } = std::mem::take(&mut *answers);
        drop(answers);
        self.languages = languages.or(self.languages.take());
        self.waiting = self.waiting.saturating_sub(words.len());
        let again = !words.is_empty() && std::mem::take(&mut self.held_back);
        let marks = again || !added.is_empty() || words.iter().any(|(_, good)| !good);
        self.known.extend(words.into_iter().map(|(w, good)| (w, Some(good))));
        for word in added {
            let word = word.to_lowercase();
            self.known.retain(|k, good| *good != Some(false) || !plain_word(k).to_lowercase().contains(&word));
        }
        (marks, missing, guesses)
    }

    fn wrong(&mut self, word: &str, new: &mut Vec<String>) -> bool {
        match self.known.get(word) {
            Some(answer) => *answer == Some(false),
            None if self.waiting >= WORDS_WAITING => {
                self.held_back = true;
                false
            }
            None => {
                self.waiting += 1;
                if self.known.len() >= SPELL_CACHE {
                    self.known.clear();
                }
                self.known.insert(word.to_owned(), None);
                new.push(word.to_owned());
                false
            }
        }
    }

    fn send(&self, words: Vec<String>, window: egui::ViewportId) {
        if !words.is_empty() {
            let _ = self.ask.send((SpellAsk::Check(words), window));
        }
    }
}

fn unbroken<T>(work: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).ok()
}

fn plain_word(word: &str) -> String {
    word.replace('\u{2019}', "'")
}

fn own_words_path() -> PathBuf {
    data_dir().join("dictionary")
}

fn own_words() -> std::io::Result<std::collections::HashSet<String>> {
    match std::fs::read(own_words_path()) {
        Ok(bytes) => {
            let text = String::from_utf8(bytes)
                .map_err(|_| std::io::Error::other(format!("The dictionary file isn't saved as UTF-8, so Stillpad has left it as it is:\n\n{}", own_words_path().display())))?;
            Ok(text.trim_start_matches('\u{feff}').lines().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e),
    }
}

fn keep_own_word(word: &str) -> std::io::Result<()> {
    let mut words = own_words()?;
    if !words.insert(word.to_owned()) {
        return Ok(());
    }
    let mut words: Vec<String> = words.into_iter().collect();
    words.sort();
    write_private(&own_words_path(), (words.join("\n") + "\n").as_bytes())
}

fn suggestions(word: &str, dictionary: &dyn Spelling) -> Vec<String> {
    let curly = word.contains('\u{2019}');
    let word = plain_word(word);
    let mut list: Vec<String> = Vec::new();
    for guess in dictionary.suggest(&word) {
        let clean = !guess.is_empty() && guess != word && !guess.contains(['\n', '\r']);
        if clean && !list.contains(&guess) {
            list.push(guess);
        }
        if list.len() == SUGGESTIONS {
            break;
        }
    }
    if curly {
        for guess in &mut list {
            *guess = guess.replace('\'', "\u{2019}");
        }
    }
    list
}

fn spelled_right(word: &str, own: &std::collections::HashSet<String>, dictionary: &dyn Spelling) -> bool {
    let word = plain_word(word);
    if word.chars().any(|c| c.is_alphabetic() && !dictionary.reads(alphabet(c))) {
        return true;
    }
    let mine = |w: &str| {
        own.contains(w) || w.chars().next().is_some_and(|c| c.is_uppercase() && own.contains(&(c.to_lowercase().to_string() + &w[c.len_utf8()..])))
    };
    let right = |w: &str| mine(w) || dictionary.right(w);
    let one = |w: &str| right(w) || w.strip_suffix("'s").is_some_and(right);
    one(&word) || (word.contains('-') && word.split('-').all(|part| part.chars().nth(1).is_none() || one(part)))
}

fn joins_letters(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}')
}

fn worth_checking(word: &str) -> bool {
    let mut letters = 0;
    let mut first = true;
    for c in word.chars() {
        match c {
            '-' => first = true,
            '\'' | '\u{2019}' => {}
            c if c.is_lowercase() || (first && c.is_uppercase()) => {
                letters += 1;
                first = false;
            }
            _ => return false,
        }
    }
    letters > 1 && word.len() <= LONGEST_WORD
}

fn words_to_check(seg: &str, cut_start: bool, cut_end: bool, mut each: impl FnMut(usize, usize)) {
    let in_word = |c: char| c.is_alphanumeric() || joins_letters(c) || matches!(c, '_' | '\'' | '\u{2019}' | '-');
    let edge = |c: char| matches!(c, '_' | '\'' | '\u{2019}' | '-');
    let mut at = 0;
    for chunk in seg.split(char::is_whitespace) {
        let start = at;
        let end = start + chunk.len();
        at = end + seg[end..].chars().next().map_or(0, char::len_utf8);
        if chunk.is_empty() || (cut_start && start == 0) || (cut_end && end == seg.len()) || looks_like_address(chunk) {
            continue;
        }
        let mut from = 0;
        for word in chunk.split(|c| !in_word(c)) {
            let word_start = start + from;
            from += word.len() + chunk[from + word.len()..].chars().next().map_or(0, char::len_utf8);
            let left = word.trim_start_matches(edge);
            let a = word_start + word.len() - left.len();
            let word = left.trim_end_matches(edge);
            if worth_checking(word) {
                each(a, a + word.len());
            }
        }
    }
}

fn looks_like_address(chunk: &str) -> bool {
    if chunk.contains(['@', '\\']) || chunk.contains("://") {
        return true;
    }
    let inner = chunk.trim_matches(|c: char| !c.is_alphanumeric() && c != '/');
    if inner.starts_with('/') || inner.matches('/').count() > 1 {
        return true;
    }
    let mut dots = inner.match_indices('.');
    dots.any(|(i, _)| {
        inner[..i].chars().next_back().is_some_and(char::is_alphanumeric) && inner[i + 1..].chars().next().is_some_and(char::is_alphanumeric)
    })
}

fn language_family(tag: &str) -> String {
    tag.split(['-', '_']).next().unwrap_or_default().to_lowercase()
}

fn same_language(a: &str, b: &str) -> bool {
    a.replace('_', "-").eq_ignore_ascii_case(&b.replace('_', "-"))
}

fn languages_to_open(chosen: &[String], system: &[String], available: &[String]) -> Vec<String> {
    let mut open: Vec<String> = Vec::new();
    for tag in chosen {
        if let Some(found) = available.iter().find(|a| same_language(a, tag)).filter(|a| !open.contains(a)) {
            open.push(found.clone());
        }
    }
    if !open.is_empty() {
        return open;
    }
    for tag in system {
        let family = language_family(tag);
        if open.iter().any(|o| language_family(o) == family) {
            continue;
        }
        let exact = available.iter().find(|a| same_language(a, tag));
        if let Some(found) = exact.or_else(|| available.iter().find(|a| language_family(a) == family)) {
            open.push(found.clone());
        }
    }
    open
}

#[cfg(windows)]
fn language_name(tag: &str) -> String {
    use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SLOCALIZEDDISPLAYNAME};
    let mut name = [0u16; 128];
    let len = unsafe { GetLocaleInfoEx(&windows::core::HSTRING::from(tag), LOCALE_SLOCALIZEDDISPLAYNAME, Some(&mut name)) };
    if len > 1 { String::from_utf16_lossy(&name[..len as usize - 1]) } else { tag.to_owned() }
}

#[cfg(not(windows))]
fn language_name(tag: &str) -> String {
    const NAMES: [(&str, &str); 48] = [
        ("af", "Afrikaans"), ("ar", "Arabic"), ("be", "Belarusian"), ("bg", "Bulgarian"), ("br", "Breton"), ("ca", "Catalan"), ("cs", "Czech"),
        ("cy", "Welsh"), ("da", "Danish"), ("de", "German"), ("el", "Greek"), ("en", "English"), ("eo", "Esperanto"), ("es", "Spanish"),
        ("et", "Estonian"), ("eu", "Basque"), ("fa", "Persian"), ("fi", "Finnish"), ("fr", "French"), ("ga", "Irish"), ("gd", "Scottish Gaelic"),
        ("gl", "Galician"), ("he", "Hebrew"), ("hi", "Hindi"), ("hr", "Croatian"), ("hu", "Hungarian"), ("hy", "Armenian"), ("id", "Indonesian"),
        ("is", "Icelandic"), ("it", "Italian"), ("ko", "Korean"), ("lt", "Lithuanian"), ("lv", "Latvian"), ("mk", "Macedonian"), ("nb", "Norwegian Bokm\u{e5}l"),
        ("nl", "Dutch"), ("nn", "Norwegian Nynorsk"), ("pl", "Polish"), ("pt", "Portuguese"), ("ro", "Romanian"), ("ru", "Russian"), ("sk", "Slovak"),
        ("sl", "Slovenian"), ("sq", "Albanian"), ("sr", "Serbian"), ("sv", "Swedish"), ("tr", "Turkish"), ("uk", "Ukrainian"),
    ];
    let family = language_family(tag);
    let Some((_, name)) = NAMES.iter().find(|(code, _)| *code == family) else { return tag.to_owned() };
    match tag.split_once(['-', '_']) {
        Some((_, rest)) => format!("{name} ({})", rest.replace(['-', '_'], " ")),
        None => (*name).to_owned(),
    }
}

fn named_languages(tags: Vec<String>) -> Vec<(String, String)> {
    let mut named: Vec<(String, String)> = tags.into_iter().map(|tag| (language_name(&tag), tag)).map(|(name, tag)| (tag, name)).collect();
    named.sort_by(|a, b| (a.1.to_lowercase(), &a.0).cmp(&(b.1.to_lowercase(), &b.0)));
    named.dedup_by(|a, b| a.0 == b.0);
    named
}

#[cfg(windows)]
fn system_dictionary(chosen: &[String]) -> Opened {
    use windows::Win32::Globalization::{GetUserDefaultLocaleName, ISpellCheckerFactory, SpellCheckerFactory};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage, CoTaskMemFree};
    use windows::core::{HSTRING, PWSTR};
    static KEEP_COM: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !KEEP_COM.get_or_init(|| unsafe { CoIncrementMTAUsage() }.is_ok()) {
        return Opened::default();
    }
    let Ok(factory) = (unsafe { CoCreateInstance::<_, ISpellCheckerFactory>(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER) }) else { return Opened::default() };
    let mut available = Vec::new();
    if let Ok(list) = unsafe { factory.SupportedLanguages() } {
        loop {
            let mut next = [PWSTR::null()];
            let mut got = 0;
            let _ = unsafe { list.Next(&mut next, Some(&mut got)) };
            if got == 0 || next[0].is_null() {
                break;
            }
            if let Ok(tag) = unsafe { next[0].to_string() } {
                available.push(tag);
            }
            unsafe { CoTaskMemFree(Some(next[0].0 as *const _)) };
        }
    }
    let mut system: Vec<String> = windows::System::UserProfile::GlobalizationPreferences::Languages()
        .map(|all| all.into_iter().map(|l| l.to_string()).collect())
        .unwrap_or_default();
    let mut name = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(&mut name) };
    if len > 1 {
        system.push(String::from_utf16_lossy(&name[..len as usize - 1]));
    }
    let mut checkers = Vec::new();
    let mut alphabets = Vec::new();
    for tag in languages_to_open(chosen, &system, &available) {
        if let Ok(checker) = unsafe { factory.CreateSpellChecker(&HSTRING::from(tag.as_str())) } {
            alphabets.push(alphabet_of_language(&tag));
            checkers.push(checker);
        }
    }
    let dictionary = (!checkers.is_empty()).then(|| Box::new(WindowsSpelling(checkers, alphabets)) as Dictionary);
    Opened { dictionary, languages: named_languages(available) }
}

#[cfg(windows)]
struct WindowsSpelling(Vec<windows::Win32::Globalization::ISpellChecker>, Vec<Alphabet>);

#[cfg(windows)]
impl Spelling for WindowsSpelling {
    fn reads(&self, alphabet: Alphabet) -> bool {
        self.1.contains(&alphabet)
    }

    fn right(&self, word: &str) -> bool {
        let wide = windows::core::HSTRING::from(word);
        self.0.iter().any(|checker| {
            let Ok(errors) = (unsafe { checker.Check(&wide) }) else { return true };
            let mut error = None;
            let _ = unsafe { errors.Next(&mut error) };
            error.is_none()
        })
    }

    fn suggest(&self, word: &str) -> Vec<String> {
        let wide = windows::core::HSTRING::from(word);
        let mut lists = Vec::new();
        for checker in &self.0 {
            let mut out = Vec::new();
            let Ok(list) = (unsafe { checker.Suggest(&wide) }) else { continue };
            for _ in 0..SUGGESTIONS {
                let mut next = [windows::core::PWSTR::null()];
                let mut got = 0;
                let _ = unsafe { list.Next(&mut next, Some(&mut got)) };
                if got == 0 || next[0].is_null() {
                    break;
                }
                if let Ok(text) = unsafe { next[0].to_string() } {
                    out.push(text);
                }
                unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(next[0].0 as *const _)) };
            }
            lists.push(out);
        }
        take_turns(lists)
    }
}

#[cfg(target_os = "macos")]
fn system_dictionary(chosen: &[String]) -> Opened {
    objc2::rc::autoreleasepool(|_| {
        let checker = objc2_app_kit::NSSpellChecker::sharedSpellChecker();
        let available: Vec<String> = checker.availableLanguages().iter().map(|l| l.to_string()).collect();
        let picked = if chosen.is_empty() { Vec::new() } else { languages_to_open(chosen, &[], &available) };
        let mut alphabets: Vec<Alphabet> = picked.iter().map(|l| alphabet_of_language(l)).collect();
        if picked.is_empty() {
            alphabets.push(alphabet_of_language(&checker.language().to_string()));
            if checker.automaticallyIdentifiesLanguages() {
                alphabets.extend(checker.userPreferredLanguages().iter().map(|l| alphabet_of_language(&l.to_string())));
            }
        }
        let dictionary = Some(Box::new(MacSpelling { checker, alphabets, picked }) as Dictionary);
        Opened { dictionary, languages: named_languages(available) }
    })
}

#[cfg(target_os = "macos")]
struct MacSpelling {
    checker: objc2::rc::Retained<objc2_app_kit::NSSpellChecker>,
    alphabets: Vec<Alphabet>,
    picked: Vec<String>,
}

#[cfg(target_os = "macos")]
impl Spelling for MacSpelling {
    fn reads(&self, alphabet: Alphabet) -> bool {
        self.alphabets.contains(&alphabet)
    }

    fn right(&self, word: &str) -> bool {
        use objc2_foundation::NSString;
        objc2::rc::autoreleasepool(|_| {
            let text = NSString::from_str(word);
            if self.picked.is_empty() {
                return self.checker.checkSpellingOfString_startingAt(&text, 0).length == 0;
            }
            self.picked.iter().any(|language| {
                let language = NSString::from_str(language);
                let found = unsafe {
                    self.checker.checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(&text, 0, Some(&language), false, 0, std::ptr::null_mut())
                };
                found.length == 0
            })
        })
    }

    fn suggest(&self, word: &str) -> Vec<String> {
        use objc2_foundation::{NSRange, NSString};
        objc2::rc::autoreleasepool(|_| {
            let text = NSString::from_str(word);
            let all = NSRange::new(0, text.length());
            let ask = |language: Option<&NSString>| -> Vec<String> {
                let list = self.checker.guessesForWordRange_inString_language_inSpellDocumentWithTag(all, &text, language, 0);
                list.map(|l| l.iter().map(|s| s.to_string()).collect()).unwrap_or_default()
            };
            if self.picked.is_empty() { ask(None) } else { take_turns(self.picked.iter().map(|l| ask(Some(&NSString::from_str(l)))).collect()) }
        })
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_dictionary(chosen: &[String]) -> Opened {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let locale = var("LC_ALL").or_else(|| var("LC_MESSAGES")).or_else(|| var("LANG")).unwrap_or_default();
    let mut folders: Vec<PathBuf> = var("DICPATH").map(|v| std::env::split_paths(&v).collect()).unwrap_or_default();
    let home = var("XDG_DATA_HOME").map(PathBuf::from).or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    folders.extend(home.map(|h| h.join("hunspell")));
    folders.extend(["/usr/share/hunspell", "/usr/local/share/hunspell", "/usr/share/myspell", "/usr/share/myspell/dicts"].map(PathBuf::from));
    open_dictionaries(&find_dictionaries(&folders), chosen, &locale)
}

#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn system_locale(locale: &str) -> String {
    let name = locale.split(['.', '@']).next().unwrap_or_default();
    if matches!(name, "" | "C" | "POSIX") { "en_US".to_owned() } else { name.to_owned() }
}

#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn find_dictionaries(folders: &[PathBuf]) -> std::collections::BTreeMap<String, PathBuf> {
    let mut found = std::collections::BTreeMap::new();
    for folder in folders {
        for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = file.path();
            let Some(name) = path.file_stem().and_then(|s| s.to_str()).map(|s| s.replace('-', "_")) else { continue };
            if path.extension().is_some_and(|e| e == "aff") && !name.starts_with("hyph_") && path.with_extension("dic").is_file() {
                found.entry(name).or_insert(path);
            }
        }
    }
    found
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_dictionaries(found: &std::collections::BTreeMap<String, PathBuf>, chosen: &[String], locale: &str) -> Opened {
    let available: Vec<String> = found.keys().cloned().collect();
    let mut open = Vec::new();
    for name in languages_to_open(chosen, &[system_locale(locale)], &available) {
        let dictionary = found.get(&name).and_then(|aff| {
            let (aff, dic) = (read_dictionary(aff)?, read_dictionary(&aff.with_extension("dic"))?);
            unbroken(|| spellbook::Dictionary::new(&aff, &dic).ok()).flatten()
        });
        open.extend(dictionary.map(|d| (d, alphabet_of_language(&name))));
    }
    let dictionary = (!open.is_empty()).then(|| Box::new(LinuxSpelling(open)) as Dictionary);
    Opened { dictionary, languages: named_languages(available) }
}

#[cfg(all(unix, not(target_os = "macos")))]
struct LinuxSpelling(Vec<(spellbook::Dictionary, Alphabet)>);

#[cfg(all(unix, not(target_os = "macos")))]
impl Spelling for LinuxSpelling {
    fn reads(&self, alphabet: Alphabet) -> bool {
        self.0.iter().any(|(_, a)| *a == alphabet)
    }

    fn right(&self, word: &str) -> bool {
        self.0.iter().any(|(d, _)| d.check(word))
    }

    fn suggest(&self, word: &str) -> Vec<String> {
        let ask = |d: &spellbook::Dictionary| {
            let mut out = Vec::new();
            d.suggest(word, &mut out);
            out
        };
        take_turns(self.0.iter().map(|(d, _)| ask(d)).collect())
    }
}

fn take_turns(lists: Vec<Vec<String>>) -> Vec<String> {
    let most = lists.iter().map(Vec::len).max().unwrap_or(0);
    (0..most).flat_map(|n| lists.iter().filter_map(move |l| l.get(n).cloned())).collect()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn read_dictionary(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect()))
}

fn language_picker(ui: &mut egui::Ui, open: &mut bool, chosen: &mut Vec<String>, languages: &[(String, String)], more: &mut bool) -> bool {
    let system = if cfg!(windows) { "Match Windows" } else { "Match system" };
    let known: Vec<&str> = languages.iter().filter(|(tag, _)| chosen.iter().any(|c| same_language(c, tag))).map(|(_, name)| name.as_str()).collect();
    let current = match known[..] {
        [] => system.to_owned(),
        [one] => one.to_owned(),
        _ => format!("{} languages", known.len()),
    };
    let was_open = *open;
    dropdown_row(ui, "Spelling", open, &current, None);
    if !*open {
        return false;
    }
    let mut changed = false;
    let p = palette(ui.ctx().theme());
    let boxed = egui::Frame::new().fill(p.bar).stroke(Stroke::new(1.0, p.text_dim.gamma_multiply(0.35))).corner_radius(6.0).inner_margin(egui::Margin::symmetric(8, 6)).outer_margin(egui::Margin { left: 6, right: 0, top: 2, bottom: 4 });
    let shown = boxed.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut matching = known.is_empty();
        if ui.checkbox(&mut matching, system).on_hover_cursor(egui::CursorIcon::PointingHand).changed() && !known.is_empty() {
            chosen.clear();
            changed = true;
        }
        solid_scroll(ui);
        egui::ScrollArea::vertical().id_salt("languages").max_height(LANGUAGES_HEIGHT).min_scrolled_height(LANGUAGES_HEIGHT).show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (tag, name) in languages {
                let mut on = chosen.iter().any(|c| same_language(c, tag));
                if ui.checkbox(&mut on, name).on_hover_cursor(egui::CursorIcon::PointingHand).changed() {
                    if on { chosen.push(tag.clone()) } else { chosen.retain(|c| !same_language(c, tag)) }
                    changed = true;
                }
            }
        });
        ui.separator();
        *more = menu_item(ui, "Get more languages\u{2026}", "").clicked();
    });
    if !was_open {
        ui.scroll_to_rect(shown.response.rect, None);
    }
    changed
}

fn text_menu(ctx: &egui::Context, id: egui::Id, layer: egui::LayerId, menu: &mut TextMenu, selected: bool, findable: bool) -> Option<TextPick> {
    let open = std::mem::take(&mut menu.opening).then_some(egui::SetOpenCommand::Bool(true));
    let mut pick = None;
    egui::Popup::new(id, ctx.clone(), menu.pos, layer)
        .kind(egui::PopupKind::Menu)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .open_memory(open)
        .show(|ui| {
            ui.set_width(180.0);
            if let Some(guesses) = &menu.guesses {
                for guess in guesses {
                    if menu_item(ui, guess, "").clicked() {
                        pick = Some(TextPick::Replace(guess.clone()));
                    }
                }
                if guesses.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("  No suggestions").size(13.0).weak());
                    ui.add_space(4.0);
                }
                if menu_item(ui, "Add to dictionary", "").clicked() {
                    pick = Some(TextPick::Add);
                }
                ui.separator();
            }
            let key = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
            for (on, label, letter, choice) in [(selected, "Cut", "X", TextPick::Cut), (selected, "Copy", "C", TextPick::Copy), (true, "Paste", "V", TextPick::Paste)] {
                if ui.add_enabled_ui(on, |ui| menu_item(ui, label, &format!("{key}+{letter}"))).inner.clicked() {
                    pick = Some(choice);
                }
            }
            if findable {
                ui.separator();
                if menu_item(ui, "Find\u{2026}", &format!("{key}+F")).clicked() {
                    pick = Some(TextPick::Find);
                }
            }
        });
    pick
}

fn paint_squiggle(painter: &egui::Painter, g: &egui::Galley, origin: egui::Pos2, a: usize, z: usize, color: Color32) {
    each_span(g, a, z, 0.0, |rect| {
        let rect = rect.translate(origin.to_vec2());
        if !painter.clip_rect().intersects(rect) {
            return;
        }
        let y = rect.bottom() - 2.0;
        let mut points = Vec::new();
        let mut x = rect.left();
        let mut up = false;
        while x < rect.right() {
            points.push(egui::pos2(x, if up { y - 1.25 } else { y + 1.25 }));
            x += 2.5;
            up = !up;
        }
        if points.len() > 1 {
            painter.line(points, Stroke::new(1.2, color));
        }
    });
}

fn paint_span(painter: &egui::Painter, g: &egui::Galley, origin: egui::Pos2, a: usize, z: usize, tail: f32, color: Color32) {
    each_span(g, a, z, tail, |rect| {
        painter.rect_filled(rect.translate(origin.to_vec2()), 0.0, color);
    });
}

fn wrapped_rows(g: &egui::Galley, starts_line: bool, ends_line: bool) -> Option<(f32, f32)> {
    let (first, last) = (g.rows.first()?, g.rows.last()?);
    let from = if starts_line { first.max_y() + 1.0 } else { first.min_y() };
    let to = if ends_line { (last.min_y() + last.max_y()) / 2.0 } else { last.max_y() };
    (from < to).then_some((from, to))
}

fn each_span(g: &egui::Galley, a: usize, z: usize, tail: f32, mut each: impl FnMut(egui::Rect)) {
    let mut rs = 0;
    let last = g.rows.len().saturating_sub(1);
    for (i, row) in g.rows.iter().enumerate() {
        let n = row.char_count_including_newline().0;
        let re = rs + n;
        let lo = a.max(rs);
        let hi = z.min(re);
        let extra = if i == last && hi == re && tail > 0.0 { tail } else { 0.0 };
        if lo < hi || (lo == hi && extra > 0.0 && lo <= re) {
            let x0 = row.pos.x + row.x_offset(egui::text::CharIndex(lo - rs));
            let x1 = row.pos.x + row.x_offset(egui::text::CharIndex(hi - rs)) + extra;
            each(egui::Rect::from_min_max(egui::pos2(x0, row.min_y()), egui::pos2(x1, row.max_y())));
        }
        rs = re;
    }
}

fn editor_key(ui: &egui::Ui, lay: &Lay, doc: &mut Doc, key: Key, m: Modifiers, now: f64, tab_size: usize, view_h: f32) {
    let mac = cfg!(target_os = "macos");
    let word = if mac { m.alt } else { m.ctrl };
    let shift = m.shift;
    let (s0, s1) = doc.view.range();
    let at = doc.view.cursor;
    let len = doc.text.len();
    let mut go: Option<(usize, bool)> = None;
    let mut keep_h = false;
    match key {
        Key::A if m.command => {
            doc.view.anchor = 0;
            doc.view.cursor = len;
            doc.view.next_row = false;
            doc.undo.last = None;
        }
        Key::Z if m.command && !shift => {
            doc.undo_step(false);
        }
        Key::Z if m.command && shift => {
            doc.undo_step(true);
        }
        Key::Y if m.command => {
            doc.undo_step(true);
        }
        Key::ArrowLeft if !shift && s0 < s1 && !word && !m.mac_cmd => go = Some((s0, true)),
        Key::ArrowRight if !shift && s0 < s1 && !word && !m.mac_cmd => go = Some((s1, false)),
        Key::ArrowLeft => {
            go = Some(if word {
                (prev_word(&doc.text, at), true)
            } else if m.mac_cmd {
                row_edge(ui, lay, &doc.text, at, doc.view.next_row, false)
            } else {
                (prev_char(&doc.text, at), true)
            });
        }
        Key::ArrowRight => {
            go = Some(if word {
                (next_word(&doc.text, at), true)
            } else if m.mac_cmd {
                row_edge(ui, lay, &doc.text, at, doc.view.next_row, true)
            } else {
                (next_char(&doc.text, at), true)
            });
        }
        Key::ArrowUp | Key::ArrowDown if m.command => go = Some((if key == Key::ArrowUp { 0 } else { len }, false)),
        Key::ArrowUp | Key::ArrowDown => {
            let (c, next_row, h) = step_row(ui, lay, &doc.text, at, doc.view.next_row, doc.view.h_pos, key == Key::ArrowDown);
            doc.view.h_pos = h;
            keep_h = true;
            go = Some((c, next_row));
        }
        Key::PageUp | Key::PageDown => {
            let down = key == Key::PageDown;
            let rows = ((view_h / lay.line_h) as usize).saturating_sub(1).max(1);
            let (mut c, mut next_row, mut h) = (at, doc.view.next_row, doc.view.h_pos);
            for _ in 0..rows {
                let step = step_row(ui, lay, &doc.text, c, next_row, h, down);
                (c, next_row, h) = step;
            }
            doc.view.h_pos = h;
            keep_h = true;
            let shift_by = rows as f32 * lay.line_h;
            doc.view.dy += if down { shift_by } else { -shift_by };
            go = Some((c, next_row));
        }
        Key::Home if m.command => go = Some((0, false)),
        Key::End if m.command => go = Some((len, false)),
        Key::Home => go = Some(row_edge(ui, lay, &doc.text, at, doc.view.next_row, false)),
        Key::End => go = Some(row_edge(ui, lay, &doc.text, at, doc.view.next_row, true)),
        Key::Backspace => {
            let range = if s0 < s1 {
                s0..s1
            } else if word {
                prev_word(&doc.text, at)..at
            } else if m.mac_cmd {
                doc.text.line_start(doc.text.line_of(at))..at
            } else {
                prev_char(&doc.text, at)..at
            };
            doc.edit(range, "", EditKind::Erase, now);
        }
        Key::Delete if !(shift && !mac) => {
            let range = if s0 < s1 {
                s0..s1
            } else if word {
                at..next_word(&doc.text, at)
            } else if m.mac_cmd {
                at..doc.text.line_end(doc.text.line_of(at))
            } else {
                at..next_char(&doc.text, at)
            };
            doc.edit(range, "", EditKind::Erase, now);
        }
        Key::Enter => {
            doc.edit(s0..s1, "\n", EditKind::Other, now);
        }
        Key::Tab => {
            let l0 = doc.text.line_of(s0);
            let mut l1 = doc.text.line_of(s1);
            if l1 > l0 && s1 == doc.text.line_start(l1) {
                l1 -= 1;
            }
            if l1 > l0 || shift {
                let a = doc.text.line_start(l0);
                let b = doc.text.line_end(l1);
                let old = doc.text[a..b].to_owned();
                let new = old
                    .split('\n')
                    .map(|line| if shift { unindent(line, tab_size).to_owned() } else { format!("\t{line}") })
                    .collect::<Vec<_>>()
                    .join("\n");
                let cursor = doc.view.cursor;
                if new != old && !doc.edit(a..b, &new, EditKind::Other, now) {
                    return;
                }
                if l1 > l0 {
                    doc.view.anchor = a;
                    doc.view.cursor = a + new.len();
                    doc.view.next_row = false;
                } else {
                    let shrink = old.len() - new.len();
                    let place = cursor.saturating_sub(shrink).max(a);
                    doc.view.put(floor_boundary(&doc.text, place), false);
                }
            } else {
                doc.edit(s0..s1, "\t", EditKind::Type, now);
            }
        }
        _ => {}
    }
    if let Some((c, next_row)) = go {
        doc.view.put(c, shift);
        doc.view.next_row = next_row;
        if !keep_h {
            doc.view.h_pos = None;
        }
        doc.view.want(Reveal::Near);
        doc.undo.last = None;
    }
}

fn editor_ime(doc: &mut Doc, event: &egui::ImeEvent, now: f64) {
    match event {
        egui::ImeEvent::Preedit { text, .. } => {
            if text == "\n" || text == "\r" {
                return;
            }
            let live = doc.view.ime.filter(|&(_, b, v)| v == doc.text.version() && b <= doc.text.len());
            if live.is_none() && text.is_empty() {
                return;
            }
            let (a, b) = match live {
                Some((a, b, _)) => (a, b),
                None => {
                    let (s0, s1) = doc.view.range();
                    if s0 < s1 {
                        doc.edit(s0..s1, "", EditKind::Other, now);
                    }
                    (doc.view.cursor, doc.view.cursor)
                }
            };
            let keep = doc.undo.version == doc.text.version();
            if !doc.text.splice(a..b, text) {
                doc.no_room = true;
                return;
            }
            if keep {
                doc.undo.version = doc.text.version();
            }
            doc.view.put(a + text.len(), false);
            doc.view.next_row = true;
            doc.view.ime = if text.is_empty() { None } else { Some((a, a + text.len(), doc.text.version())) };
            doc.view.want(Reveal::Near);
        }
        egui::ImeEvent::Commit(text) => {
            if text == "\n" || text == "\r" {
                return;
            }
            doc.drop_preedit();
            if !text.is_empty() {
                let (s0, s1) = doc.view.range();
                doc.edit(s0..s1, text, EditKind::Type, now);
            }
        }
        egui::ImeEvent::DeleteSurrounding { before_chars, after_chars } => {
            doc.drop_preedit();
            let at = doc.view.cursor;
            let mut a = at;
            for _ in 0..*before_chars {
                a = prev_char(&doc.text, a);
            }
            let mut b = at;
            for _ in 0..*after_chars {
                b = next_char(&doc.text, b);
            }
            doc.edit(a..b, "", EditKind::Other, now);
        }
        _ => {}
    }
}

fn editor_event(ui: &egui::Ui, lay: &Lay, doc: &mut Doc, event: &egui::Event, now: f64, tab_size: usize, view_h: f32) {
    let (s0, s1) = doc.view.range();
    match event {
        egui::Event::Text(t) if !t.is_empty() && t != "\n" && t != "\r" => {
            doc.edit(s0..s1, t, EditKind::Type, now);
        }
        egui::Event::Paste(t) if !t.is_empty() => {
            let t = t.replace("\r\n", "\n").replace('\0', "\u{FFFD}");
            doc.edit(s0..s1, &t, EditKind::Other, now);
        }
        egui::Event::Copy if s0 < s1 => ui.ctx().copy_text(doc.text[s0..s1].to_owned()),
        egui::Event::Cut if s0 < s1 => {
            ui.ctx().copy_text(doc.text[s0..s1].to_owned());
            doc.edit(s0..s1, "", EditKind::Other, now);
        }
        egui::Event::Key { key, pressed: true, modifiers, .. } => editor_key(ui, lay, doc, *key, *modifiers, now, tab_size, view_h),
        egui::Event::Ime(e) => editor_ime(doc, e, now),
        _ => {}
    }
}

fn scroll_bar(ui: &egui::Ui, id: egui::Id, track: egui::Rect, along: f32, thumb: f32, at: f32, grab: &mut Option<f32>, p: &Palette, vertical: bool) -> Option<f32> {
    let resp = ui.interact(track, id, Sense::click_and_drag());
    let pick = |pos: egui::Pos2| if vertical { pos.y - track.top() } else { pos.x - track.left() };
    let free = (along - thumb).max(1.0);
    let thumb_at = at * free;
    let mut out = None;
    if let Some(pos) = resp.interact_pointer_pos() {
        let here = pick(pos);
        if resp.drag_started() || grab.is_none() {
            *grab = Some(if here >= thumb_at && here <= thumb_at + thumb { here - thumb_at } else { thumb / 2.0 });
        }
        let offset = grab.unwrap_or(thumb / 2.0);
        out = Some(((here - offset) / free).clamp(0.0, 1.0));
    } else {
        *grab = None;
    }
    let wide = resp.hovered() || resp.dragged() || grab.is_some();
    let size = if wide { BAR_WIDE } else { BAR_THIN };
    let r = if vertical {
        egui::Rect::from_min_size(egui::pos2(track.right() - size, track.top() + thumb_at), Vec2::new(size, thumb))
    } else {
        egui::Rect::from_min_size(egui::pos2(track.left() + thumb_at, track.bottom() - size), Vec2::new(thumb, size))
    };
    let color = p.text_dim.gamma_multiply(if wide { 0.6 } else { 0.35 });
    ui.painter().rect_filled(r, size / 2.0, color);
    if wide {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
    }
    out
}

struct TabGhost {
    id: u64,
    after: Option<u64>,
    name: String,
    start: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum TabSlot {
    Tab(usize),
    Ghost(usize),
}

fn ease_out(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (1.0 - (1.0 - t).powi(3)) as f32
}

fn ease_in_out(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

fn tab_slots(ids: &[u64], ghosts: &[TabGhost]) -> Vec<TabSlot> {
    let mut slots = Vec::with_capacity(ids.len() + ghosts.len());
    let mut placed = vec![false; ghosts.len()];
    fn follow(after: Option<u64>, ghosts: &[TabGhost], placed: &mut [bool], slots: &mut Vec<TabSlot>) {
        for (g, ghost) in ghosts.iter().enumerate() {
            if !placed[g] && ghost.after == after {
                placed[g] = true;
                slots.push(TabSlot::Ghost(g));
                follow(Some(ghost.id), ghosts, placed, slots);
            }
        }
    }
    follow(None, ghosts, &mut placed, &mut slots);
    for (i, id) in ids.iter().enumerate() {
        slots.push(TabSlot::Tab(i));
        follow(Some(*id), ghosts, &mut placed, &mut slots);
    }
    for (g, done) in placed.iter().enumerate() {
        if !done {
            slots.push(TabSlot::Ghost(g));
        }
    }
    slots
}

#[cfg(all(windows, not(test)))]
fn animations_wanted() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| {
        let mut on: i32 = 1;
        let ok = unsafe { SystemParametersInfoW(0x1042, 0, (&mut on as *mut i32).cast(), 0) };
        ok == 0 || on != 0
    })
}

#[cfg(any(not(windows), test))]
fn animations_wanted() -> bool {
    true
}

#[derive(Clone, Copy)]
enum MenuFile {
    New,
    Open,
    Save,
    SaveAs,
    Find,
    GoTo,
}

fn group_digits(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn fold_case(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

fn find_matches(text: &str, needle: &str, match_case: bool) -> Vec<(usize, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    if match_case {
        return text.match_indices(needle).take(FIND_LIMIT).map(|(i, m)| (i, i + m.len())).collect();
    }
    let want: Vec<char> = needle.chars().map(fold_case).collect();
    let lead = want[0];
    let ascii_lead = lead.is_ascii() && lead != 'k' && lead != 's';
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() && found.len() < FIND_LIMIT {
        let b = bytes[i];
        if ascii_lead && b < 0x80 && b.to_ascii_lowercase() as char != lead {
            i += 1;
            continue;
        }
        let mut end = i;
        let mut hit = true;
        let mut chars = text[i..].char_indices();
        for &w in &want {
            match chars.next() {
                Some((k, c)) if fold_case(c) == w => end = i + k + c.len_utf8(),
                _ => {
                    hit = false;
                    break;
                }
            }
        }
        if hit {
            found.push((i, end));
            i = end;
        } else {
            i = next_char(text, i);
        }
    }
    found
}

fn draw_chevron(painter: &egui::Painter, c: egui::Pos2, r: f32, up: bool, color: Color32) {
    let s = Stroke::new(1.3, color);
    let dy = if up { r / 2.0 } else { -r / 2.0 };
    painter.line_segment([c + Vec2::new(-r, dy), c + Vec2::new(0.0, -dy)], s);
    painter.line_segment([c + Vec2::new(0.0, -dy), c + Vec2::new(r, dy)], s);
}

fn draw_side_chevron(painter: &egui::Painter, c: egui::Pos2, r: f32, way: f32, color: Color32) {
    let tip = c + Vec2::new(way * r * 0.5, 0.0);
    let back = |y: f32| tip + Vec2::new(-way * r, y * r);
    painter.line(vec![back(-1.0), tip, back(1.0)], Stroke::new(1.3, color));
}

fn draw_arrow(painter: &egui::Painter, c: egui::Pos2, r: f32, color: Color32) {
    let s = Stroke::new(1.3, color);
    painter.line_segment([c + Vec2::new(-r, 0.0), c + Vec2::new(r, 0.0)], s);
    painter.line_segment([c + Vec2::new(r * 0.2, -r * 0.8), c + Vec2::new(r, 0.0)], s);
    painter.line_segment([c + Vec2::new(r * 0.2, r * 0.8), c + Vec2::new(r, 0.0)], s);
}

fn float_box(ctx: &egui::Context, id: &str, bottom: f32, shift: Vec2, p: &Palette, add: impl FnOnce(&mut egui::Ui), edges: impl FnOnce(&mut egui::Ui, egui::Rect)) {
    egui::Area::new(egui::Id::unique(id))
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-FLOAT_GAP, -bottom) - shift)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let shown = egui::Frame::NONE
                .fill(p.bar)
                .stroke(Stroke::new(1.0, p.outline))
                .corner_radius(10.0)
                .inner_margin(egui::Margin::same(6))
                .shadow(egui::epaint::Shadow { offset: [0, 0], blur: 12, spread: 0, color: Color32::from_black_alpha(40) })
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                        add(ui);
                    });
                });
            edges(ui, shown.response.rect);
        });
}

fn box_field<'a>(ui: &egui::Ui, text: &'a mut String, id: egui::Id, width: f32, p: &Palette, focused: bool) -> egui::TextEdit<'a> {
    let font = FontId::proportional(14.0);
    let row = ui.painter().layout_no_wrap("Ag".to_owned(), font.clone(), p.text).size().y;
    let above = ((FLOAT_ROW - 2.0 - row) / 2.0).floor().max(0.0) as i8;
    let below = (FLOAT_ROW - 2.0 - row - above as f32).ceil().max(0.0) as i8;
    egui::TextEdit::singleline(text)
        .id(id)
        .font(font)
        .desired_width(width)
        .frame(
            egui::Frame::NONE
                .fill(p.editor)
                .stroke(Stroke::new(1.0, if focused { p.accent } else { p.outline }))
                .corner_radius(6.0)
                .inner_margin(egui::Margin { left: 9, right: 9, top: above, bottom: below }),
        )
}

fn select_all_in(ctx: &egui::Context, field: egui::Id, text: &str) {
    let mut state = egui::TextEdit::load_state(ctx, field).unwrap_or_default();
    let ends = [0, text.chars().count()].map(egui::text::CCursor::new);
    state.cursor.set_char_range(Some(egui::text_selection::CCursorRange::two(ends[0], ends[1])));
    state.store(ctx, field);
}

fn find_field(ui: &mut egui::Ui, text: &mut String, id: egui::Id, room: Vec2, size: [Option<f32>; 2], count: &str, p: &Palette, focused: bool) -> egui::Response {
    let font = FontId::proportional(14.0);
    let row = ui.painter().layout_no_wrap("Ag".to_owned(), font.clone(), p.text).size().y;
    let above = ((FLOAT_ROW - 2.0 - row) / 2.0).floor().max(0.0) as i8;
    let below = (FLOAT_ROW - 2.0 - row - above as f32).ceil().max(0.0) as i8;
    let label = ui.painter().layout_no_wrap(count.to_owned(), FontId::proportional(12.0), p.text).size().x.max(56.0) + 4.0;
    let widest = (room.x - label - FLOAT_ROW * 4.0 - 6.0 * 5.0 - 16.0).max(FIND_NARROW);
    let least = FLOAT_ROW - 2.0;
    let height = size[1].map(|h| h.min(room.y - 16.0).max(least));
    let tallest = height.unwrap_or((room.y / 2.0 - 16.0).max(least));
    let wanted = ui.painter().layout_no_wrap(text.clone(), font.clone(), p.text).size().x + 32.0;
    let width = size[0].unwrap_or(wanted.ceil().max(FIND_WIDTH)).min(widest);
    ui.set_max_width(ui.available_width().max(room.x));
    let shown = egui::Frame::NONE
        .fill(p.editor)
        .stroke(Stroke::new(1.0, if focused { p.accent } else { p.outline }))
        .corner_radius(6.0)
        .show(ui, |ui| {
            ui.set_width(width);
            solid_scroll(ui);
            egui::ScrollArea::vertical()
                .id_salt("find")
                .max_height(tallest)
                .min_scrolled_height(tallest)
                .show(ui, |ui| {
                    let field = egui::TextEdit::multiline(text)
                        .id(id)
                        .font(font)
                        .hint_text("Find")
                        .desired_rows(1)
                        .desired_width(width)
                        .min_size(Vec2::new(0.0, height.unwrap_or(0.0)))
                        .char_limit(FIND_LONGEST)
                        .return_key(egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::Enter))
                        .frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 9, right: 9, top: above, bottom: below }));
                    ui.add(field)
                })
                .inner
        });
    egui::Response { rect: shown.response.rect.shrink(1.0), ..shown.inner }
}

fn solid_scroll(ui: &mut egui::Ui) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle { bar_width: 6.0, bar_inner_margin: 4.0, bar_outer_margin: 0.0, handle_min_length: 24.0, foreground_color: true, ..egui::style::ScrollStyle::solid() };
}

fn box_label(ui: &mut egui::Ui, text: &str, min_width: f32, p: &Palette) {
    let font = FontId::proportional(12.0);
    let w = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), p.text_dim).size().x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w.max(min_width) + 4.0, FLOAT_ROW), Sense::hover());
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, p.text_dim);
}

fn icon_button(ui: &mut egui::Ui, hint: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(FLOAT_ROW), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(hint);
    if resp.hovered() {
        ui.painter().rect_filled(rect, 5.0, palette(ui.ctx().theme()).button_hover);
    }
    resp
}

fn menu_item(ui: &mut egui::Ui, label: &str, shortcut: &str) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = palette(ui.ctx().theme());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 5.0, p.button_hover);
    }
    let font = FontId::proportional(13.0);
    ui.painter().text(egui::pos2(rect.left() + 6.0, rect.center().y), Align2::LEFT_CENTER, label, font, p.text);
    ui.painter().text(
        egui::pos2(rect.right() - 6.0, rect.center().y),
        Align2::RIGHT_CENTER,
        shortcut,
        FontId::proportional(12.0),
        p.text_dim,
    );
    resp
}

fn mixed_eol_note(doc: &Doc) -> String {
    format!(
        "{} mixes Windows (CRLF) and Unix (LF) line endings. Stillpad shows them the same, and saving it will make them all Windows (CRLF).",
        doc.name()
    )
}

fn recovered_dir() -> PathBuf {
    data_dir().join("Recovered")
}

fn tidy_leftovers() {
    let Ok(entries) = std::fs::read_dir(data_dir()) else { return };
    let old = |e: &std::fs::DirEntry| {
        e.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|age| age >= LEFTOVER_AGE)
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !old(&entry) {
            continue;
        }
        if ["session.tmp", "settings.tmp", "dictionary.tmp"].iter().any(|t| name.starts_with(t)) {
            let _ = std::fs::remove_file(entry.path());
        } else if name.starts_with("saving-") && name.ends_with(".tmp") {
            let dir = recovered_dir();
            if std::fs::create_dir_all(&dir).is_err() {
                continue;
            }
            let stem = name.trim_end_matches(".tmp");
            let to = (1..1000)
                .map(|n| dir.join(if n == 1 { format!("interrupted {stem}.txt") } else { format!("interrupted {stem} ({n}).txt") }))
                .find(|p| !p.exists());
            if let Some(to) = to {
                let _ = std::fs::rename(entry.path(), to);
            }
        }
    }
}

fn recover(docs: &[Doc]) -> std::io::Result<Vec<PathBuf>> {
    write_copies(&recovery_copies(docs)?)
}

fn recovery_copies(docs: &[Doc]) -> std::io::Result<Vec<(PathBuf, Vec<u8>)>> {
    static STARTED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let started = *STARTED.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    let mut copies = Vec::new();
    for (n, doc) in docs.iter().filter(|d| d.dirty() && !d.text.is_empty()).enumerate() {
        let name = doc.name();
        let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let file = recovered_dir().join(format!("{stem} {started}-{}-{n}.txt", std::process::id()));
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(doc.text.len()).map_err(|_| std::io::Error::from(std::io::ErrorKind::OutOfMemory))?;
        bytes.extend_from_slice(doc.text.as_bytes());
        copies.push((file, bytes));
    }
    Ok(copies)
}

fn write_copies(copies: &[(PathBuf, Vec<u8>)]) -> std::io::Result<Vec<PathBuf>> {
    let mut written = Vec::new();
    for (file, bytes) in copies {
        write_private(file, bytes)?;
        written.push(file.clone());
    }
    Ok(written)
}

fn exit_soon() {
    if cfg!(test) {
        return;
    }
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(3));
        std::process::exit(0);
    });
}

fn shrink_icon(rgba: &[u8], width: usize, height: usize, size: usize) -> egui::ColorImage {
    let mut out = vec![0u8; size * size * 4];
    let sx = width as f64 / size as f64;
    let sy = height as f64 / size as f64;
    for oy in 0..size {
        let y0 = oy as f64 * sy;
        let y1 = y0 + sy;
        for ox in 0..size {
            let x0 = ox as f64 * sx;
            let x1 = x0 + sx;
            let mut sum = [0.0f64; 4];
            let mut area = 0.0;
            for y in (y0.floor() as usize)..(y1.ceil() as usize).min(height) {
                let wy = (y1.min(y as f64 + 1.0) - y0.max(y as f64)).max(0.0);
                for x in (x0.floor() as usize)..(x1.ceil() as usize).min(width) {
                    let w = wy * (x1.min(x as f64 + 1.0) - x0.max(x as f64)).max(0.0);
                    let i = (y * width + x) * 4;
                    let a = rgba[i + 3] as f64 / 255.0;
                    sum[0] += rgba[i] as f64 * a * w;
                    sum[1] += rgba[i + 1] as f64 * a * w;
                    sum[2] += rgba[i + 2] as f64 * a * w;
                    sum[3] += a * w;
                    area += w;
                }
            }
            let o = (oy * size + ox) * 4;
            if area > 0.0 && sum[3] > 0.0 {
                for c in 0..3 {
                    out[o + c] = (sum[c] / sum[3]).round().clamp(0.0, 255.0) as u8;
                }
                out[o + 3] = (sum[3] / area * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([size, size], &out)
}

fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png")).unwrap_or_default()
}

#[cfg(test)]
fn test_data_dir() -> Option<PathBuf> {
    Some(tests::data_override().expect("a test used the data folder without calling sandbox() first"))
}

#[cfg(not(test))]
fn test_data_dir() -> Option<PathBuf> {
    None
}

fn data_dir() -> PathBuf {
    if let Some(dir) = test_data_dir() {
        return dir;
    }
    if PORTABLE {
        if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
            return dir.join("Stillpad data");
        }
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(APP_NAME)
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support")).unwrap_or_else(std::env::temp_dir).join(APP_NAME)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home().map(|h| h.join(".local/share")))
            .unwrap_or_else(std::env::temp_dir)
            .join("stillpad")
    }
}

const RELEASES_API: &str = "https://api.github.com/repos/Hoyle95/stillpad/releases/latest";

fn days_since_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0)
}

#[cfg(windows)]
fn hidden_command(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new(program);
    command.creation_flags(0x0800_0000);
    command
}

#[cfg(not(windows))]
fn hidden_command(program: &str) -> std::process::Command {
    std::process::Command::new(program)
}

fn fetch_latest_tag() -> Option<String> {
    let out = hidden_command(CURL)
        .args(["-s", "-f", "-L", "-m", "20", "-H", "Accept: application/vnd.github+json", RELEASES_API])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let body = String::from_utf8_lossy(&out.stdout);
    let after = &body[body.find("\"tag_name\"")? + 10..];
    let start = after.find('"')? + 1;
    let len = after[start..].find('"')?;
    Some(after[start..start + len].to_owned())
}

fn version_parts(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn version_newer(candidate: &str, current: &str) -> bool {
    !candidate.trim().is_empty() && version_parts(candidate) > version_parts(current)
}

fn download_installer(tag: &str) -> Result<PathBuf, String> {
    let version = tag.trim_start_matches('v');
    let name = if PORTABLE {
        format!("Stillpad-portable-{version}.exe")
    } else {
        format!("Stillpad-installer-{version}.exe")
    };
    let url = format!("https://github.com/Hoyle95/stillpad/releases/download/{tag}/{name}");
    let folder = if PORTABLE {
        std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(Path::to_path_buf))
            .unwrap_or_else(std::env::temp_dir)
    } else {
        std::env::temp_dir()
    };
    let path = folder.join(format!("{name}.download"));
    let out = hidden_command(CURL)
        .args(["-s", "-f", "-L", "-m", "300", "-o"])
        .arg(&path)
        .arg(&url)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() && path.exists() {
        Ok(path)
    } else {
        Err(format!("GitHub didn't send the file ({url})."))
    }
}

#[cfg(windows)]
const FILE_READ_ATTRIBUTES: u32 = 0x80;
#[cfg(windows)]
const FILE_SHARE_ALL: u32 = 0x7;
#[cfg(windows)]
const REPLACEFILE_IGNORE_MERGE_ERRORS: u32 = 0x2;
#[cfg(windows)]
const REPLACEFILE_IGNORE_ACL_ERRORS: u32 = 0x4;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetFileInformationByHandle(file: std::os::windows::io::RawHandle, info: *mut u32) -> i32;
    fn ReplaceFileW(
        replaced: *const u16,
        replacement: *const u16,
        backup: *const u16,
        flags: u32,
        exclude: *mut std::ffi::c_void,
        reserved: *mut std::ffi::c_void,
    ) -> i32;
    fn AttachConsole(process: u32) -> i32;
    fn GetStdHandle(which: u32) -> isize;
}

#[cfg(not(windows))]
fn print_to_console(text: &str) {
    println!("{text}");
}

#[cfg(windows)]
fn print_to_console(text: &str) {
    use std::io::Write;
    let out = unsafe { GetStdHandle(-11i32 as u32) };
    if out != 0 && out != -1 {
        let _ = writeln!(std::io::stdout(), "{text}");
        return;
    }
    unsafe { AttachConsole(u32::MAX) };
    if let Ok(mut console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
        let _ = writeln!(console, "{text}");
    }
}

fn swap_portable(download: &Path) -> std::io::Result<()> {
    let current = std::env::current_exe()?;
    let folder = current.parent().map(Path::to_path_buf).unwrap_or_default();
    let current_name = current.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let new_name = download.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let target = if current_name.to_lowercase().starts_with("stillpad-portable-") {
        folder.join(&new_name)
    } else {
        current.clone()
    };
    let old = folder.join(format!("{current_name}.old"));
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&current, &old)?;
    if let Err(e) = std::fs::rename(download, &target) {
        let _ = std::fs::rename(&old, &current);
        return Err(e);
    }
    std::process::Command::new(&target).arg("--remove-old").arg(&old).spawn()?;
    Ok(())
}

fn is_shortcut(event: &egui::Event) -> bool {
    let egui::Event::Key { key, pressed: true, modifiers, .. } = event else { return false };
    match key {
        Key::F3 => true,
        Key::F7 => modifiers.shift,
        Key::S | Key::N | Key::T | Key::F | Key::G | Key::O | Key::W => modifiers.command,
        Key::Tab => modifiers.ctrl || modifiers.command,
        _ => false,
    }
}

fn split_point(events: &[egui::Event]) -> Option<usize> {
    let acts = |e: &egui::Event| {
        matches!(
            e,
            egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Cut | egui::Event::Copy | egui::Event::Ime(_) | egui::Event::Key { pressed: true, .. }
        )
    };
    let first = events.iter().position(acts)?;
    if is_shortcut(&events[first]) {
        return events[first + 1..].iter().position(acts).map(|k| first + 1 + k);
    }
    events.iter().position(is_shortcut)
}

const STOPS_LIMIT: u32 = 3;
const STEADY_TIME: f64 = 10.0;

fn stops_path() -> PathBuf {
    data_dir().join("stops")
}

fn stops_in_a_row() -> u32 {
    std::fs::read_to_string(stops_path()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

fn session_path() -> PathBuf {
    data_dir().join("session")
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    x: i32,
    y: i32,
    width: f32,
    height: f32,
    scale: f32,
}

impl Place {
    fn parse(value: &str) -> Option<Self> {
        let parts: Vec<&str> = value.split(',').map(str::trim).collect();
        let [x, y, width, height, scale] = parts[..] else { return None };
        let size = |v: &str, min: f32| v.parse::<f32>().ok().filter(|n| n.is_finite()).map(|n| n.clamp(min, MAX_WINDOW_SIZE));
        Some(Self {
            x: x.parse().ok()?,
            y: y.parse().ok()?,
            width: size(width, MIN_WIDTH)?,
            height: size(height, MIN_HEIGHT)?,
            scale: scale.parse::<f32>().ok().filter(|n| n.is_finite() && *n >= 0.25 && *n <= 8.0)?,
        })
    }
}

struct Settings {
    unread: bool,
    window: Option<Place>,
    maximized: bool,
    line_numbers: bool,
    line_wrap: bool,
    update_check: bool,
    update_asked: bool,
    last_update_check: u64,
    latest_release: String,
    theme: egui::ThemePreference,
    font_size: u32,
    show_whitespace: bool,
    spell_check: bool,
    spell_languages: Vec<String>,
    auto_save: bool,
    close_with_last_tab: bool,
    tab_size: u32,
    scheme: Scheme,
    status_bar: bool,
    match_case: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            unread: false,
            window: None,
            maximized: false,
            line_numbers: false,
            line_wrap: true,
            update_check: true,
            update_asked: false,
            last_update_check: 0,
            latest_release: String::new(),
            theme: egui::ThemePreference::System,
            font_size: EDITOR_FONT_SIZE,
            show_whitespace: false,
            spell_check: true,
            spell_languages: Vec::new(),
            auto_save: false,
            close_with_last_tab: false,
            tab_size: TAB_SIZE,
            scheme: Scheme::Windows,
            status_bar: false,
            match_case: false,
        }
    }
}

impl Settings {
    fn path() -> PathBuf {
        data_dir().join("settings")
    }

    fn load() -> Self {
        let mut settings = Self::default();
        let mut tries = 0;
        let bytes = loop {
            match std::fs::read(Self::path()) {
                Ok(bytes) => break bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return settings,
                Err(_) if tries < 5 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(_) => {
                    settings.unread = true;
                    return settings;
                }
            }
        };
        let text = String::from_utf8_lossy(&bytes);
        settings.scheme = Scheme::Everforest;
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                let value = value.trim();
                let on = value == "on";
                match key.trim() {
                    "window" => settings.window = Place::parse(value),
                    "maximized" => settings.maximized = on,
                    "line_numbers" => settings.line_numbers = on,
                    "line_wrap" => settings.line_wrap = on,
                    "show_whitespace" => settings.show_whitespace = on,
                    "spell_check" => settings.spell_check = on,
                    "spell_languages" => settings.spell_languages = value.split(',').map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect(),
                    "auto_save" => settings.auto_save = on,
                    "close_with_last_tab" => settings.close_with_last_tab = on,
                    "status_bar" => settings.status_bar = on,
                    "match_case" => settings.match_case = on,
                    "scheme" => settings.scheme = Scheme::from_key(value),
                    "tab_size" => settings.tab_size = value.parse().unwrap_or(TAB_SIZE).clamp(MIN_TAB_SIZE, MAX_TAB_SIZE),
                    "update_check" => settings.update_check = on,
                    "update_asked" => settings.update_asked = on,
                    "last_update_check" => settings.last_update_check = value.parse().unwrap_or(0),
                    "latest_release" => settings.latest_release = value.to_owned(),
                    "font_size" => {
                        settings.font_size = value.parse().unwrap_or(EDITOR_FONT_SIZE).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
                    }
                    "theme" => {
                        settings.theme = match value {
                            "light" => egui::ThemePreference::Light,
                            "dark" => egui::ThemePreference::Dark,
                            _ => egui::ThemePreference::System,
                        }
                    }
                    _ => {}
                }
            }
        }
        settings
    }

    fn save(&self) -> std::io::Result<()> {
        if self.unread {
            return Err(std::io::Error::other(
                "Stillpad couldn't read its settings when it started, so it has left the settings file as it is. Close Stillpad and open it again to try once more.",
            ));
        }
        let on_off = |b: bool| if b { "on" } else { "off" };
        let window = match self.window {
            Some(p) => format!("window={},{},{},{},{}\nmaximized={}\n", p.x, p.y, p.width, p.height, p.scale, on_off(self.maximized)),
            None => String::new(),
        };
        write_private(
            &Self::path(),
            format!(
                "{window}line_numbers={}\nline_wrap={}\nupdate_check={}\nupdate_asked={}\nlast_update_check={}\nlatest_release={}\ntheme={}\nfont_size={}\nshow_whitespace={}\nauto_save={}\ntab_size={}\nscheme={}\nstatus_bar={}\nmatch_case={}\nclose_with_last_tab={}\nspell_check={}\nspell_languages={}\n",
                on_off(self.line_numbers),
                on_off(self.line_wrap),
                on_off(self.update_check),
                on_off(self.update_asked),
                self.last_update_check,
                self.latest_release,
                match self.theme {
                    egui::ThemePreference::Light => "light",
                    egui::ThemePreference::Dark => "dark",
                    egui::ThemePreference::System => "windows",
                },
                self.font_size,
                on_off(self.show_whitespace),
                on_off(self.auto_save),
                self.tab_size,
                self.scheme.key(),
                on_off(self.status_bar),
                on_off(self.match_case),
                on_off(self.close_with_last_tab),
                on_off(self.spell_check),
                self.spell_languages.join(",")
            )
            .as_bytes(),
        )
    }
}

fn push_field(out: &mut Vec<u8>, name: &str, value: &[u8]) {
    out.extend_from_slice(format!("{name} {}\n", value.len()).as_bytes());
    out.extend_from_slice(value);
    out.push(b'\n');
}

fn read_fields(mut rest: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let mut fields = Vec::new();
    while !rest.is_empty() {
        let line_end = rest.iter().position(|&b| b == b'\n')?;
        let header = std::str::from_utf8(&rest[..line_end]).ok()?;
        let (name, len) = header.split_once(' ')?;
        let len: usize = len.parse().ok()?;
        let start = line_end + 1;
        let value = rest.get(start..start.checked_add(len)?)?.to_vec();
        if rest.get(start + len) != Some(&b'\n') {
            return None;
        }
        rest = &rest[start + len + 1..];
        fields.push((name.to_owned(), value));
    }
    Some(fields)
}

const SESSION_HEADER: &[u8] = b"stillpad-session 2\n";
const OLD_SESSION_HEADER: &[u8] = b"stillpad-session 1\n";

struct SavedWin {
    id: u64,
    at: Option<Place>,
    maximized: bool,
    active: usize,
    layout: String,
    panes: Vec<u64>,
}

impl SavedWin {
    fn write(&self) -> String {
        let at = self.at.map_or_else(|| "-".to_owned(), |p| format!("{},{},{},{},{}", p.x, p.y, p.width, p.height, p.scale));
        format!("{at} {} {} {}", u8::from(self.maximized), self.active, self.layout)
    }

    fn parse(id: u64, text: &str) -> Self {
        let mut parts = text.split(' ');
        let mut next = || parts.next().unwrap_or_default();
        Self { id, at: Place::parse(next()), maximized: next() == "1", active: next().parse().unwrap_or(0), layout: next().to_owned(), panes: Vec::new() }
    }
}

fn session_bytes(docs: &[Doc], active: usize, windows: &[SavedWin]) -> std::io::Result<Vec<u8>> {
    let size: usize = docs.iter().map(|d| 256 + d.path.as_ref().map_or(0, |p| p.as_os_str().len() * 4) + if d.dirty() || d.path.is_none() { d.text.len() } else { 0 }).sum();
    let mut out = Vec::new();
    out.try_reserve_exact(SESSION_HEADER.len() + 64 + size).map_err(|_| std::io::Error::from(std::io::ErrorKind::OutOfMemory))?;
    out.extend_from_slice(SESSION_HEADER);
    push_field(&mut out, "active", active.to_string().as_bytes());
    for w in windows {
        push_field(&mut out, "window", w.write().as_bytes());
    }
    for doc in docs {
        push_field(&mut out, "tab", b"");
        if let Some(p) = &doc.path {
            push_field(&mut out, "path", &path_to_bytes(p));
        }
        if let Some(n) = windows.iter().position(|w| w.id == doc.win).filter(|n| *n > 0) {
            push_field(&mut out, "win", n.to_string().as_bytes());
        }
        let panes = windows.iter().find(|w| w.id == doc.win).map_or(&[][..], |w| &w.panes);
        if let Some(n) = panes.iter().position(|p| *p == doc.pane).filter(|_| panes.len() > 1) {
            push_field(&mut out, "pane", n.to_string().as_bytes());
        }
        if doc.path.is_none() && doc.number > 0 {
            push_field(&mut out, "untitled", doc.number.to_string().as_bytes());
        }
        push_field(&mut out, "crlf", if doc.crlf { b"1" } else { b"0" });
        push_field(&mut out, "enc", doc.encoding.key().as_bytes());
        if let Some((modified, len)) = doc.stamp {
            push_field(&mut out, "stamp", format!("{modified} {len}").as_bytes());
        }
        if doc.dirty() || doc.path.is_none() {
            push_field(&mut out, "text", doc.text.as_bytes());
        }
    }
    push_field(&mut out, "end", b"");
    Ok(out)
}

fn write_session(path: &Path, out: &[u8]) -> std::io::Result<()> {
    if path.exists() {
        let backup = path.with_extension("bak");
        let _ = std::fs::remove_file(&backup);
        if std::fs::hard_link(path, &backup).is_err() {
            let _ = std::fs::copy(&path, &backup);
        }
    }
    write_private(path, out)
}

struct SavedTab {
    path: Option<PathBuf>,
    crlf: bool,
    encoding: Option<Encoding>,
    stamp: Option<Stamp>,
    text: Option<String>,
    win: u64,
    pane: Option<u64>,
    number: u32,
}

fn read_session(data: &[u8]) -> Option<(Vec<SavedTab>, usize, Vec<SavedWin>)> {
    let (rest, needs_end) = if let Some(rest) = data.strip_prefix(SESSION_HEADER) {
        (rest, true)
    } else {
        (data.strip_prefix(OLD_SESSION_HEADER)?, false)
    };
    let mut active = 0;
    let mut tabs: Vec<SavedTab> = Vec::new();
    let mut windows = Vec::new();
    let mut ended = false;
    for (name, value) in read_fields(rest)? {
        if ended {
            return None;
        }
        let text = || String::from_utf8(value.clone()).ok();
        match name.as_str() {
            "active" => active = text()?.parse().unwrap_or(0),
            "tab" => tabs.push(SavedTab { path: None, crlf: true, encoding: None, stamp: None, text: None, win: 0, pane: None, number: 0 }),
            "window" => windows.push(SavedWin::parse(windows.len() as u64, &text().unwrap_or_default())),
            "win" => tabs.last_mut()?.win = text().and_then(|t| t.parse().ok()).unwrap_or(0),
            "pane" => tabs.last_mut()?.pane = text().and_then(|t| t.parse().ok()),
            "untitled" => tabs.last_mut()?.number = text().and_then(|t| t.parse().ok()).unwrap_or(0),
            "path" => tabs.last_mut()?.path = Some(path_from_bytes(&value)),
            "crlf" => tabs.last_mut()?.crlf = value == b"1",
            "enc" => tabs.last_mut()?.encoding = Some(Encoding::from_key(&text()?)),
            "stamp" => {
                let v = text()?;
                let (m, l) = v.split_once(' ')?;
                tabs.last_mut()?.stamp = Some((m.parse().ok()?, l.parse().ok()?));
            }
            "text" => tabs.last_mut()?.text = Some(text()?),
            "end" => ended = true,
            _ => {}
        }
    }
    if needs_end && !ended {
        return None;
    }
    Some((tabs, active, windows))
}

#[derive(Debug)]
struct SessionError {
    message: String,
    keep_off: bool,
}

fn read_session_file(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut tries = 0;
    loop {
        match std::fs::read(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound && tries < 10 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            other => return other,
        }
    }
}

struct Loaded {
    docs: Vec<Doc>,
    active: usize,
    missing: Vec<String>,
    windows: Vec<SavedWin>,
}

fn load_session_noting(next_id: &mut u64, note: &mut Option<String>) -> Result<Option<Loaded>, SessionError> {
    let path = session_path();
    let backup = path.with_extension("bak");
    let from_backup = || std::fs::read(&backup).ok().and_then(|d| read_session(&d));
    let parsed = match read_session_file(&path) {
        Ok(data) => match read_session(&data) {
            Some(p) => Some(p),
            None => {
                let kept = (1..1000)
                    .map(|n| path.with_extension(if n == 1 { "unreadable".to_owned() } else { format!("unreadable-{n}") }))
                    .find(|p| !p.exists())
                    .unwrap_or_else(|| path.with_extension("unreadable"));
                if std::fs::rename(&path, &kept).is_err() {
                    let _ = std::fs::copy(&path, &kept);
                }
                match from_backup() {
                    Some(p) => {
                        *note = Some(format!(
                            "Stillpad couldn't read the tabs it kept last, so it opened the copy from just before. Anything newer may be in the unreadable file, kept at:\n\n{}",
                            kept.display()
                        ));
                        Some(p)
                    }
                    None => {
                        return Err(SessionError {
                            message: format!(
                                "Stillpad couldn't read the tabs it kept from last time. The file is kept at:\n\n{}",
                                kept.display()
                            ),
                            keep_off: !kept.exists(),
                        });
                    }
                }
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => from_backup(),
        Err(e) => {
            return Err(SessionError {
                message: format!(
                    "Stillpad couldn't read the tabs it kept from last time ({e}), so it left them alone. This window won't keep your tabs: save anything you want to keep, then close and reopen Stillpad.\n\n{}",
                    path.display()
                ),
                keep_off: true,
            });
        }
    };
    let Some((tabs, active, windows)) = parsed else { return Ok(None) };
    let active_id = (*next_id + 1).saturating_add(active as u64);

    let mut docs = Vec::new();
    let mut missing = Vec::new();
    for tab in tabs {
        *next_id += 1;
        let id = *next_id;
        let mut doc = match (tab.path, tab.text) {
            (Some(p), None) => match Doc::open(&p, id) {
                Ok(d) => d,
                Err(e) => {
                    missing.push(format!("{} ({e})", p.display()));
                    continue;
                }
            },
            (Some(p), Some(text)) => {
                let on_disk = match Doc::open(&p, id).ok() {
                    Some(mut d) if d.text == text => {
                        d.win = tab.win;
                        d.pane = tab.pane.unwrap_or(u64::MAX);
                        docs.push(d);
                        continue;
                    }
                    other => other,
                };
                let gone = on_disk.is_none() && !p.exists();
                let saved_text = on_disk.as_ref().map(|d| d.saved_text.clone()).unwrap_or_default();
                let disk_stamp = on_disk.as_ref().and_then(|d| d.stamp);
                let disk_unknown = tab.stamp.is_some() && disk_stamp.is_some() && tab.stamp != disk_stamp;
                let stamp = tab.stamp.or(disk_stamp);
                let disk_hash = if disk_unknown { None } else { on_disk.as_ref().and_then(|d| d.disk_hash) };
                let encoding = tab.encoding.or(on_disk.as_ref().map(|d| d.encoding)).unwrap_or(Encoding::Utf8);
                Doc {
                    path: Some(p),
                    text: Text::new(text),
                    saved_text,
                    crlf: tab.crlf,
                    encoding,
                    stamp,
                    gone,
                    disk_unknown,
                    disk_hash,
                    unsettled: on_disk.as_ref().is_some_and(|d| d.unsettled),
                    ..Doc::new(id)
                }
            }
            (None, Some(text)) => {
                let mut doc = Doc::new(id);
                doc.text = Text::new(text);
                doc.number = tab.number;
                doc.crlf = tab.crlf;
                doc.encoding = tab.encoding.unwrap_or(Encoding::Utf8);
                doc
            }
            (None, None) => continue,
        };
        doc.win = tab.win;
        doc.pane = tab.pane.unwrap_or(u64::MAX);
        docs.push(doc);
    }
    if docs.is_empty() {
        if missing.is_empty() {
            return Ok(None);
        }
        *next_id += 1;
        return Ok(Some(Loaded { docs: vec![Doc::new(*next_id)], active: 0, missing, windows: Vec::new() }));
    }
    let active = docs.iter().position(|d| d.id == active_id).unwrap_or(active.min(docs.len() - 1));
    Ok(Some(Loaded { docs, active, missing, windows }))
}

enum Instance {
    Primary(std::fs::File, Option<(std::net::TcpListener, String)>),
    Forwarded,
    Alone(String),
}

const HANDOVER_LIMIT: u64 = 4 * 1024 * 1024;
const HANDOVER_THREADS: usize = 16;
const HANDOVER_TIME: std::time::Duration = std::time::Duration::from_secs(5);

fn claim_instance(files: &[PathBuf]) -> Instance {
    let dir = data_dir();
    let unsure = |e: &dyn std::fmt::Display| {
        Instance::Alone(format!(
            "Stillpad couldn't check whether another of its windows is open ({e}), so this window won't keep your tabs when it closes. Save anything you want to keep."
        ))
    };
    let lock = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("instance.lock")));
    let lock = match lock {
        Ok(l) => l,
        Err(e) => return unsure(&e),
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match lock.try_lock() {
            Ok(()) => {
                let server = std::net::TcpListener::bind(("127.0.0.1", 0)).ok().and_then(|listener| {
                    let port = listener.local_addr().ok()?.port();
                    let token = make_token();
                    write_private(&dir.join("instance"), format!("{port} {token}\n").as_bytes()).ok()?;
                    Some((listener, token))
                });
                return Instance::Primary(lock, server);
            }
            Err(std::fs::TryLockError::WouldBlock) => {}
            Err(std::fs::TryLockError::Error(e)) => return unsure(&e),
        }
        if forward(&dir, files) {
            return Instance::Forwarded;
        }
        if std::time::Instant::now() > deadline {
            return Instance::Alone(
                "Another Stillpad window is open but isn't answering, so this is a separate window. It won't keep your tabs when it closes, so save anything you want to keep."
                    .to_owned(),
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

fn make_token() -> String {
    use std::hash::BuildHasher;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let a = std::collections::hash_map::RandomState::new().hash_one((nanos, std::process::id()));
    let b = std::collections::hash_map::RandomState::new().hash_one((a, nanos));
    format!("{a:016x}{b:016x}")
}

fn handover_message(token: &str, files: &[PathBuf]) -> Vec<u8> {
    let mut out = Vec::new();
    push_field(&mut out, "token", token.as_bytes());
    for f in files {
        push_field(&mut out, "path", &path_to_bytes(f));
    }
    push_field(&mut out, "end", b"");
    out
}

fn read_handover(data: &[u8], token: &str) -> Option<Vec<PathBuf>> {
    let fields = read_fields(data)?;
    let (first, rest) = fields.split_first()?;
    if first.0 != "token" || first.1 != token.as_bytes() {
        return None;
    }
    let (last, middle) = rest.split_last()?;
    if last.0 != "end" {
        return None;
    }
    middle.iter().map(|(name, value)| (name == "path").then(|| path_from_bytes(value))).collect()
}

fn read_limited(stream: &mut std::net::TcpStream) -> Option<Vec<u8>> {
    use std::io::Read;
    let deadline = std::time::Instant::now() + HANDOVER_TIME;
    let mut data = Vec::new();
    let mut chunk = [0u8; 8192];
    stream.set_read_timeout(Some(HANDOVER_TIME)).ok()?;
    loop {
        let left = deadline.checked_duration_since(std::time::Instant::now())?;
        let _ = stream.set_read_timeout(Some(left.max(std::time::Duration::from_millis(1))));
        match stream.read(&mut chunk) {
            Ok(0) => return Some(data),
            Ok(n) => {
                data.extend_from_slice(&chunk[..n]);
                if data.len() as u64 > HANDOVER_LIMIT {
                    return None;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

fn forward(dir: &Path, files: &[PathBuf]) -> bool {
    use std::io::Write;
    let Ok(info) = std::fs::read_to_string(dir.join("instance")) else { return false };
    let mut parts = info.split_whitespace();
    let (Some(port), Some(token)) = (parts.next().and_then(|p| p.parse::<u16>().ok()), parts.next()) else {
        return false;
    };
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2)) else {
        return false;
    };
    allow_foreground();
    if stream.write_all(&handover_message(token, files)).is_err() || stream.shutdown(std::net::Shutdown::Write).is_err() {
        return false;
    }
    read_limited(&mut stream).is_some_and(|reply| reply == b"ok\n")
}

fn listen(listener: std::net::TcpListener, token: String, incoming: Incoming, ctx: egui::Context) {
    use std::io::Write;
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            static BUSY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            if BUSY.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= HANDOVER_THREADS {
                BUSY.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                continue;
            }
            let token = token.clone();
            let incoming = incoming.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                if let Some(paths) = read_limited(&mut stream).and_then(|data| read_handover(&data, &token)) {
                    let accepted = match incoming.lock() {
                        Ok(mut queue) => match queue.as_mut() {
                            Some(q) => {
                                q.push(paths);
                                true
                            }
                            None => false,
                        },
                        Err(_) => false,
                    };
                    if accepted {
                        ctx.request_repaint();
                    }
                    let _ = stream.write_all(if accepted { b"ok\n" } else { b"busy\n" });
                }
                BUSY.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            });
        }
    });
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn AllowSetForegroundWindow(process: u32) -> i32;
}

#[cfg(windows)]
unsafe extern "system" {
    #[cfg(not(test))]
    fn SystemParametersInfoW(action: u32, param: u32, value: *mut std::ffi::c_void, flags: u32) -> i32;
    fn GetActiveWindow() -> isize;
    fn GetWindow(window: isize, relation: u32) -> isize;
    fn GetModuleHandleW(name: *const u16) -> isize;
    fn GetSystemMetrics(index: i32) -> i32;
    fn LoadImageW(instance: isize, name: *const u16, kind: u32, width: i32, height: i32, flags: u32) -> isize;
    fn SendMessageW(window: isize, message: u32, wparam: usize, lparam: isize) -> isize;
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct MonitorInfo {
    size: u32,
    monitor: WinRect,
    work: WinRect,
    flags: u32,
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn MonitorFromRect(rect: *const WinRect, flags: u32) -> isize;
    fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
}

#[cfg(windows)]
#[link(name = "shcore")]
unsafe extern "system" {
    fn GetDpiForMonitor(monitor: isize, kind: u32, x: *mut u32, y: *mut u32) -> i32;
}

#[cfg(windows)]
fn fit_on_screen(p: Place) -> Place {
    let width = (p.width * p.scale).round() as i32;
    let bar = (TAB_BAR_HEIGHT * p.scale).round() as i32;
    let rect = WinRect { left: p.x, top: p.y, right: p.x.saturating_add(width), bottom: p.y.saturating_add(bar) };
    let mut info = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, ..Default::default() };
    let mut dpi = (0u32, 0u32);
    let found = unsafe {
        let monitor = MonitorFromRect(&rect, 2);
        let found = monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0;
        if found && GetDpiForMonitor(monitor, 0, &mut dpi.0, &mut dpi.1) != 0 {
            dpi = (0, 0);
        }
        found
    };
    if !found {
        return p;
    }
    let work = info.work;
    let scale = if dpi.0 >= 24 { dpi.0 as f32 / 96.0 } else { p.scale };
    fit_in(p, [work.left, work.top, work.right, work.bottom], scale)
}

#[cfg(any(windows, test))]
fn fit_in(p: Place, work: [i32; 4], scale: f32) -> Place {
    let [left, top, right, bottom] = work.map(i64::from);
    let (x, y) = (i64::from(p.x), i64::from(p.y));
    let width = (p.width * scale).round() as i64;
    let height = (p.height * scale).round() as i64;
    let bar = (TAB_BAR_HEIGHT * scale).round() as i64;
    let shown = (x + width).min(right) - x.max(left);
    if y >= top && y + bar <= bottom && shown >= width.min((200.0 * scale) as i64) {
        return p;
    }
    Place {
        x: x.min(right - width).max(left) as i32,
        y: y.min(bottom - height).max(top) as i32,
        ..p
    }
}

#[cfg(not(windows))]
fn fit_on_screen(p: Place) -> Place {
    p
}

#[cfg(windows)]
fn set_window_icons() -> bool {
    unsafe {
        let window = GetActiveWindow();
        if window == 0 || GetWindow(window, 4) != 0 {
            return false;
        }
        give_icons(window);
    }
    true
}

#[cfg(windows)]
unsafe fn give_icons(window: isize) {
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        for (which, metric) in [(1usize, 11), (0usize, 49)] {
            let size = GetSystemMetrics(metric);
            let icon = LoadImageW(module, std::ptr::without_provenance::<u16>(1), 1, size, size, 0);
            if icon != 0 {
                SendMessageW(window, 0x0080, which, icon);
            }
        }
    }
}

#[cfg(not(windows))]
fn set_window_icons() -> bool {
    true
}

#[cfg(windows)]
fn allow_foreground() {
    unsafe { AllowSetForegroundWindow(u32::MAX) };
}

#[cfg(not(windows))]
fn allow_foreground() {}

fn dialog_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(text).min_size(Vec2::new(96.0, 30.0)).corner_radius(5.0)
}

fn ask<A: Copy>(ctx: &egui::Context, id: &str, message: &str, note: Option<&str>, answers: &[(&str, Option<Key>, A)]) -> Option<A> {
    let mut answer = None;
    egui::Modal::new(egui::Id::unique(id)).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.add_space(4.0);
        ui.label(egui::RichText::new(APP_NAME).size(15.0).strong());
        ui.add_space(8.0);
        ui.label(message);
        if let Some(note) = note {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(note).weak());
        }
        ui.add_space(16.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (label, key, value) in answers {
                if ui.add(dialog_button(label)).clicked() || key.is_some_and(|key| ui.input(|i| i.key_pressed(key))) {
                    answer = Some(*value);
                }
            }
        });
    });
    answer
}

fn draw_cross(painter: &egui::Painter, c: egui::Pos2, r: f32, color: Color32) {
    let s = Stroke::new(1.3, color);
    painter.line_segment([c + Vec2::new(-r, -r), c + Vec2::new(r, r)], s);
    painter.line_segment([c + Vec2::new(-r, r), c + Vec2::new(r, -r)], s);
}

fn dropdown_row(ui: &mut egui::Ui, label: &str, open: &mut bool, current: &str, fixed: Option<&str>) {
    let sense = if fixed.is_some() { egui::Sense::hover() } else { egui::Sense::click() };
    let (row_rect, row) = ui.allocate_exact_size(egui::vec2(210.0, 28.0), sense);
    let text_color = ui.visuals().text_color();
    let font = egui::TextStyle::Button.resolve(ui.style());
    if fixed.is_none() && row.hovered() {
        ui.painter().rect_filled(row_rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let label_right = ui.painter().text(row_rect.left_center() + egui::vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, label, font.clone(), text_color).right();
    if let Some(note) = fixed {
        *open = false;
        ui.painter().text(row_rect.right_center() - egui::vec2(12.0, 0.0), egui::Align2::RIGHT_CENTER, note, font, text_color.gamma_multiply(0.5));
        return;
    }
    let arrow_c = row_rect.right_center() - egui::vec2(12.0, 0.0);
    let arrow = if *open {
        vec![arrow_c + egui::vec2(-4.0, 2.5), arrow_c + egui::vec2(4.0, 2.5), arrow_c + egui::vec2(0.0, -2.5)]
    } else {
        vec![arrow_c + egui::vec2(-4.0, -2.5), arrow_c + egui::vec2(4.0, -2.5), arrow_c + egui::vec2(0.0, 2.5)]
    };
    ui.painter().add(egui::Shape::convex_polygon(arrow, text_color, Stroke::NONE));
    let mut job = egui::text::LayoutJob::simple_singleline(current.to_owned(), font, text_color);
    job.wrap = egui::text::TextWrapping::truncate_at_width((arrow_c.x - 12.0 - label_right - 10.0).max(0.0));
    let text = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(arrow_c.x - 12.0 - text.size().x, arrow_c.y - text.size().y / 2.0), text, text_color);
    if row.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        *open = !*open;
    }
}

fn dropdown<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    open: &mut bool,
    value: &mut T,
    options: &[(T, &str)],
    fixed: Option<&str>,
) -> bool {
    let mut changed = false;
    let current = options.iter().find(|(v, _)| *v == *value).map_or("", |(_, n)| *n);
    dropdown_row(ui, label, open, current, fixed);
    if *open {
        for (choice, name) in options {
            let picked = *value == *choice;
            let item = ui.add_sized([210.0, 24.0], egui::Button::selectable(picked, format!("   {name}")));
            if item.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !picked {
                *value = *choice;
                changed = true;
                *open = false;
            }
        }
    }
    changed
}

fn stepper(ui: &mut egui::Ui, label: &str, value: &mut u32, min: u32, max: u32) -> bool {
    let mut changed = false;
    let (row, _) = ui.allocate_exact_size(egui::vec2(210.0, 28.0), egui::Sense::hover());
    let text_color = ui.visuals().text_color();
    let font = egui::TextStyle::Button.resolve(ui.style());
    ui.painter().text(row.left_center() + egui::vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, label, font.clone(), text_color);
    let plus_rect = egui::Rect::from_center_size(row.right_center() - egui::vec2(14.0, 0.0), egui::vec2(24.0, 24.0));
    let minus_rect = plus_rect.translate(egui::vec2(-64.0, 0.0));
    ui.painter().text(
        egui::pos2((plus_rect.center().x + minus_rect.center().x) / 2.0, row.center().y),
        egui::Align2::CENTER_CENTER,
        value.to_string(),
        font,
        text_color,
    );
    for (rect, step) in [(minus_rect, -1), (plus_rect, 1)] {
        let next = *value as i64 + step;
        let allowed = (min as i64..=max as i64).contains(&next);
        let response = ui.interact(rect, ui.scope_id().with((label, step)), egui::Sense::click());
        if allowed && response.hovered() {
            ui.painter().rect_filled(rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let color = if allowed { text_color } else { text_color.gamma_multiply(0.3) };
        let stroke = Stroke::new(1.3, color);
        ui.painter().line_segment([rect.center() - egui::vec2(5.0, 0.0), rect.center() + egui::vec2(5.0, 0.0)], stroke);
        if step > 0 {
            ui.painter().line_segment([rect.center() - egui::vec2(0.0, 5.0), rect.center() + egui::vec2(0.0, 5.0)], stroke);
        }
        if allowed && response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *value = next as u32;
            changed = true;
        }
    }
    changed
}

fn draw_plus(painter: &egui::Painter, c: egui::Pos2, r: f32, color: Color32) {
    let s = Stroke::new(1.3, color);
    painter.line_segment([c + Vec2::new(-r, 0.0), c + Vec2::new(r, 0.0)], s);
    painter.line_segment([c + Vec2::new(0.0, -r), c + Vec2::new(0.0, r)], s);
}

fn fit_text(ui: &egui::Ui, text: &str, font: &FontId, max_w: f32) -> String {
    let width = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width(text) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    while n > 1 {
        n -= 1;
        let s: String = chars[..n].iter().collect::<String>() + "…";
        if width(&s) <= max_w {
            return s;
        }
    }
    "…".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static DATA: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    }

    pub fn data_override() -> Option<PathBuf> {
        DATA.with(|d| d.borrow().clone())
    }

    fn sandbox(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join("stillpad-tests");
        static SWEEP: std::sync::Once = std::sync::Once::new();
        SWEEP.call_once(|| {
            let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
            for entry in std::fs::read_dir(&root).into_iter().flatten().flatten() {
                if entry.metadata().and_then(|m| m.modified()).is_ok_and(|m| m < old) {
                    let _ = std::fs::remove_dir_all(entry.path());
                }
            }
        });
        let dir = root.join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).unwrap();
        DATA.with(|d| *d.borrow_mut() = Some(dir.join("data")));
        dir
    }

    fn save_session(docs: &[Doc], active: usize) -> std::io::Result<()> {
        write_session(&session_path(), &session_bytes(docs, active, &[])?)
    }

    fn parse_session(data: &[u8]) -> Option<(Vec<SavedTab>, usize)> {
        read_session(data).map(|(tabs, active, _)| (tabs, active))
    }

    fn load_session(next_id: &mut u64) -> Result<Option<(Vec<Doc>, usize, Vec<String>)>, SessionError> {
        load_session_noting(next_id, &mut None).map(|l| l.map(|l| (l.docs, l.active, l.missing)))
    }

    impl Text {
        fn push_str(&mut self, more: &str) {
            let end = self.len();
            self.splice(end..end, more);
        }

        fn push(&mut self, c: char) {
            self.push_str(c.encode_utf8(&mut [0; 4]));
        }

        fn clear(&mut self) {
            let end = self.len();
            self.splice(0..end, "");
        }
    }

    fn app(files: Vec<PathBuf>, use_session: bool) -> Stillpad {
        Stillpad::new(files, use_session, Arc::new(std::sync::Mutex::new(Some(Vec::new()))), None)
    }

    fn texts(app: &Stillpad) -> Vec<String> {
        app.docs.iter().map(|d| d.text.to_string()).collect()
    }

    fn round_trip(dir: &Path, name: &str, bytes: &[u8], expect: Encoding) {
        let a = dir.join(format!("{name}.txt"));
        std::fs::write(&a, bytes).unwrap();
        let mut doc = Doc::open(&a, 1).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(doc.encoding == expect, "{name}: wrong encoding");
        assert!(!doc.dirty(), "{name}: unsaved straight after opening");
        assert!(doc.write(a.clone(), false).is_ok(), "{name}: save failed");
        assert_eq!(std::fs::read(&a).unwrap(), bytes, "{name}: bytes changed by saving");
        let b = dir.join(format!("{name}-copy.txt"));
        assert!(doc.write(b.clone(), false).is_ok());
        assert_eq!(std::fs::read(&b).unwrap(), bytes, "{name}: bytes changed by Save As");
    }

    #[test]
    fn every_encoding_saves_back_byte_for_byte() {
        let dir = sandbox("encodings");
        round_trip(&dir, "utf8-crlf", "Hello £ é 漢字 😀\r\nline two\r\n".as_bytes(), Encoding::Utf8);
        round_trip(&dir, "utf8-lf", b"Hello\nworld\n", Encoding::Utf8);
        round_trip(&dir, "one-line", b"just one line", Encoding::Utf8);
        round_trip(&dir, "empty", b"", Encoding::Utf8);
        round_trip(&dir, "lone-cr", b"a\rb\r\nc\r\r\nd", Encoding::Utf8);
        round_trip(&dir, "bom", &[&[0xEF, 0xBB, 0xBF][..], "café\r\n".as_bytes()].concat(), Encoding::Utf8Bom);
        let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain("Grüße 😀\r\nzwei".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        round_trip(&dir, "utf16le", &le, Encoding::Utf16Le);
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain("Grüße\r\n".encode_utf16().flat_map(u16::to_be_bytes)).collect();
        round_trip(&dir, "utf16be", &be, Encoding::Utf16Be);
        round_trip(&dir, "ansi", b"Price \xA3 5, caf\xE9, \x80 euro, \x93quotes\x94\r\n", Encoding::Ansi);
        let all: Vec<u8> = (1u8..=255).collect();
        round_trip(&dir, "ansi-every-byte", &all, Encoding::Ansi);
    }

    #[test]
    fn files_that_are_not_text_are_refused() {
        let dir = sandbox("binary");
        let f = dir.join("x.exe");
        std::fs::write(&f, b"MZ\x90\x00\x03\x00").unwrap();
        assert!(Doc::open(&f, 1).is_err());
        let g = dir.join("odd16.txt");
        std::fs::write(&g, [0xFF, 0xFE, 0x41]).unwrap();
        assert!(Doc::open(&g, 1).is_err());
    }

    #[test]
    fn ansi_only_becomes_utf8_when_asked_and_after_a_good_save() {
        let dir = sandbox("ansi");
        let f = dir.join("a.txt");
        std::fs::write(&f, b"caf\xE9").unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        doc.text.push_str(" ✓");
        assert!(matches!(doc.write(f.clone(), false), Err(WriteError::NeedsUtf8)));
        assert_eq!(std::fs::read(&f).unwrap(), b"caf\xE9");
        let nowhere = dir.join("no-such-folder").join("a.txt");
        assert!(matches!(doc.write(nowhere, true), Err(WriteError::Failed(_))));
        assert!(doc.encoding == Encoding::Ansi, "encoding changed although nothing was saved");
        assert!(doc.write(f.clone(), true).is_ok());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "café ✓");
        let g = dir.join("b.txt");
        std::fs::write(&g, b"caf\xE9").unwrap();
        let mut doc = Doc::open(&g, 1).unwrap();
        doc.text.push_str(" £");
        assert!(doc.write(g.clone(), false).is_ok());
        assert_eq!(std::fs::read(&g).unwrap(), b"caf\xE9 \xA3");
    }

    #[test]
    fn line_endings_follow_the_file_and_mixed_ones_are_flagged() {
        let dir = sandbox("eol");
        let f = dir.join("lf.txt");
        std::fs::write(&f, "a\nb\n").unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        assert!(!doc.mixed_eol);
        doc.text.push_str("c\n");
        assert!(doc.write(f.clone(), false).is_ok());
        assert_eq!(std::fs::read(&f).unwrap(), b"a\nb\nc\n");
        let g = dir.join("crlf.txt");
        std::fs::write(&g, "a\r\nb").unwrap();
        let mut doc = Doc::open(&g, 1).unwrap();
        doc.text.push_str("\nc");
        assert!(doc.write(g.clone(), false).is_ok());
        assert_eq!(std::fs::read(&g).unwrap(), b"a\r\nb\r\nc");
        let h = dir.join("mixed.txt");
        std::fs::write(&h, "a\r\nb\nc\n").unwrap();
        assert!(Doc::open(&h, 1).unwrap().mixed_eol);
    }

    #[test]
    fn new_files_and_deleted_files_save() {
        let dir = sandbox("newfile");
        let f = dir.join("new.txt");
        let mut doc = Doc::new(1);
        doc.text = "fresh".into();
        assert!(doc.write(f.clone(), false).is_ok());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "fresh");
        std::fs::remove_file(&f).unwrap();
        doc.text.push('!');
        assert!(!doc.changed_on_disk());
        assert!(doc.write(f.clone(), false).is_ok());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "fresh!");
        assert!(write_file(&dir.join("empty.txt"), b"").is_ok());
        assert!(write_file(&dir.join("odd name ü ’ # %20 (1).txt"), b"x").is_ok());
    }

    fn leftovers(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains("stillpad-"))
            .collect()
    }

    #[test]
    fn read_only_files_fail_cleanly_and_stay_as_they_were() {
        let dir = sandbox("readonly");
        let r = dir.join("readonly.txt");
        std::fs::write(&r, "keep me").unwrap();
        let mut perm = std::fs::metadata(&r).unwrap().permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(&r, perm.clone()).unwrap();
        let mut doc = Doc::open(&r, 1).unwrap();
        doc.text = "changed".into();
        assert!(doc.write(r.clone(), false).is_err());
        assert!(doc.dirty(), "still unsaved after a failed save");
        assert_eq!(std::fs::read_to_string(&r).unwrap(), "keep me");
        assert!(leftovers(&dir).is_empty(), "temporary files left: {:?}", leftovers(&dir));
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        std::fs::set_permissions(&r, perm).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn hidden_held_and_locked_files_on_windows() {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        let dir = sandbox("windows-files");
        let h = dir.join("hidden.txt");
        std::io::Write::write_all(&mut std::fs::OpenOptions::new().write(true).create_new(true).attributes(0x2).open(&h).unwrap(), b"old").unwrap();
        assert!(std::fs::metadata(&h).unwrap().file_attributes() & 0x2 != 0);
        assert!(write_file(&h, b"new text").is_ok());
        assert_eq!(std::fs::read_to_string(&h).unwrap(), "new text");
        assert!(std::fs::metadata(&h).unwrap().file_attributes() & 0x2 != 0, "lost the hidden attribute");

        let shared = dir.join("shared.txt");
        std::fs::write(&shared, "original").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1 | 2).open(&shared).unwrap();
        assert!(write_file(&shared, b"new").is_ok());
        drop(held);
        assert_eq!(std::fs::read_to_string(&shared).unwrap(), "new");

        let locked = dir.join("locked.txt");
        std::fs::write(&locked, "original").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&locked).unwrap();
        assert!(write_file(&locked, b"new").is_err());
        drop(held);
        assert_eq!(std::fs::read_to_string(&locked).unwrap(), "original");
        assert!(leftovers(&dir).is_empty(), "temporary files left: {:?}", leftovers(&dir));
    }

    #[test]
    fn changes_by_other_programs_are_noticed_but_not_false_alarms() {
        let dir = sandbox("conflict");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        assert!(!doc.changed_on_disk());
        changed_elsewhere(&f, b"two!");
        assert!(doc.changed_on_disk());
        let mut same = Doc::open(&f, 2).unwrap();
        changed_elsewhere(&f, b"two!");
        assert!(!same.changed_on_disk(), "a touched but unchanged file isn't a conflict");
    }

    #[test]
    fn same_file_ignores_case_and_form() {
        let dir = sandbox("same");
        let f = dir.join("Notes.txt");
        std::fs::write(&f, "x").unwrap();
        if cfg!(windows) {
            assert!(same_file(&f, &PathBuf::from(f.to_string_lossy().to_uppercase())));
        }
        assert!(same_file(&f, &dir.join(".").join("Notes.txt")));
        assert!(!same_file(&f, &dir.join("Other.txt")));
    }

    #[test]
    fn session_keeps_unsaved_work_and_flags_it() {
        let dir = sandbox("session");
        let f = dir.join("file.txt");
        std::fs::write(&f, "on disk\r\n").unwrap();
        let clean = dir.join("clean.txt");
        std::fs::write(&clean, b"caf\xE9").unwrap();
        let mut a = Doc::open(&f, 1).unwrap();
        a.text = "on disk\nplus unsaved edit".into();
        let mut b = Doc::new(2);
        b.text = "untitled scribble 😀".into();
        let c = Doc::open(&clean, 3).unwrap();
        save_session(&[a, b, c, Doc::new(4)], 1).unwrap();
        let mut next = 0;
        let (docs, active, missing) = load_session(&mut next).unwrap().unwrap();
        assert!(missing.is_empty());
        assert_eq!(active, 1);
        assert_eq!(docs.len(), 4);
        assert_eq!(docs[0].text, "on disk\nplus unsaved edit");
        assert!(docs[0].dirty());
        assert_eq!(docs[0].saved_text, "on disk\n");
        assert_eq!(docs[1].text, "untitled scribble 😀");
        assert!(docs[1].dirty());
        assert_eq!(docs[2].text, "café");
        assert!(!docs[2].dirty());
        assert!(docs[2].encoding == Encoding::Ansi);
        assert!(!docs[3].dirty());
    }

    #[test]
    fn session_warns_about_files_changed_while_closed() {
        let dir = sandbox("session-stale");
        let f = dir.join("file.txt");
        std::fs::write(&f, "v1").unwrap();
        let mut a = Doc::open(&f, 1).unwrap();
        a.text = "v1 plus my edit".into();
        save_session(&[a], 0).unwrap();
        changed_elsewhere(&f, b"v2 from elsewhere");
        let mut next = 0;
        let (mut docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert_eq!(docs[0].text, "v1 plus my edit");
        assert!(docs[0].dirty());
        assert!(docs[0].changed_on_disk(), "should ask before overwriting v2");
    }

    #[test]
    fn missing_files_are_reported_and_deleted_ones_keep_their_text() {
        let dir = sandbox("session-missing");
        let f = dir.join("gone.txt");
        std::fs::write(&f, "x").unwrap();
        let a = Doc::open(&f, 1).unwrap();
        let mut b = Doc::new(2);
        b.text = "keep".into();
        save_session(&[a], 0).unwrap();
        std::fs::remove_file(&f).unwrap();
        let mut next = 0;
        let (docs, _, missing) = load_session(&mut next).unwrap().unwrap();
        assert_eq!(docs.len(), 1);
        assert!(docs[0].is_blank());
        assert_eq!(missing.len(), 1);
        assert!(missing[0].contains("gone.txt"));

        let g = dir.join("deleted-while-open.txt");
        std::fs::write(&g, "only copy on screen").unwrap();
        let mut c = Doc::open(&g, 3).unwrap();
        std::fs::remove_file(&g).unwrap();
        c.check_gone();
        assert!(c.dirty(), "a tab whose file was deleted must count as unsaved");
        let mut back = c.clone();
        std::fs::write(&g, "only copy on screen").unwrap();
        back.check_gone();
        assert!(!back.dirty(), "a file that comes back is no longer flagged");
        std::fs::remove_file(&g).unwrap();
        save_session(&[c, b], 0).unwrap();
        let (docs, _, missing) = load_session(&mut next).unwrap().unwrap();
        assert!(missing.is_empty());
        assert_eq!(docs[0].text, "only copy on screen");
        assert!(docs[0].dirty());
        assert_eq!(docs[1].text, "keep");
    }

    #[test]
    fn a_damaged_session_falls_back_and_is_kept() {
        let dir = sandbox("session-damaged");
        let mut a = Doc::new(1);
        a.text = "first".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        a.text = "second".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        let s = session_path();
        let data = std::fs::read(&s).unwrap();
        std::fs::write(&s, &data[..data.len() - 7]).unwrap();
        let mut next = 0;
        let (docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert_eq!(docs[0].text, "first");
        assert!(dir.join("data").join("session.unreadable").exists());
        std::fs::write(&s, "rubbish").unwrap();
        std::fs::remove_file(s.with_extension("bak")).unwrap();
        let err = load_session(&mut next).err().expect("should say so");
        assert!(err.message.contains("unreadable"));
    }

    #[test]
    fn a_stop_mid_save_never_loses_the_tabs() {
        sandbox("session-swap");
        let mut a = Doc::new(1);
        a.text = "first unsaved".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        a.text = "second unsaved".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        let s = session_path();
        assert!(s.exists() && s.with_extension("bak").exists());
        std::fs::remove_file(&s).unwrap();
        let mut next = 0;
        let (docs, _, _) = load_session(&mut next).unwrap().expect("the backup should be used");
        assert_eq!(docs[0].text, "first unsaved");
    }

    #[test]
    fn no_cut_short_session_is_taken_as_whole() {
        let dir = sandbox("session-cut");
        let f = dir.join("file.txt");
        std::fs::write(&f, "on disk").unwrap();
        let mut a = Doc::open(&f, 1).unwrap();
        a.text = "edited".into();
        let mut b = Doc::new(2);
        b.text = "untitled unsaved text".into();
        save_session(&[a, b], 1).unwrap();
        let data = std::fs::read(session_path()).unwrap();
        let accepted: Vec<usize> = (0..data.len()).filter(|&n| parse_session(&data[..n]).is_some()).collect();
        assert!(accepted.is_empty(), "cut points taken as whole: {accepted:?}");
        assert!(parse_session(&data).is_some());
    }

    #[test]
    fn sessions_from_0_3_0_still_load() {
        let dir = sandbox("session-old");
        let f = dir.join("old.txt");
        std::fs::write(&f, "disk").unwrap();
        let field = |n: &str, v: &str| format!("{n} {}\n{v}\n", v.len());
        let old = format!(
            "stillpad-session 1\n{}{}{}{}{}{}{}",
            field("active", "0"),
            field("tab", ""),
            field("path", &f.to_string_lossy()),
            field("crlf", "1"),
            field("text", "disk edited"),
            field("tab", ""),
            field("text", "untitled")
        );
        std::fs::write(session_path(), old).unwrap();
        let mut next = 0;
        let (docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert_eq!(docs.len(), 2);
        assert!(docs[0].dirty());
        assert_eq!(docs[1].text, "untitled");
    }

    #[test]
    fn closing_after_save_as_closes_the_right_tab() {
        let dir = sandbox("close-right-tab");
        let a = dir.join("a.txt");
        std::fs::write(&a, "old").unwrap();
        let mut app = app(vec![a.clone()], false);
        app.new_tab();
        app.docs[1].text = "text being saved".into();
        app.new_tab();
        app.docs[2].text = "precious unsaved".into();
        app.new_tab();
        app.docs[3].text = "another".into();
        assert!(app.write_doc(1, a.clone(), SaveHow::Manual, true));
        assert_eq!(texts(&app), vec!["precious unsaved", "another"]);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "text being saved");

        let mut app2 = self::app(vec![a.clone()], false);
        app2.new_tab();
        app2.docs[1].text = "keep me".into();
        app2.new_tab();
        app2.docs[2].text = "last tab being saved".into();
        assert!(app2.write_doc(2, a.clone(), SaveHow::Manual, true));
        assert_eq!(texts(&app2), vec!["keep me"]);
    }

    #[test]
    fn save_as_onto_a_tab_with_unsaved_changes_is_refused() {
        let dir = sandbox("save-as-dirty");
        let a = dir.join("a.txt");
        std::fs::write(&a, "old").unwrap();
        let mut app = app(vec![a.clone()], false);
        app.docs[0].text = "old plus edits".into();
        app.new_tab();
        app.docs[1].text = "other".into();
        assert!(!app.write_doc(1, a.clone(), SaveHow::Manual, false));
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "old");
        assert_eq!(app.docs.len(), 2);
        assert!(!app.errors.is_empty());
    }

    #[test]
    fn saving_updates_the_kept_tabs_at_once() {
        let dir = sandbox("save-then-crash");
        let f = dir.join("note.txt");
        std::fs::write(&f, "v0").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.docs[0].text = "v0 typed".into();
        save_session(&app.docs, 0).unwrap();
        app.docs[0].text = "v0 typed and more".into();
        assert!(app.write_doc(0, f.clone(), SaveHow::Manual, false));
        let mut next = 0;
        let (docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert_eq!(docs[0].text, "v0 typed and more");
        assert!(!docs[0].dirty(), "an older text came back as unsaved");
    }

    #[test]
    fn auto_save_never_converts_or_overwrites_without_asking() {
        let dir = sandbox("auto-save");
        let f = dir.join("ansi.txt");
        std::fs::write(&f, b"caf\xE9").unwrap();
        let mut app = app(vec![f.clone()], false);
        let id = app.docs[0].id;
        app.docs[0].text.push('✓');
        assert!(!app.write_doc(0, f.clone(), SaveHow::Auto, false));
        assert!(app.convert.is_none());
        assert!(app.auto_paused.contains(&id));
        assert_eq!(std::fs::read(&f).unwrap(), b"caf\xE9");
        assert!(!app.write_doc(0, f.clone(), SaveHow::Manual, false));
        assert!(app.convert.is_some(), "a manual save should ask");
    }

    #[test]
    fn the_last_tab_waits_for_files_being_handed_over() {
        let dir = sandbox("last-tab");
        let f = dir.join("incoming.txt");
        std::fs::write(&f, "arriving").unwrap();
        let mut app = app(Vec::new(), false);
        app.settings.close_with_last_tab = true;
        app.incoming.lock().unwrap().as_mut().unwrap().push(vec![f.clone()]);
        app.docs[0].text = "x".into();
        app.remove_tab(0);
        assert!(!app.quit, "quit with a file still being handed over");
        assert_eq!(texts(&app), vec!["arriving"]);
        assert!(app.incoming.lock().unwrap().is_some());
        app.remove_tab(0);
        assert!(app.quit);
        assert!(app.incoming.lock().unwrap().is_none(), "the hand-over should be closed while quitting");
    }

    #[test]
    fn hand_over_messages_keep_every_path_exactly() {
        let paths = vec![PathBuf::from("C:\\a b\\ü.txt"), PathBuf::from("/tmp/line\nbreak.txt"), PathBuf::from("x")];
        let msg = handover_message("secret", &paths);
        assert_eq!(read_handover(&msg, "secret").unwrap(), paths);
        assert!(read_handover(&msg, "wrong").is_none());
        for n in 0..msg.len() {
            assert!(read_handover(&msg[..n], "secret").is_none(), "cut at {n} accepted");
        }
        assert_eq!(read_handover(&handover_message("t", &[]), "t").unwrap(), Vec::<PathBuf>::new());
        assert_eq!(path_from_bytes(&path_to_bytes(&paths[0])), paths[0]);
    }

    #[test]
    fn a_second_launch_hands_its_files_over_or_hears_busy() {
        let dir = sandbox("handover");
        let data = dir.join("data");
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::fs::write(data.join("instance"), format!("{port} tok\n")).unwrap();
        let incoming: Incoming = Arc::new(std::sync::Mutex::new(Some(Vec::new())));
        listen(listener, "tok".into(), incoming.clone(), egui::Context::default());
        let f = dir.join("a.txt");
        assert!(forward(&data, std::slice::from_ref(&f)));
        assert_eq!(incoming.lock().unwrap().as_ref().unwrap().clone(), vec![vec![f.clone()]]);
        *incoming.lock().unwrap() = None;
        assert!(!forward(&data, std::slice::from_ref(&f)), "a closing window must answer busy");
        std::fs::write(data.join("instance"), format!("{port} wrong\n")).unwrap();
        *incoming.lock().unwrap() = Some(Vec::new());
        assert!(!forward(&data, std::slice::from_ref(&f)));
        assert!(incoming.lock().unwrap().as_ref().unwrap().is_empty());
    }

    #[test]
    fn a_window_that_cannot_keep_tabs_recovers_unsaved_text() {
        sandbox("recover");
        let mut a = Doc::new(1);
        a.text = "rescue me".into();
        recover(&[a, Doc::new(2)]).unwrap();
        let files: Vec<_> = std::fs::read_dir(recovered_dir()).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(files.len(), 1);
        assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), "rescue me");
        let app = app(Vec::new(), true);
        assert!(app.errors.iter().any(|e| e.contains("Recovered")));
    }

    #[test]
    fn a_deleted_file_coming_back_different_never_replaces_the_kept_text() {
        let dir = sandbox("gone-back");
        let f = dir.join("config.txt");
        std::fs::write(&f, "my settings").unwrap();
        let mut app = app(vec![f.clone()], false);
        std::fs::remove_file(&f).unwrap();
        app.reload_changed();
        assert!(app.docs[0].dirty());
        std::fs::write(&f, "defaults").unwrap();
        app.reload_changed();
        assert_eq!(app.docs[0].text, "my settings", "kept text was replaced");
        assert!(app.docs[0].dirty());
        assert!(app.docs[0].changed_on_disk(), "saving should ask first");
        std::fs::write(&f, "my settings").unwrap();
        app.reload_changed();
        assert!(!app.docs[0].dirty(), "the same file came back");
    }

    #[test]
    fn a_file_missing_at_start_is_clean_once_it_is_back() {
        let dir = sandbox("drive-away");
        let f = dir.join("share.txt");
        std::fs::write(&f, "on the share").unwrap();
        let mut a = Doc::open(&f, 1).unwrap();
        a.text = "on the share, edited".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        std::fs::remove_file(&f).unwrap();
        let mut next = 0;
        let (mut docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert!(docs[0].gone && docs[0].dirty());
        std::fs::write(&f, "on the share, edited").unwrap();
        docs[0].check_gone();
        assert!(!docs[0].dirty());
    }

    #[test]
    fn hard_links_keep_sharing_the_saved_text() {
        let dir = sandbox("hard-links");
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        std::fs::write(&a, "old").unwrap();
        std::fs::hard_link(&a, &b).unwrap();
        assert!(write_file(&a, b"new").is_ok());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "new", "the other name kept the old text");
        assert!(leftovers(&dir).is_empty());
        assert!(!std::fs::read_dir(dir.join("data")).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("saving-")));
    }

    #[test]
    fn a_change_of_line_endings_elsewhere_is_noticed() {
        let dir = sandbox("eol-change");
        let f = dir.join("a.txt");
        std::fs::write(&f, "a\r\nb").unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        changed_elsewhere(&f, b"a\nb");
        assert!(doc.changed_on_disk());
    }

    #[test]
    fn kept_text_that_matches_the_file_comes_back_clean() {
        let dir = sandbox("kept-matches");
        let f = dir.join("a.txt");
        std::fs::write(&f, "old").unwrap();
        let mut a = Doc::open(&f, 1).unwrap();
        a.text = "new".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        changed_elsewhere(&f, b"new");
        let mut next = 0;
        let (mut docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert!(!docs[0].dirty());
        assert!(!docs[0].changed_on_disk());
    }

    #[cfg(windows)]
    #[test]
    fn a_session_that_cannot_be_read_is_left_alone() {
        use std::os::windows::fs::OpenOptionsExt;
        sandbox("session-locked");
        let mut a = Doc::new(1);
        a.text = "older".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        a.text = "newest".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(session_path()).unwrap();
        let mut app = app(Vec::new(), true);
        drop(held);
        assert!(!app.use_session, "must not overwrite a session it couldn't read");
        assert!(!app.errors.is_empty());
        app.docs[0].text = "typed in the window without a session".into();
        app.touch();
        app.flush_session();
        app.save_session_now();
        app.leaving();
        let mut next = 0;
        let (docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert_eq!(docs[0].text, "newest");
    }

    #[test]
    fn closing_through_logic_keeps_the_tabs_and_stops_auto_save() {
        let dir = sandbox("logic-close");
        let f = dir.join("a.txt");
        std::fs::write(&f, "disk").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.settings.auto_save = true;
        app.docs[0].text = "typed".into();
        app.edited_at.insert(app.docs[0].id, f64::NEG_INFINITY);
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        let mut info = egui::ViewportInfo::default();
        info.events.push(egui::ViewportEvent::Close);
        raw.viewports.insert(egui::ViewportId::ROOT, info);
        let out = ctx.run_logic(&raw, |ctx| {
            app.handle_close(ctx);
            app.auto_save(ctx);
        });
        assert!(app.allow_close);
        assert!(!out.viewport_commands.values().flatten().any(|c| *c == ViewportCommand::CancelClose));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "disk", "auto save ran after the close was accepted");
        let mut next = 0;
        let (docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert_eq!(docs[0].text, "typed");
        assert!(docs[0].dirty());
    }

    #[test]
    fn a_window_without_a_session_keeps_crash_copies_and_cleans_up() {
        sandbox("fallback-copies");
        let mut app = app(Vec::new(), false);
        app.docs[0].text = "typed in the second window".into();
        app.touch();
        app.flush_session();
        let files: Vec<_> = std::fs::read_dir(recovered_dir()).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(files.len(), 1);
        assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), "typed in the second window");
        app.docs[0].text.clear();
        app.touch();
        app.flush_session();
        assert_eq!(std::fs::read_dir(recovered_dir()).unwrap().count(), 0);
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        let mut info = egui::ViewportInfo::default();
        info.events.push(egui::ViewportEvent::Close);
        raw.viewports.insert(egui::ViewportId::ROOT, info);
        app.docs[0].text = "unsaved".into();
        let out = ctx.run_logic(&raw, |ctx| app.handle_close(ctx));
        assert!(out.viewport_commands.values().flatten().any(|c| *c == ViewportCommand::CancelClose));
        assert!(!app.allow_close);
    }

    #[test]
    fn long_tab_names_end_in_a_real_ellipsis() {
        let ctx = egui::Context::default();
        let mut out = String::new();
        ctx.run_ui(Default::default(), |ui| {
            out = fit_text(ui, &"x".repeat(200), &FontId::proportional(13.0), 60.0);
        })
        .drop_without_applying_deltas();
        assert!(out.ends_with('…'), "{out:?}");
    }

    fn window_state(focused: bool, closing: bool) -> egui::RawInput {
        let mut info = egui::ViewportInfo { focused: Some(focused), ..Default::default() };
        if closing {
            info.events.push(egui::ViewportEvent::Close);
        }
        let mut raw = egui::RawInput { focused, ..Default::default() };
        raw.viewports.insert(egui::ViewportId::ROOT, info);
        raw
    }

    fn tick(app: &mut Stillpad, ctx: &egui::Context, focused: bool, closing: bool) -> Vec<ViewportCommand> {
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run_logic(&window_state(focused, closing), |ctx| eframe::App::logic(app, ctx, &mut frame));
        out.viewport_commands.values().flatten().cloned().collect()
    }

    fn changed_elsewhere(path: &Path, bytes: &[u8]) {
        let before = std::fs::metadata(path).unwrap().modified().unwrap();
        std::fs::write(path, bytes).unwrap();
        let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(before + std::time::Duration::from_secs(5)).unwrap();
    }

    fn kept() -> Vec<(Option<PathBuf>, String, bool)> {
        let mut next = 0;
        match load_session(&mut next).unwrap() {
            Some((docs, _, _)) => docs
                .into_iter()
                .map(|d| {
                    let dirty = d.dirty();
                    (d.path, d.text.to_string(), dirty)
                })
                .collect(),
            None => Vec::new(),
        }
    }

    fn block_session_writes() -> PathBuf {
        let tmp = session_path().with_extension(format!("tmp{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        tmp
    }

    fn recovered() -> Vec<String> {
        let mut all: Vec<String> = match std::fs::read_dir(recovered_dir()) {
            Ok(dir) => dir.map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap()).collect(),
            Err(_) => Vec::new(),
        };
        all.sort();
        all
    }

    fn snapshot(app: &Stillpad) -> Vec<(Option<PathBuf>, String, bool, bool, &'static str)> {
        app.docs.iter().map(|d| (d.path.clone(), d.text.to_string(), d.dirty(), d.crlf, d.encoding.key())).collect()
    }

    #[test]
    fn closing_stays_open_and_says_so_when_the_tabs_cannot_be_kept() {
        sandbox("close-fails");
        let ctx = egui::Context::default();
        let mut app = app(Vec::new(), true);
        app.docs[0].text = "must not be lost".into();
        let blocker = block_session_writes();
        let commands = tick(&mut app, &ctx, true, true);
        assert!(commands.contains(&ViewportCommand::CancelClose), "the window closed without keeping its tabs");
        assert!(!app.allow_close);
        assert!(app.errors.iter().any(|e| e.contains("stayed open")));
        assert!(app.incoming.lock().unwrap().is_some(), "files handed over must be accepted again");
        std::fs::remove_dir(&blocker).unwrap();
        let commands = tick(&mut app, &ctx, true, true);
        assert!(!commands.contains(&ViewportCommand::CancelClose));
        assert!(app.allow_close);
        assert_eq!(kept(), vec![(None, "must not be lost".to_owned(), true)]);
    }

    #[test]
    fn a_window_without_a_session_never_touches_the_kept_tabs() {
        let dir = sandbox("alone-hands-off");
        let mut main = Doc::new(1);
        main.text = "the main window's unsaved text".into();
        save_session(std::slice::from_ref(&main), 0).unwrap();
        save_session(std::slice::from_ref(&main), 0).unwrap();
        let session = std::fs::read(session_path()).unwrap();
        let backup = std::fs::read(session_path().with_extension("bak")).unwrap();
        let ctx = egui::Context::default();
        let mut app = app(Vec::new(), false);
        app.settings.close_with_last_tab = true;
        app.docs[0].text = "typed in the second window".into();
        app.touch();
        tick(&mut app, &ctx, true, false);
        tick(&mut app, &ctx, false, false);
        app.save_session_now();
        assert!(app.write_doc(0, dir.join("saved.txt"), SaveHow::Manual, false));
        app.new_tab();
        app.docs[1].text = "more".into();
        assert!(tick(&mut app, &ctx, true, true).contains(&ViewportCommand::CancelClose));
        app.leaving();
        app.remove_tab(1);
        app.remove_tab(0);
        assert!(app.quit);
        assert_eq!(std::fs::read(session_path()).unwrap(), session);
        assert_eq!(std::fs::read(session_path().with_extension("bak")).unwrap(), backup);
    }

    #[test]
    fn an_exit_without_a_close_request_still_keeps_the_tabs() {
        sandbox("exit-unseen");
        let mut first = app(Vec::new(), true);
        first.docs[0].text = "typed just before the exit".into();
        first.leaving();
        assert_eq!(kept(), vec![(None, "typed just before the exit".to_owned(), true)]);

        sandbox("exit-unseen-blocked");
        let mut second = app(Vec::new(), true);
        second.docs[0].text = "nowhere else to go".into();
        block_session_writes();
        second.leaving();
        assert_eq!(recovered(), vec!["nowhere else to go"]);
    }

    #[test]
    fn leaving_the_window_keeps_the_tabs_at_once() {
        sandbox("focus-flush");
        let ctx = egui::Context::default();
        let mut app = app(Vec::new(), true);
        tick(&mut app, &ctx, true, false);
        app.docs[0].text = "typed a moment ago".into();
        app.touch();
        app.session_saved_at = app.now() + 3600.0;
        tick(&mut app, &ctx, true, false);
        assert_eq!(kept(), vec![(None, String::new(), false)], "kept before the timer was due");
        tick(&mut app, &ctx, false, false);
        assert_eq!(kept(), vec![(None, "typed a moment ago".to_owned(), true)]);
    }

    #[test]
    fn typing_is_kept_on_the_timer_and_a_failure_is_said_once() {
        sandbox("keep-timer");
        let ctx = egui::Context::default();
        let mut app = app(Vec::new(), true);
        app.keep_session(&ctx);
        app.docs[0].text = "one".into();
        app.touch();
        app.session_saved_at = app.now();
        app.keep_session(&ctx);
        assert_eq!(kept()[0].1, "", "kept before the delay had passed");
        app.session_saved_at = app.now() - SESSION_DELAY;
        app.keep_session(&ctx);
        assert_eq!(kept()[0].1, "one");

        let blocker = block_session_writes();
        app.docs[0].text = "two".into();
        app.touch();
        app.session_saved_at = app.now() - SESSION_DELAY;
        app.keep_session(&ctx);
        assert_eq!(app.errors.iter().filter(|e| e.contains("Couldn't keep a copy")).count(), 1);
        app.errors.clear();
        for _ in 0..3 {
            app.session_saved_at = app.now() - SESSION_DELAY;
            app.keep_session(&ctx);
        }
        assert!(app.errors.is_empty(), "the same failure was said again");
        assert!(app.session_changed, "a failed write must be tried again");
        assert_eq!(kept()[0].1, "one", "the last good copy must survive a failed write");
        std::fs::remove_dir(&blocker).unwrap();
        app.session_saved_at = app.now() - SESSION_DELAY;
        app.keep_session(&ctx);
        assert_eq!(kept()[0].1, "two");
        assert!(!app.session_changed);
    }

    #[test]
    fn a_failed_write_of_the_kept_tabs_leaves_the_last_good_copy() {
        sandbox("session-write-fails");
        let text_in = |path: PathBuf| parse_session(&std::fs::read(path).unwrap()).unwrap().0.remove(0).text;
        let mut a = Doc::new(1);
        a.text = "first".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        let blocker = block_session_writes();
        a.text = "second".into();
        assert!(save_session(std::slice::from_ref(&a), 0).is_err());
        assert_eq!(text_in(session_path()).as_deref(), Some("first"), "the kept tabs must stay under their own name");
        assert_eq!(text_in(session_path().with_extension("bak")).as_deref(), Some("first"));
        std::fs::remove_dir(&blocker).unwrap();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        assert_eq!(text_in(session_path()).as_deref(), Some("second"));
        assert_eq!(text_in(session_path().with_extension("bak")).as_deref(), Some("first"));
    }

    #[test]
    fn saving_asks_before_writing_over_another_programs_change() {
        let dir = sandbox("save-conflict");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let mut app = app(vec![f.clone()], true);
        let id = app.docs[0].id;
        app.docs[0].text = "mine".into();
        changed_elsewhere(&f, b"two");
        assert!(!app.save(0, false, true));
        assert_eq!(app.conflict, Some(id));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two", "saved over a change of the same size");
        assert_eq!(texts(&app), vec!["mine"]);
        assert!(app.docs[0].dirty());
        app.conflict = None;
        assert!(app.write_doc(0, f.clone(), SaveHow::Manual, false));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "mine");
        app.docs[0].text = "mine again".into();
        assert!(app.save(0, false, false), "asked again although nothing else changed the file");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "mine again");
    }

    #[test]
    fn new_users_start_on_windows_and_others_keep_their_theme() {
        sandbox("first-theme");
        assert!(Settings::load().scheme == Scheme::Windows, "a first start should use the Windows theme");
        std::fs::write(Settings::path(), "line_numbers=on\ntheme=dark\n").unwrap();
        assert!(Settings::load().scheme == Scheme::Everforest, "0.2.0 and 0.3.0 users without a theme saved were seeing Everforest");
        std::fs::write(Settings::path(), "scheme=nord\n").unwrap();
        assert!(Settings::load().scheme == Scheme::Nord);
        let mut s = Settings::default();
        s.theme = egui::ThemePreference::Light;
        s.scheme = Scheme::FairyFloss;
        assert!(theme_preference(&s) == egui::ThemePreference::Dark, "Fairy Floss is dark only");
        s.theme = egui::ThemePreference::Dark;
        s.scheme = Scheme::SoftEra;
        assert!(theme_preference(&s) == egui::ThemePreference::Light, "Soft Era is light only");
        s.scheme = Scheme::PinkCandy;
        assert!(theme_preference(&s) == egui::ThemePreference::Dark, "Pink Candy has both");
        Settings::default().save().unwrap();
        assert!(Settings::load().scheme == Scheme::Windows, "the first save must keep the Windows theme");
    }

    #[test]
    fn a_file_deleted_while_in_the_background_is_kept_without_focus() {
        let dir = sandbox("gone-in-background");
        let f = dir.join("a.txt");
        std::fs::write(&f, "only copy").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        std::fs::remove_file(&f).unwrap();
        app.files_checked_at = f64::NEG_INFINITY;
        app.session_saved_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert!(app.docs[0].dirty(), "the tab should count as unsaved once its file is gone");
        assert_eq!(kept(), vec![(Some(f.clone()), "only copy".to_owned(), true)]);
    }

    #[test]
    fn leftovers_from_a_sudden_stop_are_tidied_and_shown() {
        let dir = sandbox("leftovers");
        let data = dir.join("data");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        let make = |name: &str, text: &str, aged: bool| {
            let p = data.join(name);
            std::fs::write(&p, text).unwrap();
            if aged {
                std::fs::OpenOptions::new().write(true).open(&p).unwrap().set_modified(old).unwrap();
            }
            p
        };
        let stale_session = make("session.tmp999", "half a session", true);
        let interrupted = make("saving-999-0.tmp", "text from a save cut short", true);
        let busy = make("saving-998-0.tmp", "a save happening right now", false);
        let app = app(Vec::new(), true);
        assert!(!stale_session.exists(), "an old half-written session should be removed");
        assert!(!interrupted.exists(), "an old safety copy should move to Recovered");
        assert!(busy.exists(), "a fresh safety copy may belong to a save in progress");
        assert_eq!(recovered(), vec!["text from a save cut short".to_owned()]);
        assert!(app.errors.iter().any(|e| e.contains("Recovered")));
    }

    #[test]
    fn saving_on_close_remembers_to_close_after_the_question() {
        let dir = sandbox("close-conflict");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.docs[0].text = "mine".into();
        changed_elsewhere(&f, b"two");
        assert!(!app.save(0, false, true));
        assert!(app.conflict_close, "Overwrite after Close, Save should still close the tab");
        app.conflict = None;
        app.conflict_close = false;
        app.settings.auto_save = true;
        app.edited_at.insert(app.docs[0].id, f64::NEG_INFINITY);
        app.auto_save(&egui::Context::default());
        assert!(app.conflict.is_some());
        assert!(!app.conflict_close, "auto save never closes a tab");
    }

    #[test]
    fn a_failed_auto_save_says_it_stopped_and_keeps_the_text() {
        let dir = sandbox("auto-save-fails");
        let f = dir.join("a.txt");
        std::fs::write(&f, "disk").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut perms = std::fs::metadata(&f).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&f, perms.clone()).unwrap();
        app.settings.auto_save = true;
        app.docs[0].text = "typed".into();
        app.edited_at.insert(app.docs[0].id, f64::NEG_INFINITY);
        app.auto_save(&egui::Context::default());
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        std::fs::set_permissions(&f, perms).unwrap();
        assert!(app.errors.iter().any(|e| e.contains("auto save stopped")), "{:?}", app.errors);
        assert!(app.auto_paused.contains(&app.docs[0].id));
        assert_eq!(texts(&app), vec!["typed"]);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "disk");
    }

    #[test]
    fn auto_save_writes_typed_tabs_only_and_stops_to_ask() {
        let dir = sandbox("auto-save-flow");
        let f = dir.join("a.txt");
        std::fs::write(&f, "disk").unwrap();
        let ctx = egui::Context::default();
        let mut app = app(vec![f.clone()], true);
        app.settings.auto_save = true;
        let id = app.docs[0].id;
        let disk = |f: &Path| std::fs::read_to_string(f).unwrap();

        app.docs[0].text = "restored, not typed".into();
        app.auto_save(&ctx);
        assert_eq!(disk(&f), "disk", "a tab that was not typed in was written");

        app.edited_at.insert(id, app.now());
        app.auto_save(&ctx);
        assert_eq!(disk(&f), "disk", "written before the delay had passed");

        app.say("a message is showing".to_owned());
        app.edited_at.insert(id, app.now() - AUTO_SAVE_DELAY);
        app.auto_save(&ctx);
        assert_eq!(disk(&f), "disk", "written behind a dialog");
        app.errors.clear();

        app.auto_save(&ctx);
        assert_eq!(disk(&f), "restored, not typed");
        assert!(!app.docs[0].dirty());
        assert_eq!(kept(), vec![(Some(f.clone()), "restored, not typed".to_owned(), false)], "the kept tabs missed the save");

        changed_elsewhere(&f, b"from another program");
        app.docs[0].text = "mine".into();
        app.edited_at.insert(id, app.now() - AUTO_SAVE_DELAY);
        app.auto_save(&ctx);
        assert_eq!(disk(&f), "from another program", "auto save wrote over another program's change");
        assert_eq!(app.conflict, Some(id));
        assert!(app.auto_paused.contains(&id));
        app.conflict = None;
        app.edited_at.insert(id, app.now() - AUTO_SAVE_DELAY);
        app.auto_save(&ctx);
        assert_eq!(disk(&f), "from another program", "a paused tab was written");

        app.new_tab();
        let untitled = app.docs[1].id;
        app.docs[1].text = "no file yet".into();
        app.edited_at.insert(untitled, app.now() - AUTO_SAVE_DELAY);
        app.auto_save(&ctx);
        assert!(app.pending.is_none() && app.docs[1].dirty());

        app.settings.auto_save = false;
        app.edited_at.insert(id, 0.0);
        app.auto_save(&ctx);
        assert!(app.edited_at.is_empty());
    }

    #[test]
    fn coming_back_to_the_window_reloads_clean_tabs_and_never_unsaved_ones() {
        let dir = sandbox("focus-reload");
        let clean = dir.join("clean.txt");
        let edited = dir.join("edited.txt");
        std::fs::write(&clean, "clean v1").unwrap();
        std::fs::write(&edited, "edited v1").unwrap();
        let ctx = egui::Context::default();
        let mut app = app(vec![clean.clone(), edited.clone()], true);
        app.docs[1].text = "edited v1 plus my typing".into();
        tick(&mut app, &ctx, true, false);
        tick(&mut app, &ctx, false, false);
        changed_elsewhere(&clean, b"clean v2");
        changed_elsewhere(&edited, b"edited v2");
        tick(&mut app, &ctx, true, false);
        assert_eq!(texts(&app), vec!["clean v2", "edited v1 plus my typing"]);
        assert!(!app.docs[0].dirty() && app.docs[1].dirty());
        assert!(!app.save(1, false, false));
        assert_eq!(std::fs::read_to_string(&edited).unwrap(), "edited v2");
    }

    #[test]
    fn every_kind_of_tab_survives_two_restarts_unchanged() {
        let dir = sandbox("two-restarts");
        let utf16 = |s: &str| -> Vec<u8> { [0xFF, 0xFE].into_iter().chain(s.encode_utf16().flat_map(u16::to_le_bytes)).collect() };
        let wide = dir.join("wide.txt");
        std::fs::write(&wide, utf16("Grüße\r\nzwei")).unwrap();
        let clean = dir.join("clean.txt");
        std::fs::write(&clean, "untouched\n").unwrap();
        let deleted = dir.join("deleted.txt");
        std::fs::write(&deleted, "only on screen now").unwrap();
        let ctx = egui::Context::default();
        let mut first = app(vec![wide.clone(), clean.clone(), deleted.clone()], true);
        first.docs[0].text.push_str("\ndrei 😀");
        first.new_tab();
        first.docs[3].text = "untitled scribble".into();
        first.new_tab();
        first.active = 1;
        std::fs::remove_file(&deleted).unwrap();
        tick(&mut first, &ctx, true, true);
        assert!(first.allow_close);
        let before = snapshot(&first);
        assert_eq!(before.iter().map(|t| t.2).collect::<Vec<_>>(), vec![true, false, true, true, false]);

        let mut second = app(Vec::new(), true);
        assert!(second.errors.is_empty(), "{:?}", second.errors);
        assert_eq!(snapshot(&second), before);
        assert_eq!(second.active, 1);
        tick(&mut second, &ctx, true, true);
        assert!(second.allow_close);

        let mut third = app(Vec::new(), true);
        assert_eq!(snapshot(&third), before);
        assert!(third.save(0, false, false));
        assert_eq!(std::fs::read(&wide).unwrap(), utf16("Grüße\r\nzwei\r\ndrei 😀"));
    }

    #[test]
    fn a_file_changed_while_closed_still_asks_after_a_second_restart() {
        let dir = sandbox("stale-twice");
        let f = dir.join("a.txt");
        std::fs::write(&f, "v1").unwrap();
        let mut first = app(vec![f.clone()], true);
        first.docs[0].text = "v1 plus mine".into();
        first.keep_before_exit().unwrap();
        changed_elsewhere(&f, b"v2");
        let mut second = app(Vec::new(), true);
        second.keep_before_exit().unwrap();
        let mut third = app(Vec::new(), true);
        assert_eq!(texts(&third), vec!["v1 plus mine"]);
        assert!(!third.save(0, false, false), "saved over v2 without asking");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "v2");
    }

    #[test]
    fn closing_tabs_keep_their_place_while_they_shrink() {
        let ghost = |id, after| TabGhost { id, after, name: String::new(), start: 0.0 };
        let ghosts = [ghost(10, Some(2)), ghost(11, None), ghost(12, Some(10)), ghost(13, Some(99))];
        assert_eq!(
            tab_slots(&[1, 2, 3], &ghosts),
            vec![TabSlot::Ghost(1), TabSlot::Tab(0), TabSlot::Tab(1), TabSlot::Ghost(0), TabSlot::Ghost(2), TabSlot::Tab(2), TabSlot::Ghost(3)]
        );
        assert_eq!(tab_slots(&[1], &[]), vec![TabSlot::Tab(0)]);
        assert_eq!(ease_out(-1.0), 0.0);
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(5.0), 1.0);
        assert_eq!(ease_in_out(-1.0), 0.0);
        assert_eq!(ease_in_out(0.5), 0.5);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert_eq!(ease_in_out(5.0), 1.0);
    }

    #[test]
    fn opening_and_closing_tabs_animate_then_settle() {
        sandbox("tab-animation");
        let mut app = app(Vec::new(), true);
        let mut screen = Screen::new(&mut app);
        app.new_tab();
        let born = app.docs[1].id;
        screen.show(&mut app, Vec::new(), Modifiers::NONE);
        assert_eq!(app.w.panes[0].tab_born.contains_key(&born), animations_wanted(), "the new tab didn't grow in");
        screen.settle(&mut app);
        assert!(app.w.panes[0].tab_born.is_empty() && app.w.panes[0].tab_ghosts.is_empty(), "the animation never finished");
        app.request_close_tab(1);
        screen.show(&mut app, Vec::new(), Modifiers::NONE);
        assert_eq!(app.w.panes[0].tab_ghosts.iter().any(|g| g.id == born), animations_wanted(), "the closed tab didn't shrink away");
        assert_eq!(app.docs.len(), 1);
        screen.settle(&mut app);
        assert!(app.w.panes[0].tab_born.is_empty() && app.w.panes[0].tab_ghosts.is_empty(), "a closed tab was left behind");
        for _ in 0..5 {
            screen.press(&mut app, command(), Key::N);
        }
        screen.press(&mut app, command(), Key::W);
        screen.settle(&mut app);
        assert_eq!(app.docs.len(), 5);
        assert!(app.w.panes[0].tab_born.is_empty() && app.w.panes[0].tab_ghosts.is_empty());
    }

    #[test]
    fn closing_the_last_tab_leaves_a_blank_tab_and_stillpad_open() {
        let dir = sandbox("last-tab-blank");
        let f = dir.join("notes.txt");
        std::fs::write(&f, "saved").unwrap();
        let mut one = app(vec![f.clone()], true);
        assert!(!one.settings.close_with_last_tab, "closing the last tab should keep Stillpad open by default");
        let old = one.docs[0].id;
        one.request_close_tab(0);
        assert!(!one.quit && !one.allow_close);
        assert_eq!(one.docs.len(), 1);
        assert!(one.docs[0].is_blank(), "the last tab should be replaced by a blank Untitled one");
        assert_ne!(one.docs[0].id, old);
        assert_eq!(one.incoming.lock().unwrap().as_ref().map(|q| q.len()), Some(0), "the hand-over must stay open");
        one.save_session_now();
        let back = app(Vec::new(), true);
        assert_eq!(back.docs.len(), 1);
        assert!(back.docs[0].is_blank(), "the closed file came back after a restart");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "saved");
    }

    #[test]
    fn the_last_tab_with_unsaved_text_still_asks_before_it_is_replaced() {
        sandbox("last-tab-asks");
        let mut app = app(Vec::new(), true);
        app.docs[0].text = "only copy".into();
        let id = app.docs[0].id;
        app.request_close_tab(0);
        assert_eq!(app.asking, Some(id), "closing unsaved text must ask first");
        assert_eq!(app.docs[0].text, "only copy");
        app.settings.close_with_last_tab = true;
        app.settings.save().unwrap();
        assert!(Settings::load().close_with_last_tab, "the setting wasn't kept");
    }

    #[test]
    fn closing_the_last_tab_starts_fresh_next_time() {
        sandbox("last-tab-clears");
        let mut a = Doc::new(1);
        a.text = "old one".into();
        let mut b = Doc::new(2);
        b.text = "old two".into();
        save_session(&[a.clone(), b.clone()], 0).unwrap();
        save_session(&[a, b], 0).unwrap();
        let mut first = app(Vec::new(), true);
        first.settings.close_with_last_tab = true;
        assert_eq!(texts(&first), vec!["old one", "old two"]);
        first.remove_tab(0);
        assert!(!first.quit);
        assert!(session_path().exists(), "closing one of two tabs cleared the kept tabs");
        first.remove_tab(0);
        assert!(first.quit && first.allow_close);
        let ctx = egui::Context::default();
        tick(&mut first, &ctx, false, true);
        first.leaving();
        assert!(!session_path().exists() && !session_path().with_extension("bak").exists(), "closed tabs were kept after all");
        let second = app(Vec::new(), true);
        assert_eq!(texts(&second), vec![""]);
        assert!(second.errors.is_empty());
    }

    #[test]
    fn a_tab_stays_open_and_unsaved_when_its_save_before_closing_fails() {
        let dir = sandbox("close-save-fails");
        let folder = dir.join("folder");
        std::fs::create_dir(&folder).unwrap();
        let f = folder.join("a.txt");
        std::fs::write(&f, "old").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.new_tab();
        app.docs[0].text = "new text".into();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(!app.save(0, false, true));
        assert_eq!(texts(&app), vec!["new text", ""]);
        assert!(app.docs[0].dirty());
        assert!(app.errors.iter().any(|e| e.contains("Couldn't save")));
        assert!(!std::fs::read_dir(dir.join("data")).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("saving-")));
        app.save_session_now();
        assert_eq!(kept()[0], (Some(f), "new text".to_owned(), true));
    }

    #[test]
    fn a_file_that_cannot_have_a_temporary_file_beside_it_still_saves_safely() {
        let dir = sandbox("no-temp-beside");
        let name = format!("{}.txt", "n".repeat(240));
        let f = dir.join(&name);
        std::fs::write(&f, "old").unwrap();
        let beside = dir.join(format!(".{name}.stillpad-{}.tmp", std::process::id()));
        assert!(std::fs::File::create(&beside).is_err(), "this folder took the temporary file, so the test shows nothing");
        let mut doc = Doc::open(&f, 1).unwrap();
        doc.text = "new".into();
        assert!(doc.write(f.clone(), false).is_ok());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new");
        assert!(!doc.dirty() && !doc.changed_on_disk());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "something was left beside the file");
        assert!(!std::fs::read_dir(dir.join("data")).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("saving-")));
    }

    #[cfg(windows)]
    #[test]
    fn a_write_that_fails_part_way_leaves_the_text_in_a_safety_copy() {
        let dir = sandbox("in-place-fails");
        let a = dir.join("a.txt");
        std::fs::write(&a, "old").unwrap();
        std::fs::hard_link(&a, dir.join("b.txt")).unwrap();
        let mut doc = Doc::open(&a, 1).unwrap();
        doc.text = "new text".into();
        let holder = std::fs::OpenOptions::new().read(true).write(true).open(&a).unwrap();
        holder.lock().unwrap();
        let Err(WriteError::Failed(message)) = doc.write(a.clone(), false) else {
            panic!("the save should have failed");
        };
        holder.unlock().unwrap();
        let copy = std::fs::read_dir(dir.join("data"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.file_name().unwrap().to_string_lossy().starts_with("saving-"))
            .expect("a safety copy in the data folder");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "new text");
        assert!(message.contains(&copy.display().to_string()), "{message}");
        assert!(doc.dirty(), "still unsaved after a failed save");
        assert!(doc.changed_on_disk(), "the half-written file should not be trusted");
        assert!(doc.write(a.clone(), false).is_ok());
        assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "new text");
        assert!(!copy.exists(), "the safety copy should go once the save has worked");
    }

    #[cfg(windows)]
    #[test]
    fn a_temporary_file_that_cannot_be_written_leaves_the_file_alone() {
        let dir = sandbox("temp-write-fails");
        let f = dir.join("a.txt");
        std::fs::write(&f, "old").unwrap();
        let tmp = dir.join(format!(".a.txt.stillpad-{}.tmp", std::process::id()));
        let holder = std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&tmp).unwrap();
        holder.lock().unwrap();
        let result = write_file(&f, b"new");
        drop(holder);
        assert!(result.is_err(), "the temporary file could not be written, so the save should fail");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "old", "the file was touched although its temporary copy failed");
        assert!(leftovers(&dir).is_empty(), "temporary files left: {:?}", leftovers(&dir));
    }

    #[cfg(windows)]
    #[test]
    fn a_hidden_file_with_two_names_saves_in_place_and_stays_hidden() {
        use std::io::Write;
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        let dir = sandbox("hidden-linked");
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        std::fs::OpenOptions::new().write(true).create_new(true).attributes(0x2).open(&a).unwrap().write_all(b"old").unwrap();
        std::fs::hard_link(&a, &b).unwrap();
        assert!(write_file(&a, b"new").is_ok());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "new", "the other name kept the old text");
        assert!(std::fs::metadata(&a).unwrap().file_attributes() & 0x2 != 0, "lost the hidden attribute");
        assert!(leftovers(&dir).is_empty());
        let long = dir.join(format!("{}.txt", "h".repeat(240)));
        std::fs::OpenOptions::new().write(true).create_new(true).attributes(0x2).open(&long).unwrap().write_all(b"old").unwrap();
        assert!(write_file(&long, b"new").is_ok());
        assert_eq!(std::fs::read_to_string(&long).unwrap(), "new");
        assert!(std::fs::metadata(&long).unwrap().file_attributes() & 0x2 != 0, "lost the hidden attribute");
    }

    #[cfg(windows)]
    #[test]
    fn a_file_name_that_is_not_unicode_is_kept_exactly() {
        use std::os::windows::ffi::OsStringExt;
        let dir = sandbox("odd-name");
        let f = dir.join(std::ffi::OsString::from_wide(&[0x6F, 0x64, 0x64, 0xD800, 0x2E, 0x74, 0x78, 0x74]));
        std::fs::write(&f, "on disk").unwrap();
        assert!(f.to_str().is_none());
        assert_eq!(path_from_bytes(&path_to_bytes(&f)), f);
        assert_eq!(read_handover(&handover_message("t", std::slice::from_ref(&f)), "t").unwrap(), vec![f.clone()]);
        let mut edited = Doc::open(&f, 1).unwrap();
        edited.text = "on disk, edited".into();
        save_session(&[edited], 0).unwrap();
        assert_eq!(kept(), vec![(Some(f.clone()), "on disk, edited".to_owned(), true)]);
        save_session(&[Doc::open(&f, 1).unwrap()], 0).unwrap();
        assert_eq!(kept(), vec![(Some(f.clone()), "on disk".to_owned(), false)]);
        let mut doc = Doc::open(&f, 1).unwrap();
        doc.text = "saved".into();
        assert!(doc.write(f.clone(), false).is_ok());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "saved");
    }

    #[test]
    fn only_one_window_owns_the_tabs_and_later_launches_hand_over() {
        let dir = sandbox("one-window");
        let Instance::Primary(lock, Some((listener, token))) = claim_instance(&[]) else {
            panic!("the first launch should own the tabs and listen");
        };
        let incoming: Incoming = Arc::new(std::sync::Mutex::new(Some(Vec::new())));
        listen(listener, token, incoming.clone(), egui::Context::default());
        let f = dir.join("later.txt");
        assert!(matches!(claim_instance(std::slice::from_ref(&f)), Instance::Forwarded));
        assert_eq!(incoming.lock().unwrap().as_ref().unwrap().clone(), vec![vec![f]]);
        drop(lock);
        assert!(matches!(claim_instance(&[]), Instance::Primary(..)), "a new launch should take over once the first has gone");
    }

    #[test]
    fn a_silent_connection_does_not_hold_up_a_hand_over() {
        let dir = sandbox("stalled-sender");
        let data = dir.join("data");
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::fs::write(data.join("instance"), format!("{port} tok\n")).unwrap();
        let incoming: Incoming = Arc::new(std::sync::Mutex::new(Some(Vec::new())));
        listen(listener, "tok".into(), incoming.clone(), egui::Context::default());
        let silent: Vec<_> = (0..4).map(|_| std::net::TcpStream::connect(("127.0.0.1", port)).unwrap()).collect();
        let started = std::time::Instant::now();
        assert!(forward(&data, &[dir.join("a.txt")]));
        assert!(started.elapsed() < HANDOVER_TIME, "the hand-over waited for the silent connections");
        drop(silent);
    }

    #[test]
    fn a_file_handed_over_opens_and_brings_the_window_up() {
        let dir = sandbox("handover-opens");
        let f = dir.join("later.txt");
        std::fs::write(&f, "from the second launch").unwrap();
        let ctx = egui::Context::default();
        let mut app = app(Vec::new(), true);
        app.incoming.lock().unwrap().as_mut().unwrap().push(vec![f.clone()]);
        let commands = tick(&mut app, &ctx, false, false);
        assert_eq!(texts(&app), vec!["from the second launch"]);
        assert!(commands.contains(&ViewportCommand::Minimized(false)) && commands.contains(&ViewportCommand::Focus));
        assert_eq!(kept(), vec![(Some(f), "from the second launch".to_owned(), false)]);
    }

    #[test]
    fn a_file_handed_over_at_the_last_moment_is_kept_with_the_tabs() {
        let dir = sandbox("handover-at-close");
        let f = dir.join("late.txt");
        std::fs::write(&f, "arrived while closing").unwrap();
        let mut app = app(Vec::new(), true);
        app.docs[0].text = "unsaved".into();
        app.incoming.lock().unwrap().as_mut().unwrap().push(vec![f.clone()]);
        app.keep_before_exit().unwrap();
        assert!(app.incoming.lock().unwrap().is_none(), "later launches must hear busy from now on");
        assert_eq!(kept(), vec![(None, "unsaved".to_owned(), true), (Some(f), "arrived while closing".to_owned(), false)]);
    }

    #[test]
    fn a_window_that_could_not_read_the_kept_tabs_never_replaces_them() {
        sandbox("session-in-the-way");
        std::fs::create_dir(session_path()).unwrap();
        std::fs::write(session_path().join("marker"), "still here").unwrap();
        let ctx = egui::Context::default();
        let mut app = app(Vec::new(), true);
        assert!(!app.use_session);
        assert!(app.errors.iter().any(|e| e.contains("won't keep your tabs")));
        app.errors.clear();
        app.docs[0].text = "typed anyway".into();
        app.touch();
        tick(&mut app, &ctx, true, false);
        tick(&mut app, &ctx, false, false);
        assert!(tick(&mut app, &ctx, true, true).contains(&ViewportCommand::CancelClose), "it closed with text it could not keep");
        app.leaving();
        assert_eq!(std::fs::read_to_string(session_path().join("marker")).unwrap(), "still here");
        assert_eq!(recovered(), vec!["typed anyway"]);
    }

    #[test]
    fn crash_copies_follow_the_unsaved_tabs_one_file_each() {
        let dir = sandbox("crash-copies");
        let mut app = app(Vec::new(), false);
        app.docs[0].text = "first untitled".into();
        app.new_tab();
        app.docs[1].text = "second untitled".into();
        app.keep_session(&egui::Context::default());
        assert_eq!(recovered(), vec!["first untitled", "second untitled"], "the timer kept no crash copies");
        assert!(!app.session_changed);
        assert!(app.write_doc(0, dir.join("first.txt"), SaveHow::Manual, false));
        app.flush_session();
        assert_eq!(recovered(), vec!["second untitled"]);
        app.docs[1].text.push_str(", longer now");
        app.touch();
        app.flush_session();
        assert_eq!(recovered(), vec!["second untitled, longer now"]);
    }

    #[test]
    fn marks_alone_round_trip_and_broken_unicode_is_refused() {
        let dir = sandbox("encoding-edges");
        round_trip(&dir, "bom-only", &[0xEF, 0xBB, 0xBF], Encoding::Utf8Bom);
        round_trip(&dir, "utf16le-mark-only", &[0xFF, 0xFE], Encoding::Utf16Le);
        round_trip(&dir, "utf16be-mark-only", &[0xFE, 0xFF], Encoding::Utf16Be);
        let refused = |name: &str, bytes: &[u8]| {
            let f = dir.join(name);
            std::fs::write(&f, bytes).unwrap();
            assert!(Doc::open(&f, 1).is_err(), "{name} was opened");
        };
        refused("bom-then-not-utf8.txt", &[0xEF, 0xBB, 0xBF, 0xE9, 0x41]);
        refused("utf16-lone-surrogate.txt", &[0xFF, 0xFE, 0x00, 0xD8, 0x41, 0x00]);
        refused("utf16-no-mark.txt", &[0x41, 0x00, 0x42, 0x00]);
        refused("nul-in-the-middle.txt", b"abc\0def");
    }

    #[test]
    #[should_panic(expected = "sandbox")]
    fn a_test_without_a_sandbox_cannot_reach_the_data_folder() {
        DATA.with(|d| *d.borrow_mut() = None);
        let _ = data_dir();
    }

    #[test]
    fn closing_the_last_tab_of_a_window_without_a_session_leaves_no_crash_copy() {
        sandbox("alone-last-tab");
        let mut app = app(Vec::new(), false);
        app.settings.close_with_last_tab = true;
        app.docs[0].text = "typed, then thrown away".into();
        app.touch();
        app.flush_session();
        assert_eq!(recovered(), vec!["typed, then thrown away"]);
        app.remove_tab(0);
        assert!(app.quit);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, true, true);
        app.leaving();
        assert!(recovered().is_empty(), "text the user threw away was left in Recovered");
    }

    #[test]
    fn a_deleted_file_dated_before_1970_is_still_noticed() {
        let dir = sandbox("old-date-gone");
        let f = dir.join("old.txt");
        std::fs::write(&f, "old but precious").unwrap();
        let long_ago = std::time::UNIX_EPOCH - std::time::Duration::from_secs(86_400 * 365);
        std::fs::OpenOptions::new().write(true).open(&f).unwrap().set_modified(long_ago).unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        std::fs::remove_file(&f).unwrap();
        doc.check_gone();
        assert!(doc.dirty(), "the only copy is on screen but the tab counts as saved");
    }

    #[test]
    fn a_changed_file_dated_before_1970_is_still_noticed() {
        let dir = sandbox("old-date-changed");
        let f = dir.join("old.txt");
        std::fs::write(&f, "old").unwrap();
        let long_ago = std::time::UNIX_EPOCH - std::time::Duration::from_secs(86_400 * 365);
        std::fs::OpenOptions::new().write(true).open(&f).unwrap().set_modified(long_ago).unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        doc.text = "mine".into();
        std::fs::write(&f, "theirs, newer").unwrap();
        assert!(doc.changed_on_disk(), "saving would write over the other program's change without asking");
    }

    #[test]
    fn a_restored_unsaved_tab_notices_a_change_of_line_endings() {
        let dir = sandbox("restored-eol");
        let f = dir.join("a.txt");
        std::fs::write(&f, "a\r\nb").unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        doc.text.push_str("\nc");
        save_session(&[doc], 0).unwrap();
        let mut next = 0;
        let (mut docs, _, _) = load_session(&mut next).unwrap().unwrap();
        changed_elsewhere(&f, b"a\nb");
        assert!(docs[0].changed_on_disk(), "the other program's line endings would be undone without asking");
    }

    #[test]
    fn falling_back_to_the_older_copy_of_the_tabs_is_said() {
        sandbox("fallback-said");
        let mut a = Doc::new(1);
        a.text = "older".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        a.text = "newest".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        std::fs::write(session_path(), "rubbish").unwrap();
        let app = app(Vec::new(), true);
        assert_eq!(texts(&app), vec!["older"]);
        assert!(app.errors.iter().any(|e| e.contains("unreadable")), "older tabs came back with no word about it: {:?}", app.errors);
    }

    #[test]
    fn every_unreadable_copy_of_the_tabs_is_kept() {
        sandbox("unreadable-twice");
        let mut next = 0;
        std::fs::write(session_path(), "first damaged copy").unwrap();
        assert!(load_session(&mut next).is_err());
        std::fs::write(session_path(), "second damaged copy").unwrap();
        assert!(load_session(&mut next).is_err());
        let all: Vec<String> = std::fs::read_dir(data_dir()).unwrap().map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap()).collect();
        assert!(all.contains(&"second damaged copy".to_owned()), "{all:?}");
        assert!(all.contains(&"first damaged copy".to_owned()), "the first unreadable copy was replaced: {all:?}");
    }

    #[test]
    fn a_0_3_0_tab_keeps_its_files_byte_order_mark() {
        let dir = sandbox("old-encoding-bom");
        let f = dir.join("bom.txt");
        std::fs::write(&f, [&[0xEF, 0xBB, 0xBF][..], b"hello\r\n"].concat()).unwrap();
        let field = |n: &str, v: &str| format!("{n} {}\n{v}\n", v.len());
        let old = format!(
            "stillpad-session 1\n{}{}{}{}{}",
            field("active", "0"),
            field("tab", ""),
            field("path", &f.to_string_lossy()),
            field("crlf", "1"),
            field("text", "hello\nmore")
        );
        std::fs::write(session_path(), old).unwrap();
        let mut next = 0;
        let (mut docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert!(docs[0].write(f.clone(), false).is_ok());
        assert_eq!(std::fs::read(&f).unwrap(), [&[0xEF, 0xBB, 0xBF][..], b"hello\r\nmore"].concat());
    }

    #[test]
    fn a_0_3_0_tab_on_an_ansi_file_asks_before_becoming_utf8() {
        let dir = sandbox("old-encoding-ansi");
        let f = dir.join("ansi.txt");
        std::fs::write(&f, b"caf\xE9").unwrap();
        let field = |n: &str, v: &str| format!("{n} {}\n{v}\n", v.len());
        let old = format!(
            "stillpad-session 1\n{}{}{}{}{}",
            field("active", "0"),
            field("tab", ""),
            field("path", &f.to_string_lossy()),
            field("crlf", "1"),
            field("text", "caf\u{FFFD} more")
        );
        std::fs::write(session_path(), old).unwrap();
        let mut next = 0;
        let (mut docs, _, _) = load_session(&mut next).unwrap().unwrap();
        assert!(matches!(docs[0].write(f.clone(), false), Err(WriteError::NeedsUtf8)), "the file was rewritten as UTF-8 without asking");
        assert_eq!(std::fs::read(&f).unwrap(), b"caf\xE9");
    }

    #[cfg(windows)]
    #[test]
    fn a_backup_held_by_another_program_does_not_stop_the_tabs_being_kept() {
        use std::os::windows::fs::OpenOptionsExt;
        sandbox("backup-held");
        let mut a = Doc::new(1);
        a.text = "first".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(session_path().with_extension("bak")).unwrap();
        a.text = "second".into();
        let result = save_session(std::slice::from_ref(&a), 0);
        drop(held);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(kept()[0].1, "second");
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_gets_the_usual_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = sandbox("unix-new-file");
        let usual = dir.join("made-the-usual-way.txt");
        std::fs::write(&usual, "x").unwrap();
        let f = dir.join("new.txt");
        assert!(write_file(&f, b"fresh").is_ok());
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&f), mode(&usual), "a new file should be readable by whoever can read any other new file");
    }

    #[cfg(unix)]
    #[test]
    fn saving_keeps_a_files_permissions_and_private_files_stay_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = sandbox("unix-modes");
        let f = dir.join("shared.txt");
        std::fs::write(&f, "old").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o640)).unwrap();
        assert!(write_file(&f, b"new").is_ok());
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&f), 0o640);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new");
        let mut a = Doc::new(1);
        a.text = "unsaved and private".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        assert_eq!(mode(&session_path()) & 0o077, 0, "other users can read the kept tabs");
        assert_eq!(mode(&session_path().with_extension("bak")) & 0o077, 0, "other users can read the backup of the kept tabs");
        recover(std::slice::from_ref(&a)).unwrap();
        let copy = std::fs::read_dir(recovered_dir()).unwrap().next().unwrap().unwrap().path();
        assert_eq!(mode(&copy) & 0o077, 0, "other users can read the crash copy");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_name_that_is_not_utf8_is_kept_exactly() {
        use std::os::unix::ffi::OsStrExt;
        let dir = sandbox("odd-name-unix");
        let f = dir.join(std::ffi::OsStr::from_bytes(b"odd\xFF\nname.txt"));
        std::fs::write(&f, "on disk").unwrap();
        assert!(f.to_str().is_none());
        assert_eq!(path_from_bytes(&path_to_bytes(&f)), f);
        assert_eq!(read_handover(&handover_message("t", std::slice::from_ref(&f)), "t").unwrap(), vec![f.clone()]);
        let mut edited = Doc::open(&f, 1).unwrap();
        edited.text = "on disk, edited".into();
        save_session(&[edited], 0).unwrap();
        assert_eq!(kept(), vec![(Some(f.clone()), "on disk, edited".to_owned(), true)]);
        let mut doc = Doc::open(&f, 1).unwrap();
        doc.text = "saved".into();
        assert!(doc.write(f.clone(), false).is_ok());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "saved");
    }

    struct Screen {
        ctx: egui::Context,
        time: f64,
    }

    fn command() -> Modifiers {
        if cfg!(target_os = "macos") { Modifiers::MAC_CMD | Modifiers::COMMAND } else { Modifiers::CTRL | Modifiers::COMMAND }
    }

    impl Screen {
        fn new(app: &mut Stillpad) -> Self {
            app.settings.update_asked = true;
            let mut screen = Self { ctx: egui::Context::default(), time: 0.0 };
            screen.show(app, Vec::new(), Modifiers::NONE);
            screen.show(app, Vec::new(), Modifiers::NONE);
            screen
        }

        fn show(&mut self, app: &mut Stillpad, events: Vec<egui::Event>, modifiers: Modifiers) {
            self.output(app, events, modifiers);
        }

        fn output(&mut self, app: &mut Stillpad, events: Vec<egui::Event>, modifiers: Modifiers) -> egui::PlatformOutput {
            self.time += 0.1;
            let mut raw = window_state(true, false);
            raw.time = Some(self.time);
            raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0)));
            raw.events = std::iter::once(egui::Event::ModifiersChanged(modifiers)).chain(events).collect();
            let mut frame = eframe::Frame::_new_kittest();
            let mut out = self.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
            let platform = std::mem::take(&mut out.platform_output);
            out.drop_without_applying_deltas();
            platform
        }

        fn settle(&mut self, app: &mut Stillpad) {
            for _ in 0..6 {
                self.show(app, Vec::new(), Modifiers::NONE);
            }
        }

        fn click(&mut self, app: &mut Stillpad, x: f32, y: f32) {
            let pos = egui::pos2(x, y);
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.show(app, vec![egui::Event::PointerMoved(pos)], Modifiers::NONE);
            self.show(app, vec![button(true)], Modifiers::NONE);
            self.show(app, vec![button(false)], Modifiers::NONE);
            self.show(app, Vec::new(), Modifiers::NONE);
        }

        fn press(&mut self, app: &mut Stillpad, modifiers: Modifiers, key: Key) {
            let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
            self.show(app, vec![event(true)], modifiers);
            self.show(app, vec![event(false)], modifiers);
            self.show(app, Vec::new(), Modifiers::NONE);
        }

        fn pick(&mut self, app: &mut Stillpad, want: &str) -> bool {
            for y in (40..240).step_by(4) {
                let tabs = app.docs.len();
                let active = app.active;
                let was_unsaved = app.docs[active].dirty();
                self.click(app, 500.0, 300.0);
                self.click(app, 20.0, 20.0);
                self.click(app, 60.0, y as f32);
                let got = if app.docs.len() > tabs {
                    "new"
                } else if matches!(app.pending, Some(FileAction::Open)) {
                    "open"
                } else if matches!(app.pending, Some(FileAction::SaveAs { close_after: false, .. })) {
                    "save as"
                } else if was_unsaved && !app.docs[active].dirty() {
                    "save"
                } else {
                    ""
                };
                if got == want {
                    return true;
                }
                if got == "new" {
                    app.remove_tab(tabs);
                    app.active = active;
                }
                app.pending = None;
            }
            false
        }

        fn focus(&self) -> Option<egui::Id> {
            self.ctx.memory(|m| m.focused())
        }
    }

    fn editor_of(app: &Stillpad) -> Option<egui::Id> {
        Some(egui::Id::unique(("editor", app.docs[app.active].id)))
    }

    #[test]
    fn the_stones_menu_runs_new_open_save_and_save_as() {
        let dir = sandbox("menu-items");
        let f = dir.join("a.txt");
        std::fs::write(&f, "on disk").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        let id = app.docs[0].id;

        assert!(screen.pick(&mut app, "new"), "New tab was not found in the menu");
        assert_eq!(texts(&app), vec!["on disk", ""]);
        assert_eq!(app.active, 1);
        app.remove_tab(1);

        assert!(screen.pick(&mut app, "open"), "Open was not found in the menu");
        assert_eq!(app.docs.len(), 1, "Open was reached through another item");
        app.pending = None;

        app.docs[0].text = "typed, then saved from the menu".into();
        assert!(screen.pick(&mut app, "save"), "Save was not found in the menu");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "typed, then saved from the menu");
        assert!(app.pending.is_none() && app.docs.len() == 1);
        assert_eq!(kept(), vec![(Some(f.clone()), "typed, then saved from the menu".to_owned(), false)]);

        app.docs[0].text = "typed again".into();
        assert!(screen.pick(&mut app, "save as"), "Save as was not found in the menu");
        assert!(matches!(app.pending, Some(FileAction::SaveAs { id: asked, close_after: false }) if asked == id));
        assert_eq!(texts(&app), vec!["typed again"]);
    }

    #[test]
    fn the_menus_save_asks_for_a_name_when_the_tab_has_none() {
        sandbox("menu-save-untitled");
        let mut app = app(Vec::new(), true);
        let mut screen = Screen::new(&mut app);
        let id = app.docs[0].id;
        app.docs[0].text = "no file yet".into();
        app.touch();
        app.session_saved_at = app.now() + 3600.0;
        assert!(screen.pick(&mut app, "save as"));
        assert!(matches!(app.pending, Some(FileAction::SaveAs { id: asked, close_after: false }) if asked == id));
        assert_eq!(kept(), vec![(None, "no file yet".to_owned(), true)], "the tabs were not kept before the Save box");
    }

    #[test]
    fn every_shortcut_in_the_readme_does_its_job() {
        let dir = sandbox("shortcuts");
        let f = dir.join("a.txt");
        std::fs::write(&f, "on disk").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        let shift = command() | Modifiers::SHIFT;

        screen.press(&mut app, command(), Key::N);
        screen.press(&mut app, command(), Key::T);
        assert_eq!(texts(&app), vec!["on disk", "", ""]);
        assert_eq!(app.active, 2);
        screen.press(&mut app, Modifiers::CTRL, Key::Tab);
        assert_eq!(app.active, 0, "Ctrl+Tab is next tab on every system, Mac included");
        screen.press(&mut app, Modifiers::CTRL | Modifiers::SHIFT, Key::Tab);
        assert_eq!(app.active, 2);
        if cfg!(target_os = "macos") {
            screen.press(&mut app, command(), Key::Tab);
            screen.press(&mut app, command() | Modifiers::SHIFT, Key::Tab);
            assert_eq!(app.active, 2, "Cmd+Tab belongs to macOS");
            assert_eq!(texts(&app), vec!["on disk", "", ""], "Cmd+Tab typed into the text");
        }
        screen.press(&mut app, command(), Key::W);
        screen.press(&mut app, command(), Key::W);
        assert_eq!(texts(&app), vec!["on disk"]);

        app.docs[0].text = "edited".into();
        screen.press(&mut app, shift, Key::S);
        assert!(matches!(app.pending, Some(FileAction::SaveAs { close_after: false, .. })), "Ctrl+Shift+S should ask for a name");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "on disk", "Ctrl+Shift+S saved over the file like Ctrl+S");
        app.pending = None;
        screen.press(&mut app, command(), Key::S);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "edited");
        assert!(app.pending.is_none());
        screen.press(&mut app, command(), Key::O);
        assert!(matches!(app.pending, Some(FileAction::Open)));
        app.pending = None;

        screen.press(&mut app, command(), Key::Plus);
        screen.press(&mut app, command(), Key::Equals);
        assert_eq!(app.settings.font_size, EDITOR_FONT_SIZE + 2);
        screen.press(&mut app, command(), Key::Minus);
        assert_eq!(app.settings.font_size, EDITOR_FONT_SIZE + 1);
        assert_eq!(Settings::load().font_size, EDITOR_FONT_SIZE + 1, "the new size was not saved");
        screen.press(&mut app, command(), Key::Num0);
        assert_eq!(app.settings.font_size, EDITOR_FONT_SIZE);

        app.docs[0].text = "edited again".into();
        screen.press(&mut app, command(), Key::W);
        assert_eq!(app.asking, Some(app.docs[0].id), "closing an unsaved tab should ask first");
        screen.press(&mut app, command(), Key::N);
        screen.press(&mut app, command(), Key::S);
        assert_eq!(app.docs.len(), 1, "a shortcut worked behind a question");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "edited");
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        assert!(app.asking.is_none());
        assert_eq!(texts(&app), vec!["edited again"]);
    }

    #[test]
    fn typing_is_kept_before_an_open_or_save_box_shows() {
        sandbox("flush-before-box");
        let mut app = app(Vec::new(), true);
        let mut screen = Screen::new(&mut app);
        app.docs[0].text = "typed a moment ago".into();
        app.touch();
        app.session_saved_at = app.now() + 3600.0;
        screen.show(&mut app, Vec::new(), Modifiers::NONE);
        assert_eq!(kept(), vec![(None, String::new(), false)], "kept before the timer was due");
        screen.press(&mut app, command(), Key::O);
        assert!(matches!(app.pending, Some(FileAction::Open)));
        assert_eq!(kept(), vec![(None, "typed a moment ago".to_owned(), true)], "the tabs were not kept before the Open box");
    }

    #[test]
    fn enter_and_escape_answer_a_question_without_typing_into_the_text() {
        let dir = sandbox("keys-in-dialogs");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        assert_eq!(screen.focus(), editor_of(&app), "the text should have the keyboard at the start");
        app.new_tab();
        app.active = 0;
        app.docs[0].text = "mine".into();

        app.say("something to read".to_owned());
        screen.settle(&mut app);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        assert!(app.errors.is_empty(), "Enter should close a message");
        app.say("something else to read".to_owned());
        screen.settle(&mut app);
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        assert!(app.errors.is_empty(), "Escape should close a message");

        screen.press(&mut app, command(), Key::W);
        assert_eq!(app.asking, Some(app.docs[0].id));
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        assert!(app.asking.is_none());
        assert_eq!(app.docs.len(), 2, "Escape should cancel the close");
        assert_eq!(texts(&app), vec!["mine", ""], "a key that answered a message was typed into the text");

        screen.press(&mut app, command(), Key::W);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "mine", "Enter should save exactly what was in the tab");
        assert_eq!(texts(&app), vec![""], "Enter should save and close the tab");
        assert_eq!(screen.focus(), editor_of(&app), "the keyboard should be back in the text");
    }

    #[test]
    fn overwrite_after_close_and_save_writes_the_file_and_closes_the_tab() {
        let dir = sandbox("close-conflict-overwrite");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        let id = app.docs[0].id;
        app.new_tab();
        app.docs[1].text = "another tab".into();
        app.docs[0].text = "mine".into();
        changed_elsewhere(&f, b"two");

        app.request_close_tab(0);
        screen.settle(&mut app);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        assert_eq!(app.conflict, Some(id), "saving over another program's change should ask");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        screen.settle(&mut app);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        assert_eq!(app.conflict, Some(id), "Enter must not choose Overwrite");
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        assert!(app.conflict.is_none() && !app.conflict_close);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        assert_eq!(texts(&app), vec!["mine", "another tab"], "Cancel should keep the tab and its text");

        app.request_close_tab(0);
        screen.settle(&mut app);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        assert_eq!(app.conflict, Some(id));
        for y in (250..450).step_by(6) {
            if app.conflict.is_some() {
                screen.click(&mut app, 518.0, y as f32);
            }
        }
        assert!(app.conflict.is_none(), "the Overwrite button was not found");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "mine");
        assert_eq!(texts(&app), vec!["another tab"], "Overwrite after Close, Save should close the tab");
        assert_eq!(kept(), vec![(None, "another tab".to_owned(), true)]);
    }

    #[test]
    fn tidying_at_start_never_touches_the_kept_tabs_or_the_settings() {
        sandbox("tidy-keeps");
        let data = data_dir();
        let mut a = Doc::new(1);
        a.text = "older".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        a.text = "newest".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        std::fs::write(data.join("session.unreadable"), "a damaged copy").unwrap();
        std::fs::write(data.join("instance"), "1 token\n").unwrap();
        std::fs::write(data.join("instance.lock"), "").unwrap();
        std::fs::write(Settings::path(), "scheme=nord\n").unwrap();
        let names = ["session", "session.bak", "session.unreadable", "instance", "instance.lock", "settings"];
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
        for name in names {
            std::fs::OpenOptions::new().write(true).open(data.join(name)).unwrap().set_modified(long_ago).unwrap();
        }
        let before: Vec<Vec<u8>> = names.iter().map(|n| std::fs::read(data.join(n)).unwrap()).collect();
        let app = app(Vec::new(), true);
        assert_eq!(texts(&app), vec!["newest"]);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        let after: Vec<Vec<u8>> = names.iter().map(|n| std::fs::read(data.join(n)).unwrap_or_default()).collect();
        assert_eq!(after, before, "tidying changed a file it should leave alone");
        assert!(recovered().is_empty());
    }

    #[test]
    fn a_window_without_a_session_leaves_the_main_windows_leftovers_alone() {
        sandbox("tidy-alone");
        let data = data_dir();
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        for name in ["session.tmp999", "saving-999-0.tmp"] {
            std::fs::write(data.join(name), "not this window's").unwrap();
            std::fs::OpenOptions::new().write(true).open(data.join(name)).unwrap().set_modified(long_ago).unwrap();
        }
        let app = app(Vec::new(), false);
        assert!(data.join("session.tmp999").exists() && data.join("saving-999-0.tmp").exists());
        assert!(recovered().is_empty() && app.errors.is_empty());
    }

    #[test]
    fn a_second_interrupted_save_does_not_replace_the_first() {
        sandbox("tidy-twice");
        let data = data_dir();
        std::fs::create_dir_all(recovered_dir()).unwrap();
        std::fs::write(recovered_dir().join("interrupted saving-999-0.txt"), "from an earlier stop").unwrap();
        std::fs::write(data.join("saving-999-0.tmp"), [0xFF, 0xFE, 0x41, 0x00]).unwrap();
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        std::fs::OpenOptions::new().write(true).open(data.join("saving-999-0.tmp")).unwrap().set_modified(long_ago).unwrap();
        app(Vec::new(), true);
        let mut all: Vec<Vec<u8>> = std::fs::read_dir(recovered_dir()).unwrap().map(|e| std::fs::read(e.unwrap().path()).unwrap()).collect();
        all.sort();
        assert_eq!(all, vec![b"from an earlier stop".to_vec(), vec![0xFF, 0xFE, 0x41, 0x00]]);
        let moved = recovered_dir().join("interrupted saving-999-0 (2).txt");
        assert_eq!(Doc::open(&moved, 1).unwrap().text, "A", "the moved copy should open as the text it holds");
    }

    #[test]
    fn a_saved_tab_follows_its_file_without_focus() {
        let dir = sandbox("follow");
        let f = dir.join("log.txt");
        std::fs::write(&f, "one").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        changed_elsewhere(&f, b"one\ntwo");
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "one", "the file was read again before the wait was over");
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "one\ntwo", "a tab with nothing unsaved should show the file as it is now");
        assert!(!app.docs[0].dirty());
        assert!(!app.docs[0].changed_on_disk());
    }

    #[test]
    fn unsaved_changes_are_never_replaced_by_the_file() {
        let dir = sandbox("follow-dirty");
        let f = dir.join("notes.txt");
        std::fs::write(&f, "start").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        app.docs[0].text = "my edit".into();
        changed_elsewhere(&f, b"their edit");
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        app.reload_changed();
        assert_eq!(app.docs[0].text, "my edit", "unsaved text was replaced");
        assert!(app.docs[0].changed_on_disk(), "saving should still ask first");
    }

    #[test]
    fn a_file_that_stops_being_text_is_left_alone_until_it_changes_again() {
        let dir = sandbox("follow-binary");
        let f = dir.join("a.txt");
        std::fs::write(&f, "text").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        let before = std::fs::metadata(&f).unwrap().modified().unwrap();
        std::fs::write(&f, b"bin\0ary").unwrap();
        std::fs::OpenOptions::new().write(true).open(&f).unwrap().set_modified(before + std::time::Duration::from_secs(5)).unwrap();
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "text");
        assert!(app.docs[0].unreadable_at.is_some(), "a file that can't be opened should be remembered, not read every second");
        assert!(app.docs[0].changed_on_disk(), "saving over it should still ask");
        std::fs::write(&f, "text again").unwrap();
        std::fs::OpenOptions::new().write(true).open(&f).unwrap().set_modified(before + std::time::Duration::from_secs(10)).unwrap();
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "text again");
    }

    fn place_tick(app: &mut Stillpad, ctx: &egui::Context, x: f32, y: f32, closing: bool) {
        let mut raw = window_state(true, closing);
        let info = raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
        let rect = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(800.0, 600.0));
        info.outer_rect = Some(rect);
        info.inner_rect = Some(rect);
        info.native_pixels_per_point = Some(1.0);
        info.maximized = Some(false);
        info.minimized = Some(false);
        let mut frame = eframe::Frame::_new_kittest();
        let _ = ctx.run_logic(&raw, |ctx| eframe::App::logic(app, ctx, &mut frame));
    }

    #[test]
    fn a_move_just_before_closing_is_kept() {
        sandbox("place-close");
        let mut app = app(Vec::new(), true);
        let ctx = egui::Context::default();
        place_tick(&mut app, &ctx, 100.0, 100.0, false);
        place_tick(&mut app, &ctx, 300.0, 200.0, true);
        assert!(app.allow_close);
        assert_eq!(Settings::load().window.map(|p| (p.x, p.y)), Some((300, 200)), "a move seen only in the closing frame was lost");
    }

    #[test]
    fn closing_the_last_tab_keeps_the_window_place() {
        sandbox("place-last-tab");
        let mut app = app(Vec::new(), true);
        app.settings.close_with_last_tab = true;
        let ctx = egui::Context::default();
        place_tick(&mut app, &ctx, 100.0, 100.0, false);
        place_tick(&mut app, &ctx, -900.0, 50.0, false);
        app.request_close_tab(0);
        assert!(app.quit);
        assert_eq!(Settings::load().window.map(|p| (p.x, p.y)), Some((-900, 50)), "the place wasn't saved before closing");
    }

    #[test]
    fn the_window_place_is_saved_and_bad_values_are_ignored() {
        sandbox("window-place");
        assert!(Settings::load().window.is_none());
        let mut s = Settings::default();
        s.window = Some(Place { x: -1910, y: 40, width: 1200.0, height: 800.0, scale: 1.5 });
        s.maximized = true;
        s.save().unwrap();
        let back = Settings::load();
        assert_eq!(back.window, s.window);
        assert!(back.maximized);
        assert!(Place::parse("1,2,3").is_none());
        assert!(Place::parse("1,2,800,600,NaN").is_none());
        assert!(Place::parse("1,2,inf,600,1").is_none());
        assert_eq!(Place::parse("1,2,10,99999,1").map(|p| (p.width, p.height)), Some((MIN_WIDTH, MAX_WINDOW_SIZE)));
    }

    #[test]
    fn the_check_for_deleted_files_waits_its_turn() {
        let dir = sandbox("gone-timer");
        let f = dir.join("a.txt");
        std::fs::write(&f, "only copy").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        std::fs::remove_file(&f).unwrap();
        tick(&mut app, &ctx, false, false);
        assert!(!app.docs[0].gone, "every tab's file was looked up again before the wait was over");
        app.files_checked_at = app.now() - FILE_CHECK;
        tick(&mut app, &ctx, false, false);
        assert!(app.docs[0].gone);
        app.allow_close = true;
        app.docs[0].gone = false;
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert!(!app.docs[0].gone, "nothing should change once the close is agreed");
    }

    #[test]
    fn the_check_after_a_save_catches_bytes_that_differ() {
        let dir = sandbox("check-written");
        let f = dir.join("a.txt");
        std::fs::write(&f, "saved").unwrap();
        assert!(check_written(&f, b"saved").is_ok());
        assert!(check_written(&f, b"saved ").is_err(), "a file that differs from what was saved was accepted");
        assert!(check_written(&f, b"").is_err());
        std::fs::write(&f, "").unwrap();
        assert!(check_written(&f, b"").is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn the_check_after_a_save_waits_for_a_program_holding_the_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = sandbox("check-written-held");
        let f = dir.join("a.txt");
        std::fs::write(&f, "saved").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
        assert!(std::fs::read(&f).is_err(), "the file can still be read, so the test shows nothing");
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(held);
        });
        assert!(check_written(&f, b"saved").is_ok(), "a short hold by another program was taken as a failed save");
        release.join().unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn keeping_the_tabs_rides_out_a_short_hold_and_survives_a_long_one() {
        use std::os::windows::fs::OpenOptionsExt;
        sandbox("session-held");
        let hold = || std::fs::OpenOptions::new().read(true).share_mode(1 | 2).open(session_path()).unwrap();
        let mut a = Doc::new(1);
        a.text = "first".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        let held = hold();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(80));
            drop(held);
        });
        a.text = "second".into();
        let result = save_session(std::slice::from_ref(&a), 0);
        release.join().unwrap();
        assert!(result.is_ok(), "a short hold stopped the tabs being kept: {result:?}");
        assert_eq!(kept()[0].1, "second");

        let held = hold();
        a.text = "third".into();
        assert!(save_session(std::slice::from_ref(&a), 0).is_err(), "the file was held the whole time, so this should fail");
        drop(held);
        assert_eq!(kept()[0].1, "second", "a failed write must leave the last good copy");
        let stray: Vec<String> = std::fs::read_dir(data_dir())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("session.tmp"))
            .collect();
        assert!(stray.is_empty(), "{stray:?}");
    }

    #[cfg(windows)]
    #[test]
    fn every_failed_save_keeps_its_own_safety_copy_until_that_file_saves() {
        let dir = sandbox("two-copies");
        let a = dir.join("a.txt");
        std::fs::write(&a, "old").unwrap();
        std::fs::hard_link(&a, dir.join("b.txt")).unwrap();
        let x = dir.join("x.txt");
        std::fs::write(&x, "x old").unwrap();
        std::fs::hard_link(&x, dir.join("y.txt")).unwrap();
        let copies = || {
            let mut all: Vec<String> = std::fs::read_dir(dir.join("data"))
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("saving-"))
                .map(|p| std::fs::read_to_string(p).unwrap())
                .collect();
            all.sort();
            all
        };
        let mut doc = Doc::open(&a, 1).unwrap();
        let holder = std::fs::OpenOptions::new().read(true).write(true).open(&a).unwrap();
        holder.lock().unwrap();
        doc.text = "first try".into();
        let Err(WriteError::Failed(first)) = doc.write(a.clone(), false) else { panic!("the save should have failed") };
        doc.text = "second try".into();
        let Err(WriteError::Failed(second)) = doc.write(a.clone(), false) else { panic!("the save should have failed") };
        holder.unlock().unwrap();
        assert_ne!(first, second, "both messages name the same safety copy");
        assert_eq!(copies(), vec!["first try", "second try"]);
        assert!(write_file(&x, b"x new").is_ok());
        assert_eq!(copies(), vec!["first try", "second try"], "a good save of another file removed these copies");
        assert!(doc.write(a.clone(), false).is_ok());
        assert!(copies().is_empty(), "{:?}", copies());
        assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "second try");
    }

    #[test]
    fn an_unknown_theme_name_falls_back_without_touching_other_settings() {
        sandbox("theme-unknown");
        std::fs::write(Settings::path(), "scheme=from-a-newer-version\nfont_size=22\nauto_save=on\n").unwrap();
        let s = Settings::load();
        assert!(s.scheme == Scheme::Everforest);
        assert!(s.font_size == 22 && s.auto_save);
        std::fs::write(Settings::path(), "").unwrap();
        assert!(Settings::load().scheme == Scheme::Everforest, "an empty settings file is still an existing user's");
        for (scheme, key, _) in SCHEMES {
            std::fs::write(Settings::path(), format!("scheme={key}\n")).unwrap();
            assert!(Settings::load().scheme == scheme, "{key}");
            Settings::load().save().unwrap();
            assert!(Settings::load().scheme == scheme, "{key} did not survive a save");
        }
    }

    #[test]
    fn the_small_icon_is_averaged_without_dark_edges() {
        let white = [255u8, 255, 255, 255];
        let clear = [0u8, 0, 0, 0];
        let half = shrink_icon(&[white, clear, white, clear].concat(), 2, 2, 1);
        assert_eq!(half.resolution(), [1, 1]);
        assert_eq!(half.pixels().to_vec(), vec![Color32::from_rgba_unmultiplied(255, 255, 255, 128)], "a clear pixel darkened its neighbour");

        let solid: Vec<u8> = [10u8, 200, 30, 255].repeat(7 * 5);
        for size in [1, 2, 3, 7, 26] {
            let small = shrink_icon(&solid, 7, 5, size);
            assert!(small.pixels().iter().all(|p| *p == Color32::from_rgb(10, 200, 30)), "a plain colour changed at size {size}");
        }

        let icon = app_icon();
        let (w, h) = (icon.width as usize, icon.height as usize);
        assert!(w >= 256 && h == w, "the bundled icon did not load");
        let same = shrink_icon(&icon.rgba, w, h, w);
        assert_eq!(same.pixels().to_vec(), egui::ColorImage::from_rgba_unmultiplied([w, h], &icon.rgba).pixels().to_vec(), "the same size should change nothing");
        let mean = |alphas: &mut dyn Iterator<Item = u8>| {
            let all: Vec<f64> = alphas.map(f64::from).collect();
            all.iter().sum::<f64>() / all.len() as f64
        };
        let before = mean(&mut icon.rgba.chunks(4).map(|p| p[3]));
        for size in [26, 33, 39, 52] {
            let small = shrink_icon(&icon.rgba, w, h, size);
            assert_eq!(small.resolution(), [size, size]);
            let after = mean(&mut small.pixels().iter().map(|p| p.a()));
            assert!((before - after).abs() < 1.5, "the icon got lighter or heavier at size {size}: {before} to {after}");
        }
        assert!(shrink_icon(&[], 0, 0, 26).pixels().iter().all(|p| *p == Color32::TRANSPARENT));
    }

    #[test]
    fn the_keyboard_goes_back_to_the_text_after_saving_from_the_menu() {
        let dir = sandbox("menu-focus");
        let f = dir.join("a.txt");
        std::fs::write(&f, "on disk").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        assert_eq!(screen.focus(), editor_of(&app), "the text should have the keyboard at the start");
        app.docs[0].text = "typed".into();
        assert!(screen.pick(&mut app, "save"));
        screen.show(&mut app, Vec::new(), Modifiers::NONE);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "typed");
        assert_eq!(screen.focus(), editor_of(&app), "after Save in the menu, typing goes nowhere until the text is clicked");
    }

    #[cfg(windows)]
    #[test]
    fn an_unreadable_copy_of_the_tabs_that_cannot_be_moved_is_still_kept() {
        use std::os::windows::fs::OpenOptionsExt;
        sandbox("unreadable-held");
        let mut a = Doc::new(1);
        a.text = "older".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        a.text = "newest".into();
        save_session(std::slice::from_ref(&a), 0).unwrap();
        std::fs::write(session_path(), "damaged, with the newest text inside").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(1 | 2).open(session_path()).unwrap();
        let mut note = None;
        let mut next = 0;
        let loaded = load_session_noting(&mut next, &mut note);
        drop(held);
        let docs = loaded.unwrap().unwrap().docs;
        assert_eq!(docs[0].text, "older");
        let named = data_dir().join("session.unreadable");
        assert!(note.unwrap().contains(&named.display().to_string()));
        assert_eq!(
            std::fs::read_to_string(&named).ok().as_deref(),
            Some("damaged, with the newest text inside"),
            "the message names a file that is not there"
        );
    }

    #[test]
    fn a_key_that_answers_a_question_is_never_typed_into_the_text() {
        let dir = sandbox("enter-typed");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        app.new_tab();
        app.active = 0;
        app.docs[0].text = "mine".into();
        screen.settle(&mut app);
        app.request_close_tab(0);
        screen.show(&mut app, Vec::new(), Modifiers::NONE);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "mine", "Enter was typed into the text and then saved");
        assert_eq!(texts(&app), vec![""]);
    }

    #[test]
    fn a_message_that_appears_while_typing_is_not_closed_by_the_next_key() {
        sandbox("message-flash");
        let mut app = app(Vec::new(), true);
        let mut screen = Screen::new(&mut app);
        app.docs[0].text = "typing along".into();
        screen.settle(&mut app);
        app.say("Couldn't keep a copy of your open tabs".to_owned());
        screen.show(&mut app, Vec::new(), Modifiers::NONE);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        assert_eq!(app.errors.len(), 1, "the message was closed before anyone could read it");
        assert_eq!(texts(&app), vec!["typing along"], "the key was typed into the text behind the message");
        app.say("a second message".to_owned());
        screen.settle(&mut app);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        assert_eq!(app.errors, vec!["a second message".to_owned()], "Enter should close a message that has been up for a moment");
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        assert_eq!(app.errors.len(), 1, "one key press closed two messages");
        screen.settle(&mut app);
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        assert!(app.errors.is_empty());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn finding_ignores_case_and_gives_byte_places() {
        assert_eq!(find_matches("Héllo héllo HÉLLO", "héllo", false), vec![(0, 6), (7, 13), (14, 20)]);
        assert_eq!(find_matches("Héllo héllo HÉLLO", "héllo", true), vec![(7, 13)]);
        assert_eq!(find_matches("aaaa", "aa", false), vec![(0, 2), (2, 4)]);
        assert_eq!(find_matches("😀ab ab", "AB", false), vec![(4, 6), (7, 9)]);
        assert_eq!(find_matches("Kelvin \u{212A}elvin", "kelvin", false), vec![(0, 6), (7, 15)]);
        assert_eq!(find_matches("long \u{17F} S s", "s", false).len(), 2);
        assert!(find_matches("😀ab ab", "AB", true).is_empty());
        assert!(find_matches("anything", "", false).is_empty());
        assert!(find_matches("short", "longer than it", false).is_empty());
    }

    fn selection_of(_screen: &Screen, app: &Stillpad) -> Option<(usize, usize)> {
        Some(app.docs[app.active].view.range())
    }

    #[test]
    fn the_find_box_takes_lines_and_grows_but_never_past_the_text() {
        sandbox("find-lines");
        let mut app = app(Vec::new(), true);
        app.docs[0].text = "a one\ntwo b\na ONE\ntwo b".into();
        let mut screen = Screen::new(&mut app);
        screen.press(&mut app, command(), Key::F);
        let size = |screen: &Screen| egui::AreaState::load(&screen.ctx, egui::Id::unique("find-bar")).unwrap().rect();
        screen.settle(&mut app);
        let small = size(&screen);
        screen.show(&mut app, vec![egui::Event::Text("one".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert!((size(&screen).size() - small.size()).length() < 2.0, "a short search shouldn't change the box");
        screen.press(&mut app, command(), Key::Enter);
        screen.show(&mut app, vec![egui::Event::Text("two".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!(app.w.find_text, "one\ntwo");
        assert_eq!(app.w.find_matches, vec![(2, 9), (14, 21)]);
        assert!(size(&screen).height() > small.height() + 10.0, "two lines need a taller box");
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        screen.settle(&mut app);
        assert_eq!((app.w.find_index, app.w.find_text.as_str()), (Some(1), "one\ntwo"), "Enter alone should go to the next match");
        screen.press(&mut app, Modifiers::SHIFT, Key::Enter);
        screen.settle(&mut app);
        assert_eq!((app.w.find_index, app.w.find_text.as_str()), (Some(0), "one\ntwo"));
        app.w.find_text = format!("{}\nshort", "wide ".repeat(10).trim_end());
        screen.settle(&mut app);
        assert!(size(&screen).height() < small.height() + 24.0, "a line was wrapped with room to spare");
        for text in ["wide ".repeat(16), "wide ".repeat(400), "line\n".repeat(300), "x".repeat(FIND_LONGEST)] {
            app.w.find_text = text;
            screen.settle(&mut app);
            screen.settle(&mut app);
            let now = size(&screen);
            assert!(now.width() > small.width() + 50.0 || now.height() > small.height() + 50.0, "it didn't grow: {now:?}");
            assert!(now.width() <= app.w.float_room.x && now.height() <= app.w.float_room.y, "{now:?} is bigger than {:?}", app.w.float_room);
            assert!(now.left() >= 0.0 && now.top() >= TAB_BAR_HEIGHT && now.right() <= 960.0 && now.bottom() <= 640.0, "{now:?} is off the text");
        }
        app.w.find_text = "one".to_owned();
        screen.settle(&mut app);
        assert!((size(&screen).size() - small.size()).length() < 2.0, "it should shrink again");
        assert_eq!(app.docs[0].text, "a one\ntwo b\na ONE\ntwo b", "finding must never change the text");
    }

    #[test]
    fn the_find_box_can_be_dragged_bigger_and_smaller() {
        sandbox("find-drag");
        let mut app = app(Vec::new(), true);
        app.docs[0].text = "one two one".into();
        let mut screen = Screen::new(&mut app);
        screen.press(&mut app, command(), Key::F);
        screen.show(&mut app, vec![egui::Event::Text("one".into())], Modifiers::NONE);
        screen.settle(&mut app);
        let size = |screen: &Screen| egui::AreaState::load(&screen.ctx, egui::Id::unique("find-bar")).unwrap().rect();
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let drag = |screen: &mut Screen, app: &mut Stillpad, from: egui::Pos2, by: Vec2| {
            screen.show(app, vec![egui::Event::PointerMoved(from)], Modifiers::NONE);
            screen.show(app, vec![button(from, true)], Modifiers::NONE);
            for part in 1..=8 {
                screen.show(app, vec![egui::Event::PointerMoved(from + by * (part as f32 / 8.0))], Modifiers::NONE);
            }
            screen.show(app, vec![button(from + by, false)], Modifiers::NONE);
            screen.settle(app);
        };
        let near = |a: f32, b: f32| (a - b).abs() < 2.0;
        let first = size(&screen);
        drag(&mut screen, &mut app, egui::pos2(first.left() + 2.0, first.bottom() - 8.0), Vec2::new(-120.0, -90.0));
        let wide = size(&screen);
        assert!(near(wide.width(), first.width() + 120.0) && near(wide.height(), first.height()), "{first:?} became {wide:?}");
        drag(&mut screen, &mut app, egui::pos2(wide.center().x, wide.top() + 2.0), Vec2::new(-60.0, -100.0));
        let tall = size(&screen);
        assert!(near(tall.width(), wide.width()) && near(tall.height(), wide.height() + 100.0), "{wide:?} became {tall:?}");
        drag(&mut screen, &mut app, tall.min + Vec2::splat(4.0), Vec2::new(40.0, 50.0));
        let both = size(&screen);
        assert!(near(both.width(), tall.width() - 40.0) && near(both.height(), tall.height() - 50.0), "{tall:?} became {both:?}");
        assert!([wide, tall, both].iter().all(|r| near(r.right(), first.right()) && near(r.bottom(), first.bottom())), "the other corner moved");
        assert_eq!(screen.focus(), Some(egui::Id::unique("find-field")), "the keyboard should stay in the find box");
        drag(&mut screen, &mut app, both.min + Vec2::splat(4.0), Vec2::new(-2000.0, -2000.0));
        let most = size(&screen);
        assert!(near(most.width(), app.w.float_room.x - FLOAT_GAP * 2.0) && near(most.height(), app.w.float_room.y - FLOAT_GAP * 2.0), "{most:?}");
        drag(&mut screen, &mut app, most.min + Vec2::splat(4.0), Vec2::new(2000.0, 2000.0));
        let least = size(&screen);
        assert!(least.width() < first.width() && least.width() > 200.0 && near(least.height(), first.height()), "{least:?}");
        app.w.find_text = "zz".to_owned();
        screen.settle(&mut app);
        let least = size(&screen);
        app.w.find_text = "line\n".repeat(20);
        screen.settle(&mut app);
        assert_eq!(size(&screen).size(), least.size(), "a size that was chosen should be kept");
        screen.click(&mut app, least.left() + 4.0, least.top() + 4.0);
        for pressed in [true, false, true, false] {
            screen.time -= 0.08;
            screen.show(&mut app, vec![button(least.min + Vec2::splat(4.0), pressed)], Modifiers::NONE);
        }
        screen.settle(&mut app);
        assert_eq!(app.w.find_size, [None; 2], "a double-click should size it by itself again");
        assert_eq!(app.docs[0].text, "one two one");
    }

    #[test]
    fn wrapped_lines_are_joined_to_their_number() {
        sandbox("wrap-marks");
        let mut app = app(Vec::new(), true);
        app.settings.line_numbers = true;
        app.settings.spell_check = false;
        let mut screen = Screen::new(&mut app);
        let mut marks = |app: &mut Stillpad, text: &str, wrap: bool| {
            app.docs[0].text = text.into();
            app.settings.line_wrap = wrap;
            screen.settle(app);
            screen.time += 0.1;
            let mut raw = window_state(true, false);
            raw.time = Some(screen.time);
            raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0)));
            let mut frame = eframe::Frame::_new_kittest();
            let mut out = screen.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
            let shapes = std::mem::take(&mut out.shapes);
            out.drop_without_applying_deltas();
            let mut found = (Vec::new(), Vec::new());
            for s in shapes {
                if let egui::Shape::LineSegment { points: [a, b], .. } = s.shape {
                    if s.clip_rect.left() < 1.0 && s.clip_rect.right() < 120.0 && a.y > TAB_BAR_HEIGHT {
                        if a.x == b.x { found.0.push((a.y, b.y)) } else { found.1.push((a, b)) }
                    }
                }
            }
            found
        };
        let long = "word ".repeat(80);
        assert_eq!(marks(&mut app, "one\n\ntwo", true), (vec![], vec![]), "nothing is wrapped");
        assert_eq!(marks(&mut app, &long, false), (vec![], vec![]), "wrap is off");
        let (down, across) = marks(&mut app, &format!("one\n{long}\ntwo\n{long}"), true);
        assert_eq!((down.len(), across.len()), (2, 2), "one mark for each wrapped line");
        for ((from, to), (a, b)) in down.iter().zip(&across) {
            assert!(to > from && a.y == *to && b.x > a.x, "the turn should be at the end of the line down");
        }
        let (down, across) = marks(&mut app, &"word ".repeat(20_000), true);
        assert!(!down.is_empty() && across.is_empty(), "the end of the line is far below");
        assert!(down.windows(2).all(|w| (w[0].1 - w[1].0).abs() < 1.0), "there's a gap in the line: {down:?}");
    }

    #[test]
    fn ctrl_f_finds_steps_through_matches_and_closes() {
        let dir = sandbox("find");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one two one two").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.press(&mut app, command(), Key::F);
        assert!(app.w.find_open);
        assert_eq!(screen.focus(), Some(egui::Id::unique("find-field")), "the find box should take the keyboard");
        screen.show(&mut app, vec![egui::Event::Text("TWO".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!(app.w.find_matches, vec![(4, 7), (12, 15)]);
        assert_eq!(app.w.find_index, Some(0), "the first match should be the current one");
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        screen.settle(&mut app);
        assert_eq!(app.w.find_index, Some(1));
        assert_eq!(screen.focus(), Some(egui::Id::unique("find-field")), "Enter should keep the keyboard in the find box");
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        screen.settle(&mut app);
        assert_eq!(app.w.find_index, Some(0), "next after the last match goes back to the first");
        screen.press(&mut app, Modifiers::SHIFT, Key::F3);
        screen.settle(&mut app);
        assert_eq!(app.w.find_index, Some(1));
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        screen.settle(&mut app);
        assert!(!app.w.find_open, "Escape should close the find box");
        assert_eq!(screen.focus(), editor_of(&app), "the keyboard goes back to the text");
        assert_eq!(selection_of(&screen, &app), Some((12, 15)), "the match stays selected");
        assert_eq!(texts(&app), vec!["one two one two"], "finding must never change the text");
        assert!(!app.docs[0].dirty());
    }

    #[test]
    fn find_keeps_up_with_edits_and_tab_changes() {
        let dir = sandbox("find-edits");
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        std::fs::write(&a, "cat dog cat").unwrap();
        std::fs::write(&b, "no pets here").unwrap();
        let mut app = app(vec![a.clone(), b.clone()], true);
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        screen.press(&mut app, command(), Key::F);
        screen.show(&mut app, vec![egui::Event::Text("cat".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!(app.w.find_matches.len(), 2);
        app.docs[0].text = "cat dog cat cat".into();
        screen.settle(&mut app);
        assert_eq!(app.w.find_matches.len(), 3, "matches follow the text as it changes");
        app.active = 1;
        screen.settle(&mut app);
        assert!(app.w.find_matches.is_empty(), "matches follow the tab being shown");
        assert_eq!(app.w.find_index, None);
        app.asking = Some(app.docs[1].id);
        screen.settle(&mut app);
        assert!(app.w.find_open, "a question hides the find box but doesn't close it");
    }

    fn select(_screen: &Screen, app: &mut Stillpad, start: usize, end: usize) {
        let view = &mut app.docs[app.active].view;
        view.anchor = start;
        view.cursor = end;
    }

    #[test]
    fn match_case_finds_only_the_same_capitals_and_is_remembered() {
        let dir = sandbox("find-case");
        let f = dir.join("a.txt");
        std::fs::write(&f, "Cat cat CAT").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.press(&mut app, command(), Key::F);
        screen.show(&mut app, vec![egui::Event::Text("cat".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!(app.w.find_matches.len(), 3);
        app.settings.match_case = true;
        screen.settle(&mut app);
        assert_eq!(app.w.find_matches, vec![(4, 7)], "match case must leave out other capitals");
        assert_eq!(app.w.find_index, Some(0));
        app.settings.status_bar = true;
        app.settings.save().unwrap();
        let back = Settings::load();
        assert!(back.match_case && back.status_bar, "both settings should be kept");
        assert!(!Settings::default().match_case && !Settings::default().status_bar, "both start off");
    }

    #[test]
    fn ctrl_g_goes_to_a_line_and_keeps_numbers_in_range() {
        let dir = sandbox("goto");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one\ntwo\nthree\nfour").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        select(&screen, &mut app, 5, 5);
        screen.press(&mut app, command(), Key::G);
        screen.settle(&mut app);
        assert!(app.w.goto_open);
        assert_eq!(app.w.goto_text, "2", "it starts on the line the cursor is on");
        assert_eq!(screen.focus(), Some(egui::Id::unique("goto-field")));
        screen.show(&mut app, vec![egui::Event::Text("3x".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!(app.w.goto_text, "3", "only digits, replacing the number that was there");
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        screen.settle(&mut app);
        assert!(!app.w.goto_open);
        assert_eq!(screen.focus(), editor_of(&app), "the keyboard goes back to the text");
        assert_eq!(selection_of(&screen, &app), Some((8, 8)), "the cursor should be at the start of line 3");
        screen.press(&mut app, command(), Key::G);
        screen.settle(&mut app);
        assert_eq!(app.w.goto_text, "3");
        screen.show(&mut app, vec![egui::Event::Text("99".into())], Modifiers::NONE);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        screen.settle(&mut app);
        assert_eq!(selection_of(&screen, &app), Some((14, 14)), "past the end goes to the last line");
        screen.press(&mut app, command(), Key::G);
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        screen.settle(&mut app);
        assert!(!app.w.goto_open, "Escape closes it");
        assert_eq!(selection_of(&screen, &app), Some((14, 14)), "Escape doesn't move the cursor");
        assert_eq!(texts(&app), vec!["one\ntwo\nthree\nfour"]);
    }

    #[test]
    fn the_status_bar_counts_and_shows_where_the_cursor_is() {
        let dir = sandbox("status");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one two\r\nthree").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        assert!(!app.settings.status_bar);
        app.settings.status_bar = true;
        select(&screen, &mut app, 9, 11);
        screen.settle(&mut app);
        assert_eq!((app.docs[0].text.words, app.docs[0].text.chars), (3, 13));
        assert_eq!(app.w.place, (2, 4, 2), "line 2, column 4, two selected");
        screen.show(&mut app, vec![egui::Event::Text("!".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!((app.docs[0].text.words, app.docs[0].text.chars), (3, 12), "counts follow the text");
        screen.click(&mut app, 30.0, 640.0 - STATUS_HEIGHT / 2.0);
        screen.settle(&mut app);
        assert!(app.w.goto_open, "clicking the line and column opens Go to line");
    }

    #[test]
    fn ctrl_and_the_wheel_change_the_text_size_one_step_a_notch() {
        let dir = sandbox("wheel");
        let mut app = app(Vec::new(), true);
        let _ = dir;
        let mut screen = Screen::new(&mut app);
        let notch = |up: f32| egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: Vec2::new(0.0, up),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: command(),
        };
        let before = app.settings.font_size;
        screen.show(&mut app, vec![egui::Event::PointerMoved(egui::pos2(400.0, 300.0)), notch(1.0)], command());
        for _ in 0..40 {
            screen.show(&mut app, Vec::new(), command());
        }
        assert_eq!(app.settings.font_size, before + 1);
        screen.show(&mut app, vec![notch(-1.0)], command());
        for _ in 0..40 {
            screen.show(&mut app, Vec::new(), command());
        }
        screen.show(&mut app, vec![notch(-1.0)], command());
        for _ in 0..40 {
            screen.show(&mut app, Vec::new(), command());
        }
        assert_eq!(app.settings.font_size, before - 1);
        assert_eq!(Settings::load().font_size, before - 1, "the new size was not saved");
        screen.show(&mut app, vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: Vec2::new(0.0, -1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }], Modifiers::NONE);
        for _ in 0..40 {
            screen.show(&mut app, Vec::new(), Modifiers::NONE);
        }
        assert_eq!(app.settings.font_size, before - 1, "the wheel alone scrolls, it doesn't resize");
    }

    #[test]
    fn the_wheel_over_the_tabs_switches_one_tab_a_notch() {
        let dir = sandbox("wheel-tabs");
        let paths: Vec<PathBuf> = ["a", "b", "c"].iter().map(|n| dir.join(format!("{n}.txt"))).collect();
        for p in &paths {
            std::fs::write(p, "x\n".repeat(200)).unwrap();
        }
        let mut app = app(paths.clone(), true);
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        let notch = |screen: &mut Screen, app: &mut Stillpad, at: egui::Pos2, down: bool| {
            let event = egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, if down { -1.0 } else { 1.0 }),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            };
            screen.show(app, vec![egui::Event::PointerMoved(at), event], Modifiers::NONE);
            for _ in 0..40 {
                screen.show(app, Vec::new(), Modifiers::NONE);
            }
        };
        let tabs = egui::pos2(300.0, 22.0);
        notch(&mut screen, &mut app, tabs, true);
        assert_eq!(app.active, 1, "one notch down goes to the next tab");
        notch(&mut screen, &mut app, tabs, true);
        notch(&mut screen, &mut app, tabs, true);
        assert_eq!(app.active, 2, "it stops at the last tab");
        notch(&mut screen, &mut app, tabs, false);
        assert_eq!(app.active, 1, "one notch up goes back one");
        notch(&mut screen, &mut app, egui::pos2(400.0, 300.0), true);
        assert_eq!(app.active, 1, "the wheel over the text scrolls the text, not the tabs");
        assert!(app.docs.iter().all(|d| !d.dirty()));
    }

    #[test]
    fn dragging_a_tab_moves_it_and_keeps_the_same_tab_shown() {
        let dir = sandbox("drag-tabs");
        let paths: Vec<PathBuf> = ["a", "b", "c"].iter().map(|n| dir.join(format!("{n}.txt"))).collect();
        for p in &paths {
            std::fs::write(p, p.file_name().unwrap().to_string_lossy().as_bytes()).unwrap();
        }
        let mut app = app(paths.clone(), true);
        app.active = 1;
        let mut screen = Screen::new(&mut app);
        let names = |app: &Stillpad| app.docs.iter().map(|d| d.name()).collect::<Vec<_>>();
        assert_eq!(names(&app), ["a.txt", "b.txt", "c.txt"]);
        let drag = |screen: &mut Screen, app: &mut Stillpad, from: f32, to: f32| {
            let y = 22.0;
            let at = |x: f32| egui::Event::PointerMoved(egui::pos2(x, y));
            let button = |x: f32, pressed| egui::Event::PointerButton { pos: egui::pos2(x, y), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            screen.show(app, vec![at(from)], Modifiers::NONE);
            screen.show(app, vec![button(from, true)], Modifiers::NONE);
            let steps = 12;
            for k in 1..=steps {
                screen.show(app, vec![at(from + (to - from) * k as f32 / steps as f32)], Modifiers::NONE);
            }
            screen.show(app, vec![button(to, false)], Modifiers::NONE);
            screen.settle(app);
        };
        app.session_changed = false;
        drag(&mut screen, &mut app, 60.0, 760.0);
        assert_eq!(names(&app), ["b.txt", "c.txt", "a.txt"], "a should have moved to the end");
        assert_eq!(app.docs[app.active].name(), "a.txt", "the dragged tab is the one shown");
        assert!(app.session_changed, "the new order should be kept for next time");
        let c_x = ICON_SLOT + 3.0 + 220.0 * 1.5;
        drag(&mut screen, &mut app, c_x, ICON_SLOT + 5.0);
        assert_eq!(names(&app), ["c.txt", "b.txt", "a.txt"]);
        assert_eq!(app.docs[app.active].name(), "c.txt");
        assert_eq!(texts(&app), vec!["c.txt", "b.txt", "a.txt"], "moving tabs must never change text");
        assert!(app.docs.iter().all(|d| !d.dirty()));
    }

    #[test]
    fn ctrl_f_starts_with_the_selected_text_and_says_when_nothing_is_found() {
        let dir = sandbox("find-selected");
        let f = dir.join("a.txt");
        std::fs::write(&f, "alpha beta alpha").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        select(&screen, &mut app, 6, 10);
        screen.press(&mut app, command(), Key::F);
        screen.settle(&mut app);
        assert_eq!(app.w.find_text, "beta");
        assert_eq!(app.w.find_index, Some(0));
        screen.show(&mut app, vec![egui::Event::Text("x".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!(app.w.find_text, "x", "typing replaces the picked text, which starts selected");
        assert!(app.w.find_matches.is_empty());
        assert_eq!(app.w.find_index, None);
        assert_eq!(texts(&app), vec!["alpha beta alpha"]);
    }

    #[test]
    fn escape_leaves_the_keyboard_on_the_text() {
        let dir = sandbox("escape-keeps-focus");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        assert_eq!(screen.focus(), editor_of(&app));
        screen.show(&mut app, vec![egui::Event::Text("!".into())], Modifiers::NONE);
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        screen.settle(&mut app);
        assert_eq!(screen.focus(), editor_of(&app), "Escape took the keyboard away from the text");
        screen.show(&mut app, vec![egui::Event::Text("?".into())], Modifiers::NONE);
        let text = &texts(&app)[0];
        assert!(text.contains("!?"), "the cursor moved or typing was lost: {text}");
    }

    #[test]
    fn ctrl_h_k_and_u_never_delete_text() {
        let dir = sandbox("hidden-keys");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one two").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        assert_eq!(screen.focus(), editor_of(&app));
        for key in [Key::H, Key::K, Key::U] {
            screen.press(&mut app, command(), key);
            assert_eq!(texts(&app), vec!["one two"], "Ctrl+{key:?} deleted text");
        }
    }

    fn logic_on(screen: &Screen, app: &mut Stillpad) {
        let mut frame = eframe::Frame::_new_kittest();
        let _ = screen.ctx.run_logic(&window_state(true, false), |ctx| eframe::App::logic(app, ctx, &mut frame));
    }

    #[test]
    fn undoing_one_letter_after_a_reload_keeps_the_reloaded_text() {
        let dir = sandbox("undo-reload");
        let f = dir.join("a.txt");
        std::fs::write(&f, "old text").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        changed_elsewhere(&f, b"new text from elsewhere");
        app.files_checked_at = f64::NEG_INFINITY;
        logic_on(&screen, &mut app);
        assert_eq!(app.docs[0].text, "new text from elsewhere");
        screen.show(&mut app, vec![egui::Event::Text("x".into())], Modifiers::NONE);
        assert!(app.docs[0].text.contains('x'), "the letter wasn't typed");
        screen.press(&mut app, command(), Key::Z);
        assert_eq!(app.docs[0].text, "new text from elsewhere", "undoing one typed letter brought back the text from before the reload");
        assert!(!app.docs[0].dirty());
    }

    #[test]
    fn undo_can_never_put_an_older_version_over_a_reloaded_file() {
        let dir = sandbox("undo-reload-save");
        let f = dir.join("a.txt");
        std::fs::write(&f, "old text").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.settings.auto_save = true;
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        screen.show(&mut app, vec![egui::Event::Text("mine ".into())], Modifiers::NONE);
        for _ in 0..4 {
            screen.settle(&mut app);
        }
        assert!(app.save(0, false, false));
        changed_elsewhere(&f, b"new text from elsewhere");
        app.w.was_focused = false;
        logic_on(&screen, &mut app);
        assert_eq!(app.docs[0].text, "new text from elsewhere", "coming back to the window should reload the tab");
        for _ in 0..4 {
            screen.settle(&mut app);
        }
        screen.show(&mut app, vec![egui::Event::Text("x".into())], Modifiers::NONE);
        for _ in 0..4 {
            screen.settle(&mut app);
        }
        for _ in 0..5 {
            screen.press(&mut app, command(), Key::Z);
        }
        assert_eq!(app.docs[0].text, "new text from elsewhere", "undo went back past the reload");
        let id = app.docs[0].id;
        if let Some(at) = app.edited_at.get_mut(&id) {
            *at -= AUTO_SAVE_DELAY + 1.0;
        }
        logic_on(&screen, &mut app);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new text from elsewhere", "an older version was saved over the other program's, without asking");
    }

    fn found_words(seg: &str) -> Vec<&str> {
        let mut out = Vec::new();
        words_to_check(seg, false, false, |a, z| out.push(&seg[a..z]));
        out
    }

    fn opened(d: impl Spelling + 'static) -> Opened {
        Opened { dictionary: Some(Box::new(d)), languages: Vec::new() }
    }

    struct Fake;

    impl Spelling for Fake {
        fn right(&self, word: &str) -> bool {
            !word.to_lowercase().starts_with("wrn")
        }

        fn suggest(&self, word: &str) -> Vec<String> {
            if word == "wrnone" { Vec::new() } else { vec![word.to_owned(), "wrong".to_owned(), "wrong".to_owned(), "wring".to_owned()] }
        }
    }

    fn spell_app(text: &str) -> (Stillpad, Screen) {
        let mut app = app(Vec::new(), true);
        app.docs[0].text = text.into();
        let mut screen = Screen::new(&mut app);
        app.settings.spell_check = true;
        app.speller = Some(Speller::start(&screen.ctx, own_words().unwrap(), || opened(Fake)));
        screen.settle(&mut app);
        (app, screen)
    }

    fn right_click(screen: &mut Screen, app: &mut Stillpad, x: f32, y: f32) -> bool {
        let pos = egui::pos2(x, y);
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
        screen.show(app, vec![egui::Event::PointerMoved(pos)], Modifiers::NONE);
        screen.show(app, vec![button(true)], Modifiers::NONE);
        screen.show(app, vec![button(false)], Modifiers::NONE);
        for _ in 0..30 {
            screen.show(app, Vec::new(), Modifiers::NONE);
            if egui::Popup::is_any_open(&screen.ctx) {
                screen.settle(app);
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    }

    #[test]
    fn right_click_on_a_wrong_word_offers_fixes() {
        sandbox("spell-fix");
        let (mut app, mut screen) = spell_app("wrnog right");
        assert!(squiggles_reach(&mut screen, &mut app, 1));
        for x in [95.0, 600.0] {
            assert!(right_click(&mut screen, &mut app, x, 60.0));
            assert!(app.w.text_menu.as_ref().unwrap().word.is_none(), "spelling offered for a word that's right");
            screen.press(&mut app, Modifiers::NONE, Key::Escape);
        }
        assert!(right_click(&mut screen, &mut app, 30.0, 60.0));
        assert_eq!(app.w.text_menu.as_ref().unwrap().guesses.as_deref(), Some(&["wrong".to_owned(), "wring".to_owned()][..]));
        let menu = app.w.text_menu.as_ref().unwrap().pos;
        screen.click(&mut app, menu.x + 40.0, menu.y + 22.0);
        screen.settle(&mut app);
        assert_eq!(app.docs[0].text, "wrong right");
        assert!(app.docs[0].dirty() && app.w.text_menu.is_none() && !egui::Popup::is_any_open(&screen.ctx));
        screen.press(&mut app, command(), Key::Z);
        assert_eq!(app.docs[0].text, "wrnog right", "undo should bring the word back");
        assert!(right_click(&mut screen, &mut app, 30.0, 60.0));
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        assert!(app.w.text_menu.is_none());
        assert_eq!(app.docs[0].text, "wrnog right");
        assert!(right_click(&mut screen, &mut app, 30.0, 60.0));
        screen.click(&mut app, 600.0, 400.0);
        screen.settle(&mut app);
        assert!(app.w.text_menu.is_none());
        screen.show(&mut app, vec![egui::Event::Text("!".into())], Modifiers::NONE);
        assert_eq!(app.docs[0].text, "wrnog right!", "typing should carry on after the menu closes");
    }

    #[test]
    fn a_long_scroll_never_builds_up_a_backlog_of_words() {
        let ctx = egui::Context::default();
        struct Slow;
        impl Spelling for Slow {
            fn right(&self, _: &str) -> bool {
                let begun = std::time::Instant::now();
                while begun.elapsed().as_micros() < 50 {}
                false
            }
            fn suggest(&self, _: &str) -> Vec<String> {
                Vec::new()
            }
        }
        let mut speller = Speller::start(&ctx, Default::default(), || opened(Slow));
        let mut asked = 0;
        for page in 0..200 {
            let mut new = Vec::new();
            for n in 0..2000 {
                speller.wrong(&format!("word{page}x{n}"), &mut new);
            }
            asked += new.len();
            speller.send(new, egui::ViewportId::ROOT);
            speller.collect();
        }
        assert!(asked < 100_000, "{asked} words were queued");
        let begun = std::time::Instant::now();
        loop {
            speller.collect();
            let mut new = Vec::new();
            if speller.wrong("last", &mut new) {
                break;
            }
            speller.send(new, egui::ViewportId::ROOT);
            assert!(begun.elapsed().as_secs_f32() < 2.0, "the words on screen wait behind ones scrolled past");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn a_dictionary_that_fails_on_one_word_carries_on_with_the_rest() {
        let ctx = egui::Context::default();
        struct Faulty;
        impl Spelling for Faulty {
            fn right(&self, word: &str) -> bool {
                assert!(word != "boom", "made to fail");
                word != "wrnog"
            }
            fn suggest(&self, _: &str) -> Vec<String> {
                panic!("made to fail")
            }
        }
        let mut speller = Speller::start(&ctx, Default::default(), || opened(Faulty));
        speller.send(vec!["boom".to_owned(), "fine".to_owned()], egui::ViewportId::ROOT);
        speller.ask.send((SpellAsk::Suggest("wrnog".to_owned()), egui::ViewportId::ROOT)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        let (_, _, guesses) = speller.collect();
        assert!(guesses.is_some_and(|g| !g.good && g.list.is_empty()), "the menu should still offer Add to dictionary");
        speller.send(vec!["wrnog".to_owned()], egui::ViewportId::ROOT);
        std::thread::sleep(std::time::Duration::from_millis(100));
        speller.collect();
        assert!(speller.wrong("wrnog", &mut Vec::new()), "one failure stopped spell check for good");
        assert!(!speller.wrong("boom", &mut Vec::new()));
    }

    #[test]
    fn a_dictionary_file_edited_by_hand_is_never_damaged() {
        sandbox("spell-own-file");
        std::fs::write(own_words_path(), b"\xEF\xBB\xBFfirst\r\nsecond\r\n").unwrap();
        let words = own_words().unwrap();
        assert!(words.contains("first") && words.contains("second"), "{words:?}");
        keep_own_word("third").unwrap();
        assert_eq!(std::fs::read_to_string(own_words_path()).unwrap(), "first\nsecond\nthird\n");
        std::fs::write(own_words_path(), b"caf\xE9\nplain\n").unwrap();
        assert!(keep_own_word("new").is_err(), "letters it can't read would be lost");
        assert_eq!(std::fs::read(own_words_path()).unwrap(), b"caf\xE9\nplain\n");
    }

    #[test]
    fn the_system_language_is_the_default_and_chosen_ones_win() {
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let have = list(&["de-DE", "en-GB", "en-US", "fr-FR", "ru"]);
        assert_eq!(languages_to_open(&[], &list(&["en-GB"]), &have), ["en-GB"]);
        assert_eq!(languages_to_open(&[], &list(&["en-US", "fr-FR", "en-GB"]), &have), ["en-US", "fr-FR"], "one of each language, in the system's order");
        assert_eq!(languages_to_open(&[], &list(&["en-NL", "ru-RU"]), &have), ["en-GB", "ru"], "the nearest kind when that one isn't there");
        assert_eq!(languages_to_open(&list(&["fr_FR", "DE-de", "fr-FR"]), &list(&["en-GB"]), &have), ["fr-FR", "de-DE"]);
        assert_eq!(languages_to_open(&list(&["en-GB", "en-US"]), &[], &have), ["en-GB", "en-US"], "both kinds of English if asked for");
        assert_eq!(languages_to_open(&list(&["xx"]), &list(&["en-GB"]), &have), ["en-GB"], "a chosen language that has gone falls back to the system's");
        assert!(languages_to_open(&[], &list(&["ja"]), &have).is_empty());
        assert_eq!(system_locale("en_GB.UTF-8"), "en_GB");
        assert_eq!(system_locale("C.UTF-8"), "en_US");
        assert_eq!(take_turns(vec![list(&["a", "b", "c"]), list(&["x"])]), ["a", "x", "b", "c"]);
        assert_eq!(alphabet_of_language("sr_Latn"), Alphabet::Latin);
        assert_eq!(alphabet_of_language("ru_RU"), Alphabet::Cyrillic);
    }

    #[test]
    fn languages_are_picked_from_the_menu() {
        sandbox("spell-menu-languages");
        let mut app = app(Vec::new(), true);
        app.settings.spell_check = true;
        let list = [("aa", "First"), ("bb", "Second")].map(|(t, n)| (t.to_owned(), n.to_owned())).to_vec();
        app.languages = list.clone();
        let mut screen = Screen::new(&mut app);
        screen.click(&mut app, 20.0, 20.0);
        let mut open_at = 0.0;
        for y in (380..460).step_by(6) {
            screen.click(&mut app, 60.0, y as f32);
            if app.w.languages_open {
                open_at = y as f32;
                break;
            }
            app.settings.spell_check = true;
        }
        assert!(app.w.languages_open, "the list never opened");
        app.newer_speller = None;
        app.languages = list.clone();
        screen.settle(&mut app);
        let mut seen = Vec::new();
        for y in (open_at as i32 - 40..open_at as i32 + 190).step_by(6) {
            app.newer_speller = None;
            app.languages = list.clone();
            app.w.languages_open = true;
            app.settings.spell_check = true;
            screen.click(&mut app, 60.0, y as f32);
            if !seen.contains(&app.settings.spell_languages) {
                seen.push(app.settings.spell_languages.clone());
            }
        }
        assert!(seen.iter().any(|s| s.contains(&"aa".to_owned())) && seen.iter().any(|s| s.contains(&"bb".to_owned())), "{seen:?}");
        assert!(app.languages_sought, "the link for more languages did nothing");
        let kept = Settings::load().spell_languages;
        assert_eq!(kept, app.settings.spell_languages, "the choice wasn't saved");
    }

    #[test]
    fn a_language_added_while_stillpad_is_open_appears() {
        sandbox("spell-new-language");
        let (mut app, mut screen) = spell_app("wrnog right");
        app.languages = vec![("old".to_owned(), "old".to_owned())];
        let with = |tags: &'static [&'static str]| move || Opened { dictionary: Some(Box::new(Fake)), languages: tags.iter().map(|t| (t.to_string(), t.to_string())).collect() };
        let wait = |app: &mut Stillpad, screen: &mut Screen| {
            for _ in 0..100 {
                screen.show(app, Vec::new(), Modifiers::NONE);
                if app.newer_speller.is_none() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(app.newer_speller.is_none(), "it's still looking");
            screen.settle(app);
        };
        app.speller.as_mut().unwrap().known.insert("kept".to_owned(), Some(true));
        app.newer_speller = Some(Speller::start(&screen.ctx, Default::default(), with(&["old"])));
        wait(&mut app, &mut screen);
        assert!(app.speller.as_ref().unwrap().known.contains_key("kept"), "nothing new, so nothing should be checked again");
        app.newer_speller = Some(Speller::start(&screen.ctx, Default::default(), with(&["new", "old"])));
        wait(&mut app, &mut screen);
        assert_eq!(app.languages.len(), 2, "the new language isn't in the list");
        app.more_languages();
        screen.show(&mut app, vec![egui::Event::WindowFocused(true)], Modifiers::NONE);
        assert!(app.newer_speller.is_some(), "coming back from the system's settings should look again");
    }

    #[test]
    fn hunspell_dictionaries_are_found_once_each() {
        let dir = sandbox("spell-folders");
        let (a, b) = (dir.join("a"), dir.join("b"));
        for (folder, name) in [(&a, "en_GB"), (&b, "en_GB"), (&b, "de-DE"), (&b, "hyph_de")] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join(format!("{name}.aff")), "SET UTF-8\n").unwrap();
            std::fs::write(folder.join(format!("{name}.dic")), "1\nhello\n").unwrap();
        }
        std::fs::write(b.join("fr_FR.aff"), "SET UTF-8\n").unwrap();
        let found = find_dictionaries(&[dir.join("missing"), a.clone(), b]);
        assert_eq!(found.keys().collect::<Vec<_>>(), ["de_DE", "en_GB"]);
        assert_eq!(found["en_GB"], a.join("en_GB.aff"), "the user's own folder comes first");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn hunspell_dictionaries_check_and_suggest() {
        let dir = sandbox("spell-hunspell");
        std::fs::write(dir.join("en_GB.aff"), "SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\nSFX S Y 1\nSFX S 0 s .\n").unwrap();
        std::fs::write(dir.join("en_GB.dic"), "2\nworld/S\nhello\n").unwrap();
        std::fs::write(dir.join("fr_FR.aff"), "SET ISO8859-1\n").unwrap();
        std::fs::write(dir.join("fr_FR.dic"), b"1\n\xE9t\xE9\n").unwrap();
        std::fs::write(dir.join("xx.aff"), [0xFF, 0x00, 0xFE]).unwrap();
        std::fs::write(dir.join("xx.dic"), [0xFF; 40]).unwrap();
        let found = find_dictionaries(&[dir]);
        let right = |o: &Opened, w: &str| spelled_right(w, &Default::default(), o.dictionary.as_deref().unwrap());
        let english = open_dictionaries(&found, &[], "en_GB.UTF-8");
        assert_eq!(english.languages.len(), 3);
        assert!(right(&english, "worlds") && right(&english, "Hello") && !right(&english, "wrold") && !right(&english, "\u{e9}t\u{e9}"));
        assert!(suggestions("wrold", english.dictionary.as_deref().unwrap()).contains(&"world".to_owned()));
        let both = open_dictionaries(&found, &["en_GB".to_owned(), "fr-FR".to_owned()], "");
        assert!(right(&both, "hello") && right(&both, "\u{e9}t\u{e9}") && !right(&both, "wrold"));
        open_dictionaries(&found, &["xx".to_owned()], "");
        assert!(open_dictionaries(&found, &[], "ja_JP.UTF-8").dictionary.is_none());
    }

    #[test]
    fn chosen_languages_are_kept_and_odd_ones_do_no_harm() {
        sandbox("spell-languages");
        let mut settings = Settings::load();
        assert!(settings.spell_languages.is_empty());
        settings.spell_languages = vec!["en-GB".to_owned(), "fr-FR".to_owned()];
        settings.save().unwrap();
        assert_eq!(Settings::load().spell_languages, ["en-GB", "fr-FR"]);
        std::fs::write(Settings::path(), "spell_languages= ,, xx-\u{1F600} ,\n").unwrap();
        let odd = Settings::load().spell_languages;
        assert_eq!(odd, ["xx-\u{1F600}"]);
        system_dictionary(&odd);
        system_dictionary(&["".to_owned(), "a".repeat(500)]);
    }

    #[test]
    fn words_that_no_dictionary_here_could_know_are_left_alone() {
        assert_eq!(found_words("cafe\u{301} co\u{ad}operate zero\u{200b}width fine"), ["fine"]);
        #[cfg(windows)]
        if let Some(d) = system_dictionary(&[]).dictionary {
            let english = !d.right("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}");
            if english {
                assert!(spelled_right("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}", &Default::default(), d.as_ref()), "every Russian word would be red");
                assert!(spelled_right("\u{3b3}\u{3b5}\u{3b9}\u{3b1}", &Default::default(), d.as_ref()), "every Greek word would be red");
                assert!(!spelled_right("wrold", &Default::default(), d.as_ref()));
            }
        }
    }

    #[test]
    fn a_menu_still_waiting_for_suggestions_goes_when_the_tab_does() {
        sandbox("spell-menu-tab");
        let mut app = three_tabs();
        app.settings.spell_check = true;
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        let doc = &app.docs[0];
        app.w.text_menu = Some(TextMenu { doc: doc.id, version: doc.text.version(), pos: egui::pos2(100.0, 100.0), word: Some((0, "one".to_owned())), guesses: None, asked: 1e9, opening: false });
        screen.show(&mut app, Vec::new(), Modifiers::NONE);
        assert!(app.w.text_menu.is_some());
        app.active = 1;
        app.sync_panes();
        screen.settle(&mut app);
        assert!(app.w.text_menu.is_none(), "it would open by itself on coming back");
    }

    #[test]
    fn a_right_click_waits_for_a_slow_dictionary() {
        sandbox("spell-slow");
        let (mut app, mut screen) = spell_app("wrnog right");
        let (go, wait) = std::sync::mpsc::channel::<()>();
        app.speller = Some(Speller::start(&screen.ctx, Default::default(), move || {
            let _ = wait.recv();
            opened(Fake)
        }));
        assert!(!right_click(&mut screen, &mut app, 30.0, 60.0), "the dictionary isn't open yet");
        go.send(()).unwrap();
        for _ in 0..1000 {
            screen.show(&mut app, Vec::new(), Modifiers::NONE);
            if egui::Popup::is_any_open(&screen.ctx) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(egui::Popup::is_any_open(&screen.ctx), "the menu never came");
        assert!(app.w.text_menu.as_ref().unwrap().guesses.is_some());
    }

    #[test]
    fn a_stuck_dictionary_never_keeps_the_menu_away() {
        sandbox("spell-stuck");
        let (mut app, mut screen) = spell_app("wrnog right");
        let (_go, wait) = std::sync::mpsc::channel::<()>();
        app.speller = Some(Speller::start(&screen.ctx, Default::default(), move || {
            let _ = wait.recv();
            opened(Fake)
        }));
        assert!(!right_click(&mut screen, &mut app, 30.0, 60.0));
        app.w.text_menu.as_mut().unwrap().asked -= GUESS_WAIT;
        screen.settle(&mut app);
        assert!(egui::Popup::is_any_open(&screen.ctx) && app.w.text_menu.as_ref().unwrap().word.is_none());
    }

    fn pick_item(screen: &mut Screen, app: &mut Stillpad, row: usize) -> (String, bool) {
        let menu = app.w.text_menu.as_ref().unwrap().pos;
        let pos = menu + Vec2::new(40.0, 20.0 + row as f32 * 32.0);
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let (mut copied, mut paste) = (String::new(), false);
        for events in [vec![egui::Event::PointerMoved(pos)], vec![button(true)], vec![button(false)], Vec::new()] {
            screen.time += 0.1;
            let mut raw = window_state(true, false);
            raw.time = Some(screen.time);
            raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0)));
            raw.events = events;
            let mut frame = eframe::Frame::_new_kittest();
            let mut out = screen.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
            for command in std::mem::take(&mut out.platform_output).commands {
                if let egui::OutputCommand::CopyText(text) = command {
                    copied = text;
                }
            }
            paste |= out.viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::RequestPaste));
            out.drop_without_applying_deltas();
        }
        (copied, paste)
    }

    #[test]
    fn right_click_finds_what_is_highlighted() {
        sandbox("text-menu-find");
        let mut app = app(Vec::new(), true);
        app.docs[0].text = "one two one\nthree".into();
        app.settings.spell_check = false;
        let mut screen = Screen::new(&mut app);
        screen.click(&mut app, 500.0, 300.0);
        for (cursor, found) in [(3, "one"), (15, "one two one\nthr"), (0, "")] {
            let offered = !found.is_empty();
            app.w.find_open = false;
            app.w.find_text = "old".to_owned();
            app.docs[0].view.anchor = 0;
            app.docs[0].view.cursor = cursor;
            assert!(right_click(&mut screen, &mut app, 20.0, 60.0));
            let menu = app.w.text_menu.as_ref().unwrap().pos;
            for y in [116.0, 122.0, 128.0] {
                if app.w.text_menu.is_some() {
                    screen.click(&mut app, menu.x + 40.0, menu.y + y);
                }
            }
            screen.settle(&mut app);
            assert_eq!(app.w.find_open, offered);
            if offered {
                assert_eq!(app.w.find_text, found);
                assert_eq!(app.w.find_matches.len(), if cursor == 3 { 2 } else { 1 });
                screen.show(&mut app, vec![egui::Event::Text("two".into())], Modifiers::NONE);
                screen.settle(&mut app);
                assert_eq!(app.w.find_text, "two", "typing should go to the find box");
                assert_eq!(app.docs[0].text, "one two one\nthree");
            }
            screen.press(&mut app, Modifiers::NONE, Key::Escape);
        }
    }

    #[test]
    fn right_click_can_cut_copy_and_paste() {
        for spelling in [false, true] {
            sandbox("text-menu");
            let mut app = app(Vec::new(), true);
            app.docs[0].text = "hello there".into();
            app.settings.spell_check = spelling;
            let mut screen = Screen::new(&mut app);
            screen.click(&mut app, 500.0, 300.0);
            app.docs[0].view.anchor = 0;
            app.docs[0].view.cursor = 5;
            assert!(right_click(&mut screen, &mut app, 30.0, 60.0));
            assert_eq!(app.docs[0].view.range(), (0, 5), "a right-click on the selection should keep it");
            assert_eq!(pick_item(&mut screen, &mut app, 1), ("hello".to_owned(), false));
            assert!(app.docs[0].text == "hello there" && app.w.text_menu.is_none());
            assert!(right_click(&mut screen, &mut app, 30.0, 60.0));
            assert_eq!(pick_item(&mut screen, &mut app, 0), ("hello".to_owned(), false));
            assert_eq!(app.docs[0].text, " there");
            assert!(right_click(&mut screen, &mut app, 600.0, 60.0));
            assert_eq!(app.docs[0].view.range(), (6, 6), "the cursor should go where the click was");
            assert_eq!(pick_item(&mut screen, &mut app, 1), (String::new(), false), "nothing is selected, so nothing to copy");
            screen.press(&mut app, Modifiers::NONE, Key::Escape);
            assert!(right_click(&mut screen, &mut app, 600.0, 60.0));
            assert_eq!(pick_item(&mut screen, &mut app, 2), (String::new(), true));
            screen.show(&mut app, vec![egui::Event::Paste(" hello".into())], Modifiers::NONE);
            assert_eq!(app.docs[0].text, " there hello");
            screen.press(&mut app, command(), Key::Z);
            assert_eq!(app.docs[0].text, " there");
        }
    }

    #[test]
    fn a_word_added_to_the_dictionary_stays_added() {
        sandbox("spell-add");
        let (mut app, mut screen) = spell_app("wrnone Wrnone wrnone\u{2019}s wrnog");
        assert!(squiggles_reach(&mut screen, &mut app, 4));
        assert!(right_click(&mut screen, &mut app, 30.0, 60.0));
        assert_eq!(app.w.text_menu.as_ref().unwrap().guesses.as_deref(), Some(&[][..]));
        let menu = app.w.text_menu.as_ref().unwrap().pos;
        let mut y = menu.y + 12.0;
        while app.w.text_menu.is_some() && y < menu.y + 90.0 {
            screen.click(&mut app, menu.x + 40.0, y);
            y += 6.0;
        }
        assert!(squiggles_reach(&mut screen, &mut app, 1), "only the other word should still be marked");
        assert_eq!(std::fs::read_to_string(own_words_path()).unwrap(), "wrnone\n");
        assert_eq!(app.docs[0].text, "wrnone Wrnone wrnone\u{2019}s wrnog");
        app.speller = Some(Speller::start(&screen.ctx, own_words().unwrap(), || opened(Fake)));
        assert!(squiggles_reach(&mut screen, &mut app, 1), "the added word was forgotten");
        keep_own_word("another").unwrap();
        assert_eq!(std::fs::read_to_string(own_words_path()).unwrap(), "another\nwrnone\n");
    }

    fn squiggles(screen: &mut Screen, app: &mut Stillpad) -> usize {
        screen.time += 0.1;
        let mut raw = window_state(true, false);
        raw.time = Some(screen.time);
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0)));
        let mut frame = eframe::Frame::_new_kittest();
        let mut out = screen.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        let red = |c: Color32| c == Color32::from_rgb(255, 99, 97) || c == Color32::from_rgb(209, 36, 47);
        shapes
            .iter()
            .filter(|s| matches!(&s.shape, egui::Shape::Path(p) if matches!(p.stroke.color, egui::epaint::ColorMode::Solid(c) if red(c))))
            .count()
    }

    fn squiggles_reach(screen: &mut Screen, app: &mut Stillpad, want: usize) -> bool {
        for _ in 0..200 {
            if squiggles(screen, app) == want {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn spell_check_picks_out_only_real_words() {
        assert_eq!(found_words("Hello, wrold! It's 'quoted' _here_."), ["Hello", "wrold", "It's", "quoted", "here"]);
        assert_eq!(found_words("caf\u{e9} don\u{2019}t well-known and/or"), ["caf\u{e9}", "don\u{2019}t", "well-known", "and", "or"]);
        assert_eq!(found_words("NASA getValue snake_case abc123 a I \u{6f22}\u{5b57} \u{1F600}"), Vec::<&str>::new());
        assert_eq!(found_words("https://exmaple.com/a me@exmaple.com C:\\Usres\\x src/main.rs /usr/bni www.exmaple.com"), Vec::<&str>::new());
        assert_eq!(found_words("end. Next line\tthen (this)"), ["end", "Next", "line", "then", "this"]);
        let mut cut = Vec::new();
        words_to_check("lf middle ha", true, true, |a, z| cut.push((a, z)));
        assert_eq!(cut, [(3, 9)], "a word cut in two was checked in halves");
        assert_eq!(found_words(&"x".repeat(61)), Vec::<&str>::new());
        assert_eq!(found_words(""), Vec::<&str>::new());
    }

    #[test]
    fn shift_f7_turns_spell_check_on_and_off_and_is_kept() {
        let dir = sandbox("spell-key");
        let f = dir.join("a.txt");
        std::fs::write(&f, "some text").unwrap();
        let mut app = app(vec![f], true);
        let mut screen = Screen::new(&mut app);
        assert!(app.settings.spell_check && app.speller.is_some(), "spell check should start on");
        screen.press(&mut app, Modifiers::NONE, Key::F7);
        assert!(app.settings.spell_check, "F7 alone should do nothing");
        screen.press(&mut app, Modifiers::SHIFT, Key::F7);
        assert!(!app.settings.spell_check && app.speller.is_none(), "the dictionary stayed in memory");
        assert!(!Settings::load().spell_check, "turning it off wasn't kept");
        screen.press(&mut app, Modifiers::SHIFT, Key::F7);
        assert!(app.settings.spell_check && app.speller.is_some());
        assert!(Settings::load().spell_check);
        assert_eq!(app.docs[0].text, "some text");
        assert!(!app.docs[0].dirty());
    }

    #[test]
    fn wrong_words_get_a_squiggle_but_not_while_typing_them() {
        sandbox("spell-marks");
        let mut app = app(Vec::new(), true);
        app.docs[0].text = "wrnog right wrnog\nright".into();
        app.settings.spell_check = false;
        let mut screen = Screen::new(&mut app);
        assert_eq!(squiggles(&mut screen, &mut app), 0, "squiggles with spell check off");
        app.settings.spell_check = true;
        app.speller = Some(Speller::start(&screen.ctx, own_words().unwrap(), || opened(Fake)));
        assert!(squiggles_reach(&mut screen, &mut app, 2), "both wrong words should be marked");
        screen.click(&mut app, 500.0, 300.0);
        screen.show(&mut app, vec![egui::Event::Text(" wrnx".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!(app.docs[0].text, "wrnog right wrnog\nright wrnx");
        assert!(!app.speller.as_ref().unwrap().known.contains_key("wrnx"), "a half-typed word was checked");
        assert_eq!(squiggles(&mut screen, &mut app), 2);
        screen.show(&mut app, vec![egui::Event::Text(" ".into())], Modifiers::NONE);
        assert!(squiggles_reach(&mut screen, &mut app, 3), "a finished word should be marked");
        app.settings.spell_check = false;
        assert_eq!(squiggles(&mut screen, &mut app), 0);
    }

    #[test]
    fn a_missing_dictionary_is_said_once_and_only_when_turned_on() {
        sandbox("spell-missing");
        let mut app = app(Vec::new(), true);
        app.docs[0].text = "words here".into();
        let mut screen = Screen::new(&mut app);
        app.settings.spell_check = true;
        for asked in [false, true] {
            app.spell_asked = asked;
            app.speller = Some(Speller::start(&screen.ctx, own_words().unwrap(), Opened::default));
            for _ in 0..30 {
                screen.show(&mut app, Vec::new(), Modifiers::NONE);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert_eq!(app.errors.len(), usize::from(asked));
        }
    }

    #[test]
    fn turning_spell_check_on_and_off_again_and_again_is_safe() {
        let ctx = egui::Context::default();
        for round in 0..40 {
            let mut speller = Speller::start(&ctx, Default::default(), || system_dictionary(&[]));
            speller.send(vec!["hello".to_owned(), "wrold".to_owned()], egui::ViewportId::ROOT);
            let mut answered = false;
            for _ in 0..500 {
                let (marks, missing, _) = speller.collect();
                if marks || missing {
                    answered = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            assert!(answered, "no answer in round {round}");
            drop(speller);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn spelling_threads_can_start_and_stop_over_each_other() {
        std::thread::scope(|scope| {
            for lane in 0..6u64 {
                scope.spawn(move || {
                    let ctx = egui::Context::default();
                    for round in 0..60u64 {
                        let speller = Speller::start(&ctx, Default::default(), || system_dictionary(&[]));
                        speller.send(vec!["hello".to_owned(), "wrold".to_owned()], egui::ViewportId::ROOT);
                        std::thread::sleep(std::time::Duration::from_micros((lane * 977 + round * 613) % 9000));
                    }
                });
            }
        });
    }

    #[cfg(windows)]
    #[test]
    fn the_windows_dictionary_knows_right_from_wrong() {
        let Some(right) = system_dictionary(&[]).dictionary else { return };
        let spelled_right = |w: &str, d: &Dictionary| spelled_right(w, &Default::default(), d.as_ref());
        assert!(suggestions("wrold", right.as_ref()).contains(&"world".to_owned()));
        assert!(suggestions("dosn\u{2019}t", right.as_ref()).contains(&"doesn\u{2019}t".to_owned()));
        for word in ["hello", "Hello", "don\u{2019}t", "Matt's", "well-known"] {
            assert!(spelled_right(word, &right), "{word}");
        }
        for word in ["wrold", "teh", "speling", "wrold-known"] {
            assert!(!spelled_right(word, &right), "{word}");
        }
        let start = std::time::Instant::now();
        for i in 0..1000 {
            let end: String = format!("{i:03}").bytes().map(|b| (b - b'0' + b'a') as char).collect();
            spelled_right(&format!("word{end}"), &right);
        }
        println!("1000 new words: {:?}", start.elapsed());
    }

    #[test]
    fn a_reload_under_a_message_does_not_break_find() {
        let dir = sandbox("find-reload");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one two one two\n".repeat(200)).unwrap();
        let mut app = app(vec![f.clone()], true);
        app.settings.status_bar = true;
        app.settings.line_numbers = true;
        app.settings.show_whitespace = true;
        let mut screen = Screen::new(&mut app);
        screen.press(&mut app, command(), Key::F);
        screen.show(&mut app, vec![egui::Event::Text("two".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert!(app.w.find_matches.len() > 100);
        app.say("a message".to_owned());
        screen.settle(&mut app);
        changed_elsewhere(&f, "two\u{1F600}\n".as_bytes());
        app.files_checked_at = f64::NEG_INFINITY;
        logic_on(&screen, &mut app);
        assert_eq!(app.docs[0].text, "two\u{1F600}\n");
        screen.settle(&mut app);
        assert_eq!(app.w.find_matches, vec![(0, 3)], "the matches still belong to the text from before the reload");
        app.errors.clear();
        screen.settle(&mut app);
        screen.press(&mut app, Modifiers::NONE, Key::F3);
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        screen.settle(&mut app);
    }

    #[test]
    fn closing_another_unsaved_tab_while_find_is_open_does_not_crash() {
        let dir = sandbox("find-close-other");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one two one two").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.new_tab();
        app.docs[1].text = "abcde\n".into();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        screen.press(&mut app, command(), Key::F);
        screen.show(&mut app, vec![egui::Event::Text("two".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!(app.w.find_matches, vec![(4, 7), (12, 15)]);
        app.request_close_tab(1);
        assert_eq!(app.asking, Some(app.docs[1].id));
        screen.settle(&mut app);
        assert!(app.w.find_matches.is_empty(), "the matches of the other tab were kept for this one");
        assert_eq!(app.docs[1].text, "abcde\n");
    }

    #[test]
    fn typing_after_a_reload_that_made_the_text_shorter_is_safe() {
        let dir = sandbox("cursor-reload");
        let f = dir.join("a.txt");
        std::fs::write(&f, "a long line of text\n".repeat(50)).unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        select(&screen, &mut app, 400, 900);
        screen.settle(&mut app);
        changed_elsewhere(&f, b"short");
        app.files_checked_at = f64::NEG_INFINITY;
        logic_on(&screen, &mut app);
        assert_eq!(app.docs[0].text, "short");
        screen.show(&mut app, vec![egui::Event::Text("x".into())], Modifiers::NONE);
        screen.settle(&mut app);
        assert_eq!(app.docs[0].text, "shortx");
        select(&screen, &mut app, 400, 900);
        screen.press(&mut app, command(), Key::X);
        screen.press(&mut app, Modifiers::NONE, Key::Backspace);
        screen.press(&mut app, command(), Key::G);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        screen.settle(&mut app);
        assert_eq!(app.docs[0].text, "short");
    }

    fn settle_place(app: &mut Stillpad, ctx: &egui::Context) {
        place_tick(app, ctx, 100.0, 100.0, false);
        place_tick(app, ctx, 100.0, 100.0, false);
        if let Some(at) = app.place_changed_at.as_mut() {
            *at -= PLACE_DELAY;
        }
        place_tick(app, ctx, 100.0, 100.0, false);
    }

    #[test]
    fn a_bad_byte_in_the_settings_does_not_cost_the_other_settings() {
        sandbox("settings-bad-byte");
        std::fs::write(Settings::path(), b"font_size=22\nscheme=nord\nauto_save=on\nupdate_asked=on\nlatest_release=v\xFF\n").unwrap();
        let mut app = app(Vec::new(), true);
        assert_eq!(app.settings.font_size, 22);
        assert!(app.settings.auto_save);
        let ctx = egui::Context::default();
        settle_place(&mut app, &ctx);
        let after = String::from_utf8_lossy(&std::fs::read(Settings::path()).unwrap()).into_owned();
        assert!(after.contains("window=100,100,"), "the window place wasn't saved:\n{after}");
        assert!(after.contains("font_size=22") && after.contains("scheme=nord") && after.contains("auto_save=on"), "the other settings were replaced by the defaults:\n{after}");
    }

    #[cfg(windows)]
    #[test]
    fn settings_that_could_not_be_read_at_start_are_never_replaced() {
        use std::os::windows::fs::OpenOptionsExt;
        sandbox("settings-locked");
        let kept = "font_size=22\nscheme=nord\nauto_save=on\nupdate_asked=on\n";
        std::fs::write(Settings::path(), kept).unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(Settings::path()).unwrap();
        let mut app = app(Vec::new(), true);
        drop(held);
        assert!(app.settings.unread);
        let ctx = egui::Context::default();
        settle_place(&mut app, &ctx);
        app.set_font_size(30);
        assert!(app.errors.iter().any(|e| e.contains("Couldn't save the settings")), "a setting that can't be kept should say so");
        let _ = app.keep_before_exit();
        assert_eq!(std::fs::read_to_string(Settings::path()).unwrap(), kept, "the settings file was replaced by the defaults");
        assert_eq!(Settings::load().font_size, 22);
    }

    #[test]
    fn a_settings_file_that_cannot_be_written_is_not_tried_every_second() {
        sandbox("settings-blocked");
        let mut app = app(Vec::new(), true);
        let ctx = egui::Context::default();
        let blocker = Settings::path().with_extension(format!("tmp{}", std::process::id()));
        std::fs::create_dir_all(&blocker).unwrap();
        settle_place(&mut app, &ctx);
        let at = app.place_changed_at.expect("a failed write must be tried again");
        assert!(at + PLACE_DELAY - app.now() > PLACE_RETRY - 2.0, "the next try comes too soon");
        place_tick(&mut app, &ctx, 400.0, 300.0, false);
        let at = app.place_changed_at.unwrap();
        assert!(at <= app.now(), "a new move should be saved after the usual wait");
        std::fs::remove_dir(&blocker).unwrap();
        place_tick(&mut app, &ctx, 400.0, 300.0, true);
        assert_eq!(Settings::load().window.map(|p| (p.x, p.y)), Some((400, 300)), "closing should still save the place");
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_was_busy_is_read_once_it_is_free() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = sandbox("busy-file");
        let f = dir.join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        changed_elsewhere(&f, b"two");
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "one");
        assert!(!app.docs[0].dirty());
        assert!(app.docs[0].changed_on_disk(), "saving should still ask");
        drop(held);
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "two", "a file that was busy for one check was never read again");
    }

    #[test]
    fn auto_save_works_again_after_a_reload_settles_a_conflict() {
        let dir = sandbox("paused-reload");
        let f = dir.join("a.txt");
        std::fs::write(&f, "start").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.settings.auto_save = true;
        let ctx = egui::Context::default();
        let id = app.docs[0].id;
        app.docs[0].text = "mine".into();
        app.edited_at.insert(id, app.now() - AUTO_SAVE_DELAY - 1.0);
        changed_elsewhere(&f, b"theirs");
        tick(&mut app, &ctx, true, false);
        assert_eq!(app.conflict, Some(id));
        app.conflict = None;
        assert!(app.auto_paused.contains(&id));
        app.docs[0].text = "start".into();
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, true, false);
        assert_eq!(app.docs[0].text, "theirs");
        app.docs[0].text.push('!');
        app.edited_at.insert(id, app.now() - AUTO_SAVE_DELAY - 1.0);
        tick(&mut app, &ctx, true, false);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "theirs!", "auto save stayed off for this tab though the conflict is over");
    }

    #[test]
    fn a_reload_does_not_rewrite_the_kept_tabs() {
        let dir = sandbox("reload-session");
        let f = dir.join("log.txt");
        std::fs::write(&f, "one").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        assert!(!app.session_changed);
        let before = std::fs::read(session_path()).unwrap();
        changed_elsewhere(&f, b"one\ntwo");
        app.files_checked_at = f64::NEG_INFINITY;
        app.session_saved_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "one\ntwo");
        assert!(!app.session_changed);
        assert!(std::fs::read(session_path()).unwrap() == before, "the kept tabs were written again though nothing in them changed");
        assert_eq!(kept(), vec![(Some(f.clone()), "one\ntwo".to_owned(), false)]);
        std::fs::remove_file(&f).unwrap();
        app.files_checked_at = f64::NEG_INFINITY;
        app.session_saved_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(kept(), vec![(Some(f), "one\ntwo".to_owned(), true)], "a deleted file's text must still go into the kept tabs at once");
    }

    #[test]
    fn mixed_line_endings_that_arrive_by_reload_are_mentioned_once() {
        let dir = sandbox("reload-mixed");
        let f = dir.join("a.txt");
        std::fs::write(&f, "a\r\nb\r\n").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        assert!(app.errors.is_empty());
        changed_elsewhere(&f, b"a\r\nb\nc\n");
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert!(app.docs[0].mixed_eol);
        assert_eq!(app.errors.len(), 1, "saving this tab will rewrite its line endings, and nothing said so");
        app.errors.clear();
        changed_elsewhere(&f, b"a\r\nb\nc\nd\n");
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "a\nb\nc\nd\n");
        assert!(app.errors.is_empty(), "the same file was mentioned again on its next reload");
    }

    #[test]
    fn a_file_replaced_by_a_folder_counts_as_gone() {
        let dir = sandbox("folder-gone");
        let f = dir.join("a.txt");
        std::fs::write(&f, "only copy").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        std::fs::remove_file(&f).unwrap();
        std::fs::create_dir(&f).unwrap();
        app.files_checked_at = f64::NEG_INFINITY;
        app.session_saved_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "only copy");
        assert!(app.docs[0].dirty(), "the file is gone (a folder has its name) but the tab still counts as saved");
        assert_eq!(kept(), vec![(Some(f.clone()), "only copy".to_owned(), true)]);
        tick(&mut app, &ctx, true, false);
        assert!(app.docs[0].dirty());
        std::fs::remove_dir(&f).unwrap();
        std::fs::write(&f, "only copy").unwrap();
        tick(&mut app, &ctx, false, false);
        tick(&mut app, &ctx, true, false);
        assert!(!app.docs[0].dirty(), "the same file came back");
    }

    fn rewrite_in_the_same_slot(path: &Path, bytes: &[u8]) {
        let before = std::fs::metadata(path).unwrap().modified().unwrap();
        std::fs::write(path, bytes).unwrap();
        std::fs::OpenOptions::new().write(true).open(path).unwrap().set_modified(before).unwrap();
    }

    #[test]
    fn a_change_inside_the_same_time_slot_is_noticed() {
        let dir = sandbox("same-slot");
        let f = dir.join("a.txt");
        std::fs::write(&f, "setting=0").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        let stamp = app.docs[0].stamp;
        rewrite_in_the_same_slot(&f, b"setting=1");
        assert_eq!(stamp_of(&f), stamp, "the test needs the same time and length");
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "setting=1", "a tab with nothing unsaved should follow the change");
        app.docs[0].text.push_str("\nmine");
        rewrite_in_the_same_slot(&f, b"setting=2");
        assert!(app.docs[0].changed_on_disk(), "saving would replace the other program's change without asking");
        assert!(!app.save(0, false, false));
        assert_eq!(app.conflict, Some(app.docs[0].id));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "setting=2");
    }

    #[test]
    fn a_change_right_after_our_own_save_is_noticed() {
        let dir = sandbox("same-slot-save");
        let f = dir.join("a.txt");
        std::fs::write(&f, "v1").unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        doc.text = "v2".into();
        assert!(doc.write(f.clone(), false).is_ok());
        assert!(!doc.changed_on_disk());
        rewrite_in_the_same_slot(&f, b"v3");
        doc.text = "v4".into();
        assert!(doc.changed_on_disk(), "a change in the same time slot as our own save went unseen");
    }

    #[test]
    fn a_settled_file_is_not_read_again() {
        let dir = sandbox("settled");
        let f = dir.join("old.txt");
        std::fs::write(&f, "old").unwrap();
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::OpenOptions::new().write(true).open(&f).unwrap().set_modified(long_ago).unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        assert!(!doc.unsettled, "a file last written an hour ago needs no second look");
        rewrite_in_the_same_slot(&f, b"new");
        assert!(!doc.changed_on_disk());
        assert!(!doc.reload_if_changed());
        let g = dir.join("new.txt");
        std::fs::write(&g, "new").unwrap();
        let mut doc = Doc::open(&g, 2).unwrap();
        assert!(doc.unsettled);
        std::fs::OpenOptions::new().write(true).open(&g).unwrap().set_modified(long_ago).unwrap();
        assert!(!doc.changed_on_disk(), "the same bytes with another time are no change");
        assert!(!doc.unsettled, "once the content is checked against an old enough time, it is settled");
    }

    #[cfg(windows)]
    #[test]
    fn a_file_busy_right_after_a_save_is_no_false_alarm() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = sandbox("busy-after-save");
        let f = dir.join("a.txt");
        std::fs::write(&f, "v1").unwrap();
        let mut doc = Doc::open(&f, 1).unwrap();
        doc.text = "v2".into();
        assert!(doc.write(f.clone(), false).is_ok());
        doc.text = "v3".into();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
        assert!(!doc.changed_on_disk(), "a file that is only busy was reported as changed by another program");
        drop(held);
        assert!(!doc.changed_on_disk());
        assert!(doc.write(f.clone(), false).is_ok());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "v3");
    }

    fn check_text(t: &Text) {
        let s = t.as_str();
        assert_eq!(t.lines, line_starts(s), "line index went wrong for {s:?}");
        assert_eq!(t.chars, s.chars().count(), "character count went wrong for {s:?}");
        assert_eq!(t.words, s.split_whitespace().count(), "word count went wrong for {s:?}");
        let mut b = t.block_at(0);
        let mut covered = vec![0usize; t.line_count()];
        let mut walked = 0;
        loop {
            assert!(b.start <= b.end && b.end - b.start <= SEG_BYTES + SEG_SLACK, "{b:?}");
            assert!(s.is_char_boundary(b.start) && s.is_char_boundary(b.end));
            assert_eq!(t.block_at(b.start), b, "a block's own start finds another block");
            covered[b.line] += b.end - b.start;
            walked += 1;
            match t.next_block(b) {
                Some(n) => {
                    assert_eq!(t.prev_block(n), Some(b), "walking back doesn't undo walking on");
                    assert!(n.start > b.start || n.line > b.line);
                    b = n;
                }
                None => break,
            }
        }
        assert_eq!(b.line, t.line_count() - 1);
        for line in 0..t.line_count() {
            assert_eq!(covered[line], t.line_end(line) - t.line_start(line), "line {line} isn't covered by its blocks once");
        }
        assert!(walked >= t.line_count());
        for at in 0..=s.len() {
            if s.is_char_boundary(at) {
                let b = t.block_at(at);
                assert!(b.start <= at && (at < b.end || at == b.end && (t.last_in_line(b) || b.start == b.end)), "{at} not in {b:?}");
            }
        }
    }

    #[test]
    fn the_text_keeps_its_lines_counts_and_blocks_right_through_any_edit() {
        let pieces = ["", "a", "\n", "word ", "héllo wörld\n", "😀😀", "\t", "  ", "\n\n", "x\ny"];
        let mut seed: u64 = 12345;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n.max(1)
        };
        let mut t = Text::new(format!("{}\n{}\nend", "é".repeat(SEG_BYTES), "ab".repeat(SEG_BYTES * 3 / 2)));
        check_text(&t);
        for _ in 0..400 {
            let len = t.len();
            let mut a = next(len + 1);
            let mut b = (a + next(40)).min(len);
            while !t.is_char_boundary(a) {
                a -= 1;
            }
            while !t.is_char_boundary(b) {
                b += 1;
            }
            let mut with = String::new();
            for _ in 0..next(4) {
                with.push_str(pieces[next(pieces.len())]);
            }
            if next(20) == 0 {
                with.push_str(&"z".repeat(SEG_BYTES + next(3)));
            }
            let before = t.version();
            let mut want = t.as_str().to_owned();
            want.replace_range(a..b, &with);
            t.splice(a..b, &with);
            assert_eq!(t.as_str(), want);
            assert_ne!(t.version(), before);
            check_text(&t);
        }
        for exact in [0, 1, SEG_BYTES - 1, SEG_BYTES, SEG_BYTES + 1, SEG_BYTES * 2, SEG_BYTES * 3] {
            check_text(&Text::new("q".repeat(exact)));
            check_text(&Text::new(format!("{}\n", "q".repeat(exact))));
            check_text(&Text::new(format!("{}\nend", "🙂".repeat(exact / 4))));
            check_text(&Text::new(format!("{} {}", "q".repeat(exact), "w ".repeat(exact))));
        }
        let spaced = Text::new("word ".repeat(2000));
        let mut b = spaced.block_at(0);
        while let Some(n) = spaced.next_block(b) {
            assert!(spaced[..n.start].ends_with(' '), "a long line was cut in the middle of a word at {}", n.start);
            b = n;
        }
    }

    #[test]
    fn counting_words_matches_splitting_on_whitespace() {
        for s in ["", " ", "a", " a ", "a b", "a\u{a0}b", "a\u{2003}b c", "😀 ok\tthen\nnext", "x\u{85}y", "日本語 テキスト"] {
            assert_eq!(count_words(s), s.split_whitespace().count(), "{s:?}");
        }
    }

    #[test]
    fn undo_joins_typing_and_takes_back_exactly_what_was_done() {
        let mut doc = Doc::new(1);
        for (i, c) in ["a", "b", "c"].iter().enumerate() {
            let at = doc.view.cursor;
            doc.edit(at..at, c, EditKind::Type, i as f64 * 0.2);
        }
        doc.edit(3..3, " later", EditKind::Type, 10.0);
        assert_eq!(doc.text, "abc later");
        assert!(doc.undo_step(false));
        assert_eq!(doc.text, "abc");
        assert_eq!(doc.view.cursor, 3);
        assert!(doc.undo_step(false));
        assert_eq!(doc.text, "", "quick typing should come back as one step");
        assert!(!doc.undo_step(false));
        assert!(doc.undo_step(true));
        assert!(doc.undo_step(true));
        assert_eq!(doc.text, "abc later");
        assert!(!doc.undo_step(true));
        doc.view.put(9, false);
        for i in 0..3 {
            let at = doc.view.cursor;
            doc.edit(prev_char(&doc.text, at)..at, "", EditKind::Erase, 20.0 + i as f64 * 0.1);
        }
        assert_eq!(doc.text, "abc la");
        doc.view.put(0, false);
        doc.edit(0..1, "", EditKind::Erase, 30.0);
        doc.edit(0..1, "", EditKind::Erase, 30.1);
        assert_eq!(doc.text, "c la");
        assert!(doc.undo_step(false));
        assert_eq!(doc.text, "abc la", "forward deletes should come back as one step");
        assert!(doc.undo_step(false));
        assert_eq!(doc.text, "abc later", "backspaces should come back as one step");
        doc.edit(0..0, "new ", EditKind::Other, 40.0);
        assert!(!doc.undo_step(true), "a new change should drop what could be redone");
    }

    #[test]
    fn undo_never_applies_to_text_that_was_replaced_from_outside() {
        let mut doc = Doc::new(1);
        doc.edit(0..0, "typed", EditKind::Type, 0.0);
        doc.text = "reloaded from disk".into();
        assert!(!doc.undo_step(false));
        assert_eq!(doc.text, "reloaded from disk");
        doc.edit(0..0, "x", EditKind::Type, 5.0);
        assert!(doc.undo_step(false));
        assert_eq!(doc.text, "reloaded from disk");
    }

    #[test]
    fn undo_lets_go_of_old_steps_past_its_memory_but_keeps_the_newest() {
        let mut doc = Doc::new(1);
        let chunk = "y".repeat(UNDO_KEEP / 4);
        for i in 0..6 {
            let end = doc.text.len();
            doc.edit(end..end, &chunk, EditKind::Other, i as f64 * 10.0);
        }
        assert!(doc.undo.bytes <= UNDO_KEEP);
        assert!(doc.undo.done.len() < 6);
        let huge = "z".repeat(UNDO_KEEP * 2);
        let end = doc.text.len();
        doc.edit(end..end, &huge, EditKind::Other, 100.0);
        assert_eq!(doc.undo.done.len(), 1, "the newest step must stay even when it's over the limit");
        assert!(doc.undo_step(false));
        assert_eq!(doc.text.len(), chunk.len() * 6);
    }

    #[test]
    fn line_endings_turn_into_newlines_in_place_and_lone_returns_stay() {
        assert_eq!(crlf_to_lf("a\r\nb\r\n".into()), "a\nb\n");
        assert_eq!(crlf_to_lf("a\rb\r\r\nc\r".into()), "a\rb\r\nc\r");
        assert_eq!(crlf_to_lf("é\r\n😀".into()), "é\n😀");
        assert!(decode(vec![0xEF, 0xBB, 0xBF, b'h', b'i']).unwrap() == ("hi".to_owned(), Encoding::Utf8Bom));
        assert!(decode(vec![b'c', 0xE9]).unwrap() == ("cé".to_owned(), Encoding::Ansi));
    }

    #[test]
    fn keys_move_select_indent_and_undo_in_the_text() {
        let dir = sandbox("editor-keys");
        let f = dir.join("a.txt");
        std::fs::write(&f, "    indented line\nsecond word here\nthird").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let at = |app: &Stillpad| app.docs[0].view.cursor;
        let shift = Modifiers { shift: true, ..Modifiers::NONE };
        let word = if cfg!(target_os = "macos") { Modifiers { alt: true, ..Modifiers::NONE } } else { Modifiers { ctrl: true, command: true, ..Modifiers::NONE } };
        select(&screen, &mut app, 10, 10);
        screen.press(&mut app, Modifiers::NONE, Key::Home);
        assert_eq!(at(&app), 4, "Home goes to the start of the words first");
        screen.press(&mut app, Modifiers::NONE, Key::Home);
        assert_eq!(at(&app), 0, "then to the very start");
        screen.press(&mut app, Modifiers::NONE, Key::End);
        assert_eq!(at(&app), 17);
        screen.press(&mut app, Modifiers::NONE, Key::ArrowDown);
        assert_eq!(at(&app), 34, "down keeps to the end of a shorter line");
        screen.press(&mut app, Modifiers::NONE, Key::ArrowDown);
        assert_eq!(at(&app), 40);
        screen.press(&mut app, Modifiers::NONE, Key::ArrowUp);
        screen.press(&mut app, Modifiers::NONE, Key::ArrowUp);
        assert_eq!(at(&app), 17, "up and down remember the column they started in");
        select(&screen, &mut app, 18, 18);
        screen.press(&mut app, word, Key::ArrowRight);
        assert_eq!(at(&app), if cfg!(target_os = "macos") { 24 } else { 25 });
        select(&screen, &mut app, 29, 29);
        screen.press(&mut app, Modifiers { shift: true, ..word }, Key::ArrowLeft);
        assert_eq!(app.docs[0].view.range(), (25, 29));
        screen.show(&mut app, vec![egui::Event::Text("phrase".into())], Modifiers::NONE);
        assert_eq!(app.docs[0].text, "    indented line\nsecond phrase here\nthird");
        select(&screen, &mut app, 20, 38);
        screen.press(&mut app, Modifiers::NONE, Key::Tab);
        assert_eq!(app.docs[0].text, "    indented line\n\tsecond phrase here\n\tthird", "Tab indents every chosen line");
        screen.press(&mut app, shift, Key::Tab);
        screen.press(&mut app, shift, Key::Tab);
        assert_eq!(app.docs[0].text, "    indented line\nsecond phrase here\nthird");
        select(&screen, &mut app, 0, 0);
        screen.press(&mut app, shift, Key::Tab);
        assert_eq!(app.docs[0].text, "indented line\nsecond phrase here\nthird", "Shift+Tab takes out one indent");
        screen.press(&mut app, command(), Key::A);
        assert_eq!(app.docs[0].view.range(), (0, app.docs[0].text.len()));
        screen.press(&mut app, Modifiers::NONE, Key::Delete);
        assert_eq!(app.docs[0].text, "");
        for _ in 0..5 {
            screen.press(&mut app, command(), Key::Z);
        }
        assert_eq!(app.docs[0].text, "    indented line\nsecond word here\nthird");
        assert!(!app.docs[0].dirty());
        screen.press(&mut app, Modifiers { shift: true, ..command() }, Key::Z);
        assert_eq!(app.docs[0].text, "    indented line\nsecond phrase here\nthird");
        select(&screen, &mut app, 6, 6);
        screen.press(&mut app, Modifiers::NONE, Key::Enter);
        assert_eq!(app.docs[0].text, "    in\ndented line\nsecond phrase here\nthird");
        assert_eq!(at(&app), 7);
        screen.press(&mut app, word, Key::Backspace);
        assert_eq!(app.docs[0].text, "    indented line\nsecond phrase here\nthird", "Ctrl+Backspace at a line start joins the lines");
        screen.press(&mut app, word, Key::Backspace);
        assert_eq!(app.docs[0].text, "    dented line\nsecond phrase here\nthird");
    }

    #[test]
    fn page_keys_move_by_a_screen_and_the_view_follows() {
        let dir = sandbox("editor-pages");
        let f = dir.join("a.txt");
        let text: String = (1..=500).map(|n| format!("line {n}\n")).collect();
        std::fs::write(&f, &text).unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        screen.press(&mut app, Modifiers::NONE, Key::PageDown);
        screen.settle(&mut app);
        let line = app.docs[0].text.line_of(app.docs[0].view.cursor);
        assert!(line > 10 && line < 60, "PageDown went to line {line}");
        let top = app.docs[0].text.line_of(app.docs[0].view.top);
        assert!(top > 5 && top <= line, "the view didn't follow: top line {top}, cursor line {line}");
        screen.press(&mut app, Modifiers::NONE, Key::PageUp);
        screen.settle(&mut app);
        assert_eq!(app.docs[0].text.line_of(app.docs[0].view.cursor), 0);
        assert_eq!(app.docs[0].view.top, 0);
        assert_eq!(app.docs[0].view.dy, -TOP_PAD);
    }

    #[test]
    fn typing_through_an_input_method_shows_the_draft_then_keeps_only_the_result() {
        let dir = sandbox("editor-ime");
        let f = dir.join("a.txt");
        std::fs::write(&f, "ab").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        select(&screen, &mut app, 1, 1);
        let ime = |e: egui::ImeEvent| egui::Event::Ime(e);
        screen.show(&mut app, vec![ime(egui::ImeEvent::Preedit { text: "ni".into(), active_range_chars: None })], Modifiers::NONE);
        assert_eq!(app.docs[0].text, "anib");
        screen.show(&mut app, vec![ime(egui::ImeEvent::Preedit { text: "你".into(), active_range_chars: None })], Modifiers::NONE);
        assert_eq!(app.docs[0].text, "a你b");
        screen.show(&mut app, vec![ime(egui::ImeEvent::Commit("你好".into()))], Modifiers::NONE);
        assert_eq!(app.docs[0].text, "a你好b");
        assert_eq!(app.docs[0].view.cursor, 1 + "你好".len());
        screen.press(&mut app, command(), Key::Z);
        assert_eq!(app.docs[0].text, "ab", "undo should take back the result, and no draft is left");
        assert!(!app.docs[0].dirty());
    }

    #[test]
    fn copy_cut_and_paste_use_the_clipboard_and_keep_newlines_plain() {
        let dir = sandbox("editor-clipboard");
        let f = dir.join("a.txt");
        std::fs::write(&f, "alpha beta").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        select(&screen, &mut app, 0, 5);
        let out = screen.output(&mut app, vec![egui::Event::Cut], Modifiers::NONE);
        assert!(out.commands.iter().any(|c| matches!(c, egui::OutputCommand::CopyText(t) if t == "alpha")), "cut didn't put the text on the clipboard");
        assert_eq!(app.docs[0].text, " beta");
        screen.show(&mut app, vec![egui::Event::Paste("one\r\ntwo".into())], Modifiers::NONE);
        assert_eq!(app.docs[0].text, "one\ntwo beta");
    }

    #[test]
    fn a_big_file_that_grows_is_still_followed() {
        let dir = sandbox("grows-big");
        let f = dir.join("big.log");
        std::fs::write(&f, "small").unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        let big = "a line of a log that keeps growing\n".repeat(400_000);
        changed_elsewhere(&f, big.as_bytes());
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text.len(), big.len());
        assert_eq!(app.docs[0].text.line_count(), 400_001);
        assert!(!app.docs[0].dirty());
        changed_elsewhere(&f, b"small again");
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, false, false);
        assert_eq!(app.docs[0].text, "small again");
    }

    #[test]
    fn a_slow_check_makes_the_next_one_wait() {
        let dir = sandbox("slow-check");
        let f = dir.join("big.log");
        let line = "2026-12-21 12:00:00 INFO something happened in the service, id=123456\r\n";
        let text = line.repeat((8 * 1024 * 1024 - 4096) / line.len());
        std::fs::write(&f, &text).unwrap();
        let mut app = app(vec![f.clone()], true);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, false, false);
        changed_elsewhere(&f, format!("{text}one more line\r\n").as_bytes());
        app.files_checked_at = f64::NEG_INFINITY;
        let began = app.now();
        tick(&mut app, &ctx, false, false);
        let took = app.now() - began;
        assert!(app.docs[0].text.ends_with("one more line\n"));
        assert!(app.files_checked_at - began > took * 4.0, "the next check isn't pushed back after a slow one ({took} s)");
        assert!(app.files_checked_at - began < FILE_CHECK_MAX + took);
        let g = dir.join("small.txt");
        std::fs::write(&g, "x").unwrap();
        let mut quick = Stillpad::new(vec![g], false, Arc::new(std::sync::Mutex::new(Some(Vec::new()))), None);
        quick.files_checked_at = f64::NEG_INFINITY;
        let began = quick.now();
        tick(&mut quick, &ctx, false, false);
        let took = quick.now() - began;
        assert!(quick.files_checked_at - began <= took * 10.0, "a quick check shouldn't delay the next one");
    }

    #[test]
    fn a_window_place_is_checked_with_the_screen_as_it_is_now() {
        let screen = [0, 0, 1920, 1040];
        let normal = Place { x: 200, y: 100, width: 960.0, height: 640.0, scale: 1.0 };
        assert_eq!(fit_in(normal, screen, 1.0), normal);
        let half_off = Place { x: -1100, y: 100, width: 960.0, height: 640.0, scale: 1.5 };
        assert_eq!(fit_in(half_off, screen, 1.5), half_off, "340 px of the bar still show at the old scale");
        let moved = fit_in(half_off, screen, 1.0);
        assert_eq!((moved.x, moved.y), (0, 100), "at the new scale the window is 960 px wide and would sit wholly off the screen");
        let under = Place { x: 200, y: 1030, width: 960.0, height: 640.0, scale: 1.0 };
        assert_eq!(fit_in(under, screen, 1.0).y, 400);
        let above = Place { x: 200, y: -50, width: 960.0, height: 640.0, scale: 1.0 };
        assert_eq!(fit_in(above, screen, 1.0).y, 0);
        let too_big = Place { x: 2500, y: 500, width: 5000.0, height: 3000.0, scale: 2.0 };
        assert_eq!((fit_in(too_big, screen, 2.0).x, fit_in(too_big, screen, 2.0).y), (0, 0));
        let left_bar = [200, 0, 3840, 2100];
        for x in [i32::MIN, i32::MIN + 1, -1_000_000, i32::MAX - 1, i32::MAX] {
            for y in [i32::MIN, 0, i32::MAX] {
                let far = Place { x, y, width: MIN_WIDTH, height: MIN_HEIGHT, scale: 0.25 };
                for (work, scale) in [(screen, 1.0), (left_bar, 0.25), (left_bar, 3.0)] {
                    let back = fit_in(far, work, scale);
                    assert!(back.x >= work[0] && back.x < work[2], "x {x} stayed off the screen: {}", back.x);
                    assert!(back.y >= work[1] && back.y < work[3], "y {y} stayed off the screen: {}", back.y);
                }
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_real_screens_can_be_asked_about_a_place() {
        let far = Place { x: 1_000_000, y: 1_000_000, width: 960.0, height: 640.0, scale: 1.0 };
        let back = fit_on_screen(far);
        assert!(back != far, "a place far off every screen was kept");
        assert_eq!(fit_on_screen(back), back, "a place already moved onto a screen should stay put");
    }

    fn step(screen: &mut Screen, app: &mut Stillpad, seconds: f64, events: Vec<egui::Event>, modifiers: Modifiers) -> Vec<ViewportCommand> {
        screen.time += seconds;
        let mut raw = window_state(true, false);
        raw.time = Some(screen.time);
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0)));
        raw.events = std::iter::once(egui::Event::ModifiersChanged(modifiers)).chain(events).collect();
        let mut frame = eframe::Frame::_new_kittest();
        let out = screen.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let commands = out.viewport_output.values().flat_map(|v| v.commands.clone()).collect();
        out.drop_without_applying_deltas();
        commands
    }

    fn double_click(screen: &mut Screen, app: &mut Stillpad, at: egui::Pos2) -> Vec<ViewportCommand> {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let mut commands = step(screen, app, 0.02, vec![egui::Event::PointerMoved(at)], Modifiers::NONE);
        commands.extend(step(screen, app, 0.02, vec![button(true)], Modifiers::NONE));
        commands.extend(step(screen, app, 0.02, vec![button(false)], Modifiers::NONE));
        for _ in 0..3 {
            commands.extend(step(screen, app, 0.02, Vec::new(), Modifiers::NONE));
        }
        commands.extend(step(screen, app, 0.02, vec![button(true)], Modifiers::NONE));
        commands.extend(step(screen, app, 0.02, vec![button(false)], Modifiers::NONE));
        for _ in 0..40 {
            commands.extend(step(screen, app, 0.02, Vec::new(), Modifiers::NONE));
        }
        commands
    }

    #[test]
    fn a_double_click_on_a_tabs_cross_never_maximises_the_window() {
        sandbox("cross-double-click");
        let mut app = app(Vec::new(), true);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let maximised = |commands: &[ViewportCommand]| commands.iter().any(|c| matches!(c, ViewportCommand::Maximized(_)));
        let first = app.docs[0].id;
        let cross = egui::pos2(ICON_SLOT + 1.0 + TAB_MAX_WIDTH - 18.0, 24.0);
        let commands = double_click(&mut screen, &mut app, cross);
        assert_ne!(app.docs[0].id, first, "the cross should have closed the only tab");
        assert!(app.docs.len() == 1 && app.docs[0].is_blank());
        assert!(!maximised(&commands), "the second click fell through to the bar behind the tabs and changed the window's size");
        app.new_tab();
        app.new_tab();
        screen.settle(&mut app);
        let last_cross = egui::pos2(ICON_SLOT + 1.0 + (TAB_MAX_WIDTH + 2.0) * 2.0 + TAB_MAX_WIDTH - 18.0, 24.0);
        let commands = double_click(&mut screen, &mut app, last_cross);
        assert!(app.docs.len() < 3, "the cross should have closed the last tab in the row");
        assert!(!maximised(&commands), "closing the last tab in the row with a double click changed the window's size");
        let bar = egui::pos2(ICON_SLOT + 1.0 + (TAB_MAX_WIDTH + 2.0) * 3.0 + 20.0, 20.0);
        let tabs = app.docs.len();
        let commands = double_click(&mut screen, &mut app, bar);
        assert!(maximised(&commands), "a double click on the empty bar should still maximise");
        assert_eq!(app.docs.len(), tabs);
    }

    fn key_down(key: Key, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    #[test]
    fn a_big_file_opens_scrolls_and_takes_typing_quickly() {
        let dir = sandbox("big-file");
        let f = dir.join("huge.log");
        let line = "2026-12-21 12:00:00 INFO something happened in the service, id=123456\r\n";
        let count = 300_000;
        std::fs::write(&f, line.repeat(count)).unwrap();
        let mut app = app(vec![f.clone()], true);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        assert_eq!(app.docs[0].text.line_count(), count + 1);
        screen.press(&mut app, command(), Key::End);
        screen.settle(&mut app);
        let end = app.docs[0].text.len();
        assert_eq!(app.docs[0].view.cursor, end);
        assert!(app.docs[0].view.top > end - 10_000, "the end wasn't brought into view");
        let began = std::time::Instant::now();
        for _ in 0..20 {
            screen.show(&mut app, vec![egui::Event::Text("x".into())], Modifiers::NONE);
        }
        let took = began.elapsed().as_secs_f64();
        assert!(app.docs[0].text.ends_with(&"x".repeat(20)));
        assert!(took < 5.0, "typing into a big file is slow: {took} s for 20 keys");
        screen.press(&mut app, command(), Key::Z);
        screen.settle(&mut app);
        assert_eq!(app.docs[0].text.len(), end);
        assert!(!app.docs[0].dirty(), "undoing every change should leave it unchanged");
        screen.press(&mut app, command(), Key::Home);
        screen.settle(&mut app);
        assert_eq!((app.docs[0].view.cursor, app.docs[0].view.top), (0, 0));
    }

    #[test]
    fn a_file_that_grew_big_while_closed_opens_with_the_other_tabs() {
        let dir = sandbox("big-at-start");
        let f = dir.join("grows.log");
        std::fs::write(&f, "small").unwrap();
        let g = dir.join("edited.txt");
        std::fs::write(&g, "base").unwrap();
        let mut first = app(vec![f.clone(), g.clone()], true);
        first.docs[1].text = "base plus mine".into();
        first.new_tab();
        first.docs[2].text = "unsaved note".into();
        first.save_session_now();
        let big = 9 * 1024 * 1024;
        std::fs::write(&f, vec![b'x'; big]).unwrap();
        std::fs::write(&g, vec![b'y'; big]).unwrap();
        let second = app(Vec::new(), true);
        let sizes: Vec<usize> = second.docs.iter().map(|d| d.text.len()).collect();
        assert_eq!(sizes, [big, "base plus mine".len(), "unsaved note".len()], "unsaved text was lost");
        assert!(!second.docs[0].dirty());
        assert!(second.docs[1..].iter().all(|d| d.dirty()));
        assert!(second.errors.is_empty(), "{:?}", second.errors);
    }

    #[test]
    fn a_new_tab_past_the_end_of_a_full_tab_row_is_brought_into_view() {
        sandbox("reveal-new-tab");
        let mut app = app(Vec::new(), true);
        for _ in 0..11 {
            app.new_tab();
        }
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let row_end = 960.0 - WINDOW_BUTTON_WIDTH * 3.0 - 48.0;
        screen.click(&mut app, row_end - 50.0, 22.0);
        assert_eq!(app.active, 11, "the test expects the last tab at the right end of the row");
        step(&mut screen, &mut app, 0.02, vec![key_down(Key::N, command())], command());
        for _ in 0..60 {
            step(&mut screen, &mut app, 0.02, Vec::new(), Modifiers::NONE);
        }
        assert_eq!((app.docs.len(), app.active), (13, 12));
        screen.click(&mut app, row_end - 50.0, 22.0);
        assert_eq!(app.active, 12, "the tab that just opened was left out of sight past the end of the row");
        assert_eq!(app.docs.len(), 13);
    }

    #[test]
    fn a_tab_that_is_still_growing_in_cannot_be_closed_where_it_is_not_drawn() {
        sandbox("growing-close");
        let mut app = app(Vec::new(), true);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        step(&mut screen, &mut app, 0.01, vec![key_down(Key::N, command())], command());
        step(&mut screen, &mut app, 0.01, Vec::new(), Modifiers::NONE);
        assert_eq!(app.docs.len(), 2);
        let cross = egui::pos2(ICON_SLOT + 1.0 + TAB_MAX_WIDTH + 2.0 + TAB_MAX_WIDTH - 18.0, 30.0);
        let button = |pressed| egui::Event::PointerButton { pos: cross, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        step(&mut screen, &mut app, 0.01, vec![egui::Event::PointerMoved(cross)], Modifiers::NONE);
        step(&mut screen, &mut app, 0.01, vec![button(true)], Modifiers::NONE);
        step(&mut screen, &mut app, 0.01, vec![button(false)], Modifiers::NONE);
        step(&mut screen, &mut app, 0.01, Vec::new(), Modifiers::NONE);
        assert_eq!(app.docs.len(), 2, "a click on the empty tab bar closed the tab that was still growing in");
        screen.settle(&mut app);
        screen.click(&mut app, cross.x, 24.0);
        assert_eq!(app.docs.len(), 1, "once the tab has grown in, its cross must work");
    }

    #[test]
    fn closing_a_tab_whose_file_has_just_been_deleted_asks_first() {
        for last_tab_closes in [false, true] {
            let dir = sandbox("close-just-deleted");
            let f = dir.join("only.txt");
            std::fs::write(&f, "the only copy").unwrap();
            let mut app = app(vec![f.clone()], true);
            app.settings.close_with_last_tab = last_tab_closes;
            let id = app.docs[0].id;
            std::fs::remove_file(&f).unwrap();
            app.request_close_tab(0);
            assert_eq!(app.asking, Some(id), "the tab closed without a question, and its text was the last copy");
            assert_eq!(texts(&app), vec!["the only copy"]);
            assert!(!app.quit && !app.allow_close);
            app.save_session_now();
            assert_eq!(kept(), vec![(Some(f.clone()), "the only copy".to_owned(), true)]);
            app.new_tab();
            app.asking = None;
            app.request_close_tab(0);
            assert_eq!(app.asking, Some(id), "with two tabs open it closed without a question");
        }
    }

    fn answer_dont_save(screen: &mut Screen, app: &mut Stillpad) -> bool {
        let Some(id) = app.asking else { return false };
        for y in (300..420).step_by(6) {
            for x in (300..660).step_by(12) {
                screen.click(app, x as f32, y as f32);
                app.pending = None;
                if app.index_of(id).is_none() {
                    return true;
                }
                if app.asking.is_none() {
                    let i = app.index_of(id).unwrap();
                    app.request_close_tab(i);
                    screen.settle(app);
                }
            }
        }
        false
    }

    #[test]
    fn dont_save_on_the_last_tab_leaves_one_blank_tab_and_stillpad_open() {
        sandbox("last-tab-dont-save");
        let mut app = app(Vec::new(), true);
        let mut screen = Screen::new(&mut app);
        let old = app.docs[0].id;
        app.docs[0].text = "thrown away on purpose".into();
        app.touch();
        app.edited_at.insert(old, 0.0);
        app.auto_paused.insert(old);
        screen.press(&mut app, command(), Key::W);
        assert_eq!(app.asking, Some(old));
        screen.settle(&mut app);
        assert!(answer_dont_save(&mut screen, &mut app), "the Don't save button was not found");
        assert_eq!(app.docs.len(), 1);
        assert!(app.docs[0].is_blank() && app.docs[0].id != old);
        assert!(!app.quit && !app.allow_close && app.asking.is_none());
        assert!(!app.edited_at.contains_key(&old) && !app.auto_paused.contains(&old), "auto save still remembers the closed tab");
        assert_eq!(app.incoming.lock().unwrap().as_ref().map(|q| q.len()), Some(0), "the hand-over must stay open");
        screen.settle(&mut app);
        assert_eq!(screen.focus(), editor_of(&app), "the keyboard should be on the new blank tab");
        screen.show(&mut app, vec![egui::Event::Text("next note".into())], Modifiers::NONE);
        assert_eq!(texts(&app), vec!["next note"]);
        app.save_session_now();
        assert_eq!(kept(), vec![(None, "next note".to_owned(), true)]);
    }

    #[test]
    fn saving_the_last_tab_on_the_way_out_writes_the_file_then_leaves_a_blank_tab() {
        let dir = sandbox("last-tab-save");
        let f = dir.join("a.txt");
        std::fs::write(&f, "old").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.docs[0].text = "new".into();
        app.request_close_tab(0);
        assert!(app.asking.is_some());
        app.asking = None;
        assert!(app.save(0, false, true));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new");
        assert!(app.docs.len() == 1 && app.docs[0].is_blank() && !app.quit);
        assert_eq!(kept(), vec![(None, String::new(), false)], "the kept tabs should hold the blank tab straight away");

        std::fs::write(&f, "old").unwrap();
        app.open_path(&f);
        assert_eq!(app.docs.len(), 1, "the file should take the blank tab's place");
        app.docs[0].text = "mine".into();
        changed_elsewhere(&f, b"theirs");
        assert!(!app.save(0, false, true));
        assert_eq!(app.conflict, Some(app.docs[0].id));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "theirs");
        assert_eq!(texts(&app), vec!["mine"], "the tab must stay until the question is answered");
    }

    #[test]
    fn the_last_tab_of_a_window_without_a_session_is_replaced_and_its_crash_copy_goes() {
        sandbox("alone-last-tab-stays");
        let mut app = app(Vec::new(), false);
        app.docs[0].text = "typed, then thrown away".into();
        app.touch();
        app.flush_session();
        assert_eq!(recovered(), vec!["typed, then thrown away"]);
        app.request_close_tab(0);
        assert!(app.asking.is_some(), "unsaved text must ask first in this window too");
        app.asking = None;
        app.remove_tab(0);
        assert!(app.docs.len() == 1 && app.docs[0].is_blank() && !app.quit && !app.allow_close);
        app.flush_session();
        assert!(recovered().is_empty(), "a crash copy of text the user threw away was left behind");
        assert!(!session_path().exists(), "this window must never write the kept tabs");
        let ctx = egui::Context::default();
        let commands = tick(&mut app, &ctx, true, true);
        assert!(app.allow_close && !commands.iter().any(|c| matches!(c, ViewportCommand::CancelClose)));
    }

    #[test]
    fn a_file_handed_over_after_the_last_tab_closed_takes_the_blank_tabs_place() {
        let dir = sandbox("last-tab-then-hand-over");
        let f = dir.join("first.txt");
        std::fs::write(&f, "first").unwrap();
        let g = dir.join("second.txt");
        std::fs::write(&g, "second").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.request_close_tab(0);
        assert!(app.docs[0].is_blank());
        app.incoming.lock().unwrap().as_mut().unwrap().push(vec![g.clone()]);
        let ctx = egui::Context::default();
        tick(&mut app, &ctx, true, false);
        assert_eq!(texts(&app), vec!["second"]);
        assert!(!app.quit && !app.allow_close);
        app.save_session_now();
        assert_eq!(kept(), vec![(Some(g), "second".to_owned(), false)]);
    }

    fn storm(seed: u64, steps: usize) {
        let dir = sandbox(&format!("tab-storm-{seed}"));
        let files: Vec<PathBuf> = (0..3).map(|n| dir.join(format!("f{n}.txt"))).collect();
        for f in &files {
            std::fs::write(f, "on disk").unwrap();
        }
        let mut app = app(if seed % 2 == 0 { files } else { Vec::new() }, true);
        let mut screen = Screen::new(&mut app);
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = move |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        let mut typed: Vec<String> = Vec::new();
        let mut pos = egui::pos2(100.0, 20.0);
        let mut down = [false; 2];
        let buttons = [egui::PointerButton::Primary, egui::PointerButton::Middle];
        for n in 0..steps {
            let seconds = (1 + next(40)) as f64 / 1000.0;
            let mut events = Vec::new();
            let mut modifiers = Modifiers::NONE;
            if app.asking.is_some() && next(3) == 0 {
                events.push(key_down(Key::Escape, Modifiers::NONE));
            } else {
                match next(16) {
                    0..=3 => {
                        pos = egui::pos2(next(960) as f32, next(40) as f32);
                        events.push(egui::Event::PointerMoved(pos));
                    }
                    4 => {
                        pos = egui::pos2(pos.x + next(300) as f32 - 150.0, pos.y);
                        events.push(egui::Event::PointerMoved(pos));
                    }
                    5..=8 => {
                        let which = usize::from(next(4) == 0);
                        down[which] = !down[which];
                        events.push(egui::Event::PointerButton { pos, button: buttons[which], pressed: down[which], modifiers: Modifiers::NONE });
                    }
                    9 if next(3) == 0 => {
                        modifiers = command();
                        events.push(key_down(Key::N, modifiers));
                    }
                    10 => {
                        modifiers = command();
                        events.push(key_down(Key::W, modifiers));
                    }
                    11 => {
                        modifiers = Modifiers::CTRL;
                        events.push(key_down(Key::Tab, modifiers));
                    }
                    12 => events.push(egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        delta: Vec2::new(0.0, if next(2) == 0 { -1.0 } else { 1.0 }),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: Modifiers::NONE,
                    }),
                    13 if app.asking.is_none() && next(12) == 0 => {
                        let words = format!("<{n}>");
                        let active = app.active;
                        app.docs[active].text.push_str(&words);
                        app.touch();
                        typed.push(words);
                    }
                    _ => {}
                }
            }
            step(&mut screen, &mut app, seconds, events, modifiers);
            app.pending = None;
            assert!(!app.docs.is_empty() && app.active < app.docs.len(), "seed {seed}, step {n}: the shown tab is out of range");
            assert!(!app.quit && !app.allow_close, "seed {seed}, step {n}: Stillpad is closing");
            assert!(app.errors.is_empty(), "seed {seed}, step {n}: {:?}", app.errors);
            for words in &typed {
                assert!(app.docs.iter().any(|d| d.text.contains(words)), "seed {seed}, step {n}: unsaved text {words} went without an answer");
            }
        }
        for which in 0..2 {
            if down[which] {
                let up = egui::Event::PointerButton { pos, button: buttons[which], pressed: false, modifiers: Modifiers::NONE };
                step(&mut screen, &mut app, 0.01, vec![up], Modifiers::NONE);
            }
        }
        screen.settle(&mut app);
        assert!(app.w.panes[0].tab_born.is_empty() && app.w.panes[0].tab_ghosts.is_empty(), "seed {seed}: the tab animation never finished");
        let mut ids: Vec<u64> = app.docs.iter().map(|d| d.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), app.docs.len(), "seed {seed}: two tabs share an id");
    }

    #[test]
    fn no_storm_of_clicks_drags_and_shortcuts_on_the_tabs_drops_unsaved_text() {
        for seed in 1..=8 {
            storm(seed, 2500);
        }
    }

    #[test]
    fn text_written_in_pieces_is_the_same_as_text_written_whole() {
        let dir = sandbox("pieces");
        let text = "añ€ a line\n\n\ttab — “q”\n".repeat(FEED_BYTES / 9);
        for encoding in [Encoding::Utf8, Encoding::Utf8Bom, Encoding::Utf16Le, Encoding::Utf16Be, Encoding::Ansi] {
            for crlf in [true, false] {
                let whole = if crlf { text.replace('\n', "\r\n") } else { text.clone() };
                let want: Vec<u8> = match encoding {
                    Encoding::Utf8 => whole.clone().into_bytes(),
                    Encoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], whole.as_bytes()].concat(),
                    Encoding::Utf16Le => [0xFF, 0xFE].into_iter().chain(whole.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
                    Encoding::Utf16Be => [0xFE, 0xFF].into_iter().chain(whole.encode_utf16().flat_map(u16::to_be_bytes)).collect(),
                    Encoding::Ansi => whole.chars().map(|c| cp1252_byte(c).unwrap()).collect(),
                };
                let f = dir.join(format!("{}-{crlf}.txt", encoding.key()));
                let mut doc = Doc::new(1);
                doc.text = text.as_str().into();
                doc.crlf = crlf;
                doc.encoding = encoding;
                assert!(doc.write(f.clone(), false).is_ok());
                assert!(std::fs::read(&f).unwrap() == want, "{} crlf {crlf}: wrong bytes on disk", encoding.key());
                assert_eq!(doc.disk_hash, Some(hash_bytes(&want)), "the hash of the pieces isn't the hash of the file");
                assert!(!doc.dirty() && !doc.changed_on_disk());
                let again = Doc::open(&f, 2).unwrap();
                assert!(again.text == text && again.encoding == encoding && again.crlf == crlf);
            }
        }
    }

    #[test]
    fn a_wrong_byte_anywhere_in_a_big_save_is_caught() {
        let dir = sandbox("wrong-byte");
        let f = dir.join("a.txt");
        let good = vec![b'x'; FEED_BYTES * 2 + 77];
        for at in [0, FEED_BYTES - 1, FEED_BYTES, good.len() - 1] {
            let mut bad = good.clone();
            bad[at] = b'y';
            std::fs::write(&f, &bad).unwrap();
            assert!(check_written(&f, good.as_slice()).is_err(), "byte {at}");
        }
        std::fs::write(&f, &good[..good.len() - 1]).unwrap();
        assert!(check_written(&f, good.as_slice()).is_err());
        std::fs::write(&f, &good).unwrap();
        assert!(check_written(&f, good.as_slice()).is_ok());
    }

    #[test]
    fn a_file_emptied_by_another_program_keeps_its_text_here() {
        let dir = sandbox("emptied");
        let f = dir.join("a.txt");
        std::fs::write(&f, "the only copy").unwrap();
        let ctx = egui::Context::default();
        let mut app = app(vec![f.clone()], true);
        changed_elsewhere(&f, b"");
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, true, false);
        assert_eq!(app.docs[0].text, "the only copy");
        assert!(app.docs[0].dirty(), "the kept text must count as unsaved");
        app.session_saved_at = f64::NEG_INFINITY;
        app.keep_session(&ctx);
        assert_eq!(kept()[0].1, "the only copy", "the text must be in the kept tabs");
        app.request_close_tab(0);
        assert!(app.asking.is_some(), "closing must ask");
        app.asking = None;
        app.save(0, false, false);
        assert!(app.conflict.is_some(), "saving must ask, as another program changed the file");
        app.conflict = None;
        changed_elsewhere(&f, b"written again");
        app.files_checked_at = f64::NEG_INFINITY;
        tick(&mut app, &ctx, true, false);
        assert_eq!(app.docs[0].text, "written again", "a file being rewritten must still be followed");
        assert!(!app.docs[0].dirty());
    }

    #[test]
    fn a_file_emptied_just_before_closing_keeps_its_text() {
        let dir = sandbox("emptied-close");
        let f = dir.join("a.txt");
        std::fs::write(&f, "the only copy").unwrap();
        let ctx = egui::Context::default();
        let mut first = app(vec![f.clone()], true);
        changed_elsewhere(&f, b"");
        tick(&mut first, &ctx, false, true);
        assert!(first.allow_close);
        let second = app(Vec::new(), true);
        assert_eq!(texts(&second), ["the only copy"]);
        assert!(second.docs[0].dirty());
    }

    #[test]
    fn a_file_with_no_known_time_is_compared_before_it_is_written_over() {
        let dir = sandbox("no-stamp");
        let f = dir.join("a.txt");
        std::fs::write(&f, "start").unwrap();
        let mut app = app(vec![f.clone()], true);
        app.docs[0].stamp = None;
        app.docs[0].text = "mine".into();
        std::fs::write(&f, "theirs").unwrap();
        app.save(0, false, false);
        assert!(app.conflict.is_some(), "another program's text was written over without asking");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "theirs");
        app.conflict = None;
        std::fs::write(&f, "start").unwrap();
        assert!(app.save(0, false, false));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "mine");
    }

    #[test]
    fn closing_the_last_tab_waits_for_a_copy_still_being_written() {
        sandbox("last-tab-copy");
        let mut app = app(Vec::new(), true);
        app.settings.close_with_last_tab = true;
        app.docs[0].text = "thrown away on purpose".into();
        let bytes = session_bytes(&app.docs, 0, &[]).unwrap();
        let path = session_path();
        app.keeping = Some((
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(200));
                write_session(&path, &bytes).map(|_| Vec::new())
            }),
            true,
        ));
        app.remove_tab(0);
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert!(app.quit && !session_path().exists(), "the closed tab came back");
    }

    #[test]
    fn an_error_inside_stillpad_keeps_every_tab() {
        let dir = sandbox("rescue");
        let f = dir.join("a.txt");
        std::fs::write(&f, "on disk").unwrap();
        for stops in 1..=STOPS_LIMIT {
            let mut broken = app(if stops == 1 { vec![f.clone()] } else { Vec::new() }, true);
            broken.docs[0].text = "typed a moment ago".into();
            assert!(broken.rescue(), "it should start again");
            assert_eq!(kept()[0].1, "typed a moment ago");
            assert_eq!(stops_in_a_row(), stops);
        }
        let fresh = app(Vec::new(), true);
        assert_eq!(texts(&fresh), [""], "tabs that stop Stillpad every time must not be opened again");
        assert!(fresh.errors.iter().any(|e| e.contains("Nothing is lost") && e.contains("a.txt")), "{:?}", fresh.errors);
        let copies = recovered();
        assert!(copies.iter().any(|t| t.contains("typed a moment ago")), "{copies:?}");
        assert!(session_path().with_extension("set-aside").exists());
        let mut fresh = fresh;
        assert!(!fresh.rescue(), "it must not start again for ever");
    }

    #[test]
    fn an_error_in_a_window_without_a_session_leaves_recovery_copies() {
        sandbox("rescue-alone");
        let mut alone = app(Vec::new(), false);
        alone.docs[0].text = "typed here".into();
        assert!(!alone.rescue());
        assert!(!session_path().exists());
        assert!(recovered().iter().any(|t| t.contains("typed here")));
    }

    #[test]
    fn one_letter_in_a_big_text_does_not_double_its_memory() {
        let mut t = Text::new("x".repeat(20_000_000));
        assert!(t.splice(5..5, "y"));
        assert!(t.s.capacity() <= 20_000_001 + ROOM_MAX);
        let before = t.s.clone();
        assert!(!t.make_room(usize::MAX / 2), "room was promised that can't exist");
        assert!(t == before, "a change that can't be made must leave the text alone");
    }

    fn typed(text: &str) -> egui::Event {
        egui::Event::Text(text.to_owned())
    }

    fn pressed(modifiers: Modifiers, key: Key) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    fn closing_frame(app: &mut Stillpad, screen: &mut Screen, events: Vec<egui::Event>) {
        screen.time += 0.1;
        let mut raw = window_state(true, true);
        raw.time = Some(screen.time);
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0)));
        raw.events = events;
        let mut frame = eframe::Frame::_new_kittest();
        let out = screen.ctx.run_ui(raw, |ui| {
            eframe::App::logic(app, ui.ctx(), &mut frame);
            eframe::App::ui(app, ui, &mut frame);
        });
        out.drop_without_applying_deltas();
        app.leaving();
    }

    #[test]
    fn letters_typed_just_before_closing_are_kept() {
        sandbox("last-letters");
        let mut first = app(Vec::new(), true);
        let mut screen = Screen::new(&mut first);
        screen.show(&mut first, vec![typed("hello")], Modifiers::NONE);
        closing_frame(&mut first, &mut screen, vec![typed(" world")]);
        assert_eq!(texts(&app(Vec::new(), true)), ["hello world"], "the last letters were lost");
    }

    #[test]
    fn letters_typed_just_before_closing_a_window_without_a_session_are_recovered() {
        sandbox("last-letters-alone");
        let mut alone = app(Vec::new(), false);
        let mut screen = Screen::new(&mut alone);
        closing_frame(&mut alone, &mut screen, vec![typed("late")]);
        assert_eq!(recovered(), ["late"]);
    }

    #[test]
    fn letters_and_shortcuts_that_arrive_together_happen_in_order() {
        let dir = sandbox("in-order");
        let (f, g) = (dir.join("a.txt"), dir.join("b.txt"));
        std::fs::write(&f, "").unwrap();
        std::fs::write(&g, "other").unwrap();
        let mut app = app(vec![g.clone(), f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.show(&mut app, vec![typed("x"), pressed(command(), Key::W)], command());
        screen.settle(&mut app);
        assert_eq!(app.docs.len(), 2, "the tab closed without asking about the letter just typed");
        assert!(app.asking.is_some());
        app.asking = None;
        app.w.focus_editor = true;
        screen.settle(&mut app);
        screen.show(&mut app, vec![typed("y"), pressed(command(), Key::S), typed("z")], command());
        screen.settle(&mut app);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "xy", "saved without the letter typed before Ctrl+S");
        assert_eq!(app.docs[1].text, "xyz");
        screen.show(&mut app, vec![pressed(command(), Key::N), typed("new")], command());
        screen.settle(&mut app);
        assert_eq!(texts(&app), ["other", "xyz", "new"], "letters typed after Ctrl+N didn't reach the new tab");
        assert!(app.docs[2].path.is_none());
    }

    #[test]
    fn a_pasted_null_never_makes_a_file_stillpad_cannot_open_again() {
        let dir = sandbox("null");
        let f = dir.join("a.txt");
        std::fs::write(&f, "").unwrap();
        let mut app = app(vec![f.clone()], true);
        let mut screen = Screen::new(&mut app);
        screen.show(&mut app, vec![egui::Event::Paste("a\0b".to_owned())], Modifiers::NONE);
        assert!(app.save(0, false, false));
        assert_eq!(Doc::open(&f, 9).map(|d| d.text.to_string()), Ok("a\u{FFFD}b".to_owned()));
    }

    #[test]
    fn an_ansi_file_that_would_read_back_as_something_else_asks_first() {
        let dir = sandbox("ansi-trap");
        let f = dir.join("a.txt");
        for (start, now) in [(&b"\xE9 \xC3\xA9"[..], "\u{C3}\u{A9}"), (b"\xE9", "\u{FF}\u{FE}ab"), (b"\xE9", "\u{EF}\u{BB}\u{BF}\u{E9}")] {
            std::fs::write(&f, start).unwrap();
            let mut doc = Doc::open(&f, 1).unwrap();
            assert!(doc.encoding == Encoding::Ansi);
            doc.text = now.into();
            assert!(matches!(doc.write(f.clone(), false), Err(WriteError::NeedsUtf8)), "{now:?} was saved as bytes that mean something else");
            assert!(doc.write(f.clone(), true).is_ok());
            assert_eq!(Doc::open(&f, 2).unwrap().text, now);
        }
    }

    fn random(seed: &mut u64) -> usize {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 11) as usize
    }

    #[test]
    fn any_file_that_opens_saves_back_byte_for_byte() {
        let dir = sandbox("any-file");
        let f = dir.join("a.txt");
        let parts: [&[u8]; 16] = [
            b"a", b" ", b"\n", b"\r\n", b"\r", b"\t", b"\xE9", b"\xC3\xA9", b"\xE2\x82\xAC", b"\xF0\x9F\x98\x80", b"\xEF\xBB\xBF", b"\xFF\xFE", b"\xFE\xFF",
            b"\x81", b"\0", b"word",
        ];
        let mut seed = 0x51_1199u64;
        let (mut opened, mut refused) = (0, 0);
        for _ in 0..600 {
            let mut bytes = Vec::new();
            for _ in 0..random(&mut seed) % 12 {
                bytes.extend_from_slice(parts[random(&mut seed) % parts.len()]);
            }
            std::fs::write(&f, &bytes).unwrap();
            let Ok(mut doc) = Doc::open(&f, 1) else {
                refused += 1;
                continue;
            };
            assert!(!doc.dirty());
            if doc.mixed_eol {
                continue;
            }
            opened += 1;
            assert!(doc.write(f.clone(), false).is_ok(), "{bytes:?}");
            assert_eq!(std::fs::read(&f).unwrap(), bytes, "saving an untouched file changed it");
        }
        assert!(opened > 100 && refused > 20, "{opened} opened, {refused} refused");
    }

    #[test]
    fn damage_anywhere_in_the_kept_tabs_never_stops_stillpad() {
        sandbox("damage");
        let mut app = app(Vec::new(), true);
        app.docs[0].text = "first\ntab".into();
        app.new_tab();
        app.docs[1].text = "sécond".into();
        let good = session_bytes(&app.docs, 1, &[]).unwrap();
        let mut seed = 77u64;
        for at in 0..good.len() {
            for _ in 0..4 {
                let mut bad = good.clone();
                bad[at] = random(&mut seed) as u8;
                let _ = parse_session(&bad);
            }
        }
        let _ = parse_session(b"stillpad-session 2\ntext 18446744073709551615\n");
        assert!(parse_session(&good).is_some());
    }

    #[test]
    fn a_kill_at_any_moment_leaves_the_file_and_the_kept_tabs_whole() {
        const FOLDER: &str = "STILLPAD_TEST_KILL";
        const SIZE: usize = 3_000_000;
        if let Some(dir) = std::env::var_os(FOLDER).map(PathBuf::from) {
            DATA.with(|d| *d.borrow_mut() = Some(dir.join("data")));
            let mut doc = Doc::new(1);
            for n in 0.. {
                doc.text = if n % 2 == 0 { "a" } else { "b" }.repeat(SIZE).into();
                assert!(doc.write(dir.join("a.txt"), false).is_ok());
                doc.path = None;
                save_session(std::slice::from_ref(&doc), 0).unwrap();
            }
        }
        let dir = sandbox("kill");
        std::fs::write(dir.join("a.txt"), "a".repeat(SIZE)).unwrap();
        let mut seed = 4242u64;
        let whole = |text: &str| text.len() == SIZE && (text.bytes().all(|b| b == b'a') || text.bytes().all(|b| b == b'b'));
        for round in 0..12 {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "tests::a_kill_at_any_moment_leaves_the_file_and_the_kept_tabs_whole"])
                .env(FOLDER, &dir)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let patience = std::time::Instant::now();
            while round == 0 && !session_path().exists() && patience.elapsed().as_secs() < 30 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            std::thread::sleep(std::time::Duration::from_millis(60 + random(&mut seed) as u64 % 120));
            child.kill().unwrap();
            child.wait().unwrap();
            finish_swaps();
            assert!(whole(&std::fs::read_to_string(dir.join("a.txt")).unwrap()), "round {round}: the file was left damaged");
            if session_path().exists() {
                let (tabs, _) = parse_session(&std::fs::read(session_path()).unwrap()).expect("the kept tabs were left damaged");
                assert!(whole(tabs[0].text.as_deref().unwrap()));
            }
        }
        assert!(session_path().exists(), "no round got as far as keeping the tabs, so this shows too little");
    }

    #[test]
    fn a_save_cut_off_while_the_files_swap_is_finished_at_the_next_start() {
        let dir = sandbox("swap");
        let f = dir.join("a.txt");
        std::fs::write(&f, "old").unwrap();
        let first = app(vec![f.clone()], true);
        save_session(&first.docs, 0).unwrap();
        let new = dir.join(".a.txt.stillpad-1.tmp");
        std::fs::write(&new, "new text").unwrap();
        let note = data_dir().join("swap-1");
        let noted = note_swap(&f, &new);
        if !cfg!(windows) {
            assert!(noted.is_none());
            return;
        }
        std::fs::rename(noted.unwrap(), &note).unwrap();
        std::fs::remove_file(&f).unwrap();
        let next = app(Vec::new(), true);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new text", "the file stayed missing");
        assert_eq!(texts(&next), ["new text"]);
        assert!(next.errors.is_empty(), "{:?}", next.errors);
        assert!(!new.exists() && !note.exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_save_cut_off_before_the_swap_keeps_the_new_text_where_it_can_be_found() {
        let dir = sandbox("swap-before");
        let f = dir.join("a.txt");
        std::fs::write(&f, "old").unwrap();
        let new = dir.join(".a.txt.stillpad-1.tmp");
        std::fs::write(&new, "new text").unwrap();
        let note = note_swap(&f, &new).unwrap();
        finish_swaps();
        assert!(note.exists() && new.exists(), "a save still going on in another window was disturbed");
        let old = std::time::SystemTime::now() - LEFTOVER_AGE * 2;
        std::fs::OpenOptions::new().write(true).open(&note).unwrap().set_modified(old).unwrap();
        finish_swaps();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "old", "the file must not be changed behind the user's back");
        assert_eq!(recovered(), ["new text"]);
        assert!(!note.exists() && !new.exists());
        assert!(write_file(&f, b"later").is_ok());
        assert!(!std::fs::read_dir(data_dir()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(SWAP_NOTE)), "a good save left its note");
    }

    fn three_tabs() -> Stillpad {
        let mut app = app(Vec::new(), true);
        for (n, text) in ["one", "two", "three"].iter().enumerate() {
            if n > 0 {
                app.new_tab();
            }
            app.docs[n].text = Text::from(*text);
        }
        app
    }

    impl Screen {
        fn drag(&mut self, app: &mut Stillpad, from: egui::Pos2, to: egui::Pos2, let_go: bool) {
            let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.show(app, vec![egui::Event::PointerMoved(from)], Modifiers::NONE);
            self.show(app, vec![button(from, true)], Modifiers::NONE);
            for part in [0.3, 0.7, 1.0] {
                self.show(app, vec![egui::Event::PointerMoved(from + (to - from) * part)], Modifiers::NONE);
            }
            self.show(app, Vec::new(), Modifiers::NONE);
            if let_go {
                self.show(app, vec![button(to, false)], Modifiers::NONE);
                self.show(app, Vec::new(), Modifiers::NONE);
            }
        }

        fn tab(&self, app: &Stillpad, n: usize) -> egui::Pos2 {
            app.w.panes.iter().flat_map(|p| &p.tab_rects).find(|r| r.0 == app.docs[n].id).unwrap().1.left_center() + Vec2::new(20.0, 5.0)
        }
    }

    fn shown(app: &Stillpad) -> Vec<String> {
        let top = |id| app.w.panes.iter().find(|p| p.id == id).unwrap().active;
        app.w.shown.ids().into_iter().map(|id| app.docs[app.index_of(top(id)).unwrap()].text.to_string()).collect()
    }

    fn beside(app: &mut Stillpad, n: usize, target: usize, side: Side) {
        app.sync_panes();
        app.move_tab(app.docs[n].id, app.w.id, Drop::Pane(app.docs[target].pane, side));
    }

    fn in_panes(app: &Stillpad) -> Vec<Vec<String>> {
        app.w.shown.ids().into_iter().map(|id| app.pane_tabs(id).iter().map(|i| app.docs[*i].text.to_string()).collect()).collect()
    }

    fn sound(app: &Stillpad) {
        assert!(!app.docs.is_empty());
        assert_eq!(app.docs[app.active].win, app.w.id, "the current tab is in another window");
        assert_eq!(app.docs[app.active].pane, app.w.focus, "the current tab isn't in the pane in use");
        let ids: Vec<u64> = app.windows().iter().map(|w| w.id).collect();
        assert!(app.docs.iter().all(|d| ids.contains(&d.win)), "a tab has no window");
        let mut all = Vec::new();
        for w in app.windows() {
            assert!(!app.tabs_of(w.id).is_empty(), "a window has no tabs");
            let panes = w.shown.ids();
            for doc in app.docs.iter().filter(|d| d.win == w.id) {
                assert!(panes.contains(&doc.pane), "a tab is in no pane");
            }
            for pane in &panes {
                let p = w.panes.iter().find(|p| p.id == *pane).expect("a pane has no tabs of its own");
                assert!(app.docs.iter().any(|d| d.id == p.active && d.win == w.id && d.pane == *pane), "a pane shows a tab it doesn't have");
            }
            assert_eq!(w.panes.len(), panes.len());
            all.extend(panes);
        }
        let count = all.len();
        all.sort();
        all.dedup();
        assert_eq!(count, all.len(), "two panes are the same");
    }

    #[test]
    fn letting_go_of_a_tab_that_just_closed_opens_no_empty_window() {
        sandbox("drag-closed");
        let mut app = three_tabs();
        let ctx = egui::Context::default();
        let gone = app.docs[1].id;
        app.sync_panes();
        app.remove_tab(1);
        app.w.dragging = Some((gone, true));
        let pos = egui::pos2(-300.0, 900.0);
        let up = egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE };
        let down = egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE };
        let input = egui::RawInput { events: vec![egui::Event::PointerMoved(pos), down, up], ..Default::default() };
        ctx.run_ui(input, |ui| app.handle_drag(ui.ctx())).textures_delta.clear();
        assert!(app.w.dragging.is_none());
        assert!(app.others.is_empty(), "an empty window opened");
        sound(&app);
    }

    #[test]
    fn dragging_a_tab_over_a_window_with_no_size_never_breaks() {
        sandbox("drag-tiny");
        let mut app = three_tabs();
        app.sync_panes();
        let id = app.docs[0].id;
        for size in [Vec2::ZERO, Vec2::new(300.0, 1.0), Vec2::new(1.0, 300.0), Vec2::new(0.0, 40.0)] {
            let ctx = egui::Context::default();
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
            ctx.run_ui(input, |ui| {
                assert_eq!(ui.ctx().content_rect().size(), size);
                for pos in [egui::pos2(-3.0, -3.0), egui::pos2(5.0, 2.0), egui::pos2(2.0, 5.0)] {
                    app.drop_for(ui.ctx(), pos, id);
                }
            })
            .textures_delta
            .clear();
        }
    }

    #[test]
    fn dragging_a_tab_onto_the_text_splits_it() {
        sandbox("split-drag");
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let from = screen.tab(&app, 2);
        screen.drag(&mut app, from, egui::pos2(930.0, 340.0), true);
        assert_eq!(shown(&app), ["one", "three"], "the text that was showing should be on the left");
        assert!(matches!(app.w.shown, Split::Pair { down: false, .. }));
        assert_eq!(app.docs[app.active].text, "three");
        screen.settle(&mut app);
        let from = screen.tab(&app, 1);
        screen.drag(&mut app, from, egui::pos2(720.0, 620.0), true);
        assert_eq!(shown(&app), ["one", "three", "two"], "a pane should split again, one above the other");
        assert_eq!(in_panes(&app), [["one"], ["three"], ["two"]]);
        sound(&app);
        app.save_tabs().unwrap();
        let back = super::tests::app(Vec::new(), true);
        assert_eq!(shown(&back), ["one", "three", "two"]);
        assert_eq!(back.docs[back.active].text, "two");
        assert!(matches!(&back.w.shown, Split::Pair { down: false, b, .. } if matches!(**b, Split::Pair { down: true, .. })));
    }

    #[test]
    fn dragging_the_shown_tab_leaves_its_neighbour_beside_it() {
        sandbox("split-own");
        let mut app = three_tabs();
        app.active = 1;
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let from = screen.tab(&app, 1);
        screen.drag(&mut app, from, egui::pos2(20.0, 340.0), true);
        assert_eq!(shown(&app), ["two", "three"]);
        assert_eq!(in_panes(&app), [vec!["two"], vec!["one", "three"]], "the other tabs stay on their own side");
        assert_eq!(app.docs[app.active].text, "two");
    }

    #[test]
    fn a_single_tab_or_a_cancelled_drag_never_splits() {
        sandbox("split-none");
        let mut app = app(Vec::new(), true);
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let from = screen.tab(&app, 0);
        screen.drag(&mut app, from, egui::pos2(930.0, 340.0), true);
        screen.drag(&mut app, from, egui::pos2(1500.0, 340.0), true);
        assert!(!app.w.shown.is_split() && app.others.is_empty());
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let from = screen.tab(&app, 2);
        screen.drag(&mut app, from, egui::pos2(930.0, 340.0), false);
        assert!(app.drag.is_some_and(|d| matches!(d.to, Drop::Pane(_, Side::Right))));
        assert_eq!(app.docs[app.active].text, "one", "the text that was showing should come back while dragging");
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        let up = egui::Event::PointerButton { pos: egui::pos2(930.0, 340.0), button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE };
        screen.show(&mut app, vec![up], Modifiers::NONE);
        assert!(!app.w.shown.is_split() && app.drag.is_none());
        assert_eq!(app.docs[app.active].text, "one");
    }

    #[test]
    fn typing_goes_to_the_pane_that_was_clicked() {
        sandbox("split-type");
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        beside(&mut app, 2, 0, Side::Right);
        screen.settle(&mut app);
        screen.show(&mut app, vec![egui::Event::Text("R".into())], Modifiers::NONE);
        screen.click(&mut app, 200.0, 500.0);
        screen.show(&mut app, vec![egui::Event::Text("L".into())], Modifiers::NONE);
        assert_eq!(texts(&app), ["oneL", "two", "Rthree"]);
        assert_eq!(shown(&app), ["oneL", "Rthree"], "clicking a pane mustn't change what is shown");
    }

    fn frame_at(screen: &mut Screen, app: &mut Stillpad, size: Vec2, ppp: f32, events: Vec<egui::Event>) {
        screen.time += 0.1;
        let mut raw = window_state(true, false);
        raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(ppp);
        raw.time = Some(screen.time);
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
        raw.events = events;
        let mut frame = eframe::Frame::_new_kittest();
        let out = screen.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        out.drop_without_applying_deltas();
    }

    fn split_numbers(name: &str) -> (Stillpad, Screen) {
        sandbox(name);
        let mut app = three_tabs();
        app.active = 0;
        app.settings.line_numbers = true;
        let mut screen = Screen::new(&mut app);
        beside(&mut app, 2, 0, Side::Right);
        beside(&mut app, 1, 0, Side::Down);
        screen.settle(&mut app);
        (app, screen)
    }

    #[test]
    fn the_layout_goes_quiet_at_every_scale() {
        let (mut app, mut screen) = split_numbers("quiet");
        let lines: Vec<u32> = include_str!("main.rs").lines().enumerate().filter(|(_, l)| l.contains("if starts(self) != drawn")).map(|(n, _)| n as u32 + 2).take(2).collect();
        assert_eq!(lines.len(), 2);
        for numbers in [true, false] {
            app.settings.line_numbers = numbers;
            for status in [false, true] {
                app.settings.status_bar = status;
                for ppp in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.25] {
                    for w in [420.0, 768.0, 953.0, 1201.0, 2047.0] {
                        let size = Vec2::new(w, 1001.0) / ppp;
                        for _ in 0..12 {
                            frame_at(&mut screen, &mut app, size, ppp, Vec::new());
                        }
                        let causes = screen.ctx.repaint_causes();
                        assert!(!causes.iter().any(|c| c.file.ends_with("main.rs") && lines.contains(&c.line)), "scale {ppp}, width {w}: {causes:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn numbers_never_take_more_than_half_a_narrow_pane() {
        let (mut app, mut screen) = split_numbers("narrow");
        for d in &mut app.docs {
            d.text = "\n".repeat(999_999).as_str().into();
        }
        app.settings.font_size = 40;
        for _ in 0..12 {
            frame_at(&mut screen, &mut app, Vec2::new(MIN_WIDTH, MIN_HEIGHT), 1.0, Vec::new());
        }
        let room: Vec<(f32, f32)> = app.w.panes.iter().map(|p| (p.rect.width(), p.numbers)).collect();
        assert!(room.iter().all(|(w, n)| *w > 0.0 && w - n >= w / 2.0), "pane width and numbers width: {room:?}");
    }

    #[test]
    fn random_use_with_numbers_never_breaks() {
        let seed = std::env::var("STILLPAD_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0x1234_5678_9ABC_DEF1);
        random_use("random-use", seed);
    }

    fn random_use(name: &str, mut seed: u64) {
        let (mut app, mut screen) = split_numbers(name);
        let mut roll = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n.max(1) as u64) as usize
        };
        for step in 0..600 {
            if step % 5 == 0 {
                app.settings.font_size = [8, 15, 40][roll(3)];
                app.settings.line_numbers = roll(4) > 0;
                app.settings.line_wrap = roll(2) == 0;
                app.settings.status_bar = roll(2) == 0;
                app.settings.show_whitespace = roll(2) == 0;
                app.settings.spell_check = roll(4) > 0;
                if roll(4) == 0 {
                    app.w.find_open = true;
                    app.w.find_text = ["", "e", "two\n", "word word\nword"][roll(4)].repeat(1 + roll(40));
                    app.w.find_size = [[None, Some(roll(3000) as f32)][roll(2)], [None, Some(roll(3000) as f32)][roll(2)]];
                }
                if roll(8) == 0 {
                    app.settings.spell_languages = [Vec::new(), vec!["en-US".to_owned()], vec!["xx".to_owned()]][roll(3)].clone();
                    app.spell_check_changed();
                }
                let i = roll(app.docs.len());
                let lines = [0, 8, 9, 98, 99, 9_999, 100_000][roll(7)];
                app.docs[i].text = format!("{}{}", "ab c\t\u{1F600}\n".repeat(lines), "word ".repeat(roll(3) * 900)).as_str().into();
                app.docs[i].clamp_view();
                if roll(3) == 0 && app.docs.len() < 8 {
                    app.new_tab();
                }
                if roll(6) == 0 && app.docs.len() > 1 {
                    let n = roll(app.docs.len());
                    app.remove_tab(n);
                }
                if roll(4) == 0 && app.tabs().len() > 1 {
                    let mine = app.tabs();
                    let (a, b) = (mine[roll(mine.len())], mine[roll(mine.len())]);
                    if a != b {
                        beside(&mut app, a, b, [Side::Left, Side::Right, Side::Up, Side::Down][roll(4)]);
                    }
                }
                app.sync_panes();
            }
            let size = Vec2::new([1.0, 60.0, 420.0, 960.0][roll(4)], [1.0, 45.0, 260.0, 640.0][roll(4)]);
            let pos = egui::pos2(roll(960) as f32, roll(640) as f32 + 42.0);
            let click = |button, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            let events = match roll(8) {
                5 => vec![egui::Event::PointerMoved(pos), click(egui::PointerButton::Secondary, true), click(egui::PointerButton::Secondary, false)],
                6 => vec![egui::Event::PointerMoved(pos), click(egui::PointerButton::Primary, true), click(egui::PointerButton::Primary, false)],
                7 => vec![egui::Event::Text([" wrnog ", "teh", "\u{2019}s ", "-"][roll(4)].into())],
                0 => vec![egui::Event::Text("x".into())],
                1 => vec![egui::Event::Key { key: [Key::Enter, Key::PageDown, Key::ArrowUp, Key::ArrowDown, Key::End, Key::Backspace][roll(6)], physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }],
                2 => vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
                3 => vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }],
                _ => Vec::new(),
            };
            frame_at(&mut screen, &mut app, size, [1.0, 1.25, 2.0][roll(3)], events);
            app.asking = None;
            app.pending = None;
            app.sync_panes();
            sound(&app);
            let mut names: Vec<String> = app.docs.iter().map(|d| d.name()).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), app.docs.len(), "two untitled tabs share a name");
        }
    }

    #[test]
    fn typing_is_kept_before_a_box_even_while_a_copy_is_being_written() {
        sandbox("box");
        let mut app = app(Vec::new(), true);
        let mut screen = Screen::new(&mut app);
        app.docs[0].text = "typed a moment ago".into();
        app.touch();
        app.session_saved_at = app.now() + 3600.0;
        let slow = std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(800));
            Ok(Vec::new())
        });
        app.keeping = Some((slow, true));
        screen.press(&mut app, command(), Key::O);
        assert!(matches!(app.pending, Some(FileAction::Open)));
        assert_eq!(kept(), vec![(None, "typed a moment ago".to_owned(), true)], "the tabs were not kept before the Open box");
    }

    #[test]
    fn strange_untitled_numbers_in_the_kept_tabs_are_harmless() {
        sandbox("untitled");
        for value in ["", "0", "-1", "1", "4294967295", "4294967296", "x", "\u{1F600}", "99999999999999999999999"] {
            let docs: Vec<Doc> = (1..4).map(|n| { let mut d = Doc::new(n); d.text = format!("text {n}").as_str().into(); d }).collect();
            let plain = session_bytes(&docs, 0, &[]).unwrap();
            let mut out = SESSION_HEADER.to_vec();
            for (name, v) in read_fields(&plain[SESSION_HEADER.len()..]).unwrap() {
                push_field(&mut out, &name, &v);
                if name == "tab" {
                    push_field(&mut out, "untitled", value.as_bytes());
                }
            }
            std::fs::write(session_path(), &out).unwrap();
            let back = super::tests::app(Vec::new(), true);
            assert_eq!(texts(&back), ["text 1", "text 2", "text 3"], "{value}");
            let names: std::collections::HashSet<String> = back.docs.iter().map(|d| d.name()).collect();
            assert_eq!(names.len(), 3, "{value}: {names:?}");
        }
    }

    #[test]
    fn untitled_tabs_are_numbered_when_there_are_several() {
        let dir = sandbox("untitled-numbers");
        let names = |app: &Stillpad| app.docs.iter().map(|d| d.name()).collect::<Vec<_>>();
        let mut one = app(Vec::new(), true);
        let mut screen = Screen::new(&mut one);
        assert_eq!(names(&one), ["Untitled"], "one on its own has no number");
        screen.press(&mut one, command(), Key::N);
        screen.press(&mut one, command(), Key::N);
        assert_eq!(names(&one), ["Untitled 1", "Untitled 2", "Untitled 3"]);
        assert_eq!(one.w.last_title, "Untitled 3 - Stillpad");
        one.remove_tab(1);
        screen.settle(&mut one);
        assert_eq!(names(&one), ["Untitled 1", "Untitled 3"], "the others keep their numbers");
        for (doc, text) in one.docs.iter_mut().zip(["first", "third"]) {
            doc.text = text.into();
        }
        one.docs.swap(0, 1);
        one.save_session_now();
        drop(one);

        let mut back = app(Vec::new(), true);
        let mut screen = Screen::new(&mut back);
        assert_eq!(texts(&back), ["third", "first"]);
        assert_eq!(names(&back), ["Untitled 3", "Untitled 1"], "numbers come back with their tabs");
        screen.press(&mut back, command(), Key::N);
        assert_eq!(names(&back), ["Untitled 3", "Untitled 1", "Untitled 2"], "a new tab takes the lowest free number");
        assert!(back.write_doc(0, dir.join("saved.txt"), SaveHow::Manual, false));
        screen.settle(&mut back);
        assert_eq!(names(&back), ["saved.txt", "Untitled 1", "Untitled 2"]);
        back.remove_tab(1);
        screen.settle(&mut back);
        assert_eq!(names(&back), ["saved.txt", "Untitled"], "the last one left has no number");
        screen.press(&mut back, command(), Key::N);
        assert_eq!(names(&back), ["saved.txt", "Untitled 1", "Untitled 2"]);
        back.docs[2].number = 1;
        screen.settle(&mut back);
        assert_eq!(names(&back), ["saved.txt", "Untitled 1", "Untitled 2"], "two tabs never share a number");
    }

    #[test]
    fn each_pane_has_its_own_tabs() {
        sandbox("split-tabs");
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        beside(&mut app, 2, 0, Side::Right);
        screen.settle(&mut app);
        let strips: Vec<egui::Rect> = app.w.panes.iter().map(|p| p.strip).collect();
        assert!(strips.iter().all(|s| s.top() == 0.0), "tabs of the top panes belong in the title row");
        assert!(app.w.panes[1].tab_rects[0].1.left() >= app.w.panes[1].rect.left(), "tabs should be above their own side");
        assert_eq!(app.w.panes[1].body.top(), TAB_BAR_HEIGHT);
        screen.press(&mut app, command(), Key::N);
        assert_eq!(in_panes(&app), [vec!["one", "two"], vec!["three", ""]], "a new tab opens in the pane in use");
        let left = screen.tab(&app, 1);
        screen.click(&mut app, left.x, left.y);
        assert_eq!(shown(&app), ["two", ""], "each side shows its own tab");
        screen.press(&mut app, Modifiers::CTRL, Key::Tab);
        assert_eq!(shown(&app), ["one", ""], "Ctrl+Tab stays in its pane");
        sound(&app);
        beside(&mut app, 1, 2, Side::Down);
        screen.settle(&mut app);
        let low = app.w.panes.iter().find(|p| p.id == app.w.focus).unwrap();
        assert!(!low.in_bar && low.strip.top() == low.rect.top() && low.body.top() == low.strip.bottom(), "a lower pane has its tabs just above it");
        let from = screen.tab(&app, app.active);
        let to = app.w.panes[0].strip.left_center() + Vec2::new(5.0, 0.0);
        screen.drag(&mut app, from, to, true);
        assert_eq!(in_panes(&app)[0], ["two", "one"], "a tab dropped on another pane's tabs should join them");
        assert_eq!(app.w.shown.ids().len(), 2, "a pane that gave away its last tab should close");
        sound(&app);
    }

    #[test]
    fn a_full_row_of_tabs_moves_with_its_arrows() {
        sandbox("tab-arrows");
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        let rest = |screen: &mut Screen, app: &mut Stillpad| (0..5).for_each(|_| screen.settle(app));
        rest(&mut screen, &mut app);
        let buttons = 960.0 - WINDOW_BUTTON_WIDTH * 3.0;
        assert_eq!(app.w.panes[0].strip.right(), buttons, "the tabs should reach the window buttons");
        assert_eq!(app.w.panes[0].tab_view, app.w.panes[0].strip, "no arrows while there's room");
        for _ in 0..17 {
            app.new_tab();
        }
        rest(&mut screen, &mut app);
        let seen = |app: &Stillpad, n: usize| {
            let p = &app.w.panes[0];
            p.tab_view.expand(0.6).contains_rect(p.tab_rects[n].1)
        };
        let view = app.w.panes[0].tab_view;
        assert_eq!(view.right() + TAB_ARROW + PLUS_WIDTH, buttons, "no gap is left when the row is full");
        assert!(seen(&app, 19) && !seen(&app, 0), "the tab in use should be in view");
        let active = app.active;
        let (left, right) = (view.left() - TAB_ARROW / 2.0, view.right() + TAB_ARROW / 2.0);
        screen.click(&mut app, right, 24.0);
        rest(&mut screen, &mut app);
        assert!(seen(&app, 19), "it can't move past the end");
        let first = |app: &Stillpad| (0..20).find(|n| seen(app, *n)).unwrap();
        while first(&app) > 0 {
            let before = first(&app);
            screen.click(&mut app, left, 24.0);
            rest(&mut screen, &mut app);
            assert_eq!(first(&app), before - 1, "the left arrow moves along one tab");
        }
        assert!(seen(&app, 0) && !seen(&app, 19), "the left arrow should reach the first tab");
        assert_eq!(app.active, active, "the arrows move the tabs, they don't switch");
        screen.click(&mut app, right, 24.0);
        rest(&mut screen, &mut app);
        assert_eq!(first(&app), 1, "the right arrow moves along one tab");
        screen.click(&mut app, left, 24.0);
        rest(&mut screen, &mut app);
        for n in 0..20 {
            let mut clicks = 0;
            while !seen(&app, n) {
                screen.click(&mut app, right, 24.0);
                rest(&mut screen, &mut app);
                clicks += 1;
                assert!(clicks < 3, "tab {n} can't be reached");
            }
        }
        let from = screen.tab(&app, 19);
        let id = app.docs[19].id;
        screen.drag(&mut app, from, egui::pos2(left, 24.0), false);
        for _ in 0..80 {
            screen.show(&mut app, Vec::new(), Modifiers::NONE);
        }
        assert_eq!(app.index_of(id), Some(0), "a tab held over an arrow should travel along the row");
        screen.show(&mut app, vec![egui::Event::PointerButton { pos: egui::pos2(left, 24.0), button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }], Modifiers::NONE);
        rest(&mut screen, &mut app);
        while app.docs.len() > 3 {
            app.remove_tab(app.docs.len() - 1);
        }
        rest(&mut screen, &mut app);
        assert!((0..3).all(|n| seen(&app, n)) && app.w.panes[0].tab_off == 0.0, "the row should settle when there's room again");
        sound(&app);
    }

    #[test]
    fn each_arrow_click_moves_one_whole_tab_at_any_width() {
        sandbox("tab-steps");
        let mut app = three_tabs();
        for _ in 0..17 {
            app.new_tab();
        }
        let mut screen = Screen::new(&mut app);
        for wide in [420.0, 503.0, 640.0, 777.0, 960.0, 1111.0, 1500.0] {
            let size = Vec2::new(wide, 640.0);
            let rest = |screen: &mut Screen, app: &mut Stillpad| (0..30).for_each(|_| frame_at(screen, app, size, 1.0, Vec::new()));
            app.active = 19;
            rest(&mut screen, &mut app);
            let whole = |app: &Stillpad| {
                let p = &app.w.panes[0];
                let inside: Vec<usize> = (0..20).filter(|n| p.tab_view.expand(0.6).contains_rect(p.tab_rects[*n].1)).collect();
                let touching = (0..20).filter(|n| p.tab_view.shrink(0.6).intersects(p.tab_rects[*n].1)).count();
                assert_eq!(inside.len(), touching, "width {wide}: a tab is cut off");
                inside[0]
            };
            let mut first = whole(&app);
            assert!(first > 0, "width {wide}: the row should be full");
            for way in [-1i32, 1] {
                let view = app.w.panes[0].tab_view;
                let x = if way < 0 { view.left() - TAB_ARROW / 2.0 } else { view.right() + TAB_ARROW / 2.0 };
                for _ in 0..if way < 0 { first } else { 20 } {
                    let pos = egui::pos2(x, 24.0);
                    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                    for event in [egui::Event::PointerMoved(pos), button(true), button(false)] {
                        frame_at(&mut screen, &mut app, size, 1.0, vec![event]);
                    }
                    rest(&mut screen, &mut app);
                    let now = whole(&app);
                    if way > 0 && now == first {
                        break;
                    }
                    assert_eq!(now as i32, first as i32 + way, "width {wide}: one click, one tab");
                    first = now;
                }
            }
            let p = &app.w.panes[0];
            assert!((p.tab_rects[19].1.right() - p.tab_view.right()).abs() < 1.0, "width {wide}: no gap is left at the end");
        }
    }

    #[test]
    fn resizing_draws_at_most_twenty_times_a_second() {
        let ms = std::time::Duration::from_millis;
        let start = std::time::Instant::now();
        let mut pace = Pace { size: Vec2::ZERO, drawn: start, resized: None };
        let size = |n: u64| Vec2::new(900.0, 600.0 + n as f32);
        assert_eq!(pace.wait(size(0), start), ms(0), "the first frame never waits");
        assert_eq!(pace.wait(size(0), start + ms(5)), ms(0), "a steady window never waits");
        assert_eq!(pace.wait(size(1), start + ms(500)), ms(0), "one change of size is drawn at once");
        let mut now = start + ms(500);
        let mut last = now;
        for n in 2..60 {
            now += ms(8);
            now += pace.wait(size(n), now);
            assert!(now - last >= ms(50) && now - last <= ms(58), "frame {n} came after {:?}", now - last);
            last = now;
        }
        assert_eq!(pace.wait(size(59), now + ms(10)), ms(40), "a repeat of the last size waits its turn too");
        assert_eq!(pace.wait(size(59), now + ms(200)), ms(0), "typing isn't held up once the size settles");
        assert_eq!(pace.wait(size(59), now + ms(201)), ms(0));
    }

    #[test]
    fn the_text_is_rounded_except_under_its_tab() {
        sandbox("round-text");
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0));
        let corners = |app: &Stillpad, n: usize, numbers: f32| {
            let p = &app.w.panes[n];
            let c = p.corners(p.body.with_min_x(p.body.left() + numbers), window);
            [c.nw, c.ne, c.sw, c.se].map(|r| r > 0)
        };
        let stones = app.w.bar.left();
        screen.settle(&mut app);
        assert_eq!(corners(&app, 0, 0.0), [false; 4], "on its own the text touches the window's edges all round");
        assert_eq!(corners(&app, 0, stones), [false; 4], "the first tab joins the text at its corner");
        app.active = 1;
        screen.settle(&mut app);
        assert_eq!(corners(&app, 0, stones), [true, false, false, false], "beside the numbers, with another tab in use, that corner is round");
        beside(&mut app, 2, 0, Side::Right);
        screen.settle(&mut app);
        assert_eq!(app.w.panes.len(), 2);
        assert_eq!(corners(&app, 0, 0.0), [false, true, false, false], "only the corner away from the window's edges is round");
        assert_eq!(corners(&app, 1, 0.0), [false; 4], "its tab joins one corner and the rest are at the edges");
        app.settings.status_bar = true;
        screen.settle(&mut app);
        assert_eq!(corners(&app, 0, 0.0), [false, true, false, true], "above the status bar the inner corner is round");
        assert_eq!(corners(&app, 1, 0.0), [false, false, true, false], "above the status bar the inner corner is round");
    }

    #[test]
    fn line_numbers_keep_the_text_size_and_the_strip_fits_them() {
        sandbox("number-strip");
        let mut app = app(Vec::new(), true);
        app.settings.line_numbers = true;
        let mut screen = Screen::new(&mut app);
        let mut strip = |app: &mut Stillpad, lines: usize, size: u32| {
            app.settings.font_size = size as _;
            app.docs[0].text = "\n".repeat(lines - 1).as_str().into();
            app.w.editor_select = Some((app.docs[0].id, lines - 1, lines - 1));
            screen.settle(app);
            screen.time += 0.1;
            let mut raw = window_state(true, false);
            raw.time = Some(screen.time);
            raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0)));
            let mut frame = eframe::Frame::_new_kittest();
            let mut out = screen.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
            let shapes = std::mem::take(&mut out.shapes);
            out.drop_without_applying_deltas();
            let last = lines.to_string();
            let (clip, text) = shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == last => Some((s.clip_rect, t.clone())),
                    _ => None,
                })
                .expect("the last line's number is drawn");
            assert_eq!(text.galley.job.sections[0].format.font_id.size, size as f32, "{lines} lines at {size}");
            let number = text.galley.rect.translate(text.pos.to_vec2());
            assert!(number.left() >= clip.left() + NUMBER_LEFT - 0.5, "{lines} lines at {size}: {number:?} in {clip:?}");
            assert!(number.right() <= clip.right(), "{lines} lines at {size}: {number:?} in {clip:?}");
            let spare = clip.width() - number.width() * if lines < 10 { 2.0 } else { 1.0 };
            let stones = app.w.bar.left();
            assert!(clip.width() == stones || (clip.width() > stones && spare <= NUMBER_LEFT + NUMBER_RIGHT + 2.5), "{lines} lines at {size}: {spare} px spare");
            assert_eq!(clip.right(), app.w.panes[0].strip.left(), "{lines} lines at {size}: the text starts with the first tab");
            clip.width()
        };
        for size in [8, 15, 40] {
            let widths = [9, 10, 100, 1000, 10_000, 123_456].map(|lines| strip(&mut app, lines, size));
            assert!(widths.windows(2).all(|w| w[0] <= w[1]) && widths[0] < widths[5], "more digits widen the strip: {widths:?}");
        }
        let stones = app.w.bar.left();
        assert_eq!(strip(&mut app, 9, 15), stones, "beside the stones the strip is never narrower than them");
    }

    #[test]
    fn tabs_start_where_the_text_does_and_make_way_for_the_numbers() {
        sandbox("tabs-flush");
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        beside(&mut app, 2, 0, Side::Right);
        beside(&mut app, 1, 2, Side::Down);
        screen.settle(&mut app);
        let stones = app.w.bar.left();
        for p in &app.w.panes {
            let start = if p.rect.left() == 0.0 { stones } else { p.rect.left() };
            assert_eq!(p.strip.left(), start, "no numbers: the tabs start with the text");
        }
        app.settings.line_numbers = true;
        let mut last = 0.0;
        for lines in [9, 999, 9_999, 99_999] {
            for i in 0..app.docs.len() {
                app.docs[i].text = "\n".repeat(lines - 1).as_str().into();
            }
            screen.settle(&mut app);
            let digit = screen.ctx.fonts_mut(|f| f.layout_no_wrap("0".into(), FontId::monospace(app.settings.font_size as f32), Color32::WHITE).size().x);
            let wide = app.number_width(0, digit);
            assert!(wide > last, "{lines} lines");
            assert!(wide >= digit * 2.0 + NUMBER_LEFT + NUMBER_RIGHT, "{lines} lines: there's always room for two digits");
            last = wide;
            for p in &app.w.panes {
                let start = if p.rect.left() == 0.0 { stones.max(wide) } else { p.rect.left() + wide };
                assert!((p.strip.left() - start).abs() <= 1.0, "{lines} lines: {} not {start}", p.strip.left());
                assert_eq!(p.rect.left() + p.numbers, p.strip.left(), "{lines} lines: the numbers end where the tabs start");
                assert!(p.tab_rects.iter().all(|(_, r)| r.left() >= p.strip.left() - 0.5), "{lines} lines");
            }
        }
        assert!(last > stones, "a long file pushes the first tab past the stones");

        let mut app = three_tabs();
        app.active = 0;
        app.settings.line_numbers = true;
        let mut screen = Screen::new(&mut app);
        beside(&mut app, 2, 0, Side::Right);
        beside(&mut app, 1, 0, Side::Down);
        let lower = app.docs[app.active].id;
        for lines in [9, 99_999] {
            let low = app.docs.iter().position(|d| d.id == lower).unwrap();
            app.docs[low].text = "\n".repeat(lines - 1).as_str().into();
            screen.settle(&mut app);
            let left: Vec<f32> = app.w.panes.iter().filter(|p| p.rect.left() == 0.0).map(|p| p.strip.left()).collect();
            assert_eq!(left.len(), 2);
            assert_eq!(left[0], left[1], "{lines} lines below: panes down the left line up");
            assert!(left[0] >= stones && (lines == 9 || left[0] > stones), "{lines} lines below: {left:?}");
            assert!(app.w.panes.iter().all(|p| p.rect.left() + p.numbers == p.strip.left()), "{lines} lines below");
            assert!(app.w.panes.iter().any(|p| p.rect.left() > 0.0 && p.numbers < stones), "the pane on the right only takes what it needs");
        }
    }

    #[test]
    fn every_pane_has_room_that_moves_the_window() {
        sandbox("pane-gap");
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        beside(&mut app, 2, 0, Side::Right);
        beside(&mut app, 1, 2, Side::Down);
        screen.settle(&mut app);
        assert_eq!(app.w.panes.len(), 3);
        for (numbers, between) in [(false, TAB_TOP), (true, 0.0)] {
            app.settings.line_numbers = numbers;
            screen.settle(&mut app);
            let rect = |n: usize| app.w.panes[n].rect;
            assert_eq!(rect(1).left() - rect(0).right(), between, "line numbers: {numbers}");
            assert_eq!(rect(2).left() - rect(0).right(), between, "line numbers: {numbers}");
        }
        let rects: Vec<(egui::Rect, egui::Rect, egui::Rect)> = app.w.panes.iter().map(|p| (p.rect, p.strip, p.body)).collect();
        for (rect, strip, body) in rects {
            for x in [(rect.left() + strip.left()) / 2.0, strip.right() - 60.0] {
                let mut moved = false;
                let y = body.top() - 15.0;
                let button = |pressed| egui::Event::PointerButton { pos: egui::pos2(x, y), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                for events in [vec![egui::Event::PointerMoved(egui::pos2(x, y))], vec![button(true)], vec![egui::Event::PointerMoved(egui::pos2(x + 30.0, y))], vec![button(false)]] {
                    screen.time += 0.1;
                    let mut raw = window_state(true, false);
                    raw.time = Some(screen.time);
                    raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0)));
                    raw.events = events;
                    let mut frame = eframe::Frame::_new_kittest();
                    let out = screen.ctx.run_ui(raw, |ui| eframe::App::ui(&mut app, ui, &mut frame));
                    moved |= out.viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::StartDrag));
                    out.drop_without_applying_deltas();
                }
                assert!(moved, "dragging at {x}, {y} should move the window");
                screen.settle(&mut app);
            }
        }
    }

    #[test]
    fn everything_but_tabs_and_text_moves_the_window() {
        sandbox("drag-anywhere");
        let mut app = three_tabs();
        app.settings.line_numbers = true;
        app.settings.status_bar = true;
        for _ in 0..17 {
            app.new_tab();
        }
        app.docs[19].text = "one\ntwo\nthree\nfour".into();
        let mut screen = Screen::new(&mut app);
        for _ in 0..5 {
            screen.settle(&mut app);
        }
        let moves = |screen: &mut Screen, app: &mut Stillpad, from: egui::Pos2| {
            let mut moved = false;
            let button = |pressed| egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            for event in [egui::Event::PointerMoved(from), button(true), egui::Event::PointerMoved(from + Vec2::new(30.0, 5.0)), button(false)] {
                screen.time += 0.1;
                let mut raw = window_state(true, false);
                raw.time = Some(screen.time);
                raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(960.0, 640.0)));
                raw.events = vec![event];
                let mut frame = eframe::Frame::_new_kittest();
                let out = screen.ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
                moved |= out.viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::StartDrag));
                out.drop_without_applying_deltas();
            }
            screen.settle(app);
            moved
        };
        let view = app.w.panes[0].tab_view;
        let before = (app.docs.len(), app.active, app.w.panes[0].tab_to);
        let low = 640.0 - STATUS_HEIGHT / 2.0;
        for (what, x, y) in [
            ("the stones", 24.0, 20.0),
            ("the left arrow", view.left() - TAB_ARROW / 2.0, 24.0),
            ("the right arrow", view.right() + TAB_ARROW / 2.0, 24.0),
            ("the plus", view.right() + TAB_ARROW + PLUS_WIDTH / 2.0, 24.0),
            ("the numbers", 20.0, 60.0),
            ("under the numbers", 20.0, 400.0),
            ("the line and column", 30.0, low),
            ("the middle of the status bar", 400.0, low),
            ("the end of the status bar", 930.0, low),
        ] {
            assert!(moves(&mut screen, &mut app, egui::pos2(x, y)), "dragging {what} should move the window");
            assert_eq!((app.docs.len(), app.active, app.w.panes[0].tab_to), before, "dragging {what} did something else too");
            assert!(!app.w.goto_open, "dragging {what} opened Go to line");
        }
        let tab = screen.tab(&app, 19);
        for (what, at) in [("text", egui::pos2(300.0, 70.0)), ("a tab", tab)] {
            assert!(!moves(&mut screen, &mut app, at), "dragging {what} should not move the window");
        }
        app.active = app.index_of(app.docs[app.active].id).unwrap();
        let line = screen.ctx.fonts_mut(|f| f.layout_no_wrap("0".into(), FontId::monospace(app.settings.font_size as f32), Color32::WHITE).size().y) + 2.0;
        screen.click(&mut app, 20.0, TAB_BAR_HEIGHT + TOP_PAD + line * 2.5);
        assert_eq!(app.docs[app.active].view.range(), (8, 8), "clicking a number puts the cursor on its line");
        screen.show(&mut app, vec![egui::Event::Text("x".into())], Modifiers::NONE);
        assert_eq!(app.docs[app.active].text, "one\ntwo\nxthree\nfour");
    }

    #[test]
    fn closing_the_last_tab_of_a_pane_closes_the_pane() {
        sandbox("split-close");
        let mut app = three_tabs();
        app.active = 0;
        beside(&mut app, 2, 0, Side::Right);
        assert_eq!(in_panes(&app), [vec!["one", "two"], vec!["three"]]);
        app.remove_tab(2);
        assert_eq!(in_panes(&app), [["one", "two"]], "the room goes back to the other pane");
        assert_eq!(app.docs[app.active].text, "one", "the other pane keeps showing what it showed");
        beside(&mut app, 0, 1, Side::Up);
        app.remove_tab(0);
        assert_eq!(app.docs.len(), 1);
        sound(&app);
    }

    #[test]
    fn the_drag_cursor_stays_while_dragging_anywhere() {
        sandbox("drag-cursor");
        let mut app = three_tabs();
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let from = screen.tab(&app, 2);
        screen.drag(&mut app, from, egui::pos2(300.0, 300.0), false);
        for (x, y) in [(300.0, 20.0), (700.0, 20.0), (2.0, 300.0), (958.0, 300.0), (500.0, 638.0), (-3.0, 300.0), (1500.0, 300.0), (400.0, -200.0), (-900.0, 900.0)] {
            let out = screen.output(&mut app, vec![egui::Event::PointerMoved(egui::pos2(x, y))], Modifiers::NONE);
            assert_eq!(out.cursor_icon, egui::CursorIcon::Grabbing, "at {x}, {y}");
        }
        let out = screen.output(&mut app, vec![egui::Event::PointerGone], Modifiers::NONE);
        assert_eq!(out.cursor_icon, egui::CursorIcon::Grabbing, "as the pointer leaves the window");
    }

    fn torn() -> (Stillpad, Screen) {
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let from = screen.tab(&app, 2);
        screen.drag(&mut app, from, egui::pos2(1500.0, 340.0), true);
        (app, screen)
    }

    #[test]
    fn dragging_a_tab_outside_makes_a_window_and_everything_comes_back() {
        sandbox("tear-out");
        let (mut app, _) = torn();
        assert_eq!(app.others.len(), 1);
        assert_eq!(app.docs[2].win, 1);
        assert_eq!(app.docs[app.active].text, "one");
        sound(&app);
        app.others[0].at = Some(Place { x: 50, y: 60, width: 700.0, height: 500.0, scale: 1.0 });
        assert!(app.enter(1));
        app.keep_before_exit().unwrap();
        let mut back = super::tests::app(Vec::new(), true);
        assert_eq!(texts(&back), ["one", "two", "three"]);
        assert_eq!(back.others.len(), 1);
        assert_eq!(back.others[0].born.map(|p| (p.x, p.y, p.width)), Some((50, 60, 700.0)));
        assert_eq!(back.docs[2].win, 1);
        assert!(back.enter(1));
        assert_eq!(back.docs[back.active].text, "three");
        sound(&back);
    }

    #[test]
    fn closing_any_window_closes_them_all_and_keeps_every_tab() {
        sandbox("close-all");
        let (mut app, _) = torn();
        app.enter(1);
        let ctx = egui::Context::default();
        let raw = window_state(true, true);
        let _ = ctx.run_logic(&raw, |ctx| app.handle_close(ctx));
        assert!(app.allow_close, "closing the second window should close Stillpad");
        assert_eq!(app.docs.len(), 3);
        let back = super::tests::app(Vec::new(), true);
        assert_eq!((texts(&back).len(), back.others.len()), (3, 1));
    }

    #[test]
    fn the_last_tab_closes_its_window_unless_it_is_the_last_window() {
        sandbox("last-tabs");
        let (mut app, _) = torn();
        let third = app.index_of(app.docs[2].id).unwrap();
        app.remove_tab(third);
        assert!(app.others.is_empty(), "the second window should close with its last tab");
        assert_eq!(texts(&app), ["one", "two"]);
        assert!(!app.quit && !app.allow_close);
        for on in [false, true] {
            sandbox(&format!("last-tabs-{on}"));
            let (mut app, _) = torn();
            app.settings.close_with_last_tab = on;
            app.remove_tab(0);
            app.remove_tab(0);
            assert_eq!(texts(&app), ["three"], "closing the first window's last tab leaves the other window");
            assert!(app.others.is_empty() && !app.quit);
            assert_eq!(app.root_gone, HIDE_FIRST);
            sound(&app);
            app.remove_tab(0);
            assert_eq!(app.quit, on);
            if !on {
                assert_eq!(texts(&app), [""]);
                sound(&app);
            }
        }
    }

    #[test]
    fn a_tab_can_be_dropped_into_another_window() {
        sandbox("move-between");
        let (mut app, mut screen) = torn();
        app.w.screen = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(960.0, 640.0)));
        app.others[0].screen = Some(egui::Rect::from_min_size(egui::pos2(2000.0, 0.0), Vec2::new(960.0, 640.0)));
        let lay = |app: &mut Stillpad| {
            app.enter(1);
            let bar = egui::Rect::from_min_max(egui::pos2(49.0, 0.0), egui::pos2(700.0, 40.0));
            app.lay_panes(egui::Rect::from_min_max(egui::pos2(0.0, 40.0), egui::pos2(960.0, 640.0)), bar, 8.0);
            app.enter(0);
        };
        lay(&mut app);
        let from = screen.tab(&app, 1);
        screen.drag(&mut app, from, egui::pos2(2020.0, 340.0), true);
        assert_eq!(app.tabs_of(1).len(), 2);
        sound(&app);
        lay(&mut app);
        screen.settle(&mut app);
        let from = screen.tab(&app, 0);
        screen.drag(&mut app, from, egui::pos2(2300.0, 10.0), true);
        assert!(app.others.is_empty(), "a window that gave away its last tab should close");
        assert_eq!(app.docs.len(), 3);
        assert_eq!(in_panes(&app), [vec!["two", "one"], vec!["three"]], "a tab dropped on a pane's tabs should join them");
        assert_eq!(app.docs[app.active].text, "one");
        sound(&app);
    }

    #[test]
    fn a_windows_only_tab_can_split_another_window() {
        sandbox("move-and-split");
        let (mut app, _) = torn();
        app.enter(1);
        let target = app.others[0].shown.ids()[0];
        app.move_tab(app.docs[app.active].id, 0, Drop::Pane(target, Side::Right));
        assert!(app.others.is_empty() && app.w.id == 0);
        assert_eq!(in_panes(&app), [vec!["one", "two"], vec!["three"]]);
        sound(&app);
    }

    #[test]
    fn a_file_open_in_another_window_is_shown_there() {
        let dir = sandbox("other-window-file");
        let path = dir.join("a.txt");
        std::fs::write(&path, "hello").unwrap();
        let (mut app, _) = torn();
        app.enter(1);
        app.open_path(&path);
        app.enter(0);
        app.open_path(&path);
        assert_eq!(app.docs.len(), 4, "the file was opened twice");
        assert_eq!(app.raise, Some(1));
        app.enter(1);
        assert_eq!(app.docs[app.active].text, "hello");
    }

    #[test]
    fn a_file_changed_elsewhere_stays_in_its_window_and_pane() {
        let dir = sandbox("reload-place");
        let path = dir.join("a.txt");
        std::fs::write(&path, "before").unwrap();
        let (mut app, _) = torn();
        app.enter(1);
        app.open_path(&path);
        beside(&mut app, 3, 2, Side::Right);
        let place = (app.docs[3].win, app.docs[3].pane);
        assert_eq!(place.0, 1);
        app.enter(0);
        changed_elsewhere(&path, b"after");
        let reloaded = app.reload_changed();
        assert_eq!(reloaded.len(), 1);
        assert_eq!(app.docs[3].text, "after");
        assert_eq!((app.docs[3].win, app.docs[3].pane), place, "a reload moved the tab");
        sound(&app);
    }

    #[test]
    fn auto_save_never_changes_the_tab_in_use() {
        let dir = sandbox("auto-save-place");
        let path = dir.join("a.txt");
        std::fs::write(&path, "disk").unwrap();
        let mut app = app(vec![path.clone()], true);
        app.settings.auto_save = true;
        app.docs[0].text = "typed".into();
        app.new_tab();
        app.edited_at.insert(app.docs[0].id, app.now() - AUTO_SAVE_DELAY);
        app.auto_save(&egui::Context::default());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "typed");
        assert_eq!(app.active, 1, "auto save switched to the tab it saved");
    }

    #[test]
    fn the_same_tab_is_shown_when_an_earlier_file_has_gone() {
        let dir = sandbox("missing-before");
        let paths: Vec<PathBuf> = ["a", "b", "c", "d"].iter().map(|n| dir.join(format!("{n}.txt"))).collect();
        for path in &paths {
            std::fs::write(path, path.file_stem().unwrap().to_str().unwrap()).unwrap();
        }
        let mut before = app(paths.clone(), true);
        before.active = 1;
        before.save_tabs().unwrap();
        std::fs::remove_file(&paths[0]).unwrap();
        let back = app(Vec::new(), true);
        assert_eq!(back.docs[back.active].text, "b");
    }

    fn in_window(win: u64, closing: bool, place: Option<egui::Rect>) -> egui::RawInput {
        let mut raw = window_state(true, closing);
        let mut info = raw.viewports.remove(&egui::ViewportId::ROOT).unwrap();
        info.outer_rect = place;
        info.inner_rect = place;
        info.native_pixels_per_point = Some(1.0);
        raw.viewports.insert(egui::ViewportId::ROOT, egui::ViewportInfo::default());
        raw.viewports.insert(viewport_of(win), info);
        raw.viewport_id = viewport_of(win);
        raw
    }

    #[test]
    fn closing_a_second_window_tells_the_first_to_close() {
        sandbox("close-second");
        let (mut app, screen) = torn();
        app.enter(1);
        let out = screen.ctx.run_ui(in_window(1, true, None), |ui| app.handle_close(ui.ctx()));
        assert!(app.allow_close);
        assert!(out.viewport_output[&egui::ViewportId::ROOT].commands.contains(&ViewportCommand::Close), "Stillpad would stay running with no window");
        out.drop_without_applying_deltas();
    }

    #[test]
    fn a_file_handed_over_opens_in_the_window_last_used() {
        let dir = sandbox("handover-window");
        let path = dir.join("a.txt");
        std::fs::write(&path, "handed over").unwrap();
        let (mut app, _) = torn();
        app.front = 1;
        app.incoming.lock().unwrap().as_mut().unwrap().push(vec![path]);
        app.take_incoming(&egui::Context::default());
        assert_eq!(app.w.id, 0);
        assert_eq!((app.docs[3].text.as_str(), app.docs[3].win, app.raise), ("handed over", 1, Some(1)));
        sound(&app);
    }

    #[test]
    fn moving_a_second_window_is_kept_and_leaves_the_first_ones_place_alone() {
        sandbox("second-place");
        let (mut app, _) = torn();
        let first = app.settings.window;
        app.enter(1);
        let ctx = egui::Context::default();
        let go = |app: &mut Stillpad, x: f32| {
            let rect = egui::Rect::from_min_size(egui::pos2(x, 90.0), Vec2::new(800.0, 600.0));
            ctx.run_ui(in_window(1, false, Some(rect)), |ui| app.track_window(ui.ctx())).drop_without_applying_deltas();
        };
        go(&mut app, 100.0);
        go(&mut app, 100.0);
        app.session_changed = false;
        go(&mut app, 100.0);
        assert!(!app.session_changed, "a window that stays put should not be written again");
        go(&mut app, 300.0);
        assert!(app.session_changed, "the move would be forgotten");
        assert_eq!(app.w.at.map(|p| p.x), Some(300));
        assert_eq!(app.settings.window, first);
    }

    #[test]
    fn the_window_left_over_hands_its_place_to_the_next_start() {
        sandbox("left-over-place");
        let (mut app, _) = torn();
        let place = Some(Place { x: 70, y: 80, width: 700.0, height: 500.0, scale: 1.0 });
        app.others[0].at = place;
        app.remove_tab(0);
        app.remove_tab(0);
        assert!(app.others.is_empty());
        if HIDE_FIRST {
            assert_eq!(app.settings.window, place);
            assert!(app.place_changed_at.is_some());
        }
    }

    #[test]
    fn a_cancelled_drag_goes_back_to_the_tab_in_use() {
        sandbox("drag-cancel");
        let mut app = three_tabs();
        app.active = 0;
        let mut screen = Screen::new(&mut app);
        screen.settle(&mut app);
        let from = screen.tab(&app, 2);
        screen.drag(&mut app, from, from + Vec2::new(15.0, 0.0), false);
        assert_eq!(app.docs[app.active].text, "three");
        screen.press(&mut app, Modifiers::NONE, Key::Escape);
        assert_eq!(app.docs[app.active].text, "one");
        sound(&app);
    }

    #[test]
    fn damaged_layouts_never_panic_or_lose_a_tab() {
        let read = |text: &str| Split::read(text, &mut |n| n as u64 + 1);
        let mut split = Split::Pane(1);
        assert!(split.put(1, 2, Side::Right) && split.put(2, 3, Side::Up) && split.put(1, 4, Side::Left));
        let mut text = String::new();
        split.write(&|id| Some(id as usize - 1), &mut text);
        assert_eq!(read(&text), Some(split));
        let tame = |text: &str| Split::read(text, &mut |n| n.min(9) as u64);
        for n in 0..text.len() {
            let _ = tame(&text[..n]);
            for c in ["(", ",", ")", "h", "9", "é", "-"] {
                let _ = tame(&format!("{}{c}{}", &text[..n], &text[n + 1..]));
            }
        }
        assert_eq!(read("hNaN(0,1)"), None);
        assert_eq!(read(&"h0.5(".repeat(100_000)), None);
        sandbox("damaged-windows");
        let docs = [Doc::new(1), Doc::new(2)];
        for layout in ["", "h0.5(0", "7", "v2(1,0)", "h0.5(0,0)", "h0.5(0,99999999999999999999999)", "v0.5(h0.5(1,1),x)"] {
            let mut bytes = session_bytes(&docs, 0, &[]).unwrap();
            let at = SESSION_HEADER.len();
            let mut extra = Vec::new();
            push_field(&mut extra, "window", format!("- 0 99 {layout}").as_bytes());
            bytes.splice(at..at, extra);
            std::fs::write(session_path(), &bytes).unwrap();
            let back = super::tests::app(Vec::new(), true);
            assert_eq!(back.docs.len(), 2, "{layout}");
            sound(&back);
        }
    }

    #[test]
    fn random_splits_moves_and_closes_never_lose_text() {
        sandbox("random-windows");
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut roll = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n.max(1) as u64) as usize
        };
        let ctx = egui::Context::default();
        for round in 0..60 {
            let _ = std::fs::remove_file(session_path());
            let _ = std::fs::remove_file(session_path().with_extension("bak"));
            let mut app = three_tabs();
            app.use_session = false;
            let mut kept: Vec<String> = texts(&app);
            for step in 0..60 {
                let wins: Vec<u64> = app.windows().iter().map(|w| w.id).collect();
                app.enter(wins[roll(wins.len())]);
                app.sync_panes();
                let mine = app.tabs();
                let i = mine[roll(mine.len())];
                let id = app.docs[i].id;
                let side = [Side::Left, Side::Right, Side::Up, Side::Down][roll(4)];
                let to_pane = |app: &Stillpad, win: u64, n: usize| {
                    let there = app.windows().into_iter().find(|w| w.id == win).unwrap().shown.ids();
                    there[n % there.len()]
                };
                let target = to_pane(&app, app.w.id, roll(100));
                match roll(7) {
                    0 => {
                        app.new_tab();
                        let text = format!("{round}-{step}");
                        let at = app.active;
                        app.docs[at].text = Text::from(text.as_str());
                        kept.push(text);
                    }
                    1 => app.move_tab(id, app.w.id, Drop::Pane(target, side)),
                    2 => app.move_tab(id, app.w.id, Drop::Tabs(target, None)),
                    3 if mine.len() > 1 => {
                        let _ = ctx.run_logic(&egui::RawInput::default(), |ctx| app.tear_out(id, ctx, egui::pos2(5.0, 5.0)));
                    }
                    4 => {
                        let win = wins[roll(wins.len())];
                        if win != app.w.id {
                            let there = to_pane(&app, win, roll(100));
                            app.move_tab(id, win, if roll(2) == 0 { Drop::Tabs(there, None) } else { Drop::Pane(there, side) });
                        }
                    }
                    5 if app.docs.len() > 1 => {
                        let any = roll(app.docs.len());
                        let text = app.docs[any].text.to_string();
                        kept.retain(|t| *t != text);
                        app.remove_tab(any);
                    }
                    _ => app.active = i,
                }
                app.sync_panes();
                sound(&app);
                let mut now = texts(&app);
                now.sort();
                kept.sort();
                assert_eq!(now, kept, "round {round}, step {step}");
            }
            app.save_tabs().unwrap();
            let back = super::tests::app(Vec::new(), true);
            sound(&back);
            assert_eq!(texts(&back), texts(&app));
            assert_eq!(back.windows().len(), app.windows().len());
            let layout = |app: &Stillpad| -> Vec<(usize, usize, usize)> {
                let wins: Vec<u64> = app.windows().iter().map(|w| w.id).collect();
                app.docs
                    .iter()
                    .map(|d| {
                        let w = app.windows().into_iter().find(|w| w.id == d.win).unwrap();
                        let pane = w.shown.ids().iter().position(|p| *p == d.pane).unwrap();
                        let top = w.panes.iter().any(|p| p.active == d.id);
                        (wins.iter().position(|w| *w == d.win).unwrap(), pane, usize::from(top))
                    })
                    .collect()
            };
            assert_eq!(layout(&back), layout(&app), "round {round}: the tabs came back in different places");
        }
    }
}
