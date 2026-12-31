//! Skins: complete visual identities for the same editor.
//!
//! A [`Skin`] owns every shape that gives the app its character (panels, tabs,
//! buttons, sliders, the timeline...) while panels keep owning layout and
//! behaviour. [`current`] returns `None` for the original look, in which case
//! everything falls back to stock egui widgets.
//!
//! Rostrum is the default. Pick another with
//! `FRAMEBOLT_SKIN=classic|strike|hive|cutout|filament|rostrum` or from
//! View > Style (Menu > Style on the touch layout).

use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicU8, Ordering};

use egui::{
    Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Response, RichText, Sense, Shape,
    Stroke, TextStyle, Ui, Vec2, Visuals, pos2, vec2,
};

use crate::panels::PanelId;

mod cutout;
pub mod draw;
mod filament;
mod hive;
mod rostrum;
mod strike;

/// Font family used for tabs and section headings.
pub const DISPLAY: &str = "display";

pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub accent: Color32,
    pub accent_dim: Color32,
    /// Readable on top of `accent`.
    pub on_accent: Color32,
}

/// Sizes that differ between skins. The arrangement of panels never does.
#[derive(Clone, Copy)]
pub struct Metrics {
    /// Gap between docked panels.
    pub gap: f32,
    pub tab_h: f32,
    pub tab_w: f32,
    pub margin: i8,
    pub tool: f32,
    pub tool_gap: f32,
    pub button: f32,
    pub button_gap: f32,
    pub ruler_h: f32,
    pub row_h: f32,
    pub cell_w: f32,
    pub bar_h: f32,
}

pub struct Fonts {
    pub body: &'static [u8],
    pub display: &'static [u8],
    pub mono: &'static [u8],
    pub icons: egui_phosphor::Variant,
    pub body_size: f32,
    pub display_size: f32,
}

#[derive(Clone, Copy, Default)]
pub struct State {
    pub hover: bool,
    pub down: bool,
    pub on: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Text button.
    Button,
    /// The confirming button of a dialog.
    Primary,
    /// Small square icon button.
    Icon,
    /// Big square button in the tool panel.
    Tool,
    /// Number or text entry.
    Field,
    /// Menu bar entry or menu item.
    Menu,
    /// Readout floating over the canvas.
    Hud,
}

/// One keyframe and the frames it stays on screen for.
pub struct Exposure {
    pub rect: Rect,
    pub cell_w: f32,
    pub current: bool,
    pub hidden: bool,
    pub empty: bool,
}

pub trait Skin: Sync {
    fn palette(&self) -> &'static Palette;
    fn metrics(&self) -> Metrics;
    fn fonts(&self) -> Fonts;
    /// Corner radius for the few widgets egui draws itself (menus, dialogs).
    fn radius(&self) -> u8;

    /// Behind the docked panels.
    fn backdrop(&self, p: &Painter, rect: Rect);
    /// Menu bar (`top`) and status bar.
    fn bar(&self, p: &Painter, rect: Rect, top: bool);
    /// A panel's faceplate over `rect`, with `inner` the part under its
    /// content. A skin may give `inner` its own material that moves by
    /// `scroll`, the panel's scroll offset, so it moves with the content (see
    /// [`set_panel_scroll`] and [`rescroll_panel`]); what lies outside `inner`
    /// stays put.
    fn panel(&self, p: &Painter, rect: Rect, inner: Rect, id: PanelId, scroll: Vec2);
    fn tab(&self, p: &Painter, rect: Rect, title: &str, active: bool, hover: bool);
    /// How wide a tab must be for [`Skin::tab`] to fit `title`; narrower
    /// tabs get [`Skin::icon_tab`]. Zero (the default) keeps the title.
    fn tab_width(&self, _title: &str) -> f32 {
        0.0
    }
    /// A tab too narrow for its title, showing the panel's `icon` instead.
    fn icon_tab(&self, p: &Painter, rect: Rect, icon: &str, active: bool, hover: bool) {
        self.tab(p, rect, icon, active, hover);
    }

    /// Where a panel's close button sits on the faceplate [`Skin::panel`]
    /// draws for `rect` and `inner`, as a circle (centre, radius), if this
    /// skin has one. [`Skin::panel`] draws it unless
    /// [`set_panel_closable`] said otherwise.
    fn close_button(&self, _rect: Rect, _inner: Rect) -> Option<(Pos2, f32)> {
        None
    }

