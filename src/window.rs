//! Fenêtre Windows : événements, affichage de l'image et réglages enregistrés.

use crate::app::App;
use crate::paint::Canvas;
use egui::{Event, ViewportBuilder, ViewportId, ViewportInfo};
use egui_winit::{WindowSettings, accesskit_winit};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows_sys::Win32::Graphics::Gdi;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::windows::{IconExtWindows, WindowExtWindows};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Icon, Window, WindowId};

/// Écart minimal entre deux images quand seule la souris bouge (250 images/s).
const MOVE_INTERVAL: Duration = Duration::from_millis(4);

pub type Settings = BTreeMap<String, String>;

/// Même fichier et même format que les versions précédentes.
fn settings_path() -> Option<PathBuf> {
    let appdata = PathBuf::from(std::env::var_os("APPDATA")?);
    let dir = appdata.join("rustcalc");
    if !dir.exists() {
        // Réglages de l'époque où l'application s'appelait Calcurust.
        let _ = std::fs::rename(appdata.join("calcurust"), &dir);
    }
    Some(dir.join("data\\app.ron"))
}

fn load_settings() -> Settings {
    settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| ron::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_settings(s: &Settings) -> Option<()> {
    let path = settings_path()?;
    let text = ron::ser::to_string_pretty(s, Default::default()).ok()?;
    std::fs::create_dir_all(path.parent()?).ok()?;
    std::fs::write(path, text).ok()
}

#[derive(Debug)]
enum Wake {
    /// Un autre fil d'exécution (mise à jour) demande une nouvelle image.
    Repaint,
    Accessibility(accesskit_winit::Event),
}

impl From<accesskit_winit::Event> for Wake {
    fn from(e: accesskit_winit::Event) -> Self {
        Self::Accessibility(e)
    }
}

struct Open {
    window: Window,
    egui: egui_winit::State,
    info: ViewportInfo,
    app: App,
    canvas: Canvas,
}

struct Host {
    ctx: egui::Context,
    proxy: EventLoopProxy<Wake>,
    settings: Settings,
    geometry: Option<egui_winit::WindowGeometry>,
    open: Option<Open>,
    last_frame: Instant,
    repaint_at: Option<Instant>,
}

pub fn run() -> Result<(), winit::error::EventLoopError> {
    let event_loop = EventLoop::<Wake>::with_user_event().build()?;
    let ctx = egui::Context::default();
    let (proxy, main) = (event_loop.create_proxy(), std::thread::current().id());
    ctx.set_request_repaint_callback(move |_| {
        // Les demandes faites pendant le dessin sont lues dans le résultat de l'image.
        if std::thread::current().id() != main {
            let _ = proxy.send_event(Wake::Repaint);
        }
    });
    let proxy = event_loop.create_proxy();
    event_loop.run_app(&mut Host {
        ctx,
        proxy,
        settings: load_settings(),
        geometry: None,
        open: None,
        last_frame: Instant::now(),
        repaint_at: None,
    })
}

impl Host {
    fn create(&mut self, event_loop: &ActiveEventLoop) -> Result<(), winit::error::OsError> {
        let mut builder = ViewportBuilder::default()
            .with_title("RustCalc")
            .with_inner_size([360.0, 600.0])
            .with_min_inner_size([320.0, 480.0])
            .with_drag_and_drop(false);
        let mut saved: Option<WindowSettings> = self.settings.get("window").and_then(|s| ron::from_str(s).ok());
        if let Some(s) = &mut saved {
            let screens = event_loop.available_monitors().map(|m| m.size().to_logical::<f32>(m.scale_factor()));
            let largest = screens.fold(egui::Vec2::ZERO, |a, s| a.max(egui::vec2(s.width, s.height)));
            s.clamp_size_to_sane_values(largest);
            s.clamp_position_to_monitors(1.0, event_loop);
            self.geometry = Some(s.normal_geometry());
            builder = s.initialize_viewport_builder(1.0, builder);
        }
        // Cachée jusqu'à la première image, et exigé par les lecteurs d'écran.
        let window = egui_winit::create_window(&self.ctx, event_loop, &builder.with_visible(false))?;
        if let Some(s) = saved {
            s.initialize_window(&window);
        }
        if let Ok(icon) = Icon::from_resource(1, None) {
            window.set_window_icon(Some(icon.clone()));
            window.set_taskbar_icon(Some(icon));
        }

        let mut egui = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            // Largeur de la texture des caractères : 1024 est le minimum d'egui.
            Some(1024),
        );
        egui.init_accesskit(event_loop, &window, self.proxy.clone());
        let app = App::new(&self.ctx, |k| self.settings.get(k).cloned());
        let mut info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &self.ctx, &window, true);
        self.open = Some(Open { window, egui, info, app, canvas: Canvas::default() });
        self.frame(event_loop);
        if let Some(o) = &self.open {
            o.window.set_visible(true);
            o.window.request_redraw();
        }
        Ok(())
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let Some(o) = &mut self.open else { return };
        let size = o.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return; // fenêtre réduite
        }
        // Une souris rapide demanderait jusqu'à 1000 images par seconde : on espace
        // ces images-là, jamais celles d'un clic ou d'une frappe.
        let events = &o.egui.egui_input().events;
        let next = self.last_frame + MOVE_INTERVAL;
        let only_moves = !events.is_empty()
            && events.iter().all(|e| matches!(e, Event::PointerMoved(_) | Event::MouseMoved(_)));
        if only_moves && Instant::now() < next {
            self.repaint_at = Some(self.repaint_at.map_or(next, |t| t.min(next)));
            return;
        }
        self.last_frame = Instant::now();
        self.repaint_at = None;

        egui_winit::update_viewport_info(&mut o.info, &self.ctx, &o.window, false);
        o.egui.egui_input_mut().viewports.insert(ViewportId::ROOT, o.info.clone());
        let input = o.egui.take_egui_input(&o.window);
        let mut out = self.ctx.run_ui(input, |ui| o.app.draw(ui));
        o.info.events.clear();
        o.egui.handle_platform_output_with_event_loop(&o.window, event_loop, out.platform_output);

        o.canvas.resize(size.width as usize, size.height as usize);
        o.canvas.update_textures(&out.textures_delta);
        out.textures_delta.clear();
        let scale = out.pixels_per_point;
        o.canvas.paint(&self.ctx.tessellate(out.shapes, scale), scale);
        present(&o.window, &o.canvas);

        if let Some(v) = out.viewport_output.remove(&ViewportId::ROOT) {
            egui_winit::process_viewport_commands(&self.ctx, &mut o.info, v.commands, &o.window, &mut Vec::new());
            self.repaint_at = Instant::now().checked_add(v.repaint_delay);
        }
        if o.info.close_requested() {
            event_loop.exit();
        } else if self.repaint_at.is_some_and(|t| t <= Instant::now()) {
            self.repaint_at = None;
            o.window.request_redraw();
        }
    }

    fn save(&mut self) {
        let Some(o) = &self.open else { return };
        let mut new = o.app.settings();
        if o.window.is_minimized() == Some(true) {
            // La taille d'une fenêtre réduite n'a pas de sens : on garde la précédente.
            new.extend(self.settings.get("window").map(|w| ("window".into(), w.clone())));
        } else {
            let s = WindowSettings::from_window(1.0, &o.window, self.geometry);
            self.geometry = Some(s.normal_geometry());
            new.extend(ron::to_string(&s).ok().map(|w| ("window".into(), w)));
        }
        if new != self.settings {
            save_settings(&new);
            self.settings = new;
        }
    }
}

