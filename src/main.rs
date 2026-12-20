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
    let files: Vec<PathBuf> = args.into_iter().map(PathBuf::from).collect();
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
            let app = Stillpad::new(files);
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

struct Doc {
    path: Option<PathBuf>,
    text: String,
    saved_text: String,
    crlf: bool,
    id: u64,
}

impl Doc {
    fn new(id: u64) -> Self {
        Self { path: None, text: String::new(), saved_text: String::new(), crlf: true, id }
    }

    fn open(path: &Path, id: u64) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let raw = String::from_utf8(bytes)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
        let raw = raw.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(raw);
        let crlf = raw.contains("\r\n") || !raw.contains('\n');
        let text = raw.replace("\r\n", "\n");
        Ok(Self { path: Some(path.to_owned()), saved_text: text.clone(), text, crlf, id })
    }

    fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned())
    }

    fn dirty(&self) -> bool {
        self.text != self.saved_text
    }

    fn is_blank(&self) -> bool {
        self.path.is_none() && self.text.is_empty()
    }

    fn write(&mut self, path: PathBuf) -> std::io::Result<()> {
        let out = if self.crlf { self.text.replace('\n', "\r\n") } else { self.text.clone() };
        std::fs::write(&path, out)?;
        self.path = Some(path);
        self.saved_text = self.text.clone();
        Ok(())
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
    theme_open: bool,
    scheme_open: bool,
    allow_close: bool,
    error: Option<String>,
    focus_editor: bool,
    last_title: String,
    icon: Option<egui::TextureHandle>,
    on_edge: bool,
}

impl Stillpad {
    fn new(files: Vec<PathBuf>) -> Self {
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
            error: None,
            focus_editor: true,
            last_title: String::new(),
            icon: None,
            on_edge: false,
        };
        if let Some((docs, active)) = load_session(&mut app.next_id) {
            app.docs = docs;
            app.active = active;
        }
        for f in files {
            app.open_path(&f);
        }
        if app.docs.is_empty() {
            app.new_tab();
        }
        app
    }

    fn update_available(&self) -> Option<String> {
        let tag = &self.settings.latest_release;
        (self.settings.update_asked && self.settings.update_check && version_newer(tag, env!("CARGO_PKG_VERSION"))).then(|| tag.clone())
    }

    fn start_update(&mut self, tag: &str, ctx: &egui::Context) {
        if !SELF_UPDATE {
            let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
            if let Err(e) = std::process::Command::new(opener).arg(RELEASES_PAGE).spawn() {
                self.error = Some(format!("Couldn't open the download page.\n\n{RELEASES_PAGE}\n\n{e}"));
            }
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
                self.error = Some(format!("Couldn't download the update.\n\n{e}"));
                return;
            }
        };
        if let Err(e) = save_session(&self.docs, self.active) {
            self.error = Some(format!("Couldn't save the open tabs, so the update didn't start.\n\n{e}"));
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
            }
            Err(e) => self.error = Some(format!("Couldn't start the update.\n\n{e}")),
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

    fn new_tab(&mut self) {
        let id = self.take_id();
        self.docs.push(Doc::new(id));
        self.active = self.docs.len() - 1;
        self.focus_editor = true;
    }

    fn open_path(&mut self, path: &Path) {
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref() == Some(path)) {
            self.active = i;
            return;
        }
        let id = self.take_id();
        match Doc::open(path, id) {
            Ok(doc) => {
                if self.docs.len() == 1 && self.docs[0].is_blank() {
                    self.docs[0] = doc;
                    self.active = 0;
                } else {
                    self.docs.push(doc);
                    self.active = self.docs.len() - 1;
                }
                self.focus_editor = true;
            }
            Err(e) => self.error = Some(format!("Couldn't open {}\n\n{e}", path.display())),
        }
    }

    fn open_dialog(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Text files", &["txt"])
            .add_filter("All files", &["*"])
            .pick_files()
        {
            for p in paths {
                self.open_path(&p);
            }
        }
    }

    fn save(&mut self, i: usize, save_as: bool) -> bool {
        let path = match (&self.docs[i].path, save_as) {
            (Some(p), false) => p.clone(),
            _ => {
                let doc = &self.docs[i];
                let mut dialog = rfd::FileDialog::new()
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
                match dialog.save_file() {
                    Some(p) => p,
                    None => return false,
                }
            }
        };
        match self.docs[i].write(path.clone()) {
            Ok(()) => true,
            Err(e) => {
                self.error = Some(format!("Couldn't save {}\n\n{e}", path.display()));
                false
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
            let _ = std::fs::remove_file(session_path());
            self.allow_close = true;
            self.quit = true;
            return;
        }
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
            self.save(self.active, true);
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
            self.save(self.active, false);
        }
        if pressed(ctrl(Key::N)) || pressed(ctrl(Key::T)) {
            self.new_tab();
        }
        if pressed(ctrl(Key::O)) {
            self.open_dialog();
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
                self.error = Some(format!("Couldn't save the settings.\n\n{e}"));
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
                self.error = Some(format!("Couldn't save the settings.\n\n{e}"));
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
                    if self.focus_editor {
                        out.response.response.request_focus();
                        self.focus_editor = false;
                    }
                });
            });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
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
                    if ui.add(dialog_button("Cancel")).clicked()
                        || ui.input(|i| i.key_pressed(Key::Escape))
                    {
                        answer = Some(0);
                    }
                    if ui.add(dialog_button("Don't save")).clicked() {
                        answer = Some(2);
                    }
                    if ui.add(dialog_button("Save")).clicked()
                        || ui.input(|i| i.key_pressed(Key::Enter))
                    {
                        answer = Some(1);
                    }
                });
            });
            match answer {
                Some(0) => self.asking = None,
                Some(a) => {
                    self.asking = None;
                    if a == 1 && !self.save(i, false) {
                        return;
                    }
                    self.remove_tab(i);
                }
                None => {}
            }
        }

        if !self.settings.update_asked && self.asking.is_none() && self.error.is_none() {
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
                    self.error = Some(format!("Couldn't save the settings.\n\n{e}"));
                }
                self.focus_editor = true;
            }
        }

        if let Some(msg) = self.error.clone() {
            egui::Modal::new(egui::Id::unique("error")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(msg);
                ui.add_space(14.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(dialog_button("OK")).clicked()
                        || ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape))
                    {
                        self.error = None;
                    }
                });
            });
        }
    }
}

