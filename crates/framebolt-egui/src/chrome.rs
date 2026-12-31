//! Panel chrome: everything around a panel's content — its tab group's
//! header (tabs, close button, overflow menu), frame margins and minimum size.
//! Every registered panel gets exactly the same treatment from these rules,
//! in either look; a panel only draws its content (see [`crate::panels`]).
//!
//! # The rules
//!
//! 1. **A header belongs to a tab group.** Panels docked together share one
//!    header. Each panel in it gets a tab; the one in front is *active*.
//! 2. **Space is handed out in priority order:** the active tab (at least its
//!    icon), then the close button, then the overflow button, then the other
//!    tabs. Nothing is ever drawn outside the header or over the close button.
//! 3. **Tabs give way in steps, each tried only when the last didn't fit:**
//!    - every tab with its full name, at a comfortable width;
//!    - every tab with its full name, at its natural width;
//!    - other tabs become icons, farthest from the active tab first;
//!    - the active tab's name is shortened with "…" (never below
//!      [`Look::min_chars`] letters);
//!    - the active tab becomes its icon;
//!    - the tabs that still don't fit are hidden behind an overflow button
//!      (a ▾ menu listing every panel in the group, with Close); the visible
//!      ones are a run around the active tab;
//!    - the close button goes, then everything but the overflow button.
//!
//!    A tab showing an icon or a shortened name tells its full name on hover.
//! 4. **Close** (only for panels registered as closable, desktop only) closes
//!    the active panel. Where it sits is the look's choice: a slot at the end
//!    of the header ([`CloseSlot::Trailing`], Tactile's bolt) or inside the
//!    active tab ([`CloseSlot::InTab`], Modern's ×). Middle-click on a tab
//!    closes that panel. View > Panels brings any panel back.
//! 5. **The body** gets the look's margin ([`Body::Padded`]) or as little as
//!    the look allows ([`Body::Flush`]). Content is clipped to it, and a
//!    panel whose body has no room at all is not asked to draw.
//! 6. **Minimum size** of a group = the header's least width (the active tab's
//!    icon, the close slot and, with more than one tab, the overflow button)
//!    and the margins, around the larger of the panel's registered
//!    `min_size` and what its content last reported
//!    ([`crate::panels::report_least_size`]).
//! 7. **Titles and icons are checked once, at registration**: one line, at
//!    most [`crate::panels::TITLE_MAX`] characters, exactly one icon glyph
//!    (with a fallback when the font lacks it).

use egui::{Align2, Color32, FontId, Painter, Rect, Stroke, Vec2, pos2, vec2};

use crate::{
    panels::{Body, FALLBACK_ICON, PanelSpec},
    skin, theme,
};

/// Where a look puts the close button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CloseSlot {
    /// A slot this wide at the right end of the header.
    Trailing(f32),
    /// This much extra width inside the active tab, at its right end.
    InTab(f32),
}

/// The measurements a look gives the header rules.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub tab_h: f32,
    /// Between neighbouring tabs.
    pub gap: f32,
    /// The width a titled tab gets when there is room to spare.
    pub comfort_w: f32,
    /// The width of a tab showing only its icon.
    pub icon_w: f32,
    /// The width of the overflow (▾) button.
    pub overflow_w: f32,
    pub close: CloseSlot,
    /// The fewest letters a shortened name keeps before its "…".
    pub min_chars: usize,
    /// Margin between the frame and padded content: left, right, top, bottom.
    pub padded: [f32; 4],
    /// Margin between the frame and flush content.
    pub flush: [f32; 4],
}

/// The narrowest a tab can be: the dock's own floor.
pub const DOCK_MIN_TAB: f32 = 16.0;

