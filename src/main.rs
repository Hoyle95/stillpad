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
const SESSION_DELAY: f64 = 2.0;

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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([420.0, 260.0])
            .with_drag_and_drop(true)
            .with_decorations(false)
            .with_icon(Arc::new(app_icon())),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
            if let Some((listener, token)) = server {
                listen(listener, token, incoming.clone(), cc.egui_ctx.clone());
            }
            let app = Stillpad::new(files, use_session, incoming, notice);
            app.settings.scheme.make_current();
            setup_fonts(&cc.egui_ctx, app.settings.tab_size);
            setup_style(&cc.egui_ctx);
            cc.egui_ctx.set_theme(theme_preference(&app.settings));
            Ok(Box::new(app))
        }),
    )
}

struct Palette {
    bar: Color32,
    editor: Color32,
    gutter: Color32,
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
}

const SCHEMES: [(Scheme, &str, &str); 8] = [
    (Scheme::Windows, "windows", "Windows"),
    (Scheme::Solarized, "solarized", "Solarized"),
    (Scheme::Gruvbox, "gruvbox", "Gruvbox"),
    (Scheme::Catppuccin, "catppuccin", "Catppuccin"),
    (Scheme::RosePine, "rose-pine", "Rosé Pine"),
    (Scheme::Everforest, "everforest", "Everforest"),
    (Scheme::Nord, "nord", "Nord"),
    (Scheme::Dracula, "dracula", "Dracula"),
];

