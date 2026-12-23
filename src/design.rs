// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Shared color, type, spacing and interaction styles.
use crate::model::Color;
use eframe::egui::{self, *};

pub mod icons;
pub use icons::{draw, Icon};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub rail: Color32,
    pub card: Color32,
    pub surface: Color32,
    pub rule: Color32,
    pub edge: Color32,
    pub ink: Color32,
    pub sub: Color32,
    pub accent: Color32,
    pub primary: Color32,
    pub good: Color32,
    pub red: Color32,
    pub amber: Color32,
}
fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
pub fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    a.lerp_to_gamma(b, k.clamp(0., 1.))
}
pub fn palette(ui: &Ui) -> Palette {
    Palette::new(ui.visuals().dark_mode)
}
impl Palette {
    pub fn new(dark: bool) -> Self {
        let pair = |a, b| rgb(if dark { a } else { b });
        Self {
            dark,
            bg: pair(0x101116, 0xf4f5fa),
            rail: pair(0x15161d, 0xfcfcff),
            card: pair(0x1a1c25, 0xffffff),
            surface: pair(0x232530, 0xf1f3f9),
            rule: pair(0x2d303d, 0xe0e3ee),
            edge: pair(0x3b3f50, 0xcdd2e1),
            ink: pair(0xf3f4fa, 0x1b1d30),
            sub: pair(0xa2a7bc, 0x606882),
            accent: pair(0xb19aff, 0x6441d7),
            primary: pair(0x7954ea, 0x6941d9),
            good: pair(0x53ddb5, 0x007a5b),
            red: pair(0xff7c89, 0xc33048),
            amber: pair(0xffbd64, 0x995500),
        }
    }
    pub fn tint(self, c: Color32) -> Color32 {
        mix(self.card, c, if self.dark { 0.15 } else { 0.1 })
    }
    pub fn lane(self, c: Color) -> Color32 {
        let (bright, deep) = match c {
            Color::Kick => (0xff9965, 0xb6490b),
            Color::Red => (0xff717f, 0xce3045),
            Color::Yellow => (0xf5cc58, 0x936600),
            Color::Blue => (0x66b1ff, 0x1765bf),
            Color::Orange => (0xffaf4f, 0xb25a09),
            Color::Green => (0x46d6ad, 0x007858),
        };
        rgb(if self.dark { bright } else { deep })
    }
}