    /// The body of a button, field or readout.
    fn plate(&self, p: &Painter, rect: Rect, st: State, role: Role, seed: u64) -> Shape;
    fn icon_color(&self, st: State) -> Color32 {
        let c = self.palette();
        if st.on {
            c.on_accent
        } else if st.hover {
            Color32::WHITE
        } else {
            c.text
        }
    }
    fn icon_offset(&self, _st: State) -> Vec2 {
        Vec2::ZERO
    }
    fn separator(&self, p: &Painter, rect: Rect, vertical: bool);
    fn heading(&self, p: &Painter, rect: Rect, text: &str);
    /// `x` is the position of the handle.
    fn slider(&self, p: &Painter, rail: Rect, x: f32, st: State);
    fn check(&self, p: &Painter, rect: Rect, on: bool, st: State);
    /// Outline of a colour swatch. Rects may overlap by the overhang.
    fn swatch(&self, rect: Rect, seed: u64) -> Vec<Pos2>;
    fn swatch_frame(&self, p: &Painter, outline: &[Pos2], selected: bool, hover: bool) {
        let c = self.palette();
        let (w, color) = match (selected, hover) {
            (true, _) => (2.0, c.accent),
            (_, true) => (1.5, Color32::WHITE),
            _ => (1.0, c.line),
        };
        p.add(draw::outline(outline.to_vec(), w, color));
    }
    /// Whether tools and palettes tessellate instead of sitting on a grid.
    fn honeycomb(&self) -> bool {
        false
    }

    /// Behind and around the paper.
    fn canvas(&self, p: &Painter, rect: Rect, paper: &[Pos2; 4]);

    fn timeline_bg(&self, p: &Painter, rect: Rect, ruler: Rect, headers: Rect);
    fn ruler_tick(&self, p: &Painter, ruler: Rect, x: f32, major: Option<usize>) {
        let c = self.palette();
        let h = if major.is_some() { 7.0 } else { 3.0 };
        p.line_segment([pos2(x, ruler.bottom() - h), pos2(x, ruler.bottom())], Stroke::new(1.0_f32, c.line));
        if let Some(n) = major {
            p.text(
                pos2(x + 3.0, ruler.top() + 3.0),
                egui::Align2::LEFT_TOP,
                n,
                FontId::monospace(10.5),
                c.weak,
            );
        }
    }
    fn row(&self, p: &Painter, rect: Rect, current: bool);
    fn exposure(&self, p: &Painter, e: &Exposure);
    fn cell_cursor(&self, p: &Painter, cell: Rect);
    fn playhead(&self, p: &Painter, x: f32, ruler: Rect, bottom: f32, frame: usize);
    fn layer_header(&self, p: &Painter, rect: Rect, current: bool);
    /// One exposure on the exposure sheet (the timeline drawn with frames
    /// running down, when its panel is taller than wide): `e.rect` spans the
    /// frames top to bottom and `e.cell_w` is one frame's height.
    fn exposure_vertical(&self, p: &Painter, e: &Exposure) {
        let c = self.palette();
        let dim = if e.hidden { 0.4 } else { 1.0 };
        let inset = ((e.rect.width() - 26.0) * 0.5).max(5.0);
        let bar = Rect::from_min_max(e.rect.min + vec2(inset, 1.0), e.rect.max - vec2(inset, 1.0));
        p.rect_filled(bar, 4.0, if e.current { c.accent_dim } else { c.raised }.gamma_multiply(dim));
        let center = pos2(e.rect.center().x, e.rect.top() + e.cell_w * 0.5);
        let r = (e.cell_w.min(bar.width()) * 0.3).max(3.0);
        let marker = if e.current { c.accent } else { c.text }.gamma_multiply(dim);
        if e.empty {
            p.circle_stroke(center, r, Stroke::new(1.5_f32, marker));
        } else {
            p.circle_filled(center, r, marker);
        }
    }
    /// The exposure sheet's frame-number column. Returns the colour for the
    /// numbers on it.
    fn frame_column(&self, p: &Painter, rect: Rect) -> Color32 {
        p.rect_filled(rect, 0.0, self.palette().panel);
        self.palette().weak
    }
    /// Scroll position on the touch layout, drawn in the margin beside a
    /// scrolling panel: a groove (`track`) and the part in view (`handle`).
    fn scroll_slot(&self, p: &Painter, track: Rect, handle: Rect, vertical: bool) {
        let _ = vertical;
        let c = self.palette();
        let r = track.width().min(track.height()) * 0.5;
        p.rect_filled(track, r, c.bg);
        p.rect_filled(handle, r, c.weak);
    }
    /// Frame counter in the transport. Return false to use a plain label.
    fn counter(&self, _ui: &mut Ui, _frame: usize, _total: usize) -> bool {
        false
    }
}