impl ApplicationHandler<Wake> for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_none() && self.create(event_loop).is_err() {
            event_loop.exit();
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {
        if self.repaint_at.is_some_and(|t| t <= Instant::now()) {
            self.repaint_at = None;
            if let Some(o) = &self.open {
                o.window.request_redraw();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(self.repaint_at.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn user_event(&mut self, _: &ActiveEventLoop, wake: Wake) {
        let Some(o) = &mut self.open else { return };
        if let Wake::Accessibility(e) = wake {
            match e.window_event {
                accesskit_winit::WindowEvent::InitialTreeRequested => self.ctx.enable_accesskit(),
                accesskit_winit::WindowEvent::ActionRequested(r) => o.egui.on_accesskit_action_request(r),
                accesskit_winit::WindowEvent::AccessibilityDeactivated => self.ctx.disable_accesskit(),
            }
        }
        o.window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(o) = &mut self.open else { return };
        match event {
            WindowEvent::RedrawRequested => return self.frame(event_loop),
            WindowEvent::CloseRequested => return event_loop.exit(),
            _ => {}
        }
        if o.egui.on_window_event(&o.window, &event).repaint {
            if matches!(event, WindowEvent::MouseInput { .. } | WindowEvent::KeyboardInput { .. }) {
                // Windows ne rafraîchit une fenêtre qu'une fois tous ses messages lus :
                // un clic ou une frappe n'attend pas que la souris s'arrête.
                return self.frame(event_loop);
            }
            o.window.request_redraw();
        }
        match event {
            // Pendant un redimensionnement, l'image doit suivre la fenêtre sans attendre.
            WindowEvent::Resized(_) => {
                if !o.window.is_maximized() && o.window.is_minimized() != Some(true) {
                    self.geometry = Some(egui_winit::WindowGeometry::from_window(1.0, &o.window));
                }
                self.frame(event_loop);
            }
            // Windows peut fermer la session sans prévenir : on enregistre dès qu'on
            // passe à une autre fenêtre.
            WindowEvent::Focused(false) => self.save(),
            _ => {}
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.save();
    }
}

fn present(window: &Window, canvas: &Canvas) {
    let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else { return };
    let hwnd = handle.hwnd.get() as _;
    let (w, h) = (canvas.width as i32, canvas.height as i32);
    // SAFETY: `pixels` contient exactement w × h pixels de 32 bits, comme l'annonce
    // l'en-tête, et la fenêtre existe tant que `window` est emprunté.
    unsafe {
        let mut info: Gdi::BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = Gdi::BITMAPINFOHEADER {
            biSize: size_of::<Gdi::BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // ligne du haut en premier
            biPlanes: 1,
            biBitCount: 32,
            biCompression: Gdi::BI_RGB,
            ..std::mem::zeroed()
        };
        let dc = Gdi::GetDC(hwnd);
        let bits = canvas.pixels.as_ptr().cast();
        Gdi::SetDIBitsToDevice(dc, 0, 0, w as u32, h as u32, 0, 0, 0, h as u32, bits, &info, Gdi::DIB_RGB_COLORS);
        Gdi::ReleaseDC(hwnd, dc);
    }
}