pub fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    // Use the system's UI faces where available, with the built-in fonts as fallbacks.
    #[cfg(target_os = "windows")]
    let (dir, faces) = (
        std::env::var_os("WINDIR").map(|d| std::path::PathBuf::from(d).join("Fonts")),
        ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf"],
    );
    #[cfg(target_os = "macos")]
    let (dir, faces) = (
        Some(std::path::PathBuf::from(
            "/System/Library/Fonts/Supplemental",
        )),
        ["Arial.ttf", "Arial Bold.ttf", "Arial Bold.ttf"],
    );
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_arch = "wasm32")))]
    let (dir, faces) = (
        Some(std::path::PathBuf::from("/usr/share/fonts/truetype/dejavu")),
        [
            "DejaVuSans.ttf",
            "DejaVuSans-Bold.ttf",
            "DejaVuSans-Bold.ttf",
        ],
    );
    #[cfg(target_arch = "wasm32")]
    for family in [bold(14.).family, heavy(14.).family] {
        fonts
            .families
            .insert(family, fonts.families[&FontFamily::Proportional].clone());
    }
    #[cfg(not(target_arch = "wasm32"))]
    for (family, file) in [
        FontFamily::Proportional,
        bold(14.).family,
        heavy(14.).family,
    ]
    .into_iter()
    .zip(faces)
    {
        let mut list = fonts.families[&FontFamily::Proportional].clone();
        if fonts.font_data.contains_key(file) {
            list.insert(0, file.into());
        } else if let Some(bytes) = dir.as_ref().and_then(|p| std::fs::read(p.join(file)).ok()) {
            fonts
                .font_data
                .insert(file.into(), FontData::from_owned(bytes).into());
            list.insert(0, file.into());
        }
        fonts.families.insert(family, list);
    }
    fonts
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn heavy(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn style(ctx: &Context, dark: bool, reduce: bool) {
    let c = Palette::new(dark);
    ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
    ctx.global_style_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(TextStyle::Button, bold(14.0));
        s.text_styles.insert(TextStyle::Heading, heavy(24.));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(13.));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::monospace(13.));
        s.animation_time = if reduce { 0. } else { 0.14 };
        s.spacing.item_spacing = vec2(9., 8.);
        s.spacing.button_padding = vec2(11., 6.);
        s.spacing.interact_size = vec2(32., 32.);
        s.spacing.slider_width = 146.;
        s.spacing.slider_rail_height = 5.;
        s.spacing.icon_width = 17.;
        s.spacing.icon_spacing = 7.;
        s.spacing.window_margin = Margin::same(18);
        let v = &mut s.visuals;
        v.panel_fill = c.bg;
        v.window_fill = c.card;
        v.window_corner_radius = 12.into();
        v.window_stroke = Stroke::new(1., c.rule);
        v.faint_bg_color = c.surface;
        v.extreme_bg_color = c.bg;
        v.hyperlink_color = c.accent;
        v.weak_text_color = Some(c.sub);
        v.selection.bg_fill = c.primary;
        v.selection.stroke = Stroke::new(1.5, Color32::WHITE);
        v.slider_trailing_fill = true;
        v.interact_cursor = Some(CursorIcon::PointingHand);
        let w = &mut v.widgets;
        for (widget, fill, border, fg) in [
            (&mut w.noninteractive, c.card, c.rule, c.ink),
            (&mut w.inactive, c.surface, c.edge, c.ink),
            (&mut w.hovered, c.tint(c.accent), c.accent, c.ink),
            (&mut w.active, c.tint(c.accent), c.accent, c.accent),
            (&mut w.open, c.tint(c.accent), c.accent, c.ink),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.fg_stroke = Stroke::new(1.55, fg);
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.expansion = 0.;
            widget.corner_radius = 8.into();
        }
    });
}