/// Every look, in menu order. The first is the original one.
pub const NAMES: [&str; 6] = ["Classic", "Strike", "Hive", "Cutout", "Filament", "Rostrum"];

/// The look Framebolt starts with: Rostrum.
pub const DEFAULT: usize = 5;

// Starts as Classic, which needs no fonts installed; `SharedApp::configure_egui`
// selects the default (or FRAMEBOLT_SKIN) at startup.
static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn index() -> usize {
    CURRENT.load(Ordering::Relaxed) as usize
}

pub fn current() -> Option<&'static dyn Skin> {
    get(index())
}

fn get(index: usize) -> Option<&'static dyn Skin> {
    Some(match index {
        1 => &strike::Strike,
        2 => &hive::Hive,
        3 => &cutout::Cutout,
        4 => &filament::Filament,
        5 => &rostrum::Rostrum,
        _ => return None,
    })
}

/// Use look `index` from now on. Only call this between frames.
pub fn select(ctx: &egui::Context, index: usize) {
    CURRENT.store(index as u8, Ordering::Relaxed);
    crate::theme::apply(ctx, get(index));
}

/// Skin to use from the next frame, plus one; 0 when there is none.
static NEXT: AtomicU8 = AtomicU8::new(0);

/// Like [`select`], but safe in the middle of a frame: new fonts only exist
/// from the next one.
pub fn switch(ctx: &egui::Context, index: usize) {
    crate::theme::apply(ctx, get(index));
    NEXT.store(index as u8 + 1, Ordering::Relaxed);
    ctx.request_repaint();
}

pub fn finish_switch() {
    let next = NEXT.swap(0, Ordering::Relaxed);
    if next > 0 {
        CURRENT.store(next - 1, Ordering::Relaxed);
    }
}

pub fn index_from_env() -> usize {
    let Ok(name) = std::env::var("FRAMEBOLT_SKIN") else {
        return DEFAULT;
    };
    NAMES.iter().position(|n| n.eq_ignore_ascii_case(name.trim())).unwrap_or_else(|| {
        eprintln!("Framebolt: unknown FRAMEBOLT_SKIN {name:?}; expected one of {NAMES:?}");
        DEFAULT
    })
}

pub fn accent() -> Color32 {
    current().map_or(crate::theme::ACCENT, |s| s.palette().accent)
}

pub fn display_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DISPLAY.into()))
}