static SCHEME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Scheme {
    fn dark_only(self) -> bool {
        matches!(self, Scheme::Nord | Scheme::Dracula)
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
    if settings.scheme.dark_only() { egui::ThemePreference::Dark } else { settings.theme }
}

fn palette(theme: Theme) -> Palette {
    match (Scheme::current(), theme) {
        (Scheme::Windows, Theme::Light) => Palette {
            bar: rgb(0xEEEEEE),
            editor: rgb(0xFBFBFB),
            gutter: rgb(0xF3F3F3),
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
            gutter: rgb(0x262626),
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
            gutter: rgb(0xF5EFDC),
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
            gutter: rgb(0x00252F),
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
            gutter: rgb(0xF2E5BC),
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
            gutter: rgb(0x232323),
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
            gutter: rgb(0xE9ECF1),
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
            gutter: rgb(0x1B1B29),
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
            gutter: rgb(0xF4EDE8),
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
            gutter: rgb(0x1C1A29),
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
            gutter: rgb(0xF4F0D9),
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
            gutter: rgb(0x293036),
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
            gutter: rgb(0x2A303B),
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
            gutter: rgb(0x252631),
            tab_hover: rgb(0x242530),
            text: rgb(0xF8F8F2),
            text_dim: rgb(0x7B86B8),
            button_hover: rgb(0x343746),
            accent: rgb(0xBD93F9),
            selection: rgb(0x44475A),
            outline: rgb(0x343746),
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

fn decode(bytes: &[u8]) -> Result<(String, Encoding), String> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(rest.to_vec()).map(|t| (t, Encoding::Utf8Bom)).map_err(|_| NOT_TEXT.to_owned());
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
    match std::str::from_utf8(bytes) {
        Ok(t) => Ok((t.to_owned(), Encoding::Utf8)),
        Err(_) => Ok((bytes.iter().map(|&b| cp1252_char(b)).collect(), Encoding::Ansi)),
    }
}

fn encode(text: &str, encoding: Encoding) -> Option<Vec<u8>> {
    Some(match encoding {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
        Encoding::Utf16Le => [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect(),
        Encoding::Utf16Be => [0xFE, 0xFF].into_iter().chain(text.encode_utf16().flat_map(u16::to_be_bytes)).collect(),
        Encoding::Ansi => text.chars().map(cp1252_byte).collect::<Option<Vec<u8>>>()?,
    })
}

type Stamp = (u128, u64);

fn stamp_of(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((modified, meta.len()))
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

#[cfg(not(any(unix, windows)))]
fn must_write_in_place(_target: &Path) -> std::io::Result<bool> {
    Ok(false)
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

fn check_written(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if std::fs::read(target)? != bytes {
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

fn stage(file: std::fs::File, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = file;
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

fn write_in_place_safely(target: &Path, bytes: &[u8], copy: Option<PathBuf>) -> std::io::Result<()> {
    use std::io::Write;
    let copy = match copy {
        Some(c) => c,
        None => {
            let dir = data_dir();
            std::fs::create_dir_all(&dir)?;
            let c = dir.join(format!("saving-{}.tmp", std::process::id()));
            stage(private_options().open(&c)?, &c, bytes)?;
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
    let kept = |e: std::io::Error| std::io::Error::other(format!("{e}. Your text is safe in {}", copy.display()));
    file.write_all(bytes).and_then(|_| file.sync_all()).map_err(kept)?;
    drop(file);
    sync_folder(target);
    check_written(target, bytes).map_err(kept)?;
    let _ = std::fs::remove_file(&copy);
    Ok(())
}

fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if must_write_in_place(&target)? {
        return write_in_place_safely(&target, bytes, None);
    }
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = target.with_file_name(format!(".{name}.stillpad-{}.tmp", std::process::id()));
    let file = match private_options().open(&tmp) {
        Ok(f) => f,
        Err(_) => return write_in_place_safely(&target, bytes, None),
    };
    stage(file, &tmp, bytes)?;
    if target.exists() && owned_by_someone_else(&target, &tmp) {
        return write_in_place_safely(&target, bytes, Some(tmp));
    }
    if let Err(e) = replace_file(&target, &tmp) {
        if !target.exists() {
            if tmp.exists() {
                return Err(std::io::Error::other(format!("{e}. Your text is safe in {}", tmp.display())));
            }
            return Err(e);
        }
        return write_in_place_safely(&target, bytes, Some(tmp));
    }
    sync_folder(&target);
    check_written(&target, bytes)
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let written = private_options().open(&tmp).and_then(|file| stage(file, &tmp, bytes));
    if let Err(e) = written.and_then(|_| std::fs::rename(&tmp, path)) {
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

#[cfg(not(any(unix, windows)))]
fn path_to_bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().as_bytes().to_vec()
}

#[cfg(not(any(unix, windows)))]
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn read_disk(path: &Path, crlf: bool) -> Option<(String, Encoding, u64)> {
    let bytes = std::fs::read(path).ok()?;
    let (raw, encoding) = decode(&bytes).ok()?;
    let text = if crlf { raw.replace("\r\n", "\n") } else { raw };
    Some((text, encoding, hash_bytes(&bytes)))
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

struct Doc {
    path: Option<PathBuf>,
    text: String,
    saved_text: String,
    crlf: bool,
    encoding: Encoding,
    stamp: Option<Stamp>,
    gone: bool,
    disk_unknown: bool,
    disk_hash: Option<u64>,
    mixed_eol: bool,
    id: u64,
}

impl Doc {
    fn new(id: u64) -> Self {
        Self {
            path: None,
            text: String::new(),
            saved_text: String::new(),
            crlf: cfg!(windows),
            encoding: Encoding::Utf8,
            stamp: None,
            gone: false,
            disk_unknown: false,
            disk_hash: None,
            mixed_eol: false,
            id,
        }
    }

    fn open(path: &Path, id: u64) -> Result<Self, String> {
        let stamp = stamp_of(path);
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let (raw, encoding) = decode(&bytes)?;
        let crlf_count = raw.matches("\r\n").count();
        let lf_count = raw.matches('\n').count();
        let crlf = if crlf_count > 0 {
            true
        } else if lf_count > 0 {
            false
        } else {
            cfg!(windows)
        };
        let mixed_eol = crlf_count > 0 && crlf_count != lf_count;
        let text = if crlf { raw.replace("\r\n", "\n") } else { raw };
        Ok(Self {
            path: Some(path.to_owned()),
            saved_text: text.clone(),
            text,
            crlf,
            encoding,
            stamp,
            gone: false,
            disk_unknown: false,
            disk_hash: Some(hash_bytes(&bytes)),
            mixed_eol,
            id,
        })
    }

    fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned())
    }

    fn dirty(&self) -> bool {
        self.gone || self.text != self.saved_text
    }

    fn is_blank(&self) -> bool {
        self.path.is_none() && self.text.is_empty()
    }

    fn check_gone(&mut self) {
        let Some(p) = self.path.clone() else { return };
        if self.stamp.is_none() && !self.gone {
            return;
        }
        let missing = stamp_of(&p).is_none() && !p.exists();
        if !self.gone {
            self.gone = missing;
            return;
        }
        if missing {
            return;
        }
        let Some((text, encoding, hash)) = read_disk(&p, self.crlf) else { return };
        if text != self.text && text != self.saved_text {
            return;
        }
        self.gone = false;
        self.saved_text = text;
        self.encoding = encoding;
        self.stamp = stamp_of(&p);
        self.disk_hash = Some(hash);
        self.disk_unknown = false;
    }

    fn changed_on_disk(&mut self) -> bool {
        let (Some(p), Some(stamp)) = (&self.path, self.stamp) else { return false };
        let Some(now) = stamp_of(p) else { return false };
        if now == stamp {
            return false;
        }
        if self.disk_unknown {
            return true;
        }
        let same = match self.disk_hash {
            Some(h) => std::fs::read(p).is_ok_and(|b| hash_bytes(&b) == h),
            None => read_disk(p, self.crlf).is_some_and(|(text, encoding, _)| encoding == self.encoding && text == self.saved_text),
        };
        if same {
            self.stamp = Some(now);
        }
        !same
    }

    fn write(&mut self, path: PathBuf, allow_utf8: bool) -> Result<(), WriteError> {
        let text = if self.crlf { self.text.replace('\n', "\r\n") } else { self.text.clone() };
        let (bytes, encoding) = match encode(&text, self.encoding) {
            Some(bytes) => (bytes, self.encoding),
            None if allow_utf8 => (text.into_bytes(), Encoding::Utf8),
            None => return Err(WriteError::NeedsUtf8),
        };
        write_file(&path, &bytes).map_err(|e| WriteError::Failed(e.to_string()))?;
        self.encoding = encoding;
        self.stamp = stamp_of(&path);
        self.path = Some(path);
        self.saved_text = self.text.clone();
        self.gone = false;
        self.disk_unknown = false;
        self.disk_hash = Some(hash_bytes(&bytes));
        self.mixed_eol = false;
        Ok(())
    }
}

type Incoming = Arc<std::sync::Mutex<Option<Vec<Vec<PathBuf>>>>>;

enum FileAction {
    Open,
    SaveAs { id: u64, close_after: bool },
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
    theme_open: bool,
    scheme_open: bool,
    allow_close: bool,
    errors: Vec<String>,
    focus_editor: bool,
    started: std::time::Instant,
    edited_at: std::collections::HashMap<u64, f64>,
    auto_paused: std::collections::HashSet<u64>,
    conflict: Option<u64>,
    convert: Option<(u64, PathBuf, bool)>,
    pending: Option<FileAction>,
    use_session: bool,
    recovery_files: Vec<PathBuf>,
    session_changed: bool,
    session_saved_at: f64,
    session_failed: bool,
    incoming: Incoming,
    was_focused: bool,
    last_title: String,
    icon: Option<egui::TextureHandle>,
    on_edge: bool,
}

impl Stillpad {
    fn new(files: Vec<PathBuf>, use_session: bool, incoming: Incoming, notice: Option<String>) -> Self {
        let mut app = Self {
            docs: Vec::new(),
            active: 0,
            next_id: 0,
            asking: None,
            quit: false,
            settings: Settings::load(),
            update_result: Arc::default(),
            update_started: false,
            update_download: Arc::default(),
            downloading: false,
            theme_open: false,
            scheme_open: false,
            allow_close: false,
            errors: Vec::new(),
            focus_editor: true,
            started: std::time::Instant::now(),
            edited_at: std::collections::HashMap::new(),
            auto_paused: std::collections::HashSet::new(),
            conflict: None,
            convert: None,
            pending: None,
            use_session,
            recovery_files: Vec::new(),
            session_changed: false,
            session_saved_at: f64::NEG_INFINITY,
            session_failed: false,
            incoming,
            was_focused: true,
            last_title: String::new(),
            icon: None,
            on_edge: false,
        };
        if let Some(n) = notice {
            app.say(n);
        }
        if use_session && std::fs::read_dir(recovered_dir()).is_ok_and(|mut d| d.next().is_some()) {
            app.say(format!(
                "Unsaved text from a Stillpad window that closed unexpectedly was kept in this folder. Open it from there, then delete the files you don't need:\n\n{}",
                recovered_dir().display()
            ));
        }
        if use_session {
            match load_session(&mut app.next_id) {
                Ok(Some((docs, active, missing))) => {
                    app.docs = docs;
                    app.active = active;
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
        for f in files {
            app.open_path(&f);
        }
        if app.docs.is_empty() {
            app.new_tab();
        }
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
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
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
        self.seal_incoming();
        self.mark_gone();
        save_session(&self.docs, self.active)
    }

    fn keep_recovery(&mut self) -> std::io::Result<()> {
        let written = recover(&self.docs)?;
        for old in &self.recovery_files {
            if !written.contains(old) {
                let _ = std::fs::remove_file(old);
            }
        }
        self.recovery_files = written;
        Ok(())
    }

    fn clear_recovery(&mut self) {
        for old in self.recovery_files.drain(..) {
            let _ = std::fs::remove_file(old);
        }
    }

    fn flush_session(&mut self) {
        if !self.session_changed || self.allow_close || self.quit {
            return;
        }
        if self.use_session {
            self.save_session_now();
        } else if self.keep_recovery().is_ok() {
            self.session_changed = false;
        }
    }

    fn save_session_now(&mut self) {
        if !self.use_session || self.allow_close {
            return;
        }
        if save_session(&self.docs, self.active).is_ok() {
            self.session_changed = false;
            self.session_failed = false;
            self.session_saved_at = self.now();
        }
    }

    fn keep_session(&mut self, ctx: &egui::Context) {
        if self.quit || self.allow_close || !self.session_changed {
            return;
        }
        let now = self.now();
        let wait = SESSION_DELAY - (now - self.session_saved_at);
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        self.session_saved_at = now;
        let kept = if self.use_session { save_session(&self.docs, self.active) } else { self.keep_recovery() };
        match kept {
            Ok(()) => {
                self.session_changed = false;
                self.session_failed = false;
            }
            Err(e) => {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(SESSION_DELAY));
                if !self.session_failed {
                    self.session_failed = true;
                    self.say(format!(
                        "Couldn't keep a copy of your open tabs, so unsaved text could be lost if Stillpad stops suddenly. It will keep trying.\n\n{e}"
                    ));
                }
            }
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
        self.open_batches(batches);
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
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
        let before: Vec<bool> = self.docs.iter().map(|d| d.gone).collect();
        for doc in &mut self.docs {
            doc.check_gone();
        }
        if self.docs.iter().map(|d| d.gone).ne(before) {
            self.touch();
        }
    }

    fn reload_changed(&mut self) {
        self.mark_gone();
        let mut reloaded = false;
        for doc in &mut self.docs {
            if doc.dirty() || !doc.changed_on_disk() {
                continue;
            }
            let Some(path) = doc.path.clone() else { continue };
            if let Ok(fresh) = Doc::open(&path, doc.id) {
                *doc = fresh;
                reloaded = true;
            }
        }
        if reloaded {
            self.touch();
        }
    }

    fn new_tab(&mut self) {
        self.touch();
        let id = self.take_id();
        self.docs.push(Doc::new(id));
        self.active = self.docs.len() - 1;
        self.focus_editor = true;
    }

    fn open_path(&mut self, path: &Path) {
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref().is_some_and(|p| same_file(p, path))) {
            self.active = i;
            return;
        }
        let id = self.take_id();
        match Doc::open(path, id) {
            Ok(doc) => {
                self.touch();
                if doc.mixed_eol {
                    self.say(format!(
                        "{} mixes Windows (CRLF) and Unix (LF) line endings. Stillpad shows them the same, and saving it will make them all Windows (CRLF).",
                        doc.name()
                    ));
                }
                if self.docs.len() == 1 && self.docs[0].is_blank() {
                    self.docs[0] = doc;
                    self.active = 0;
                } else {
                    self.docs.push(doc);
                    self.active = self.docs.len() - 1;
                }
                self.focus_editor = true;
            }
            Err(e) => self.say(format!("Couldn't open {}\n\n{e}", path.display())),
        }
    }

    fn run_file_action(&mut self, action: FileAction, frame: &eframe::Frame) {
        match action {
            FileAction::Open => {
                if let Some(paths) = rfd::FileDialog::new()
                    .set_parent(frame)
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
                let mut dialog = rfd::FileDialog::new()
                    .set_parent(frame)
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
                    None => dialog.set_file_name("Untitled.txt"),
                };
                if let Some(path) = dialog.save_file() {
                    if let Some(i) = self.index_of(id) {
                        self.write_doc(i, path, SaveHow::Manual, close_after);
                    }
                }
            }
        }
        self.focus_editor = true;
    }

    fn save(&mut self, i: usize, save_as: bool, close_after: bool) -> bool {
        let id = self.docs[i].id;
        match (self.docs[i].path.clone(), save_as) {
            (Some(path), false) => {
                if self.docs[i].changed_on_disk() {
                    self.conflict = Some(id);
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
                } else if let Some(k) = self.index_of(id) {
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
                }
                self.say(format!("Couldn't save {}\n\n{e}", path.display()));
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
                return;
            }
            if !self.write_doc(i, path, SaveHow::Auto, false) {
                return;
            }
        }
    }

    fn request_close_tab(&mut self, i: usize) {
        if self.docs[i].dirty() {
            self.active = i;
            self.asking = Some(self.docs[i].id);
        } else {
            self.remove_tab(i);
        }
    }

    fn remove_tab(&mut self, i: usize) {
        if self.docs.len() == 1 {
            let id = self.docs[i].id;
            self.seal_incoming();
            let Some(i) = self.index_of(id) else {
                self.unseal_incoming();
                return;
            };
            if self.docs.len() == 1 {
                if self.use_session {
                    let _ = std::fs::remove_file(session_path().with_extension("bak"));
                    let _ = std::fs::remove_file(session_path());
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
        self.docs.remove(i);
        if self.active > i || self.active >= self.docs.len() {
            self.active = self.active.saturating_sub(1);
        }
        self.focus_editor = true;
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let ctrl = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        let ctrl_shift = |k| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k);
        let pressed = |s: KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(&s));

        if pressed(ctrl_shift(Key::S)) {
            self.save(self.active, true, false);
        }
        if pressed(ctrl_shift(Key::Tab)) {
            let n = self.docs.len();
            self.active = (self.active + n - 1) % n;
            self.focus_editor = true;
        }
        if pressed(ctrl(Key::Tab)) {
            self.active = (self.active + 1) % self.docs.len();
            self.focus_editor = true;
        }
        if pressed(ctrl(Key::S)) {
            self.save(self.active, false, false);
        }
        if pressed(ctrl(Key::N)) || pressed(ctrl(Key::T)) {
            self.new_tab();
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
        let new_size = if reset {
            EDITOR_FONT_SIZE
        } else if bigger {
            (size + 1).min(MAX_FONT_SIZE)
        } else if smaller {
            size.saturating_sub(1).max(MIN_FONT_SIZE)
        } else {
            size
        };
        if new_size != size {
            self.settings.font_size = new_size;
            if let Err(e) = self.settings.save() {
                self.say(format!("Couldn't save the settings.\n\n{e}"));
            }
        }
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx().theme());
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, p.bar);
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        let drag = ui.interact(rect, ui.scope_id().with("drag"), Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started() && !self.on_edge {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        let icon_gap = 4.0;
        let icon_w = TAB_BAR_HEIGHT;
        let buttons_w = WINDOW_BUTTON_WIDTH * 3.0;
        let drag_gap = 48.0;
        let plus_w = 36.0;

        let icon_rect = egui::Rect::from_min_size(
            rect.min + Vec2::splat(icon_gap),
            Vec2::splat(TAB_BAR_HEIGHT - icon_gap * 2.0),
        );
        let tex = self.icon.get_or_insert_with(|| {
            let icon = app_icon();
            ctx.load_texture(
                "app-icon",
                egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                egui::TextureOptions {
                    mipmap_mode: Some(egui::TextureFilter::Linear),
                    ..egui::TextureOptions::LINEAR
                },
            )
        });
        let icon_resp = ui.interact(icon_rect, ui.scope_id().with("icon"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let icon_draw = egui::Rect::from_center_size(icon_rect.center(), Vec2::splat(26.0));
        if icon_resp.hovered() {
            ui.painter().rect_filled(icon_rect, 6.0, p.button_hover);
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
        let theme_open = &mut self.theme_open;
        let scheme_open = &mut self.scheme_open;
        let mut changed = false;
        let mut theme_changed = false;
        let mut tab_changed = false;
        egui::Popup::menu(&icon_resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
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
                changed |= ui.checkbox(&mut settings.line_numbers, "Line numbers").on_hover_cursor(egui::CursorIcon::PointingHand).changed();
                changed |= ui.checkbox(&mut settings.line_wrap, "Line wrap").on_hover_cursor(egui::CursorIcon::PointingHand).changed();
                changed |= ui.checkbox(&mut settings.show_whitespace, "Show whitespace").on_hover_cursor(egui::CursorIcon::PointingHand).changed();
                changed |= ui.checkbox(&mut settings.auto_save, "Auto save").on_hover_cursor(egui::CursorIcon::PointingHand).changed();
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
                let fixed = settings.scheme.dark_only().then_some("Dark only");
                if dropdown(ui, "Mode", theme_open, &mut settings.theme, &modes, fixed) {
                    changed = true;
                    theme_changed = true;
                }
                if *theme_open {
                    *scheme_open = false;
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
        if let Some(tag) = install {
            self.start_update(&tag, &ctx);
        }
        if theme_changed {
            self.settings.scheme.make_current();
            setup_style(&ctx);
            ctx.set_theme(theme_preference(&self.settings));
        }
        if tab_changed {
            setup_fonts(&ctx, self.settings.tab_size);
        }
        if changed {
            if let Err(e) = self.settings.save() {
                self.say(format!("Couldn't save the settings.\n\n{e}"));
            }
            self.focus_editor = true;
        }

        self.window_buttons(ui, rect, maximized, &p);

        let tabs_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left() + icon_w, rect.top()),
            egui::pos2((rect.right() - buttons_w - drag_gap).max(rect.left() + icon_w + plus_w), rect.bottom()),
        );
        let available = (tabs_rect.width() - plus_w).max(0.0);
        let n = self.docs.len() as f32;
        let tab_w = (available / n - 2.0).clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH);
        let tab_h = TAB_BAR_HEIGHT - 8.0;

        let mut switch_to = None;
        let mut close = None;

        let mut tabs_ui = ui.new_child(egui::UiBuilder::new().max_rect(tabs_rect));
        let ui = &mut tabs_ui;
        egui::ScrollArea::horizontal()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (i, doc) in self.docs.iter().enumerate() {
                        let active = i == self.active;
                        let (tab_rect, resp) = ui.allocate_exact_size(
                            Vec2::new(tab_w, TAB_BAR_HEIGHT),
                            Sense::click(),
                        );
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let body = egui::Rect::from_min_max(
                            egui::pos2(tab_rect.left(), tab_rect.bottom() - tab_h),
                            tab_rect.max,
                        );
                        let painter = ui.painter();
                        if active {
                            painter.rect_filled(
                                body,
                                CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 },
                                p.editor,
                            );
                        } else if resp.hovered() {
                            painter.rect_filled(body.shrink2(Vec2::new(0.0, 3.0)), 6.0, p.tab_hover);
                        }

                        let close_rect = egui::Rect::from_center_size(
                            egui::pos2(body.right() - 18.0, body.center().y),
                            Vec2::splat(22.0),
                        );
                        let close_resp = ui.interact(
                            close_rect,
                            ui.scope_id().with(("close", doc.id)),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let show_close = active || resp.hovered() || close_resp.hovered();
                        if close_resp.hovered() {
                            ui.painter().rect_filled(close_rect, 4.0, p.button_hover);
                        }
                        if show_close && !(doc.dirty() && !close_resp.hovered()) {
                            draw_cross(ui.painter(), close_rect.center(), 4.5, p.text_dim);
                        } else if doc.dirty() {
                            ui.painter().circle_filled(close_rect.center(), 3.5, p.text_dim);
                        }

                        let font = FontId::proportional(13.0);
                        let max_w = close_rect.left() - body.left() - 14.0;
                        let title = fit_text(ui, &doc.name(), &font, max_w);
                        ui.painter().text(
                            egui::pos2(body.left() + 12.0, body.center().y),
                            Align2::LEFT_CENTER,
                            title,
                            font,
                            if active { p.text } else { p.text_dim },
                        );

                        let resp = resp.on_hover_text(
                            doc.path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| doc.name()),
                        );
                        if close_resp.clicked() || resp.middle_clicked() {
                            close = Some(i);
                        } else if resp.clicked() || resp.is_pointer_button_down_on() {
                            switch_to = Some(i);
                        }
                    }

                    let (plus_rect, plus_resp) =
                        ui.allocate_exact_size(Vec2::new(plus_w, TAB_BAR_HEIGHT), Sense::click());
                    let plus_resp = plus_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let r = egui::Rect::from_center_size(
                        egui::pos2(plus_rect.center().x, plus_rect.bottom() - tab_h / 2.0),
                        Vec2::splat(28.0),
                    );
                    if plus_resp.hovered() {
                        ui.painter().rect_filled(r, 5.0, p.button_hover);
                    }
                    draw_plus(ui.painter(), r.center(), 6.0, p.text_dim);
                    if plus_resp.on_hover_text("New tab (Ctrl+N)").clicked() {
                        self.new_tab();
                    }
                });
            });

        if let Some(i) = switch_to {
            if self.active != i {
                self.active = i;
                self.focus_editor = true;
            }
        }
        if let Some(i) = close {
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
        self.on_edge = false;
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
        self.on_edge = true;
        ctx.set_cursor_icon(dir.1);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir.0));
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx().theme());
        let line_numbers = self.settings.line_numbers;
        let line_wrap = self.settings.line_wrap;
        let show_whitespace = self.settings.show_whitespace;
        let doc = &mut self.docs[self.active];
        let doc_id = doc.id;
        let id = egui::Id::unique(("editor", doc.id));
        let font = FontId::monospace(self.settings.font_size as f32);
        let layout_font = font.clone();
        let mut layouter = move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
            let row = ui.painter().layout_no_wrap("0".into(), layout_font.clone(), p.text).size().y;
            let mut job = egui::text::LayoutJob::simple(
                buf.as_str().to_owned(),
                layout_font.clone(),
                p.text,
                if line_wrap { wrap_width } else { f32::INFINITY },
            );
            for section in &mut job.sections {
                section.format.line_height = Some(row + 2.0);
            }
            ui.painter().layout_job(job)
        };
        egui::ScrollArea::new([!line_wrap, true])
            .id_salt(("scroll", doc.id))
            .auto_shrink(false)
            .show(ui, |ui| {
                let gutter_w = if line_numbers { TAB_BAR_HEIGHT } else { 0.0 };
                let number_font = {
                    let lines = doc.text.bytes().filter(|&b| b == b'\n').count() + 1;
                    let digits = lines.to_string().len() as f32;
                    let digit_w = ui.painter().layout_no_wrap("0".into(), font.clone(), p.text).size().x;
                    let room = TAB_BAR_HEIGHT - 5.0;
                    let scale = (room / (digits * digit_w)).min(1.0);
                    egui::FontId::new(font.size * scale, font.family.clone())
                };
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (gutter, _) =
                        ui.allocate_exact_size(Vec2::new(gutter_w, ui.available_height()), Sense::hover());
                    let left = if line_numbers { 12 } else { 16 };
                    let mut edit = egui::TextEdit::multiline(&mut doc.text)
                        .id(id)
                        .font(font.clone())
                        .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                            left,
                            right: 16,
                            top: 12,
                            bottom: 12,
                        }))
                        .desired_width(f32::INFINITY)
                        .min_size(ui.available_size())
                        .lock_focus(true);
                    edit = edit.layouter(&mut layouter);
                    let out = edit.show(ui);
                    if line_numbers {
                        let clip = ui.clip_rect();
                        ui.painter().rect_filled(
                            egui::Rect::from_x_y_ranges(
                                gutter.x_range(),
                                gutter.top().max(clip.top())..=gutter.bottom().max(clip.bottom()),
                            ),
                            0.0,
                            p.gutter,
                        );
                        let color = p.text_dim.gamma_multiply(0.7);
                        let mut line = 1;
                        let mut starts_line = true;
                        for row in &out.galley.rows {
                            let y = out.galley_pos.y + row.pos.y;
                            if starts_line && y + row.rect().height() >= clip.top() && y <= clip.bottom() {
                                ui.painter().text(
                                    egui::pos2(gutter.right() - 4.0, y + row.rect().height() / 2.0),
                                    Align2::RIGHT_CENTER,
                                    line.to_string(),
                                    number_font.clone(),
                                    color,
                                );
                            }
                            if row.ends_with_newline {
                                line += 1;
                                starts_line = true;
                            } else {
                                starts_line = false;
                            }
                        }
                    }
                    if show_whitespace {
                        let clip = ui.clip_rect();
                        let mark = p.text_dim.gamma_multiply(0.45);
                        for row in &out.galley.rows {
                            let rect = row.rect().translate(out.galley_pos.to_vec2());
                            if rect.bottom() < clip.top() || rect.top() > clip.bottom() {
                                continue;
                            }
                            for glyph in &row.glyphs {
                                let left = rect.left() + glyph.pos.x;
                                let y = rect.center().y;
                                match glyph.chr {
                                    ' ' => {
                                        ui.painter().circle_filled(egui::pos2(left + glyph.advance_width / 2.0, y), 1.3, mark);
                                    }
                                    '\t' => {
                                        let start = left + 2.0;
                                        let end = left + glyph.advance_width - 3.0;
                                        let stroke = Stroke::new(1.0, mark);
                                        ui.painter().line_segment([egui::pos2(start, y), egui::pos2(end, y)], stroke);
                                        ui.painter().line_segment([egui::pos2(end - 3.5, y - 3.5), egui::pos2(end, y)], stroke);
                                        ui.painter().line_segment([egui::pos2(end - 3.5, y + 3.5), egui::pos2(end, y)], stroke);
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    if out.response.response.changed() {
                        self.edited_at.insert(doc_id, self.started.elapsed().as_secs_f64());
                        self.session_changed = true;
                    }
                    if self.focus_editor {
                        out.response.response.request_focus();
                        self.focus_editor = false;
                    }
                });
            });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(msg) = self.errors.first().cloned() {
            egui::Modal::new(egui::Id::unique("error")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(msg);
                ui.add_space(14.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(dialog_button("OK")).clicked() || ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape)) {
                        self.errors.remove(0);
                        self.focus_editor = true;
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
            let mut answer = None;
            egui::Modal::new(egui::Id::unique("save_changes")).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.add_space(4.0);
                ui.label(egui::RichText::new(APP_NAME).size(15.0).strong());
                ui.add_space(8.0);
                ui.label(format!("Do you want to save changes to {name}?"));
                ui.add_space(16.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(dialog_button("Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        answer = Some(CloseAnswer::Cancel);
                    }
                    if ui.add(dialog_button("Don't save")).clicked() {
                        answer = Some(CloseAnswer::Discard);
                    }
                    if ui.add(dialog_button("Save")).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        answer = Some(CloseAnswer::Save);
                    }
                });
            });
            if let Some(answer) = answer {
                self.asking = None;
                self.focus_editor = true;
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
            let mut answer = None;
            egui::Modal::new(egui::Id::unique("changed_on_disk")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.add_space(4.0);
                ui.label(egui::RichText::new(APP_NAME).size(15.0).strong());
                ui.add_space(8.0);
                ui.label(format!(
                    "{name} was changed by another program since Stillpad opened it. Saving now would replace those changes with yours."
                ));
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Not sure? Cancel, then use Save As (Ctrl+Shift+S) to keep both.").weak());
                ui.add_space(16.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(dialog_button("Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        answer = Some(false);
                    }
                    if ui.add(dialog_button("Overwrite")).clicked() {
                        answer = Some(true);
                    }
                });
            });
            if let Some(overwrite) = answer {
                self.conflict = None;
                self.focus_editor = true;
                if overwrite {
                    if let Some(path) = self.docs[i].path.clone() {
                        self.write_doc(i, path, SaveHow::Manual, false);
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
            let mut answer = None;
            egui::Modal::new(egui::Id::unique("convert_encoding")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.add_space(4.0);
                ui.label(egui::RichText::new(APP_NAME).size(15.0).strong());
                ui.add_space(8.0);
                ui.label(format!(
                    "{name} now has characters its encoding (ANSI) can't hold. Save it as UTF-8 to keep every one of them?"
                ));
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("If the file isn't really ANSI, some of its letters may already look wrong. Cancel to leave it as it is.")
                        .weak(),
                );
                ui.add_space(16.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(dialog_button("Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        answer = Some(false);
                    }
                    if ui.add(dialog_button("Save as UTF-8")).clicked() {
                        answer = Some(true);
                    }
                });
            });
            if let Some(convert) = answer {
                self.convert = None;
                self.focus_editor = true;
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
                self.focus_editor = true;
            }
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
                exit_soon();
            }
            return;
        }
        match self.keep_before_exit() {
            Ok(()) => {
                self.allow_close = true;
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

impl eframe::App for Stillpad {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.take_incoming(ctx);
        self.handle_close(ctx);
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if focused && !self.was_focused {
            self.reload_changed();
        }
        if !focused && self.was_focused {
            self.flush_session();
        }
        self.was_focused = focused;
        self.check_for_updates(ctx);
        self.finish_update(ctx);
        self.auto_save(ctx);
        self.keep_session(ctx);
    }

    fn on_exit(&mut self) {
        if !self.allow_close {
            self.allow_close = true;
            if !self.use_session || self.keep_before_exit().is_err() {
                let _ = self.keep_recovery();
            }
        }
        exit_soon();
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for p in dropped {
            self.open_path(&p);
        }

        if !self.has_dialog() {
            self.shortcuts(&ctx);
        }

        let doc = &self.docs[self.active];
        let title = format!("{}{} - {APP_NAME}", if doc.dirty() { "*" } else { "" }, doc.name());
        if title != self.last_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }

        egui::Panel::top("tabs")
            .exact_size(TAB_BAR_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.tab_bar(ui));

        egui::CentralPanel::no_frame()
            .frame(egui::Frame::NONE.fill(palette(ctx.theme()).editor))
            .show(ui, |ui| self.editor(ui));

        self.dialogs(&ctx);
        if let Some(action) = self.pending.take() {
            self.run_file_action(action, frame);
        }
        self.auto_save(&ctx);
        self.keep_session(&ctx);
        if self.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            exit_soon();
        }
        self.resize_edges(&ctx);

        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            let line = palette(ctx.theme()).outline;
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("outline")))
                .rect_stroke(ctx.content_rect(), 0.0, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        }
    }
}

fn recovered_dir() -> PathBuf {
    data_dir().join("Recovered")
}

fn recover(docs: &[Doc]) -> std::io::Result<Vec<PathBuf>> {
    static STARTED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let started = *STARTED.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    let mut written = Vec::new();
    for (n, doc) in docs.iter().filter(|d| d.dirty() && !d.text.is_empty()).enumerate() {
        let name = doc.name();
        let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let file = recovered_dir().join(format!("{stem} {started}-{}-{n}.txt", std::process::id()));
        write_private(&file, doc.text.as_bytes())?;
        written.push(file);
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

fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()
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

fn session_path() -> PathBuf {
    data_dir().join("session")
}

struct Settings {
    line_numbers: bool,
    line_wrap: bool,
    update_check: bool,
    update_asked: bool,
    last_update_check: u64,
    latest_release: String,
    theme: egui::ThemePreference,
    font_size: u32,
    show_whitespace: bool,
    auto_save: bool,
    tab_size: u32,
    scheme: Scheme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            line_numbers: false,
            line_wrap: true,
            update_check: true,
            update_asked: false,
            last_update_check: 0,
            latest_release: String::new(),
            theme: egui::ThemePreference::System,
            font_size: EDITOR_FONT_SIZE,
            show_whitespace: false,
            auto_save: false,
            tab_size: TAB_SIZE,
            scheme: Scheme::Everforest,
        }
    }
}

impl Settings {
    fn path() -> PathBuf {
        data_dir().join("settings")
    }

    fn load() -> Self {
        let mut settings = Self::default();
        let Ok(text) = std::fs::read_to_string(Self::path()) else {
            return settings;
        };
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                let value = value.trim();
                let on = value == "on";
                match key.trim() {
                    "line_numbers" => settings.line_numbers = on,
                    "line_wrap" => settings.line_wrap = on,
                    "show_whitespace" => settings.show_whitespace = on,
                    "auto_save" => settings.auto_save = on,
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
        let on_off = |b: bool| if b { "on" } else { "off" };
        write_private(
            &Self::path(),
            format!(
                "line_numbers={}\nline_wrap={}\nupdate_check={}\nupdate_asked={}\nlast_update_check={}\nlatest_release={}\ntheme={}\nfont_size={}\nshow_whitespace={}\nauto_save={}\ntab_size={}\nscheme={}\n",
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
                self.scheme.key()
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

fn save_session(docs: &[Doc], active: usize) -> std::io::Result<()> {
    let mut out = SESSION_HEADER.to_vec();
    push_field(&mut out, "active", active.to_string().as_bytes());
    for doc in docs {
        push_field(&mut out, "tab", b"");
        if let Some(p) = &doc.path {
            push_field(&mut out, "path", &path_to_bytes(p));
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
    let path = session_path();
    if path.exists() {
        let backup = path.with_extension("bak");
        let _ = std::fs::remove_file(&backup);
        if std::fs::hard_link(&path, &backup).is_err() {
            std::fs::copy(&path, &backup)?;
        }
    }
    write_private(&path, &out)
}

struct SavedTab {
    path: Option<PathBuf>,
    crlf: bool,
    encoding: Encoding,
    stamp: Option<Stamp>,
    text: Option<String>,
}

fn parse_session(data: &[u8]) -> Option<(Vec<SavedTab>, usize)> {
    let (rest, needs_end) = if let Some(rest) = data.strip_prefix(SESSION_HEADER) {
        (rest, true)
    } else {
        (data.strip_prefix(OLD_SESSION_HEADER)?, false)
    };
    let mut active = 0;
    let mut tabs: Vec<SavedTab> = Vec::new();
    let mut ended = false;
    for (name, value) in read_fields(rest)? {
        if ended {
            return None;
        }
        let text = || String::from_utf8(value.clone()).ok();
        match name.as_str() {
            "active" => active = text()?.parse().unwrap_or(0),
            "tab" => tabs.push(SavedTab { path: None, crlf: true, encoding: Encoding::Utf8, stamp: None, text: None }),
            "path" => tabs.last_mut()?.path = Some(path_from_bytes(&value)),
            "crlf" => tabs.last_mut()?.crlf = value == b"1",
            "enc" => tabs.last_mut()?.encoding = Encoding::from_key(&text()?),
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
    Some((tabs, active))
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

fn load_session(next_id: &mut u64) -> Result<Option<(Vec<Doc>, usize, Vec<String>)>, SessionError> {
    let path = session_path();
    let backup = path.with_extension("bak");
    let from_backup = || std::fs::read(&backup).ok().and_then(|d| parse_session(&d));
    let parsed = match read_session_file(&path) {
        Ok(data) => match parse_session(&data) {
            Some(p) => Some(p),
            None => {
                let kept = path.with_extension("unreadable");
                let _ = std::fs::rename(&path, &kept);
                match from_backup() {
                    Some(p) => Some(p),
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
    let Some((tabs, active)) = parsed else { return Ok(None) };

    let mut docs = Vec::new();
    let mut missing = Vec::new();
    for tab in tabs {
        *next_id += 1;
        let id = *next_id;
        let doc = match (tab.path, tab.text) {
            (Some(p), None) => match Doc::open(&p, id) {
                Ok(d) => d,
                Err(e) => {
                    missing.push(format!("{} ({e})", p.display()));
                    continue;
                }
            },
            (Some(p), Some(text)) => {
                let on_disk = match Doc::open(&p, id).ok() {
                    Some(d) if d.text == text => {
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
                Doc {
                    path: Some(p),
                    text,
                    saved_text,
                    crlf: tab.crlf,
                    encoding: tab.encoding,
                    stamp,
                    gone,
                    disk_unknown,
                    disk_hash: None,
                    mixed_eol: false,
                    id,
                }
            }
            (None, Some(text)) => {
                let mut doc = Doc::new(id);
                doc.text = text;
                doc.crlf = tab.crlf;
                doc.encoding = tab.encoding;
                doc
            }
            (None, None) => continue,
        };
        docs.push(doc);
    }
    if docs.is_empty() {
        if missing.is_empty() {
            return Ok(None);
        }
        *next_id += 1;
        return Ok(Some((vec![Doc::new(*next_id)], 0, missing)));
    }
    let active = active.min(docs.len() - 1);
    Ok(Some((docs, active, missing)))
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
    loop {
        let left = deadline.checked_duration_since(std::time::Instant::now())?;
        stream.set_read_timeout(Some(left.max(std::time::Duration::from_millis(1)))).ok()?;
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
fn allow_foreground() {
    unsafe { AllowSetForegroundWindow(u32::MAX) };
}

#[cfg(not(windows))]
fn allow_foreground() {}

fn dialog_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(text).min_size(Vec2::new(96.0, 30.0)).corner_radius(5.0)
}

fn draw_cross(painter: &egui::Painter, c: egui::Pos2, r: f32, color: Color32) {
    let s = Stroke::new(1.3, color);
    painter.line_segment([c + Vec2::new(-r, -r), c + Vec2::new(r, r)], s);
    painter.line_segment([c + Vec2::new(-r, r), c + Vec2::new(r, -r)], s);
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
    let sense = if fixed.is_some() { egui::Sense::hover() } else { egui::Sense::click() };
    let (row_rect, row) = ui.allocate_exact_size(egui::vec2(210.0, 28.0), sense);
    let text_color = ui.visuals().text_color();
    let font = egui::TextStyle::Button.resolve(ui.style());
    ui.painter().text(row_rect.left_center() + egui::vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, label, font.clone(), text_color);
    if let Some(note) = fixed {
        *open = false;
        ui.painter().text(row_rect.right_center() - egui::vec2(12.0, 0.0), egui::Align2::RIGHT_CENTER, note, font, text_color.gamma_multiply(0.5));
        return false;
    }
    if row.hovered() {
        ui.painter().rect_filled(row_rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let current = options.iter().find(|(v, _)| *v == *value).map_or("", |(_, n)| *n);
    let arrow_c = row_rect.right_center() - egui::vec2(12.0, 0.0);
    let arrow = if *open {
        vec![arrow_c + egui::vec2(-4.0, 2.5), arrow_c + egui::vec2(4.0, 2.5), arrow_c + egui::vec2(0.0, -2.5)]
    } else {
        vec![arrow_c + egui::vec2(-4.0, -2.5), arrow_c + egui::vec2(4.0, -2.5), arrow_c + egui::vec2(0.0, 2.5)]
    };
    ui.painter().add(egui::Shape::convex_polygon(arrow, text_color, Stroke::NONE));
    ui.painter().text(arrow_c - egui::vec2(12.0, 0.0), egui::Align2::RIGHT_CENTER, current, font, text_color);
    if row.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        *open = !*open;
    }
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
        let dir = std::env::temp_dir().join("stillpad-tests").join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).unwrap();
        DATA.with(|d| *d.borrow_mut() = Some(dir.join("data")));
        dir
    }

    impl Doc {
        fn clone_for_test(&self) -> Doc {
            Doc {
                path: self.path.clone(),
                text: self.text.clone(),
                saved_text: self.saved_text.clone(),
                crlf: self.crlf,
                encoding: self.encoding,
                stamp: self.stamp,
                gone: self.gone,
                disk_unknown: self.disk_unknown,
                disk_hash: self.disk_hash,
                mixed_eol: self.mixed_eol,
                id: self.id,
            }
        }
    }

    fn app(files: Vec<PathBuf>, use_session: bool) -> Stillpad {
        Stillpad::new(files, use_session, Arc::new(std::sync::Mutex::new(Some(Vec::new()))), None)
    }

    fn texts(app: &Stillpad) -> Vec<String> {
        app.docs.iter().map(|d| d.text.clone()).collect()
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
        std::fs::write(&h, "old").unwrap();
        assert!(std::process::Command::new("attrib").arg("+h").arg(&h).status().unwrap().success());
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
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&f, "two!").unwrap();
        assert!(doc.changed_on_disk());
        let mut same = Doc::open(&f, 2).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&f, "two!").unwrap();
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
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&f, "v2 from elsewhere").unwrap();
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
        let mut back = c.clone_for_test();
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
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&f, "a\nb").unwrap();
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
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&f, "new").unwrap();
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
        let app = app(Vec::new(), true);
        drop(held);
        assert!(!app.use_session, "must not overwrite a session it couldn't read");
        assert!(!app.errors.is_empty());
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
}