pub fn card(ui: &Ui) -> Frame {
    let c = palette(ui);
    Frame::new()
        .inner_margin(18)
        .corner_radius(15)
        .fill(c.card)
        .stroke(Stroke::new(1., c.rule))
}
pub fn section(ui: &mut Ui, icon: Icon, text: &str) {
    let c = palette(ui);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(19.), Sense::hover());
        draw(ui.painter(), icon, r.center(), 19., c.accent);
        ui.label(RichText::new(text).font(bold(17.)).color(c.ink));
    });
}
pub fn small(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(RichText::new(text).font(bold(13.)).color(palette(ui).sub))
}
pub fn rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().rect_filled(r, 0, palette(ui).rule);
}
pub fn tag(ui: &mut Ui, text: &str, color: Color32) {
    let c = palette(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), bold(12.5), color);
    let (r, _) = ui.allocate_exact_size(vec2(galley.size().x + 32., 26.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 13, c.tint(color));
    p.circle_filled(r.left_center() + vec2(12., 0.), 3.5, color);
    p.galley(
        r.left_center() + vec2(22., -galley.size().y / 2.),
        galley,
        color,
    );
}
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Neutral,
    Subtle,
    Danger,
    Record,
}
pub fn action(ui: &mut Ui, icon: Icon, text: &str, kind: Kind, enabled: bool) -> Response {
    let c = palette(ui);
    let title = ui.painter().layout_no_wrap(text.into(), bold(14.), c.ink);
    let w = if text.is_empty() {
        36.
    } else {
        title.size().x + 51.
    };
    let (r, response) = ui.allocate_exact_size(
        vec2(w, 36.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            enabled,
            if text.is_empty() { icon.name() } else { text },
        )
    });
    let hot = ui.ctx().animate_bool(
        response.id.with("hover"),
        enabled && (response.hovered() || response.has_focus()),
    );
    let (fill, fg, line) = if !enabled {
        (c.surface, c.sub, c.rule)
    } else {
        match kind {
            Kind::Primary => (c.primary, Color32::WHITE, c.primary),
            Kind::Danger => (rgb(0xc83151), Color32::WHITE, rgb(0xc83151)),
            Kind::Record | Kind::Neutral => (c.card, c.ink, c.edge),
            Kind::Subtle => (c.tint(c.accent), c.accent, c.tint(c.accent)),
        }
    };
    let pressed = enabled && response.is_pointer_button_down_on();
    let base = mix(fill, fg, if pressed { 0.17 } else { hot * 0.08 });
    let r = if pressed { r.shrink(0.8) } else { r };
    let p = ui.painter();
    p.rect(
        r,
        9,
        base,
        Stroke::new(1., mix(line, c.accent, hot * 0.8)),
        StrokeKind::Inside,
    );
    let center = if text.is_empty() {
        r.center()
    } else {
        r.left_center() + vec2(21., 0.)
    };
    draw(
        p,
        icon,
        center,
        17.,
        if kind == Kind::Record {
            if enabled {
                c.red
            } else {
                mix(c.red, c.sub, 0.4)
            }
        } else {
            fg
        },
    );
    if !text.is_empty() {
        p.galley_with_override_text_color(
            r.left_center() + vec2(36., -title.size().y / 2.),
            title,
            fg,
        );
    }
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn check(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let c = palette(ui);
    let text = ui
        .painter()
        .layout_no_wrap(label.into(), FontId::proportional(14.), c.ink);
    let (r, mut res) = ui.allocate_exact_size(
        vec2(
            if label.is_empty() {
                20.
            } else {
                text.size().x + 27.
            },
            26.,
        ),
        Sense::click(),
    );
    if res.clicked() {
        *value = !*value;
        res.mark_changed();
    }
    res.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *value, label));
    let t = ui.ctx().animate_bool(res.id.with("on"), *value);
    let b = Rect::from_center_size(r.left_center() + vec2(10., 0.), Vec2::splat(18.));
    let border = if res.hovered() || res.has_focus() {
        c.accent
    } else {
        mix(c.sub, c.primary, t)
    };
    let p = ui.painter();
    p.rect(
        b,
        5,
        mix(c.surface, c.primary, t),
        Stroke::new(1.25, border),
        StrokeKind::Inside,
    );
    if t > 0.01 {
        draw(p, Icon::Check, b.center(), 17. * t, Color32::WHITE);
    }
    p.galley(
        r.left_center() + vec2(27., -text.size().y * 0.5),
        text,
        c.ink,
    );
    res.on_hover_cursor(CursorIcon::PointingHand)
}

/// Two options with a sliding selection background.
pub fn segment(ui: &mut Ui, selected: &mut bool, options: [(Icon, &str); 2], width: f32) {
    let c = palette(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(width, 38.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 10, if c.dark { c.bg } else { c.surface });
    let w = (width - 6.) / 2.;
    let slot = |i: f32| Rect::from_min_size(r.min + vec2(3. + w * i, 3.), vec2(w, 32.));
    let t = ui.ctx().animate_bool(resp.id.with("slider"), *selected);
    p.rect(
        slot(t),
        8,
        if c.dark { c.surface } else { c.card },
        Stroke::new(1., c.rule),
        StrokeKind::Inside,
    );
    for (i, (icon, label)) in options.iter().enumerate() {
        let b = slot(i as f32);
        let res = ui
            .interact(b, resp.id.with(i), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let on = *selected == (i == 1);
        res.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, *label));
        if res.clicked() {
            *selected = i == 1;
        }
        let color = if on {
            c.ink
        } else if res.hovered() || res.has_focus() {
            c.accent
        } else {
            c.sub
        };
        let text = p.layout_no_wrap((*label).into(), bold(13.), color);
        let left = b.center() - vec2((text.size().x + 22.) / 2., 0.);
        draw(p, *icon, left + vec2(8., 0.), 16., color);
        p.galley(left + vec2(22., -text.size().y / 2.), text, color);
    }
}
pub fn combo(id: impl std::hash::Hash + std::fmt::Debug, width: f32) -> egui::ComboBox<'static> {
    egui::ComboBox::from_id_salt(id)
        .width(width)
        .truncate()
        .icon(|ui, r, v, _| {
            draw(ui.painter(), Icon::Down, r.center(), 16., v.text_color());
        })
}