impl Look {
    /// The current look's measurements.
    pub fn current() -> Self {
        match skin::current() {
            Some(s) => {
                let m = s.metrics();
                let pad = m.margin as f32;
                Look {
                    tab_h: m.tab_h,
                    gap: 0.0,
                    comfort_w: m.tab_w,
                    // The label tape starts 12 in; an icon needs about 24.
                    icon_w: 38.0,
                    overflow_w: 26.0,
                    // Clear of the bolt in the corner (12 in, radius 5).
                    close: CloseSlot::Trailing(24.0),
                    min_chars: 3,
                    padded: [pad, pad, pad - 5.0, pad - 5.0],
                    flush: [6.0, 6.0, 4.0, 7.0],
                }
            }
            None => Look {
                tab_h: MODERN_TAB_H,
                gap: 0.0,
                comfort_w: 0.0,
                icon_w: 32.0,
                overflow_w: 24.0,
                close: CloseSlot::InTab(18.0),
                min_chars: 3,
                padded: [6.0; 4],
                flush: [1.0; 4],
            },
        }
    }

    pub fn margin(&self, body: Body) -> [f32; 4] {
        match body {
            Body::Padded => self.padded,
            Body::Flush => self.flush,
        }
    }

    pub fn egui_margin(&self, body: Body) -> egui::Margin {
        let [l, r, t, b] = self.margin(body);
        egui::Margin { left: l as i8, right: r as i8, top: t as i8, bottom: b as i8 }
    }

    /// The width of `label` as a tab, without any close slot.
    fn label_w(&self, label: &Label, title: &str, measure: &dyn Fn(&str) -> f32, comfortable: bool) -> f32 {
        let w = match label {
            Label::Full => {
                let natural = measure(title);
                if comfortable { natural.max(self.comfort_w) } else { natural }
            }
            Label::Short(s) => measure(s),
            Label::Icon => self.icon_w,
            Label::Hidden => DOCK_MIN_TAB,
        };
        w.max(DOCK_MIN_TAB)
    }

    /// The least width of a header for a group of `tabs` panels whose
    /// active one is `closable`.
    pub fn least_header_w(&self, tabs: usize, closable: bool) -> f32 {
        let close = match self.close {
            CloseSlot::Trailing(w) | CloseSlot::InTab(w) if closable => w,
            _ => 0.0,
        };
        self.icon_w + close + if tabs > 1 { self.overflow_w } else { 0.0 }
    }

    /// The least size of a tab group whose active panel is `spec`, with
    /// `reported` what its content last asked for.
    pub fn least_group_size(&self, spec: &PanelSpec, reported: Option<Vec2>, tabs: usize) -> Vec2 {
        let content = reported.map_or(spec.min_size, |r| r.max(spec.min_size));
        let [l, r, t, b] = self.margin(spec.body);
        vec2(
            (content.x + l + r).max(self.least_header_w(tabs, spec.closable)),
            content.y + t + b + self.tab_h,
        )
    }
}

/// Modern's tab strip height (egui_dock's default).
pub const MODERN_TAB_H: f32 = 24.0;

/// What a tab shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Label {
    Full,
    /// The name cut short, ending in "…".
    Short(String),
    Icon,
    /// Behind the overflow button.
    Hidden,
}

/// One tab as laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub label: Label,
    /// From the header's left edge, after scrolling.
    pub x: f32,
    /// The width drawn (and clicked).
    pub w: f32,
    /// The width the dock is asked to give the tab; more than `w` only for
    /// padding the dock needs to scroll the run of visible tabs into place.
    pub dock_w: f32,
}

/// A tab group's header as laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub tabs: Vec<Slot>,
    /// The overflow button: x and width from the header's left edge.
    pub overflow: Option<(f32, f32)>,
    /// The close button's slot, the same way, if it is shown.
    pub close: Option<(f32, f32)>,
    /// How far the dock must scroll its tabs (zero or negative).
    pub scroll: f32,
}

