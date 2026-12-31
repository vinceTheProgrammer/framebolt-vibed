//! Panels and their registration.
//!
//! A panel is only its content. Everything around it — the tab with its name
//! or icon, the close button, the frame, the overflow menu, the minimum size
//! — comes from [`crate::chrome`], driven by the [`PanelSpec`] the panel
//! gives when it is registered. A panel (built in or from a plugin) never
//! draws or sizes its own chrome; it only lays out its content in the rect it
//! is given, however small that is.

use egui::{
    self,
    ahash::{HashMap, HashMapExt},
};

use crate::app::SharedApp;

pub mod canvas;
pub mod properties;
pub mod timeline;
pub mod tools;

/// A panel's stable identity: a short dotted key such as
/// `"framebolt.timeline"`. Built-in panels use the `framebolt.` prefix;
/// plugins should use their own, e.g. `"myplugin.palette"`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PanelId(&'static str);

impl PanelId {
    pub const TIMELINE: PanelId = PanelId("framebolt.timeline");
    pub const TOOLS: PanelId = PanelId("framebolt.tools");
    pub const CANVAS: PanelId = PanelId("framebolt.canvas");
    pub const PROPERTIES: PanelId = PanelId("framebolt.properties");

    pub const fn new(key: &'static str) -> Self {
        PanelId(key)
    }

    /// For keys only known at run time (a plugin read from disk). The key
    /// is kept for the life of the program.
    pub fn from_string(key: String) -> Self {
        PanelId(Box::leak(key.into_boxed_str()))
    }

    pub fn key(self) -> &'static str {
        self.0
    }

    /// A number that stays the same for the same key, for anything drawn
    /// with a little per-panel variety.
    pub fn seed(self) -> u64 {
        // FNV-1a.
        self.0.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
    }
}

/// Where a panel lives when it is first shown, or shown again after being
/// closed. On the touch layouts it is the slot it is shown in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Home {
    Left,
    Right,
    Bottom,
    /// The middle of the window. Only one panel (the canvas) should live
    /// here; others with this home join its tab group.
    Center,
}

/// How the content sits in the panel's frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Body {
    /// The usual margin between the frame and the content.
    Padded,
    /// As close to the frame as the look allows, for a view that wants every
    /// pixel (the canvas).
    Flush,
}

/// What a panel declares about itself when it is registered. Everything the
/// chrome needs is here, so any panel gets the same, complete treatment.
#[derive(Clone, Debug)]
pub struct PanelSpec {
    pub id: PanelId,
    /// The name on its tab and in menus. Cleaned up when registered: one
    /// line, at most [`TITLE_MAX`] characters.
    pub title: String,
    /// One icon glyph (an `egui_phosphor` icon), shown when the name does not
    /// fit and on touch-layout buttons. A missing or unknown glyph is
    /// replaced with a generic one.
    pub icon: &'static str,
    pub home: Home,
    /// The least room the content needs, in points, not counting the chrome.
    /// The content can ask for more as it draws (see [`report_least_size`]).
    pub min_size: egui::Vec2,
    /// Whether the user may close it (View > Panels brings it back).
    pub closable: bool,
    pub body: Body,
}

/// The longest title a panel may have; longer ones end in "…".
pub const TITLE_MAX: usize = 24;

/// Shown for a panel whose icon is missing or not in the icon font.
pub const FALLBACK_ICON: &str = egui_phosphor::regular::SQUARES_FOUR;

impl PanelSpec {
    pub fn new(id: PanelId, title: impl Into<String>, icon: &'static str) -> Self {
        Self {
            id,
            title: title.into(),
            icon,
            home: Home::Right,
            min_size: egui::vec2(120.0, 80.0),
            closable: true,
            body: Body::Padded,
        }
    }

    pub fn home(mut self, home: Home) -> Self {
        self.home = home;
        self
    }

    pub fn min_size(mut self, size: egui::Vec2) -> Self {
        self.min_size = size;
        self
    }

    pub fn flush(mut self) -> Self {
        self.body = Body::Flush;
        self
    }

    pub fn not_closable(mut self) -> Self {
        self.closable = false;
        self
    }

    /// The spec as the chrome uses it: a clean one-line title, one icon
    /// glyph and a sane minimum size.
    fn cleaned(mut self) -> Self {
        self.title = clean_title(&self.title, self.id);
        let mut glyphs = self.icon.chars().filter(|c| !c.is_whitespace());
        self.icon = match (glyphs.next(), glyphs.next()) {
            (Some(_), None) => self.icon.trim(),
            _ => FALLBACK_ICON,
        };
        let finite = |v: f32| if v.is_finite() { v.clamp(0.0, 4000.0) } else { 0.0 };
        self.min_size = egui::vec2(finite(self.min_size.x), finite(self.min_size.y));
        self
    }
}

/// One line, no control characters, at most [`TITLE_MAX`] characters; the
/// last word of the key when nothing is left.
fn clean_title(title: &str, id: PanelId) -> String {
    let words: Vec<&str> = title.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    let mut title = words.join(" ");
    if title.is_empty() {
        let last = id.key().rsplit(['.', ':', '/']).next().unwrap_or("Panel");
        let mut chars = last.chars();
        title = chars.next().map_or("Panel".into(), |c| c.to_uppercase().chain(chars).collect());
    }
    if title.chars().count() > TITLE_MAX {
        title = title.chars().take(TITLE_MAX - 1).collect::<String>().trim_end().to_string() + "…";
    }
    title
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Desktop,
    Mobile,
}

pub enum PanelLocation {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    Docked,
    Floating,
}

pub struct PanelContext<'a> {
    pub platform: Platform,
    pub panel_location: PanelLocation,
    pub shared: &'a mut SharedApp,
    pub queue: Option<&'a wgpu::Queue>,
}

