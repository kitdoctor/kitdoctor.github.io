// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;
impl Session {
    pub(super) fn draw_timeline(&mut self, ui: &mut Ui, an: &Analysis) {
        let compare = self.compare.as_ref().and_then(|r| r.as_ref().ok());
        let c = palette(ui);
        let pink = if c.dark {
            Color32::from_rgb(245, 121, 225)
        } else {
            Color32::from_rgb(171, 30, 153)
        };
        card(ui).show(ui,|ui|{
            ui.set_width(ui.available_width());
        // rows: chart lanes (if any) then notes
        let mut rows: Vec<(String, Option<u8>, Option<Color>)> = Vec::new();
        if let Some(c) = &compare {
            let mut cols: Vec<Color> = c.gem_times.iter().map(|g| g.1.color()).collect();
            cols.sort();
            cols.dedup();
            for col in cols {
                rows.push((format!("Chart {}", col.name()), None, Some(col)));
            }
        }
        let mut notes: Vec<u8> = an.stats.iter().map(|s| s.note).collect();
        notes.sort_by_key(|n| (drummap::info(*n).pad, *n));
        for n in &notes {
            rows.push((self.settings.label_of(*n), Some(*n), None));
        }
        let row_h = 24.0;
        let label_w = 166.0;
        let height = (rows.len() as f32 * row_h + 38.0).max(90.);
        let dur_s=(compare.map_or(an.duration_ms,|v|v.span_ms.1)/1000.) as f32+0.35;
        let first=compare.map_or(0.,|v|(v.span_ms.0/1000.) as f32);
        let plot_width=(ui.available_width()-label_w).max(1.);
        ui.horizontal_wrapped(|ui|{
            small(ui,"Zoom");
            ui.add(Slider::new(&mut self.timeline.zoom,5.0..=1500.0).logarithmic(true).suffix(" px/s"));
            small(ui,"Position");
            let end=(dur_s-plot_width/self.timeline.zoom).max(first);
            ui.add(Slider::new(&mut self.timeline.start,first..=end).suffix(" s"));
            if ui.button("Reset").clicked(){self.timeline=Timeline{show:true,start:first,..Default::default()};}
        });
        ui.horizontal_wrapped(|ui|{
            for (color,name) in [(c.ink,"Clean"),(c.amber,"Double"),(c.accent,"Zone double"),(pink,"Crosstalk"),(c.red,"Too soft"),(c.sub,"Unbound")]{
                let (r,_)=ui.allocate_exact_size(vec2(9.,9.),Sense::hover());
                ui.painter().circle_filled(r.center(),4.,color);
                small(ui,name);
            }
        });
        if compare.is_some_and(|v| !v.mistakes.is_empty()) {
            small(ui,"Purple rings mark possible mistakes. Hover over a stroke to check its timing.");
        }
        let (rect,resp)=ui.allocate_exact_size(vec2(ui.available_width(),height),Sense::click_and_drag());
        let resp=resp.on_hover_cursor(CursorIcon::Grab);
        if resp.dragged(){ui.ctx().set_cursor_icon(CursorIcon::Grabbing);}
        if let Some(pointer)=resp.hover_pos(){
            let scroll=ui.input_mut(|i|std::mem::take(&mut i.smooth_scroll_delta.y));
            if scroll!=0.0{
                let local=(pointer.x-rect.left()-label_w).max(0.);
                let old=self.timeline.zoom;
                self.timeline.zoom=(old*(scroll*0.003).exp()).clamp(5.,1500.);
                self.timeline.start+=local/old-local/self.timeline.zoom;
            }
        }
        let max_start=(dur_s-plot_width/self.timeline.zoom).max(first);
        self.timeline.start=(self.timeline.start-resp.drag_delta().x/self.timeline.zoom).clamp(first,max_start);
        let p=ui.painter_at(rect);
        p.rect_filled(rect,8,c.bg);
        let plot_x0=rect.left()+label_w;
        let x_of = |t_ms: f64| plot_x0 + ((t_ms as f32 / 1000.0) - self.timeline.start) * self.timeline.zoom;
        let y_of = |row: usize| rect.top() + 6.0 + row as f32 * row_h + row_h * 0.5;
        // grid seconds
        let step = if self.timeline.zoom > 300.0 { 0.25 } else if self.timeline.zoom > 60.0 { 1.0 } else if self.timeline.zoom>12.{ 5.0 }else{15.};
        let mut s = (self.timeline.start / step).floor() * step;
        for _ in 0..512 { if x_of(s as f64 * 1000.0)>=rect.right(){break;}
            let x = x_of(s as f64 * 1000.0);
            if x >= plot_x0 {
                p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom() - 14.0)], Stroke::new(1.0, c.rule));
                p.text(Pos2::new(x + 2.0, rect.bottom() - 2.0), Align2::LEFT_BOTTOM, format!("{:.2}s", s), FontId::monospace(10.0), c.sub);
            }
            s += step;
        }
        let mut hover: Option<(f32, String)> = None;
        let pointer = resp.hover_pos();
        let mut consider = |pos: Pos2, txt: String| {
            if let Some(pp) = pointer {
                let d = pos.distance(pp);
                if d < 8.0 && hover.as_ref().map(|h| d < h.0).unwrap_or(true) {
                    hover = Some((d, txt));
                }
            }
        };
        let left_ms=(self.timeline.start as f64-0.03)*1000.;
        let right_ms=left_ms+60.+1000.*(plot_width/self.timeline.zoom) as f64;
        let first_hit=an.hits.partition_point(|h|h.t_ms<left_ms);
        let last_hit=an.hits.partition_point(|h|h.t_ms<=right_ms);
        for (ri, (label, note, col)) in rows.iter().enumerate() {
            let y = y_of(ri);
            let lc = match (note, col) {
                (_, Some(lane)) => c.lane(*lane),
                (Some(n), _) => self.settings.lane_of(*n).map(|l| c.lane(l.color())).unwrap_or(c.sub),
                _ => c.sub,
            };
            p.with_clip_rect(rect.with_max_x(plot_x0-3.)).text(Pos2::new(rect.left() + 6.0, y), Align2::LEFT_CENTER, label, FontId::proportional(12.0), lc);
            p.line_segment([Pos2::new(plot_x0, y), Pos2::new(rect.right(), y)], Stroke::new(1.0, c.rule));
            if let (Some(c), Some(color)) = (&compare, col) {
                let start=c.gem_times.partition_point(|g|g.0<left_ms);
                for &(t,lane,hit) in c.gem_times[start..].iter().take_while(|g|g.0<=right_ms).filter(|g|g.1.color()==*color){
                    let x = x_of(t);
                    if x < plot_x0 - 5.0 || x > rect.right() + 5.0 {
                        continue;
                    }
                    let in_span = hit || t >= c.span_ms.0 && t <= c.span_ms.1;
                    let stroke_c = if !in_span { Color32::from_gray(70) } else if hit { Color32::from_rgb(90, 200, 110) } else { Color32::from_rgb(235, 60, 60) };
                    if lane.is_cymbal() {
                        p.circle_stroke(Pos2::new(x, y), 5.0, Stroke::new(2.0, stroke_c));
                    } else {
                        p.rect_stroke(Rect::from_center_size(Pos2::new(x, y), Vec2::splat(9.0)), 1.0, Stroke::new(2.0, stroke_c), egui::StrokeKind::Middle);
                    }
                    consider(Pos2::new(x, y), format!("{:.3}s chart {}{}", t / 1000.0, lane.name(), if !in_span { "" } else if hit { " - hit" } else { " - MISSED" }));
                }
            }
            if let Some(n) = note {
                for idx in first_hit..last_hit{
                    let h=&an.hits[idx];
                    if h.note!=*n{continue;}
                    let f=&an.flags[idx];
                    let x = x_of(h.t_ms);
                    if x < plot_x0 - 5.0 || x > rect.right() + 5.0 {
                        continue;
                    }
                    let mistake=compare.and_then(|v|v.mistake_at(idx));
                    let color=if mistake.is_some(){c.accent}else if f.iter().any(|x|matches!(x,Flag::Retrigger{..})){c.amber}
                    else if f.iter().any(|x|matches!(x,Flag::ZoneDouble{..})){c.accent}
                    else if f.iter().any(|x|matches!(x,Flag::Crosstalk{..})){pink}
                    else if f.contains(&Flag::Unbound){c.sub}
                    else if !f.is_empty(){c.red}else{c.ink};
                    let hh = 3.0 + 6.0 * h.vel as f32 / 127.0;
                    p.line_segment([Pos2::new(x, y - hh), Pos2::new(x, y + hh)], Stroke::new(2.5, color));
                    if mistake.is_some(){p.circle_stroke(pos2(x,y),7.,Stroke::new(1.5,c.accent));}
                    if !pointer.is_some_and(|pt|pt.distance(pos2(x,y))<8.){continue;}
                    let mut txt = format!("{:.3}s  {}  vel {}", h.t_ms / 1000.0, self.settings.label_of(h.note), h.vel);
                    if let Some(m)=mistake{txt+=&format!("\nPossible mistake · {}",m.describe(self.settings.window()));}
                    else if let Some(delta)=compare.and_then(|c|c.timing_ms[idx]){
                        txt+=&format!("\nMatched · {delta:+.1} ms from aligned note");
                    }
                    for fl in f {
                        txt += &match fl {
                            Flag::Retrigger { dt, .. } => format!("\nDOUBLE TRIGGER: {:.0} ms after previous", dt),
                            Flag::ZoneDouble { of, dt } => format!("\nZONE DOUBLE with {} ({:.0} ms)", self.settings.label_of(an.hits[*of].note), dt),
                            Flag::Crosstalk { from, dt } => format!("\nCROSSTALK from {} ({:.0} ms)", self.settings.label_of(an.hits[*from].note), dt),
                            Flag::BelowThreshold { thr } => format!("\nbelow game threshold {}", thr),
                            Flag::Unbound => "\nnot bound in game".to_string(),
                        };
                    }
                    consider(Pos2::new(x, y), txt);
                }
                for &(dn, t) in an.suspected_drops.iter().filter(|d| d.0 == *n) {
                    let _ = dn;
                    let x = x_of(t);
                    if x >= plot_x0 && x <= rect.right() {
                        p.circle_stroke(Pos2::new(x, y), 4.0, Stroke::new(1.5, Color32::from_rgb(240, 220, 80)));
                        consider(Pos2::new(x, y), format!("{:.3}s possible missing hit (gap in steady pattern)", t / 1000.0));
                    }
                }
            }
        }
        p.line_segment([Pos2::new(plot_x0, rect.top()), Pos2::new(plot_x0, rect.bottom())], Stroke::new(1.0, c.edge));
        if let Some((_,txt))=hover{resp.on_hover_text_at_pointer(txt);}
        small(ui,"Drag to pan or scroll to zoom. Hover for hit details. Taller marks mean stronger hits. Yellow rings mark possible gaps.");
        if compare.is_some_and(|v|!v.mistakes.is_empty()){small(ui,"Purple rings mark possible mistakes. Hover to see the expected lane or timing difference.");}
        if compare.is_some(){small(ui,"Chart rows show cymbals as circles and drums as squares. Green marks were matched, red marks were missed.");}
        });
    }
}