/// Install fonts and egui styling for `skin`.
pub fn apply(ctx: &egui::Context, skin: &dyn Skin) {
    let f = skin.fonts();
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, f.icons);
    for (name, data) in [("skin_body", f.body), ("skin_display", f.display), ("skin_mono", f.mono)] {
        fonts.font_data.insert(name.into(), FontData::from_static(data).into());
    }
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "skin_body".into());
    let mut display = proportional.clone();
    display.insert(0, "skin_display".into());
    fonts.families.insert(FontFamily::Name(DISPLAY.into()), display);
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "skin_mono".into());
    ctx.set_fonts(fonts);

    let c = skin.palette();
    let radius = egui::CornerRadius::same(skin.radius());
    ctx.all_styles_mut(|style| {
        let mut v = Visuals::dark();
        v.panel_fill = c.panel;
        v.window_fill = c.panel;
        v.extreme_bg_color = c.bg;
        v.faint_bg_color = c.raised;
        v.code_bg_color = c.bg;
        v.window_stroke = Stroke::new(1.0_f32, c.line);
        v.window_corner_radius = radius;
        v.menu_corner_radius = radius;
        v.selection.bg_fill = c.accent_dim;
        v.selection.stroke = Stroke::new(1.0_f32, c.accent);
        v.hyperlink_color = c.accent;
        v.override_text_color = Some(c.text);
        v.weak_text_color = Some(c.weak);
        v.slider_trailing_fill = true;
        for (w, fill, stroke) in [
            (&mut v.widgets.noninteractive, c.panel, c.line),
            (&mut v.widgets.inactive, c.raised, Color32::TRANSPARENT),
            (&mut v.widgets.hovered, c.hover, c.weak),
            (&mut v.widgets.active, c.accent_dim, c.accent),
            (&mut v.widgets.open, c.hover, Color32::TRANSPARENT),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0_f32, stroke);
            w.corner_radius = radius;
        }
        style.visuals = v;

        style.spacing.item_spacing = vec2(8.0, 7.0);
        style.spacing.button_padding = vec2(10.0, 4.0);
        style.spacing.window_margin = egui::Margin::same(16);
        style.spacing.menu_margin = egui::Margin::same(8);
        style.spacing.interact_size.y = 25.0;
        style.spacing.slider_width = 82.0;
        style.spacing.icon_width = 17.0;
        style.spacing.scroll = crate::theme::desktop_scroll();

        let body = |s| FontId::new(s, FontFamily::Proportional);
        style.text_styles.insert(TextStyle::Body, body(f.body_size));
        style.text_styles.insert(TextStyle::Button, body(f.body_size));
        style.text_styles.insert(TextStyle::Small, body(f.body_size - 2.0));
        style.text_styles.insert(TextStyle::Monospace, FontId::monospace(f.body_size));
        style.text_styles.insert(TextStyle::Heading, display_font(f.display_size + 6.0));
    });
}

// ----- skin-aware widgets ------------------------------------------------
// Each one is the stock egui widget with its own background hidden and the
// skin's drawn in its place, so input, focus and accessibility are unchanged.

fn hide_chrome(ui: &mut Ui) {
    let v = ui.visuals_mut();
    v.extreme_bg_color = Color32::TRANSPARENT;
    v.selection.bg_fill = Color32::TRANSPARENT;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.bg_fill = Color32::TRANSPARENT;
        w.weak_bg_fill = Color32::TRANSPARENT;
        w.bg_stroke = Stroke::NONE;
        w.expansion = 0.0;
    }
}

/// Run `add` with egui's own widget backgrounds hidden.
fn without_chrome<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let saved = ui.visuals().clone();
    hide_chrome(ui);
    let result = add(ui);
    *ui.visuals_mut() = saved;
    result
}

pub fn state(r: &Response) -> State {
    State {
        hover: r.hovered() || r.has_focus() || r.dragged(),
        down: r.is_pointer_button_down_on(),
        on: false,
    }
}

/// Draw the skin's plate behind whatever `add` puts on screen.
pub fn plated(ui: &mut Ui, role: Role, seed: u64, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let Some(skin) = current() else {
        return add(ui);
    };
    let slot = ui.painter().add(Shape::Noop);
    let r = without_chrome(ui, add);
    ui.painter().set(slot, skin.plate(ui.painter(), r.rect, state(&r), role, seed));
    r
}

pub fn button(ui: &mut Ui, text: impl Into<String>) -> Response {
    let text = text.into();
    plated(ui, Role::Button, draw::seed_of(&text), |ui| ui.button(text))
}

pub fn small_button(ui: &mut Ui, text: impl Into<String>) -> Response {
    let text = text.into();
    plated(ui, Role::Button, draw::seed_of(&text), |ui| ui.small_button(text))
}

pub fn primary_button(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    let label = RichText::new(text).strong();
    match current() {
        None => ui.add_enabled(enabled, egui::Button::new(label).fill(crate::theme::ACCENT_DIM)),
        Some(skin) => {
            let label = label.color(skin.palette().on_accent);
            ui.add_enabled_ui(enabled, |ui| {
                plated(ui, Role::Primary, draw::seed_of(text), |ui| ui.button(label))
            })
            .inner
        }
    }
}

pub fn drag_value(ui: &mut Ui, value: egui::DragValue<'_>) -> Response {
    plated(ui, Role::Field, 5, |ui| ui.add(value))
}

