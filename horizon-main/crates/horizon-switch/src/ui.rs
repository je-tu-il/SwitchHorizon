//! Same renderer on Switch and in the host preview; no simulated game screen.
use crate::{bundle::Manifest, i18n::tr, version};
use ab_glyph::{Font, FontRef, ScaleFont, point};
use alloc::{format, string::String, vec::Vec};

pub const WIDTH: usize = 1280;
pub const HEIGHT: usize = 720;
const PAGE: u32 = 0x0d0e13;
const PLATE: u32 = 0x181a22;
const RULE: u32 = 0x24262f;
const INK: u32 = 0xecedf3;
const MUTED: u32 = 0x8b8f9c;
const ACCENT: u32 = 0x9a86ff;

pub trait Surface {
    fn pixel(&mut self, x: i32, y: i32, rgb: u32);
}
pub struct Painter<S> {
    surface: S,
    font: FontRef<'static>,
}
impl<S: Surface> Painter<S> {
    pub fn new(surface: S) -> Self {
        Self {
            surface,
            font: FontRef::try_from_slice(include_bytes!(
                "../../horizon-theme/fonts/Geist-Regular.ttf"
            ))
            .unwrap(),
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        for py in y.max(0)..(y + h).min(HEIGHT as i32) {
            for px in x.max(0)..(x + w).min(WIDTH as i32) {
                self.surface.pixel(px, py, rgb);
            }
        }
    }
    pub fn text(&mut self, x: i32, y: i32, size: f32, color: u32, text: &str) {
        let scaled = self.font.as_scaled(size);
        let mut caret = point(x as f32, y as f32 + scaled.ascent());
        let mut previous = None;
        for ch in text.chars() {
            let mut glyph = scaled.scaled_glyph(ch);
            if let Some(id) = previous {
                caret.x += scaled.kern(id, glyph.id);
            }
            glyph.position = caret;
            previous = Some(glyph.id);
            caret.x += scaled.h_advance(glyph.id);
            if let Some(outline) = self.font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|dx, dy, alpha| {
                    if alpha > 0.5 {
                        self.surface.pixel(
                            bounds.min.x as i32 + dx as i32,
                            bounds.min.y as i32 + dy as i32,
                            color,
                        );
                    }
                });
            }
        }
    }
    fn wrapped(&mut self, x: i32, mut y: i32, size: f32, color: u32, text: &str) {
        let mut line = String::new();
        let mut width = 0.;
        for ch in text.chars() {
            let advance = self.font.as_scaled(size).h_advance(self.font.glyph_id(ch));
            if ch == '\n' || width + advance > (WIDTH as i32 - 64 - x) as f32 {
                self.text(x, y, size, color, &line);
                line.clear();
                width = 0.;
                y += size as i32 + 6;
            }
            if ch != '\n' {
                line.push(ch);
                width += advance;
            }
        }
        self.text(x, y, size, color, &line);
    }
    fn button(&mut self, label: &str, active: bool) {
        self.rect(928, 562, 288, 56, if active { ACCENT } else { PLATE });
        self.text(952, 575, 26., if active { PAGE } else { MUTED }, label);
    }
    pub fn draw(&mut self, model: &Model) {
        self.rect(0, 0, WIDTH as i32, HEIGHT as i32, PAGE);
        self.text(64, 36, 42., INK, "Horizon");
        self.text(850, 49, 21., MUTED, tr("launcher"));
        self.rect(64, 110, 1152, 1, RULE);
        match model.page {
            Page::Versions => {
                self.text(64, 146, 46., INK, tr("versions"));
                self.text(64, 205, 23., MUTED, tr("choose"));
                let first = model.selected.saturating_sub(3);
                for (row, (i, entry)) in model
                    .entries
                    .iter()
                    .enumerate()
                    .skip(first)
                    .take(4)
                    .enumerate()
                {
                    let y = 268 + row as i32 * 66;
                    if i == model.selected {
                        self.rect(64, y, 1152, 64, PLATE);
                        self.rect(64, y, 3, 64, ACCENT);
                    }
                    self.text(88, y + 19, 22., MUTED, &format!("{:02}", i + 1));
                    self.text(
                        150,
                        y + 14,
                        30.,
                        INK,
                        &format!("Minecraft {}", entry.manifest.minecraft),
                    );
                    self.text(
                        776,
                        y + 21,
                        20.,
                        MUTED,
                        tr(if entry.staged { "staged" } else { "installed" }),
                    );
                    self.rect(64, y + 65, 1152, 1, RULE);
                }
                if model.entries.is_empty() {
                    self.rect(64, 268, 1152, 78, PLATE);
                    self.text(
                        88,
                        288,
                        30.,
                        INK,
                        &format!("Minecraft {}", version::VANILLA_VERSION),
                    );
                    self.text(850, 296, 21., MUTED, tr("missing"));
                    self.text(64, 378, 28., INK, tr("empty.title"));
                    self.text(64, 424, 22., MUTED, tr("empty.body"));
                    self.text(64, 460, 22., MUTED, tr("empty.note"));
                }
                self.text(64, 576, 20., MUTED, tr("verify.hint"));
                let label = model
                    .entries
                    .get(model.selected)
                    .map_or("unavailable", |e| if e.staged { "install" } else { "play" });
                self.button(tr(label), !model.entries.is_empty());
                self.text(64, 660, 21., MUTED, tr("controls"));
            }
            Page::Network => {
                self.text(64, 146, 46., INK, tr("network"));
                self.text(64, 218, 24., MUTED, tr("network.note"));
                self.text(64, 300, 32., INK, &model.server);
                self.wrapped(64, 364, 24., ACCENT, &model.network_status);
                self.text(64, 440, 21., MUTED, tr("network.help"));
                self.text(64, 660, 21., MUTED, tr("network.controls"));
            }
            Page::Verify => {
                self.text(64, 146, 46., INK, tr("verify"));
                self.wrapped(64, 278, 25., MUTED, &model.current_file);
                self.rect(64, 360, 1152, 8, RULE);
                let width = model
                    .done
                    .saturating_mul(1152)
                    .checked_div(model.total)
                    .unwrap_or(0);
                self.rect(64, 360, width.min(1152) as i32, 8, ACCENT);
                self.text(
                    64,
                    400,
                    25.,
                    INK,
                    &format!("{} / {} MiB", model.done / 1048576, model.total / 1048576),
                );
                self.text(64, 660, 21., MUTED, tr("verify.controls"));
            }
            Page::Message => {
                self.wrapped(64, 176, 36., INK, &model.message);
                self.text(64, 660, 21., MUTED, tr("dismiss"));
            }
        }
    }
}

#[derive(Clone)]
pub struct Entry {
    pub manifest: Manifest,
    pub staged: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Versions,
    Network,
    Verify,
    Message,
}
pub struct Model {
    pub entries: Vec<Entry>,
    pub selected: usize,
    pub page: Page,
    pub message: String,
    pub server: String,
    pub network_status: String,
    pub done: u64,
    pub total: u64,
    pub current_file: String,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            selected: 0,
            page: Page::Versions,
            message: String::new(),
            server: String::new(),
            network_status: tr("network.idle").into(),
            done: 0,
            total: 0,
            current_file: String::new(),
        }
    }
}
impl Model {
    pub fn message(&mut self, key: &str) {
        self.message = tr(key).into();
        self.page = Page::Message;
    }
}
