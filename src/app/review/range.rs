// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Non-destructive trim controls. Only Apply or Auto triggers a new alignment.
use super::*;

impl Session {
    pub(super) fn song_range(&mut self, ui: &mut Ui) {
        let Some(rec) = &self.rec else { return };
        let end = rec.duration_ms();
        if end <= 0. {
            return;
        }
        let c = palette(ui);
        let comp = self.compare.as_ref().and_then(|r| r.as_ref().ok());
        let current = comp.map(|v| v.span_ms).or(self.cut).unwrap_or((0., end));
        let mut apply = false;
        let mut auto = false;
        let mut cancel = false;
        card(ui).inner_margin(Margin::symmetric(16,11)).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui|{
                let mode=if self.cut.is_some(){"Manual"}else{"Auto"};
                tag(ui,mode,c.accent);
                ui.label(RichText::new(format!("Song range   {:.2} – {:.2} s",current.0/1000.,current.1/1000.)).font(bold(14.)));
                if let Some(v)=comp {small(ui,format!("{} hits excluded",v.excluded_hits));}
                if self.editing_cut.is_none() && ui.button("Edit range").clicked(){self.editing_cut=Some(current);}
                if self.cut.is_some() && ui.link("Reset to auto").clicked(){auto=true;}
            });
            if let Some((from,to))=&mut self.editing_cut{
                small(ui,"Drag either edge or enter times in seconds. The saved recording stays intact.");
                let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),49.),Sense::hover());
                let plot=r.shrink2(vec2(8.,0.));
                let x=|ms:f64|plot.left()+(ms/end).clamp(0.,1.) as f32*plot.width();
                let p=ui.painter().clone();
                p.rect_filled(r,7,c.bg);
                let selection=Rect::from_x_y_ranges(x(*from)..=x(*to),r.y_range());
                p.rect_filled(selection,3,c.tint(c.accent));
                // Collapse dense hits into screen columns so very long recordings stay smooth.
                let mut columns=vec![0u8;plot.width().ceil() as usize+1];
                for e in rec.events.iter().filter(|e|e.kind==EvKind::NoteOn){
                    let i=(x(e.t_ms)-plot.left()) as usize;
                    columns[i]=columns[i].max(e.d2);
                }
                for (i,vel) in columns.iter().enumerate().filter(|(_,v)|**v>0){
                    let center=pos2(plot.left()+i as f32,r.center().y);
                    let h=2.+*vel as f32*0.14;
                    p.vline(center.x,center.y-h..=center.y+h,Stroke::new(1.5,if selection.contains(center){c.accent}else{c.sub}));
                }
                let grip=|name:&str,value:&mut f64,lower:f64,upper:f64|{
                    let center=pos2(x(*value),plot.center().y);
                    let target=Rect::from_center_size(center,vec2(16.,r.height()));
                    let response=ui.interact(target,ui.make_persistent_id(name),Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
                    if response.dragged(){
                        *value=(*value+response.drag_delta().x as f64/plot.width() as f64*end).clamp(lower,upper);
                    }
                    p.rect_filled(target.shrink2(vec2(2.,0.)),4,c.primary);
                    p.vline(center.x,center.y-6.0..=center.y+6.,Stroke::new(1.8,Color32::WHITE));
                };
                let gap=end.min(1.);
                grip("start",from,0.,(*to-gap).max(0.));
                grip("end",to,(*from+gap).min(end),end);
                ui.horizontal_wrapped(|ui|{
                    let mut start=*from/1000.;
                    let mut stop=*to/1000.;
                    small(ui,"Start");
                    if ui.add(DragValue::new(&mut start).speed(0.01).fixed_decimals(3).suffix(" s").range(0.0..=(*to-gap).max(0.)/1000.)).changed(){*from=start*1000.;}
                    small(ui,"End");
                    if ui.add(DragValue::new(&mut stop).speed(0.01).fixed_decimals(3).suffix(" s").range((*from+gap).min(end)/1000.0..=end/1000.)).changed(){*to=stop*1000.;}
                    apply=action(ui,Icon::Check,"Apply",Kind::Primary,*to>*from).clicked();
                    cancel=ui.button("Cancel").clicked();
                });
            }
        });
        if auto || apply {
            self.cut = if auto { None } else { self.editing_cut };
            self.compare_dirty = true;
        }
        if auto || apply || cancel {
            self.editing_cut = None;
        }
    }
}