pub fn text_field(ui: &mut Ui, text: &mut String) -> Response {
    let edit = egui::TextEdit::singleline(text).desired_width(f32::INFINITY);
    if current().is_none() {
        return ui.add(edit);
    }
    plated(ui, Role::Field, 9, |ui| {
        // Keep room for the plate's pointed or slanted ends.
        let width = ui.available_width();
        ui.add(edit.frame(false).margin(egui::Margin::symmetric(12, 5)).desired_width(width - 26.0))
    })
}

pub fn menu_button<R>(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui) -> R) {
    let Some(skin) = current() else {
        ui.menu_button(text, add);
        return;
    };
    let slot = ui.painter().add(Shape::Noop);
    let r = without_chrome(ui, |ui| ui.menu_button(text, add)).response;
    let mut st = state(&r);
    st.on = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&r));
    if st.hover || st.on {
        ui.painter().set(slot, skin.plate(ui.painter(), r.rect, st, Role::Menu, 3));
    }
}

pub fn checkbox(ui: &mut Ui, value: &mut bool, text: &str) -> Response {
    let Some(skin) = current() else {
        return ui.checkbox(value, text);
    };
    let r = without_chrome(ui, |ui| {
        let w = &mut ui.visuals_mut().widgets;
        for w in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            w.fg_stroke = Stroke::NONE;
        }
        ui.checkbox(value, text)
    });
    let side = ui.spacing().icon_width;
    let icon = Rect::from_center_size(pos2(r.rect.left() + side * 0.5, r.rect.center().y), Vec2::splat(side));
    skin.check(ui.painter(), icon, *value, state(&r));
    r
}

pub fn slider(
    ui: &mut Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    logarithmic: bool,
    percent: bool,
    text: &str,
) -> Response {
    fn as_percent(v: f64, _: RangeInclusive<usize>) -> String {
        format!("{:.0}%", v * 100.0)
    }
    fn build(value: &mut f32, range: RangeInclusive<f32>, logarithmic: bool, percent: bool) -> egui::Slider<'_> {
        let slider = egui::Slider::new(value, range).logarithmic(logarithmic);
        if percent { slider.custom_formatter(as_percent) } else { slider }
    }
    let Some(skin) = current() else {
        return ui.add(build(value, range.clone(), logarithmic, percent).text(text));
    };
    ui.horizontal(|ui| {
        let r = without_chrome(ui, |ui| {
            let w = &mut ui.visuals_mut().widgets;
            for w in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                w.fg_stroke = Stroke::NONE;
            }
            ui.add(build(value, range.clone(), logarithmic, percent).show_value(false))
        });
        let (lo, hi) = (*range.start(), *range.end());
        let t = if logarithmic {
            (*value / lo).ln() / (hi / lo).ln()
        } else {
            (*value - lo) / (hi - lo)
        };
        // Matches where egui puts its (hidden) handle.
        let travel = r.rect.x_range().shrink(r.rect.height() / 2.5);
        let x = egui::lerp(travel.min..=travel.max, t.clamp(0.0, 1.0));
        let rail = Rect::from_x_y_ranges(travel, r.rect.y_range());
        skin.slider(ui.painter(), rail, x, state(&r));

        let mut number = egui::DragValue::new(value).range(range.clone()).speed(0.01 * (hi - lo) / 4.0);
        number = if percent { number.custom_formatter(as_percent).custom_parser(|s| {
            s.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|v| v / 100.0)
        }) } else { number.custom_formatter(|v, _| {
            if (v - v.round()).abs() < 0.05 { format!("{v:.0}") } else { format!("{v:.1}") }
        }) };
        let n = drag_value(ui, number);
        // Narrow panels have no room for the label; the tooltip still names it.
        let font = TextStyle::Body.resolve(ui.style());
        let width = ui.painter().layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x;
        if ui.available_width() >= width {
            ui.label(text);
        }
        r.union(n).on_hover_text(text)
    })
    .inner
}

pub fn separator(ui: &mut Ui) {
    let Some(skin) = current() else {
        ui.separator();
        return;
    };
    let vertical = ui.layout().main_dir().is_horizontal();
    let available = ui.available_size_before_wrap();
    let size = if vertical { vec2(12.0, available.y) } else { vec2(available.x, 12.0) };
    let (rect, _) = ui.allocate_at_least(size, Sense::hover());
    skin.separator(ui.painter(), rect, vertical);
}