/// Lay out a header `width` wide for tabs with these `titles`, `active` in
/// front, following the rules in the module docs. `measure` gives the width
/// of a tab showing a text label.
pub fn layout(width: f32, titles: &[&str], active: usize, closable: bool, look: &Look, measure: &dyn Fn(&str) -> f32) -> Header {
    let n = titles.len();
    if n == 0 {
        return Header { tabs: Vec::new(), overflow: None, close: None, scroll: 0.0 };
    }
    let width = width.max(0.0);
    let a = active.min(n - 1);
    let (trailing, in_tab) = match look.close {
        CloseSlot::Trailing(w) if closable && width >= look.icon_w + w => (w, 0.0),
        CloseSlot::InTab(w) if closable && width >= look.icon_w + w => (0.0, w),
        _ => (0.0, 0.0),
    };
    let w_of = |labels: &[Label], i: usize, comfortable: bool| {
        look.label_w(&labels[i], titles[i], measure, comfortable) + if i == a { in_tab } else { 0.0 }
    };
    let total = |labels: &[Label], comfortable: bool| {
        (0..n).map(|i| w_of(labels, i, comfortable)).sum::<f32>() + look.gap * (n - 1) as f32
    };
    let room = width - trailing;
    let mut labels = vec![Label::Full; n];

    // a, b: full names.
    for comfortable in [true, false] {
        if total(&labels, comfortable) <= room {
            return place(&labels, None, comfortable, width, trailing, in_tab, a, look, titles, measure);
        }
    }
    // c: other tabs become icons, farthest first (rightmost first on a tie).
    let mut others: Vec<usize> = (0..n).filter(|&i| i != a).collect();
    others.sort_by(|&i, &j| j.abs_diff(a).cmp(&i.abs_diff(a)).then(j.cmp(&i)));
    for i in others {
        labels[i] = Label::Icon;
        if total(&labels, false) <= room {
            return place(&labels, None, false, width, trailing, in_tab, a, look, titles, measure);
        }
    }
    // d: shorten the active name.
    let chars: Vec<char> = titles[a].chars().collect();
    for k in (look.min_chars..chars.len()).rev() {
        let short = chars[..k].iter().collect::<String>().trim_end().to_string() + "…";
        labels[a] = Label::Short(short);
        if total(&labels, false) <= room {
            return place(&labels, None, false, width, trailing, in_tab, a, look, titles, measure);
        }
    }
    // e: the active tab's icon.
    labels[a] = Label::Icon;
    if total(&labels, false) <= room {
        return place(&labels, None, false, width, trailing, in_tab, a, look, titles, measure);
    }
    // f: a run of icon tabs around the active one, the rest behind the
    // overflow button.
    let icon = |i: usize, in_tab: f32| look.icon_w.max(DOCK_MIN_TAB) + if i == a { in_tab } else { 0.0 };
    let (mut trailing, mut in_tab) = (trailing, in_tab);
    let mut room = width - trailing - look.overflow_w;
    if icon(a, in_tab) > room {
        // g: drop the close button first, then the tabs.
        (trailing, in_tab) = (0.0, 0.0);
        room = width - look.overflow_w;
    }
    let mut labels = vec![Label::Hidden; n];
    if icon(a, in_tab) <= room {
        labels[a] = Label::Icon;
        let (mut lo, mut hi, mut used) = (a, a, icon(a, in_tab));
        loop {
            let mut grew = false;
            for side in [1, -1] {
                let next = if side == 1 { (hi + 1 < n).then_some(hi + 1) } else { lo.checked_sub(1) };
                if let Some(i) = next
                    && used + look.gap + icon(i, in_tab) <= room
                {
                    used += look.gap + icon(i, in_tab);
                    labels[i] = Label::Icon;
                    if side == 1 { hi = i } else { lo = i }
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
    }
    let overflow = (width >= 1.0).then_some(look.overflow_w.min(width));
    place(&labels, overflow, false, width, trailing, in_tab, a, look, titles, measure)
}

/// Positions for `labels`: visible tabs from the left edge, hidden ones
/// scrolled out of the way, the overflow button and close slot at the right.
#[allow(clippy::too_many_arguments)]
fn place(
    labels: &[Label],
    overflow: Option<f32>,
    comfortable: bool,
    width: f32,
    trailing: f32,
    in_tab: f32,
    a: usize,
    look: &Look,
    titles: &[&str],
    measure: &dyn Fn(&str) -> f32,
) -> Header {
    let n = labels.len();
    let mut tabs: Vec<Slot> = (0..n)
        .map(|i| {
            let w = look.label_w(&labels[i], titles[i], measure, comfortable) + if i == a && labels[i] != Label::Hidden { in_tab } else { 0.0 };
            Slot { label: labels[i].clone(), x: 0.0, w, dock_w: w }
        })
        .collect();
    // Unscrolled positions, as the dock lays them out.
    let mut x = 0.0;
    for t in &mut tabs {
        t.x = x;
        x += t.dock_w + look.gap;
    }
    let first_shown = tabs.iter().position(|t| t.label != Label::Hidden);
    let scroll = first_shown.map_or(0.0, |i| -tabs[i].x);
    // The dock scrolls at most as far as its tabs overflow the header: pad
    // the last tab so it can scroll this far.
    let full = x - look.gap;
    let need = -scroll + width;
    if full < need {
        tabs[n - 1].dock_w += need - full;
    }
    for t in &mut tabs {
        t.x += scroll;
    }
    let close = (trailing > 0.0)
        .then_some((width - trailing, trailing))
        .or_else(|| (in_tab > 0.0 && tabs[a].label != Label::Hidden).then(|| (tabs[a].x + tabs[a].w - in_tab, in_tab)));
    let overflow = overflow.map(|w| (width - trailing - w, w));
    Header { tabs, overflow, close, scroll }
}

/// An icon the icon font can draw: `icon`, or the generic one.
pub fn drawable_icon(ctx: &egui::Context, icon: &'static str) -> &'static str {
    let font = FontId::proportional(14.0);
    let ok = icon.chars().next().is_some_and(|c| ctx.fonts_mut(|f| f.has_glyph(&font, c)));
    if ok { icon } else { FALLBACK_ICON }
}

/// The width of a tab showing `text`, in the current look.
pub fn measure(ctx: &egui::Context) -> impl Fn(&str) -> f32 + '_ {
    let skin = skin::current();
    move |text: &str| match skin {
        Some(s) => s.tab_width(text).max(text.chars().count() as f32 * 9.6 + 30.0),
        None => {
            let font = egui::TextStyle::Button.resolve(&ctx.style());
            ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x) + 16.0
        }
    }
}

/// Paint one tab in the current look. `close` is the close slot inside it
/// (Modern), with whether the pointer is over it.
pub fn paint_tab(p: &Painter, rect: Rect, text: &str, icon: bool, active: bool, hover: bool, close: Option<(Rect, bool)>) {
    if let Some(s) = skin::current() {
        if icon {
            s.icon_tab(p, rect, text, active, hover);
        } else {
            s.tab(p, rect, text, active, hover);
        }
        return;
    }
    let v = &p.ctx().style().visuals;
    let r = rect.shrink2(vec2(0.0, 0.5));
    if active {
        let radius = egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 };
        p.rect_filled(r, radius, v.panel_fill);
        p.rect_stroke(r, radius, Stroke::new(1.0_f32, v.widgets.noninteractive.bg_stroke.color), egui::StrokeKind::Inside);
        // Open into the body below.
        p.hline(r.x_range().shrink(1.0), r.bottom(), Stroke::new(1.5_f32, v.panel_fill));
    } else if hover {
        p.rect_filled(r, egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, v.widgets.hovered.weak_bg_fill.gamma_multiply(0.6));
    }
    let text_rect = match close {
        Some((c, _)) => Rect::from_min_max(r.min, pos2(c.left(), r.max.y)),
        None => r,
    };
    let color = if active { theme::ACCENT } else if hover { v.strong_text_color() } else { v.weak_text_color() };
    let font = if icon { FontId::proportional(14.0) } else { egui::TextStyle::Button.resolve(&p.ctx().style()) };
    p.text(text_rect.center(), Align2::CENTER_CENTER, text, font, color);
    if let Some((c, hot)) = close {
        paint_x(p, c, hot);
    }
}

/// Modern's × in `rect`.
fn paint_x(p: &Painter, rect: Rect, hot: bool) {
    let c = rect.center();
    if hot {
        p.rect_filled(Rect::from_center_size(c, Vec2::splat(15.0)), 3.0, p.ctx().style().visuals.widgets.hovered.bg_fill);
    }
    let d = 3.5;
    let color = if hot { Color32::from_gray(235) } else { Color32::from_gray(130) };
    let stroke = Stroke::new(1.3_f32, color);
    p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], stroke);
    p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], stroke);
}

