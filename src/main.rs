#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Key,
    KeyboardShortcut, Modifiers, Sense, Stroke, Theme, Vec2, ViewportCommand,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const APP_NAME: &str = "Stillpad";
const TAB_BAR_HEIGHT: f32 = 40.0;
const TAB_MIN_WIDTH: f32 = 90.0;
const TAB_MAX_WIDTH: f32 = 220.0;
const EDITOR_FONT_SIZE: f32 = 15.0;
const WINDOW_BUTTON_WIDTH: f32 = 46.0;

fn main() -> eframe::Result {
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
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
            setup_fonts(&cc.egui_ctx);
            setup_style(&cc.egui_ctx);
            Ok(Box::new(Stillpad::new(files)))
        }),
    )
}

struct Palette {
    bar: Color32,
    editor: Color32,
    tab_hover: Color32,
    text: Color32,
    text_dim: Color32,
    button_hover: Color32,
}

fn palette(theme: Theme) -> Palette {
    match theme {
        Theme::Light => Palette {
            bar: Color32::from_rgb(0xEE, 0xEE, 0xEE),
            editor: Color32::from_rgb(0xFB, 0xFB, 0xFB),
            tab_hover: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            text: Color32::from_rgb(0x1A, 0x1A, 0x1A),
            text_dim: Color32::from_rgb(0x5F, 0x5F, 0x5F),
            button_hover: Color32::from_rgb(0xE0, 0xE0, 0xE0),
        },
        Theme::Dark => Palette {
            bar: Color32::from_rgb(0x20, 0x20, 0x20),
            editor: Color32::from_rgb(0x2B, 0x2B, 0x2B),
            tab_hover: Color32::from_rgb(0x27, 0x27, 0x27),
            text: Color32::from_rgb(0xF0, 0xF0, 0xF0),
            text_dim: Color32::from_rgb(0xA8, 0xA8, 0xA8),
            button_hover: Color32::from_rgb(0x33, 0x33, 0x33),
        },
    }
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var_os("WINDIR")
        .map(|w| PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\Fonts"));
    for (name, file, family) in [
        ("segoe", "segoeui.ttf", FontFamily::Proportional),
        ("consolas", "consola.ttf", FontFamily::Monospace),
    ] {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, name.to_owned());
        }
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
            v.selection.bg_fill = match theme {
                Theme::Light => Color32::from_rgb(0xB4, 0xD5, 0xFE),
                Theme::Dark => Color32::from_rgb(0x26, 0x4F, 0x78),
            };
            v.selection.stroke = Stroke::new(1.0, p.text);
            v.text_cursor.stroke = Stroke::new(1.5, p.text);
            v.window_corner_radius = CornerRadius::same(8);
            style.spacing.scroll.floating = true;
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

#[derive(Clone, Copy, PartialEq)]
enum Pending {
    CloseTab(u64),
    CloseWindow,
}

struct Stillpad {
    docs: Vec<Doc>,
    active: usize,
    next_id: u64,
    asking: Option<(u64, Pending)>,
    closing_window: bool,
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
            closing_window: false,
            allow_close: false,
            error: None,
            focus_editor: true,
            last_title: String::new(),
            icon: None,
            on_edge: false,
        };
        for f in files {
            app.open_path(&f);
        }
        if app.docs.is_empty() {
            app.new_tab();
        }
        app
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
            self.asking = Some((self.docs[i].id, Pending::CloseTab(self.docs[i].id)));
        } else {
            self.remove_tab(i);
        }
    }

    fn remove_tab(&mut self, i: usize) {
        self.docs.remove(i);
        if self.docs.is_empty() {
            if self.closing_window {
                return;
            }
            self.new_tab();
        }
        if self.active > i || self.active >= self.docs.len() {
            self.active = self.active.saturating_sub(1);
        }
        self.focus_editor = true;
    }

    fn continue_closing_window(&mut self, ctx: &egui::Context) {
        if let Some(i) = self.docs.iter().position(|d| d.dirty()) {
            self.active = i;
            self.asking = Some((self.docs[i].id, Pending::CloseWindow));
        } else {
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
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

        let icon_w = 44.0;
        let buttons_w = WINDOW_BUTTON_WIDTH * 3.0;
        let drag_gap = 48.0;
        let plus_w = 36.0;

        let icon_rect = egui::Rect::from_min_size(rect.min, Vec2::new(icon_w, TAB_BAR_HEIGHT));
        let tex = self.icon.get_or_insert_with(|| {
            let icon = app_icon();
            ctx.load_texture(
                "app-icon",
                egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                egui::TextureOptions::LINEAR,
            )
        });
        let icon_resp = ui.interact(icon_rect, ui.scope_id().with("icon"), Sense::click());
        let icon_draw = egui::Rect::from_center_size(icon_rect.center() + Vec2::new(2.0, 0.0), Vec2::splat(18.0));
        if icon_resp.hovered() {
            ui.painter().rect_filled(icon_draw.expand(5.0), 5.0, p.button_hover);
        }
        ui.painter().image(
            tex.id(),
            icon_draw,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );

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
                        );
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
            let resp = ui.interact(r, ui.scope_id().with(kind), Sense::click());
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
        let doc = &mut self.docs[self.active];
        let id = egui::Id::unique(("editor", doc.id));
        egui::ScrollArea::vertical()
            .id_salt(("scroll", doc.id))
            .auto_shrink(false)
            .show(ui, |ui| {
                let resp = ui.add_sized(
                    ui.available_size(),
                    egui::TextEdit::multiline(&mut doc.text)
                        .id(id)
                        .font(FontId::monospace(EDITOR_FONT_SIZE))
                        .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(16, 12)))
                        .desired_width(f32::INFINITY)
                        .lock_focus(true),
                );
                if self.focus_editor {
                    resp.request_focus();
                    self.focus_editor = false;
                }
            });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some((doc_id, then)) = self.asking {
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
                Some(0) => {
                    self.asking = None;
                    self.closing_window = false;
                }
                Some(a) => {
                    self.asking = None;
                    if a == 1 && !self.save(i, false) {
                        self.closing_window = false;
                        return;
                    }
                    match then {
                        Pending::CloseTab(_) => self.remove_tab(i),
                        Pending::CloseWindow => {
                            if a == 2 {
                                self.docs[i].saved_text = self.docs[i].text.clone();
                            }
                            self.continue_closing_window(ctx);
                        }
                    }
                }
                None => {}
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
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.asking.is_none() {
                self.closing_window = true;
                self.continue_closing_window(&ctx);
            }
        }

        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for p in dropped {
            self.open_path(&p);
        }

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
        self.resize_edges(&ctx);

        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            let line = match ctx.theme() {
                Theme::Light => Color32::from_rgb(0xC8, 0xC8, 0xC8),
                Theme::Dark => Color32::from_rgb(0x3C, 0x3C, 0x3C),
            };
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("outline")))
                .rect_stroke(ctx.content_rect(), 0.0, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        }
    }
}

