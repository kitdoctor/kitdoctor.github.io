// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Resolution-independent line icons on a 24-unit grid.
use eframe::egui::*;

#[derive(Clone, Copy)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))] // Desktop-only actions share the icon set.
pub enum Icon {
    Pulse,
    Bind,
    Results,
    Song,
    Settings,
    Help,
    Sun,
    Moon,
    Play,
    Pause,
    Stop,
    Record,
    Open,
    Save,
    Reset,
    Connect,
    LinkOff,
    Copy,
    Export,
    Next,
    Down,
    Check,
    Close,
    Drum,
    Meter,
    List,
    Notes,
    Trash,
    Tune,
    Clock,
    Info,
    Flag,
}
impl Icon {
    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "Open recording",
            Self::Save => "Save recording",
            Self::Reset => "Refresh MIDI ports",
            Self::Trash => "Clear",
            Self::Close => "Close",
            Self::Play => "Play",
            Self::Pause => "Pause",
            _ => "",
        }
    }
}
pub fn draw(p: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    use Icon::*;
    let k = size / 24.;
    let xy = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * k;
    let s = Stroke::new((k * 2.).max(1.4), color);
    let path = |a: &[(f32, f32)]| {
        p.add(Shape::line(a.iter().map(|&(x, y)| xy(x, y)).collect(), s));
    };
    let circle = |x, y, r: f32| {
        p.circle_stroke(xy(x, y), r * k, s);
    };
    let dot = |x, y, r: f32| {
        p.circle_filled(xy(x, y), r * k, color);
    };
    let rect = |x, y, w: f32, h: f32| {
        p.rect_stroke(
            Rect::from_min_size(xy(x, y), vec2(w, h) * k),
            2,
            s,
            StrokeKind::Middle,
        );
    };
    match icon {
        Pulse => path(&[
            (1., 12.),
            (6., 12.),
            (9., 3.),
            (14., 21.),
            (18., 12.),
            (23., 12.),
        ]),
        Bind => {
            for y in [4., 12., 20.] {
                dot(4., y, 2.);
                path(&[(9., y), (21., y)]);
            }
        }
        Results => {
            for (x, y) in [(5., 13.), (12., 4.), (19., 9.)] {
                rect(x - 1.5, y, 3., 21. - y);
            }
        }
        Song => {
            circle(5., 18., 3.);
            circle(17., 15., 3.);
            path(&[(8., 18.), (8., 5.), (20., 2.), (20., 15.)]);
        }
        Settings => {
            circle(12., 12., 3.4);
            let vs = (0..=32)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::TAU / 32.;
                    let r = if i % 4 <= 1 { 10.6 } else { 8. };
                    center + vec2(a.cos(), a.sin()) * k * r
                })
                .collect();
            p.add(Shape::line(vs, s));
        }
        Help => {
            circle(12., 12., 9.6);
            path(&[
                (9., 9.),
                (10., 7.),
                (13., 6.8),
                (15., 8.5),
                (15., 10.5),
                (12., 13.),
                (12., 14.),
            ]);
            dot(12., 17., 1.2);
        }
        Info => {
            circle(12., 12., 9.5);
            dot(12., 7., 1.2);
            path(&[(12., 10.), (12., 17.)]);
        }
        Sun => {
            circle(12., 12., 4.5);
            for i in 0..8 {
                let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * k;
                p.line_segment([center + v * 7.5, center + v * 11.], s);
            }
        }
        Moon => path(&[
            (10., 2.),
            (8., 5.),
            (8., 9.),
            (10., 13.),
            (14., 15.5),
            (18., 16.),
            (22., 14.),
            (20., 18.),
            (16., 21.),
            (10., 21.5),
            (6., 19.5),
            (3., 15.),
            (3., 9.),
            (6., 4.),
            (10., 2.),
        ]),
        Play => {
            p.add(Shape::convex_polygon(
                vec![xy(6., 2.5), xy(21., 12.), xy(6., 21.5)],
                color,
                Stroke::NONE,
            ));
        }
        Pause => {
            for x in [5., 14.] {
                p.rect_filled(Rect::from_min_size(xy(x, 4.), vec2(5., 16.) * k), 1, color);
            }
        }
        Record => dot(12., 12., 7.5),
        Stop => {
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(size * 0.64)),
                2,
                color,
            );
        }
        Open => {
            path(&[
                (2., 19.),
                (2., 5.),
                (3., 4.),
                (9., 4.),
                (12., 7.),
                (20., 7.),
                (20., 10.),
            ]);
            path(&[(2., 19.), (5., 10.), (22., 10.), (19., 19.), (2., 19.)]);
        }
        Save | Export => {
            path(&[(12., 2.), (12., 15.)]);
            path(&[(6., 10.), (12., 16.), (18., 10.)]);
            path(&[(3., 15.), (3., 21.), (21., 21.), (21., 15.)]);
        }
        Reset => {
            path(&[(21., 3.), (21., 9.), (15., 9.)]);
            path(&[
                (21., 9.),
                (18., 5.),
                (14., 3.),
                (9., 3.),
                (5., 6.),
                (3., 10.),
                (3.5, 15.),
                (6., 19.),
                (10., 21.),
                (15., 21.),
                (19., 18.),
                (21., 14.),
            ]);
        }
        Connect | LinkOff => {
            path(&[(8., 2.), (8., 8.)]);
            path(&[(16., 2.), (16., 8.)]);
            path(&[(3., 8.), (21., 8.)]);
            path(&[
                (6., 8.),
                (6., 14.),
                (10., 18.),
                (14., 18.),
                (18., 14.),
                (18., 8.),
            ]);
            path(&[(12., 18.), (12., 23.)]);
            if matches!(icon, LinkOff) {
                path(&[(2., 2.), (22., 22.)]);
            }
        }
        Copy => {
            rect(8., 8., 13., 13.);
            path(&[(5., 16.), (3., 16.), (3., 3.), (16., 3.), (16., 5.)]);
        }
        Next => path(&[(9., 5.), (16., 12.), (9., 19.)]),
        Down => path(&[(5., 9.), (12., 16.), (19., 9.)]),
        Check => path(&[(4., 12.), (10., 18.), (20., 6.)]),
        Close => {
            path(&[(5., 5.), (19., 19.)]);
            path(&[(19., 5.), (5., 19.)]);
        }
        Drum => {
            rect(2., 9., 20., 11.);
            path(&[(3., 10.), (8., 19.), (13., 10.), (17., 19.), (21., 10.)]);
            path(&[(1., 2.), (12., 7.)]);
            path(&[(14., 7.), (22., 1.)]);
        }
        Meter => {
            for (x, h) in [(3., 3.), (7.5, 7.), (12., 10.), (16.5, 5.), (21., 3.)] {
                path(&[(x, 12. - h), (x, 12. + h)]);
            }
        }
        List => {
            for y in [5., 12., 19.] {
                path(&[(3., y), (21., y)]);
            }
        }
        Notes => {
            rect(3., 3., 7., 7.);
            rect(14., 3., 7., 7.);
            rect(3., 14., 7., 7.);
            rect(14., 14., 7., 7.);
        }
        Trash => {
            path(&[(3., 6.), (21., 6.)]);
            path(&[(5., 6.), (7., 21.), (17., 21.), (19., 6.)]);
            path(&[(9., 3.), (15., 3.)]);
        }
        Tune => {
            for (x, y) in [(8., 6.), (16., 12.), (10., 18.)] {
                path(&[(2., y), (x - 2., y)]);
                circle(x, y, 2.);
                path(&[(x + 2., y), (22., y)]);
            }
        }
        Clock => {
            circle(12., 12., 9.5);
            path(&[(12., 6.), (12., 12.), (16., 15.)]);
        }
        Flag => {
            path(&[
                (5., 22.),
                (5., 3.),
                (12., 3.),
                (14., 5.),
                (21., 5.),
                (21., 15.),
                (14., 15.),
                (12., 13.),
                (5., 13.),
            ]);
        }
    }
}