impl eframe::App for Stillpad {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if let Err(e) = save_session(&self.docs, self.active) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.error = Some(format!("Couldn't save the open tabs, so Stillpad stayed open.\n\n{e}"));
            } else {
                self.allow_close = true;
            }
        }

        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for p in dropped {
            self.open_path(&p);
        }

        self.check_for_updates(&ctx);
        self.finish_update(&ctx);

        if self.asking.is_none() && self.error.is_none() {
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
        if self.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        self.resize_edges(&ctx);

        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            let line = palette(ctx.theme()).outline;
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("outline")))
                .rect_stroke(ctx.content_rect(), 0.0, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        }
    }
}

fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()
}

fn data_dir() -> PathBuf {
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
#[link(name = "kernel32")]
unsafe extern "system" {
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
        std::fs::create_dir_all(data_dir())?;
        let on_off = |b: bool| if b { "on" } else { "off" };
        std::fs::write(
            Self::path(),
            format!(
                "line_numbers={}\nline_wrap={}\nupdate_check={}\nupdate_asked={}\nlast_update_check={}\nlatest_release={}\ntheme={}\nfont_size={}\nshow_whitespace={}\ntab_size={}\nscheme={}\n",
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
                self.tab_size,
                self.scheme.key()
            ),
        )
    }
}

fn push_field(out: &mut Vec<u8>, name: &str, value: &[u8]) {
    out.extend_from_slice(format!("{name} {}\n", value.len()).as_bytes());
    out.extend_from_slice(value);
    out.push(b'\n');
}

fn save_session(docs: &[Doc], active: usize) -> std::io::Result<()> {
    let mut out = b"stillpad-session 1\n".to_vec();
    push_field(&mut out, "active", active.to_string().as_bytes());
    for doc in docs {
        let dirty = doc.dirty();
        push_field(&mut out, "tab", b"");
        if let Some(p) = &doc.path {
            push_field(&mut out, "path", p.to_string_lossy().as_bytes());
        }
        push_field(&mut out, "crlf", if doc.crlf { b"1" } else { b"0" });
        if dirty || doc.path.is_none() {
            push_field(&mut out, "text", doc.text.as_bytes());
        }
    }
    let path = session_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, out)?;
    std::fs::rename(tmp, path)
}

fn load_session(next_id: &mut u64) -> Option<(Vec<Doc>, usize)> {
    let data = std::fs::read(session_path()).ok()?;
    let mut rest = data.strip_prefix(b"stillpad-session 1\n".as_slice())?;
    let mut fields: Vec<(String, Vec<u8>)> = Vec::new();
    while !rest.is_empty() {
        let line_end = rest.iter().position(|&b| b == b'\n')?;
        let header = std::str::from_utf8(&rest[..line_end]).ok()?;
        let (name, len) = header.split_once(' ')?;
        let len: usize = len.parse().ok()?;
        let start = line_end + 1;
        let value = rest.get(start..start + len)?.to_vec();
        fields.push((name.to_owned(), value));
        rest = rest.get(start + len + 1..)?;
    }

    let mut active = 0;
    let mut tabs: Vec<(Option<PathBuf>, bool, Option<String>)> = Vec::new();
    for (name, value) in fields {
        let text = String::from_utf8_lossy(&value).into_owned();
        match name.as_str() {
            "active" => active = text.parse().unwrap_or(0),
            "tab" => tabs.push((None, true, None)),
            "path" => tabs.last_mut()?.0 = Some(PathBuf::from(text)),
            "crlf" => tabs.last_mut()?.1 = text == "1",
            "text" => tabs.last_mut()?.2 = Some(text),
            _ => {}
        }
    }

    let mut docs = Vec::new();
    for (path, crlf, text) in tabs {
        *next_id += 1;
        let id = *next_id;
        let doc = match (path, text) {
            (Some(p), None) => match Doc::open(&p, id) {
                Ok(d) => d,
                Err(_) => continue,
            },
            (Some(p), Some(t)) => {
                let saved_text = Doc::open(&p, id).map(|d| d.saved_text).unwrap_or_default();
                Doc { path: Some(p), text: t, saved_text, crlf, id }
            }
            (None, Some(t)) => Doc { path: None, text: t, saved_text: String::new(), crlf, id },
            (None, None) => continue,
        };
        docs.push(doc);
    }
    if docs.is_empty() {
        return None;
    }
    let active = active.min(docs.len() - 1);
    Some((docs, active))
}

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
        let s: String = chars[..n].iter().collect::<String>() + "â€¦";
        if width(&s) <= max_w {
            return s;
        }
    }
    "â€¦".to_owned()
}