fn app_icon() -> egui::IconData {
    const S: usize = 64;
    let mut rgba = vec![0u8; S * S * 4];
    let mut put = |x: usize, y: usize, c: [u8; 4]| {
        let i = (y * S + x) * 4;
        rgba[i..i + 4].copy_from_slice(&c);
    };
    let (l, r, t, b) = (12, 52, 6, 58);
    for y in t..b {
        for x in l..r {
            let edge = x < l + 3 || x >= r - 3 || y < t + 3 || y >= b - 3;
            let corner = (x < l + 2 || x >= r - 2) && (y < t + 2 || y >= b - 2);
            if corner {
                continue;
            }
            put(x, y, if edge { [0x3A, 0x7B, 0xD5, 255] } else { [0xFA, 0xFA, 0xFA, 255] });
        }
    }
    for (row, len) in [(20, 24), (30, 24), (40, 16)] {
        for y in row..row + 3 {
            for x in 20..20 + len {
                put(x, y, [0x3A, 0x7B, 0xD5, 255]);
            }
        }
    }
    egui::IconData { rgba, width: S as u32, height: S as u32 }
}

fn dialog_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(text).min_size(Vec2::new(84.0, 30.0)).corner_radius(5.0)
}

fn draw_cross(painter: &egui::Painter, c: egui::Pos2, r: f32, color: Color32) {
    let s = Stroke::new(1.3, color);
    painter.line_segment([c + Vec2::new(-r, -r), c + Vec2::new(r, r)], s);
    painter.line_segment([c + Vec2::new(-r, r), c + Vec2::new(r, -r)], s);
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