pub fn heading(ui: &mut Ui, text: &str) -> bool {
    let Some(skin) = current() else {
        return false;
    };
    let h = skin.fonts().display_size + 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    skin.heading(ui.painter(), rect, text);
    true
}

fn panel_scroll_id(id: PanelId) -> egui::Id {
    egui::Id::new(("framebolt_panel_scroll", id as u8))
}

/// Record how far `id`'s content is scrolled, for its faceplate texture.
pub fn set_panel_scroll(ctx: &egui::Context, id: PanelId, offset: Vec2) {
    ctx.data_mut(|d| d.insert_temp(panel_scroll_id(id), offset));
}

thread_local! {
    static PANEL_CLOSABLE: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Whether the next faceplates drawn get a close button (see
/// [`Skin::close_button`]). Set it back to true afterwards.
pub fn set_panel_closable(closable: bool) {
    PANEL_CLOSABLE.set(closable);
}

pub(crate) fn panel_closable() -> bool {
    PANEL_CLOSABLE.get()
}

/// The close button on the faceplate drawn for `rect` and `inner`: true when
/// it was clicked. Call after the panel's content, so the button wins over
/// anything under it.
pub fn close_button(ui: &mut egui::Ui, rect: Rect, inner: Rect, id: PanelId) -> bool {
    let Some((c, r)) = current().and_then(|s| s.close_button(rect, inner)) else { return false };
    // A little bigger than the bolt, but clear of the scroll slots beside it.
    let reach = r + 4.0;
    // The bolt is on the frame, outside the clip of the panel's content.
    let hit = Rect::from_center_size(c, Vec2::splat(reach * 2.0));
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(hit));
    ui.set_clip_rect(hit);
    let resp = ui
        .interact(hit, egui::Id::new(("close_panel", id)), egui::Sense::click())
        .on_hover_text("Close panel")
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.clicked()
}

/// How far `id`'s content was scrolled when it last drew.
pub fn panel_scroll(ctx: &egui::Context, id: PanelId) -> Vec2 {
    ctx.data(|d| d.get_temp(panel_scroll_id(id))).unwrap_or_default()
}

/// The texture shape of the panel drawn last: where it was painted and how to
/// draw it again with another scroll offset.
struct PanelTexture {
    shape: egui::layers::ShapeIdx,
    points: Vec<Pos2>,
    texture: egui::TextureHandle,
    tile: Vec2,
    tint: Color32,
    /// The texture origin it was painted with.
    origin: Vec2,
}

thread_local! {
    static PANEL_TEXTURE: std::cell::RefCell<Option<PanelTexture>> = const { std::cell::RefCell::new(None) };
}

/// Paint a panel's texture, scrolled by `scroll`, so [`rescroll_panel`] can
/// move it once the content has drawn.
pub(crate) fn panel_texture(
    p: &Painter,
    points: Vec<Pos2>,
    texture: &egui::TextureHandle,
    tile: Vec2,
    tint: Color32,
    scroll: Vec2,
) {
    let shape = p.add(draw::textured_scrolled(&points, texture, tile, tint, scroll));
    PANEL_TEXTURE.with_borrow_mut(|t| {
        *t = Some(PanelTexture { shape, points, texture: texture.clone(), tile, tint, origin: draw::texture_origin() });
    });
}

/// Draw the texture of the panel just drawn on `p` again, scrolled by
/// `scroll`: the content's offset for this frame, known only after it drew.
pub fn rescroll_panel(p: &Painter, scroll: Vec2) {
    if let Some(t) = PANEL_TEXTURE.take() {
        let painted_with = draw::texture_origin();
        draw::set_texture_origin(t.origin);
        p.set(t.shape, draw::textured_scrolled(&t.points, &t.texture, t.tile, t.tint, scroll));
        draw::set_texture_origin(painted_with);
    }
}

/// Forget the last panel texture, so [`rescroll_panel`] cannot touch a shape
/// from another panel.
pub fn clear_panel_texture() {
    PANEL_TEXTURE.set(None);
}