/// Paint the overflow (▾) button.
pub fn paint_overflow(p: &Painter, rect: Rect, hover: bool, open: bool) {
    let (color, font) = match skin::current() {
        Some(s) => (if hover || open { s.palette().accent } else { s.palette().weak }, FontId::proportional(14.0)),
        None => {
            let v = &p.ctx().style().visuals;
            if hover || open {
                p.rect_filled(rect.shrink2(vec2(2.0, 3.0)), 3.0, v.widgets.hovered.weak_bg_fill);
            }
            (if hover || open { v.strong_text_color() } else { v.weak_text_color() }, FontId::proportional(13.0))
        }
    };
    p.text(rect.center(), Align2::CENTER_CENTER, egui_phosphor::regular::CARET_DOWN, font, color);
}

/// The rect of the header slot `(x, w)` in the header `bar`.
pub fn slot_rect(bar: Rect, (x, w): (f32, f32)) -> Rect {
    Rect::from_min_max(pos2(bar.left() + x, bar.top()), pos2(bar.left() + x + w, bar.bottom()))
}

/// The bar a group's header occupies, from the group's rect.
pub fn header_rect(group: Rect, look: &Look) -> Rect {
    Rect::from_min_size(group.min, vec2(group.width(), look.tab_h))
}

/// A tab group's rect from its body's rect (the room its content had).
pub fn group_from_body(body: Rect, look: &Look, kind: Body) -> Rect {
    let [l, r, t, b] = look.margin(kind);
    Rect::from_min_max(pos2(body.left() - l, body.top() - t - look.tab_h), pos2(body.right() + r, body.bottom() + b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(close: CloseSlot) -> Look {
        Look {
            tab_h: 24.0,
            gap: 2.0,
            comfort_w: 100.0,
            icon_w: 30.0,
            overflow_w: 20.0,
            close,
            min_chars: 3,
            padded: [6.0; 4],
            flush: [0.0; 4],
        }
    }
    fn m(s: &str) -> f32 {
        s.chars().count() as f32 * 8.0 + 16.0
    }
    const TITLES: [&str; 3] = ["Tools", "Properties", "Timeline"];

    /// Everything shown fits in the header, left of the overflow button and
    /// a trailing close slot.
    fn check(h: &Header, width: f32, trailing: bool) {
        let mut end = width;
        if let Some((x, _)) = h.overflow {
            end = end.min(x);
        }
        if let Some((x, _)) = h.close
            && trailing
        {
            end = end.min(x);
        }
        for t in h.tabs.iter().filter(|t| t.label != Label::Hidden) {
            assert!(t.x >= -0.01, "{h:?}");
            assert!(t.x + t.w <= end + 0.01, "tab past its room: {h:?}");
        }
        if let Some((x, w)) = h.overflow {
            assert!(x >= -0.01 && x + w <= width + 0.01, "{h:?}");
        }
        // The dock can scroll as far as asked.
        let total: f32 = h.tabs.iter().map(|t| t.dock_w).sum::<f32>() + 2.0 * (h.tabs.len() - 1) as f32;
        assert!(-h.scroll <= (total - width).max(0.0) + 0.01, "{h:?}");
    }

    #[test]
    fn wide_headers_show_full_names() {
        let h = layout(1000.0, &TITLES, 1, true, &look(CloseSlot::Trailing(24.0)), &m);
        assert!(h.tabs.iter().all(|t| t.label == Label::Full));
        assert_eq!(h.tabs[0].w, 100.0);
        assert_eq!(h.close, Some((976.0, 24.0)));
        assert_eq!(h.overflow, None);
        check(&h, 1000.0, true);
    }

    #[test]
    fn tabs_give_way_in_order() {
        let l = look(CloseSlot::Trailing(24.0));
        let mut last = 0;
        // Shrinking the header only ever moves down the ladder.
        for w in (0..=400).rev() {
            let w = w as f32;
            let h = layout(w, &TITLES, 1, true, &l, &m);
            check(&h, w, true);
            let hidden = h.tabs.iter().all(|t| t.label == Label::Hidden);
            let step = match (&h.tabs[0].label, &h.tabs[1].label, h.overflow) {
                _ if hidden => 5,
                (_, _, Some(_)) => 5,
                (_, Label::Icon, _) => 4,
                (_, Label::Short(_), _) => 3,
                (Label::Icon, Label::Full, _) => 2,
                _ => 1,
            };
            assert!(step >= last, "width {w}: step {step} after {last}: {h:?}");
            last = step;
        }
        assert_eq!(last, 5);
    }

    #[test]
    fn farthest_tabs_become_icons_first() {
        let titles = ["Aaaaaaaa", "Bbbbbbbb", "Cccccccc", "Dddddddd"];
        let l = look(CloseSlot::Trailing(0.0));
        // Each full tab is 80 wide at its natural width; an icon saves 50.
        let h = layout(4.0 * 80.0 + 6.0 - 30.0, &titles, 1, false, &l, &m);
        assert_eq!(h.tabs[3].label, Label::Icon);
        assert_eq!(h.tabs[0].label, Label::Full);
    }

    #[test]
    fn active_name_is_shortened_before_its_icon() {
        let titles = ["Properties"];
        let l = look(CloseSlot::InTab(18.0));
        let h = layout(16.0 + 6.0 * 8.0 + 18.0, &titles, 0, true, &l, &m);
        assert_eq!(h.tabs[0].label, Label::Short("Prope…".into()));
        // The × sits at the end of the active tab.
        assert_eq!(h.close, Some((h.tabs[0].w - 18.0, 18.0)));
        check(&h, 82.0, false);
    }

    #[test]
    fn overflow_keeps_the_active_tab_in_view() {
        let titles = ["A", "B", "C", "D", "E", "F"];
        let l = look(CloseSlot::Trailing(24.0));
        let h = layout(24.0 + 20.0 + 30.0 * 2.0 + 2.0, &titles, 4, true, &l, &m);
        assert!(h.overflow.is_some());
        let shown: Vec<usize> = (0..6).filter(|&i| h.tabs[i].label != Label::Hidden).collect();
        assert!(shown.contains(&4), "{h:?}");
        assert_eq!(shown.len(), 2);
        // The run starts at the left edge.
        assert!(h.tabs[shown[0]].x.abs() < 0.01, "{h:?}");
        check(&h, 106.0, true);
    }

    #[test]
    fn tiny_headers_drop_close_then_tabs() {
        let l = look(CloseSlot::Trailing(24.0));
        let h = layout(55.0, &TITLES, 0, true, &l, &m);
        assert_eq!(h.close, None);
        assert_eq!(h.tabs[0].label, Label::Icon);
        let h = layout(25.0, &TITLES, 0, true, &l, &m);
        assert!(h.tabs.iter().all(|t| t.label == Label::Hidden));
        assert!(h.overflow.is_some());
        check(&h, 25.0, true);
        for w in [0.0, 0.5, f32::NAN] {
            let h = layout(w, &TITLES, 0, true, &l, &m);
            assert_eq!(h.tabs.len(), 3);
        }
    }

    #[test]
    fn not_closable_has_no_close() {
        let h = layout(1000.0, &TITLES, 0, false, &look(CloseSlot::Trailing(24.0)), &m);
        assert_eq!(h.close, None);
        let h = layout(1000.0, &TITLES, 0, false, &look(CloseSlot::InTab(18.0)), &m);
        assert_eq!(h.close, None);
    }

    #[test]
    fn least_size_fits_the_header() {
        let l = look(CloseSlot::Trailing(24.0));
        let spec = PanelSpec::new(crate::panels::PanelId::new("t.t"), "T", "x").min_size(vec2(10.0, 10.0));
        let least = l.least_group_size(&spec, None, 3);
        let h = layout(least.x, &TITLES, 2, true, &l, &m);
        assert!(h.close.is_some() && h.overflow.is_some());
        assert_eq!(h.tabs[2].label, Label::Icon);
    }
}