pub trait Panel {
    /// Called once, when the panel is registered.
    fn spec(&self) -> PanelSpec;

    /// Draw the content into `ui`, which is exactly the room the panel has.
    fn ui(&mut self, ui: &mut egui::Ui, ctx: &mut PanelContext);
}

/// Let the chrome know the least room the content needs right now, when it
/// depends on what is shown (a tool palette that can be one column or one
/// row). Called from [`Panel::ui`]; takes effect next frame. Never less than
/// the spec's `min_size`.
pub fn report_least_size(ctx: &egui::Context, id: PanelId, size: egui::Vec2) {
    ctx.data_mut(|d| d.insert_temp(least_size_id(id), size));
}

pub(crate) fn reported_least_size(ctx: &egui::Context, id: PanelId) -> Option<egui::Vec2> {
    ctx.data(|d| d.get_temp(least_size_id(id)))
}

fn least_size_id(id: PanelId) -> egui::Id {
    egui::Id::new(("framebolt_panel_least", id))
}

#[derive(Debug, PartialEq, Eq)]
pub enum RegisterError {
    /// The key is empty or has spaces in it.
    BadId(&'static str),
    /// A panel with this key is registered already.
    Taken(&'static str),
}

impl std::fmt::Display for RegisterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegisterError::BadId(k) => write!(f, "panel key {k:?} must be non-empty with no spaces"),
            RegisterError::Taken(k) => write!(f, "a panel with key {k:?} is registered already"),
        }
    }
}

impl std::error::Error for RegisterError {}

struct Entry {
    spec: PanelSpec,
    panel: Box<dyn Panel>,
}

/// Every panel the app knows, in the order registered (menus list them in
/// this order).
pub struct PanelRegistry {
    panels: HashMap<PanelId, Entry>,
    order: Vec<PanelId>,
}

impl Default for PanelRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PanelRegistry {
    pub fn new() -> Self {
        Self { panels: HashMap::new(), order: Vec::new() }
    }

    /// Add a panel. Its spec is read once, here, and cleaned up.
    pub fn register(&mut self, panel: Box<dyn Panel>) -> Result<PanelId, RegisterError> {
        let spec = panel.spec();
        let key = spec.id.key();
        if key.is_empty() || key.chars().any(char::is_whitespace) {
            return Err(RegisterError::BadId(key));
        }
        if self.panels.contains_key(&spec.id) {
            return Err(RegisterError::Taken(key));
        }
        let spec = spec.cleaned();
        let id = spec.id;
        self.order.push(id);
        self.panels.insert(id, Entry { spec, panel });
        Ok(id)
    }

    pub fn panel_mut(&mut self, id: PanelId) -> Option<&mut Box<dyn Panel>> {
        self.panels.get_mut(&id).map(|e| &mut e.panel)
    }

    pub fn spec(&self, id: PanelId) -> Option<&PanelSpec> {
        self.panels.get(&id).map(|e| &e.spec)
    }

    /// Every registered panel's spec, in the order registered.
    pub fn specs(&self) -> impl Iterator<Item = &PanelSpec> {
        self.order.iter().filter_map(|id| self.spec(*id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dummy(PanelSpec);
    impl Panel for Dummy {
        fn spec(&self) -> PanelSpec {
            self.0.clone()
        }
        fn ui(&mut self, _ui: &mut egui::Ui, _ctx: &mut PanelContext) {}
    }

    fn register(spec: PanelSpec) -> Result<PanelSpec, RegisterError> {
        let mut r = PanelRegistry::new();
        let id = r.register(Box::new(Dummy(spec)))?;
        Ok(r.spec(id).unwrap().clone())
    }

    #[test]
    fn titles_are_cleaned() {
        let id = PanelId::new("plugin.color_mixer");
        let s = register(PanelSpec::new(id, "  Colour\n\tmixer  ", "x")).unwrap();
        assert_eq!(s.title, "Colour mixer");
        let s = register(PanelSpec::new(id, "A really very extremely long panel name indeed", "x")).unwrap();
        assert_eq!(s.title.chars().count(), TITLE_MAX);
        assert!(s.title.ends_with('…'));
        let s = register(PanelSpec::new(id, " \n ", "x")).unwrap();
        assert_eq!(s.title, "Color_mixer");
    }

    #[test]
    fn icons_are_one_glyph() {
        let id = PanelId::new("plugin.p");
        assert_eq!(register(PanelSpec::new(id, "P", "")).unwrap().icon, FALLBACK_ICON);
        assert_eq!(register(PanelSpec::new(id, "P", "ab")).unwrap().icon, FALLBACK_ICON);
        assert_eq!(register(PanelSpec::new(id, "P", " a ")).unwrap().icon, "a");
    }

    #[test]
    fn bad_and_duplicate_keys_are_refused() {
        let mut r = PanelRegistry::new();
        let spec = PanelSpec::new(PanelId::new("plugin.p"), "P", "x");
        assert!(r.register(Box::new(Dummy(spec.clone()))).is_ok());
        assert_eq!(r.register(Box::new(Dummy(spec))), Err(RegisterError::Taken("plugin.p")));
        let bad = PanelSpec::new(PanelId::new("has space"), "P", "x");
        assert_eq!(r.register(Box::new(Dummy(bad))), Err(RegisterError::BadId("has space")));
        let nan = PanelSpec::new(PanelId::new("plugin.q"), "Q", "x").min_size(egui::vec2(f32::NAN, -5.0));
        assert!(r.register(Box::new(Dummy(nan))).is_ok());
        assert_eq!(r.spec(PanelId::new("plugin.q")).unwrap().min_size, egui::Vec2::ZERO);
    }
}
