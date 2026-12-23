// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! The browser has one ephemeral demo session and no desktop app instance.
use super::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = kitDoctorEvent)]
    fn demo_event(event: &str);
}

struct Demo {
    session: Session,
    ready: bool,
}

impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let s = &mut self.session;
        let before = (s.settings.dark_mode, s.settings.reduce_motion);
        s.update_monitor(&ctx);
        s.shell(ui);
        if s.finish_frame(&ctx, before).1 {
            demo_event("exit");
        } else if !self.ready {
            if ctx.cumulative_frame_nr() >= 4 && !ctx.will_discard() {
                self.ready = true;
                demo_event("ready");
            } else {
                ctx.request_repaint();
            }
        }
    }
}

#[wasm_bindgen]
pub struct BrowserDemo(eframe::WebRunner);

#[wasm_bindgen]
impl BrowserDemo {
    pub fn failed(&self) -> bool {
        self.0.has_panicked()
    }
    pub fn destroy(&self) {
        self.0.destroy()
    }
}

#[wasm_bindgen]
pub async fn start_demo(
    canvas: web_sys::HtmlCanvasElement,
    reduce_motion: bool,
    view: &str,
) -> Result<BrowserDemo, JsValue> {
    let tab = match view {
        "review" => Tab::Results,
        "compare" => Tab::Song,
        _ => Tab::Live,
    };
    let runner = eframe::WebRunner::new();
    runner
        .start(
            canvas,
            eframe::WebOptions {
                max_fps: Some(60),
                ..Default::default()
            },
            Box::new(move |cc| {
                cc.egui_ctx.set_fonts(fonts());
                style(&cc.egui_ctx, true, reduce_motion);
                let settings = Settings {
                    dark_mode: true,
                    reduce_motion,
                    ..Default::default()
                };
                let mut session = Session::demo(&settings);
                session.tab = tab;
                Ok(Box::new(Demo {
                    session,
                    ready: false,
                }))
            }),
        )
        .await?;
    Ok(BrowserDemo(runner))
}
