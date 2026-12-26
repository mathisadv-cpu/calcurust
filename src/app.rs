//! Interface : modes, clavier, historique, mémoire et réglages.

use crate::convert::{self, CATEGORIES};
use crate::engine::{Arith, CalcError, Engine, Op};
use crate::programmer::{Base, Int};
use crate::real::{Angle, Real, Trig, int};
use crate::theme::{self, Key, Kind, cell, icon, palette};
use crate::update::{State, Updater};
use chrono::{Datelike, Local, NaiveDate};
use std::time::{Duration, Instant};
use eframe::egui::{
    self, Align2, CentralPanel, ComboBox, DragValue, Event, FontId, Frame, Margin, Modifiers, Rect, ScrollArea,
    Sense, ThemePreference, Ui, UiBuilder, ViewportCommand, WindowLevel, pos2, vec2,
};

/// Écart minimal entre deux images quand seule la souris bouge (250 images/s).
const MOVE_INTERVAL: Duration = Duration::from_millis(4);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Standard,
    Scientific,
    Programmer,
    Dates,
    Convert(usize),
}

impl Mode {
    fn all() -> impl Iterator<Item = Mode> {
        [Mode::Standard, Mode::Scientific, Mode::Programmer, Mode::Dates]
            .into_iter()
            .chain((0..CATEGORIES.len()).map(Mode::Convert))
    }

    fn name(self) -> &'static str {
        match self {
            Mode::Standard => "Standard",
            Mode::Scientific => "Scientifique",
            Mode::Programmer => "Programmeur",
            Mode::Dates => "Calcul de dates",
            Mode::Convert(i) => CATEGORIES[i].name,
        }
    }

    fn has_engine(self) -> bool {
        matches!(self, Mode::Standard | Mode::Scientific | Mode::Programmer)
    }
}

/// Fonctions à un opérande du mode réel.
#[derive(Clone, Copy, PartialEq)]
enum Fun {
    Square,
    Cube,
    Sqrt,
    Cbrt,
    Inv,
    Abs,
    Exp10,
    Exp2,
    ExpE,
    Log,
    Ln,
    Fact,
    Floor,
    Ceil,
    Trig(Trig),
}

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Digit(char),
    Point,
    Exp,
    Op(Op),
    Eq,
    Neg,
    Pct,
    Back,
    Clear,
    ClearEntry,
    Open,
    Close,
    Fun(Fun),
    Pi,
    E,
    Rand,
    Second,
    Swap,
    Hyp,
    Angle,
    ForceExp,
    Not,
    RotL,
    RotR,
    MemClear,
    MemRecall,
    MemAdd,
    MemSub,
    MemStore,
}

#[derive(Clone, Copy, PartialEq)]
enum SideTab {
    History,
    Memory,
}

pub struct App {
    mode: Mode,
    real: Engine<Real>,
    int: Engine<Int>,
    second: bool,
    hyp: bool,
    bits_open: bool,
    menu_open: bool,
    side_open: bool,
    side_tab: SideTab,
    on_top: bool,
    theme: ThemePreference,
    auto_update: bool,
    updater: Updater,
    conv_input: String,
    /// La prochaine frappe remplace la valeur affichée au lieu de la compléter.
    conv_fresh: bool,
    conv_units: Vec<(usize, usize)>,
    date_a: NaiveDate,
    date_b: NaiveDate,
    date_shift: bool,
    date_add: bool,
    date_delta: (u32, u32, u32),
    last_frame: Instant,
    /// Une action a eu lieu depuis le début du dessin.
    changed: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let app = Self::build(&cc.egui_ctx, |k| cc.storage.and_then(|s| s.get_string(k)));
        if app.auto_update && !cfg!(debug_assertions) {
            app.check_updates(&cc.egui_ctx);
        }
        app
    }

    fn build(ctx: &egui::Context, get: impl Fn(&str) -> Option<String>) -> Self {
        theme::setup(ctx);
        let mode = get("mode")
            .and_then(|n| Mode::all().find(|m| m.name() == n))
            .unwrap_or(Mode::Standard);
        let theme = match get("theme").as_deref() {
            Some("light") => ThemePreference::Light,
            Some("dark") => ThemePreference::Dark,
            _ => ThemePreference::System,
        };
        ctx.set_theme(theme);
        let today = Local::now().date_naive();
        let mut app = Self {
            mode,
            real: Engine::new(Real::new(), true),
            int: Engine::new(Int::new(), false),
            second: false,
            hyp: false,
            bits_open: false,
            menu_open: false,
            side_open: false,
            side_tab: SideTab::History,
            on_top: false,
            theme,
            auto_update: get("auto_update").as_deref() != Some("false"),
            updater: Updater::new(),
            conv_input: "1".into(),
            conv_fresh: true,
            conv_units: CATEGORIES.iter().map(|c| c.default).collect(),
            date_a: today,
            date_b: today,
            date_shift: false,
            date_add: true,
            date_delta: (0, 0, 0),
            last_frame: Instant::now(),
            changed: false,
        };
        app.set_mode(mode);
        app
    }

    fn check_updates(&self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        self.updater.start(move || ctx.request_repaint());
    }

    fn set_mode(&mut self, mode: Mode) {
        if matches!(mode, Mode::Standard | Mode::Scientific) {
            let standard = mode == Mode::Standard;
            self.real.immediate = standard;
            self.real.arith.digits = if standard { 16 } else { 32 };
            self.real.arith.force_exp &= !standard;
            self.real.reset_keep_value();
        }
        if matches!(mode, Mode::Convert(_)) {
            self.conv_input = "1".into();
            self.conv_fresh = true;
        }
        self.mode = mode;
        self.menu_open = false;
    }

    // --- Actions ---

    fn act(&mut self, a: Act) {
        self.changed = true;
        match self.mode {
            Mode::Programmer => self.act_int(a),
            Mode::Convert(_) => self.act_convert(a),
            Mode::Standard | Mode::Scientific => self.act_real(a),
            Mode::Dates => {}
        }
    }

    fn act_real(&mut self, a: Act) {
        let e = &mut self.real;
        if act_common(e, a) {
            return;
        }
        match a {
            Act::Digit(c) if c.is_ascii_digit() => e.digit(c),
            Act::Point => e.decimal_point(),
            Act::Exp => e.exponent(),
            Act::Pct => e.percent(),
            Act::Pi => {
                let v = e.arith.pi();
                e.set_value(v, Some("π"));
            }
            Act::E => {
                let v = e.arith.e();
                e.set_value(v, Some("e"));
            }
            Act::Rand => {
                let v = astro_float::BigFloat::from_f64(random(), 256);
                e.set_value(v, None);
            }
            Act::Second => self.second = !self.second,
            Act::Hyp => self.hyp = !self.hyp,
            Act::ForceExp => e.arith.force_exp = !e.arith.force_exp,
            Act::Angle => {
                e.arith.angle = match e.arith.angle {
                    Angle::Deg => Angle::Rad,
                    Angle::Rad => Angle::Grad,
                    Angle::Grad => Angle::Deg,
                }
            }
            Act::Fun(f) => self.fun(f),
            _ => {}
        }
    }

    fn fun(&mut self, f: Fun) {
        let e = &mut self.real;
        let (inv, hyp) = (self.second, self.hyp);
        match f {
            Fun::Square => e.unary("sqr", |a, v| a.pow(v, &int(2))),
            Fun::Cube => e.unary("cube", |a, v| a.pow(v, &int(3))),
            Fun::Sqrt => e.unary("√", Real::sqrt),
            Fun::Cbrt => e.unary("∛", |a, v| a.root(v, &int(3))),
            Fun::Inv => e.unary("1/", |a, v| {
                if v.is_zero() { Err(CalcError::DivisionByZero) } else { a.div(&int(1), v) }
            }),
            Fun::Abs => e.unary("abs", |_, v| Ok(v.abs())),
            Fun::Exp10 => e.unary("10^", |a, v| a.pow(&int(10), v)),
            Fun::Exp2 => e.unary("2^", |a, v| a.pow(&int(2), v)),
            Fun::ExpE => e.unary("e^", Real::exp),
            Fun::Log => e.unary("log", Real::log10),
            Fun::Ln => e.unary("ln", Real::ln),
            Fun::Fact => e.unary("fact", Real::factorial),
            Fun::Floor => e.unary("floor", |a, v| Ok(a.floor(v))),
            Fun::Ceil => e.unary("ceil", |a, v| Ok(a.ceil(v))),
            Fun::Trig(t) => {
                let name = trig_name(t, inv, hyp);
                e.unary(name, |a, v| match (inv, hyp) {
                    (false, false) => a.trig(t, v),
                    (true, false) => a.arc(t, v),
                    (false, true) => a.hyp(t, v),
                    (true, true) => a.arc_hyp(t, v),
                });
            }
        }
    }

    fn act_int(&mut self, a: Act) {
        let e = &mut self.int;
        if act_common(e, a) {
            return;
        }
        match a {
            Act::Digit(c) if c.is_digit(e.arith.base as u32) => e.digit(c.to_ascii_uppercase()),
            Act::Not => e.unary("NOT", |a, v| Ok(a.not(*v))),
            Act::RotL => e.unary("RoL", |a, v| Ok(a.rotate(*v, true))),
            Act::RotR => e.unary("RoR", |a, v| Ok(a.rotate(*v, false))),
            _ => {}
        }
    }

    fn act_convert(&mut self, a: Act) {
        if let (Act::Swap, Mode::Convert(i)) = (a, self.mode) {
            let (from, to) = self.conv_units[i];
            self.conv_units[i] = (to, from);
            return;
        }
        let s = &mut self.conv_input;
        if std::mem::take(&mut self.conv_fresh) && matches!(a, Act::Digit(_) | Act::Point) {
            *s = "0".into();
        }
        match a {
            Act::Digit(c) if c.is_ascii_digit() => {
                if s.chars().filter(char::is_ascii_digit).count() < 15 {
                    if s == "0" {
                        s.clear();
                    }
                    s.push(c);
                }
            }
            Act::Point if !s.contains('.') => s.push('.'),
            Act::Neg | Act::Op(Op::Sub) => match s.strip_prefix('-') {
                Some(r) => *s = r.into(),
                None => s.insert(0, '-'),
            },
            Act::Back => {
                s.pop();
                if s.is_empty() || s == "-" {
                    *s = "0".into();
                }
            }
            Act::Clear | Act::ClearEntry => *s = "0".into(),
            _ => {}
        }
    }

    // --- Clavier ---

    fn keyboard(&mut self, ctx: &egui::Context) {
        let focused = ctx.memory(|m| m.focused().is_some());
        for ev in ctx.input(|i| i.events.clone()) {
            match ev {
                Event::Key { key: egui::Key::Escape, pressed: true, .. } if self.menu_open => {
                    self.menu_open = false;
                }
                Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
                    self.key(key, physical_key, modifiers, focused);
                }
                Event::Text(t) if !self.menu_open => t.chars().for_each(|c| self.char(c)),
                Event::Paste(t) if !self.menu_open => self.paste(&t),
                Event::Copy | Event::Cut if !self.menu_open => self.copy(ctx),
                _ => {}
            }
        }
    }

    fn key(&mut self, key: egui::Key, physical: Option<egui::Key>, m: Modifiers, focused: bool) {
        use egui::Key as K;
        if m.alt && !m.ctrl {
            // Touche physique : fonctionne aussi en AZERTY, où 1 se tape avec Maj.
            match physical.unwrap_or(key) {
                K::Num1 => self.set_mode(Mode::Standard),
                K::Num2 => self.set_mode(Mode::Scientific),
                K::Num3 => self.set_mode(Mode::Programmer),
                K::Num4 => self.set_mode(Mode::Dates),
                _ => {}
            }
            return;
        }
        if m.ctrl && !m.alt {
            match key {
                K::H => self.side_open = !self.side_open,
                K::M => self.act(Act::MemStore),
                K::R => self.act(Act::MemRecall),
                K::P => self.act(Act::MemAdd),
                K::Q => self.act(Act::MemSub),
                K::L => self.act(Act::MemClear),
                _ => {}
            }
            return;
        }
        if self.menu_open {
            return;
        }
        match key {
            // Une touche sélectionnée avec Tab reçoit déjà Entrée.
            K::Enter if !focused => self.act(Act::Eq),
            K::Backspace => self.act(Act::Back),
            K::Delete => self.act(Act::ClearEntry),
            K::Escape => self.act(Act::Clear),
            K::F9 => self.act(Act::Neg),
            _ => {}
        }
    }

    fn char(&mut self, c: char) {
        let programmer = self.mode == Mode::Programmer;
        let scientific = self.mode == Mode::Scientific;
        let act = match c {
            '0'..='9' => Act::Digit(c),
            'a'..='f' | 'A'..='F' if programmer => Act::Digit(c),
            '.' | ',' => Act::Point,
            '+' => Act::Op(Op::Add),
            '-' | '−' => Act::Op(Op::Sub),
            '*' | '×' => Act::Op(Op::Mul),
            '/' | '÷' | ':' => Act::Op(Op::Div),
            '=' => Act::Eq,
            '%' if programmer => Act::Op(Op::Mod),
            '%' => Act::Pct,
            '(' if self.mode != Mode::Standard => Act::Open,
            ')' if self.mode != Mode::Standard => Act::Close,
            '&' if programmer => Act::Op(Op::And),
            '|' if programmer => Act::Op(Op::Or),
            '^' if programmer => Act::Op(Op::Xor),
            '~' if programmer => Act::Not,
            '<' if programmer => Act::Op(Op::Shl),
            '>' if programmer => Act::Op(Op::Shr),
            '^' if scientific => Act::Op(Op::Pow),
            '!' if scientific => Act::Fun(Fun::Fact),
            'p' if scientific => Act::Pi,
            'e' if scientific => Act::Exp,
            's' if scientific => Act::Fun(Fun::Trig(Trig::Sin)),
            'o' if scientific => Act::Fun(Fun::Trig(Trig::Cos)),
            't' if scientific => Act::Fun(Fun::Trig(Trig::Tan)),
            'l' if scientific => Act::Fun(Fun::Log),
            'n' if scientific => Act::Fun(Fun::Ln),
            '@' | '²' | 'r' | 'q' if !programmer => Act::Fun(match c {
                '@' => Fun::Sqrt,
                'r' => Fun::Inv,
                _ => Fun::Square,
            }),
            _ => return,
        };
        self.act(act);
    }

    fn paste(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_whitespace()).take(500).collect();
        // Si les deux séparateurs sont présents, le dernier est le séparateur décimal.
        let thousands = match (text.rfind(','), text.rfind('.')) {
            (Some(c), Some(p)) => Some(if c > p { '.' } else { ',' }),
            _ => None,
        };
        let text: String = text.chars().filter(|&c| Some(c) != thousands).collect();
        // Notation scientifique « 1,5e-7 » et nombre négatif seul.
        let number = text.replace(',', ".").replace('−', "-");
        if self.mode != Mode::Programmer && number.parse::<f64>().is_ok_and(f64::is_finite) {
            if let Mode::Convert(_) = self.mode {
                if !number.contains(['e', 'E']) && number.len() <= 17 {
                    self.conv_input = number;
                    self.conv_fresh = true;
                }
            } else if let Some(v) = self.real.arith.parse(&number.to_lowercase()) {
                self.real.set_value(v, None);
            }
            return;
        }
        text.chars().for_each(|c| self.char(c));
    }

    fn copy(&mut self, ctx: &egui::Context) {
        let text = match self.mode {
            Mode::Programmer => self.int.display(),
            Mode::Convert(i) => self.converted(i),
            Mode::Dates => return,
            _ => self.real.display(),
        };
        ctx.copy_text(text.replace('\u{a0}', ""));
    }

    // --- Affichage ---

    fn header(&mut self, ui: &mut Ui, r: Rect) {
        let p = palette(ui.ctx());
        let s = r.height();
        let button = |i: usize| Rect::from_min_size(pos2(r.right() - s * (i + 1) as f32, r.top()), vec2(s, s));
        let menu = Rect::from_min_size(r.min, vec2(s, s));
        if Key::new(icon::MENU, "Menu", Kind::Flat, 16.0).selected(self.menu_open).show(ui, menu) {
            self.menu_open = !self.menu_open;
        }
        let title = if self.menu_open { "Menu" } else { self.mode.name() };
        ui.painter().text(
            pos2(menu.right() + 8.0, r.center().y),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(20.0),
            p.text,
        );
        let pin = if self.on_top { icon::PINNED } else { icon::PIN };
        if Key::new(pin, "Garder au premier plan", Kind::Flat, 15.0).selected(self.on_top).show(ui, button(0)) {
            self.on_top = !self.on_top;
            let level = if self.on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
            ui.ctx().send_viewport_cmd(ViewportCommand::WindowLevel(level));
        }
        if self.mode.has_engine()
            && !self.menu_open
            && Key::new(icon::HISTORY, "Historique et mémoire (Ctrl+H)", Kind::Flat, 15.0)
                .selected(self.side_open)
                .show(ui, button(1))
        {
            self.side_open = !self.side_open;
        }
    }

    fn menu(&mut self, ui: &mut Ui) {
        let p = palette(ui.ctx());
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for m in Mode::all() {
                if m == Mode::Standard {
                    ui.weak("Calculatrice");
                } else if m == Mode::Convert(0) {
                    ui.add_space(8.0);
                    ui.weak("Convertisseur");
                }
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 34.0), Sense::hover());
                if Key::new(m.name(), "", Kind::Func, 15.0).selected(m == self.mode).show(ui, r) {
                    self.set_mode(m);
                }
            }
            ui.add_space(12.0);
            ui.weak("Thème");
            ui.horizontal(|ui| {
                for (t, n) in [
                    (ThemePreference::System, "Système"),
                    (ThemePreference::Light, "Clair"),
                    (ThemePreference::Dark, "Sombre"),
                ] {
                    if ui.selectable_label(self.theme == t, n).clicked() {
                        self.theme = t;
                        ui.ctx().set_theme(t);
                    }
                }
            });
            ui.add_space(12.0);
            ui.weak("Mises à jour");
            ui.checkbox(&mut self.auto_update, "Mettre à jour automatiquement");
            let state = self.updater.state();
            let busy = matches!(state, State::Checking | State::Downloading(_) | State::Ready(_));
            if ui.add_enabled(!busy, egui::Button::new("Rechercher maintenant")).clicked() {
                self.check_updates(ui.ctx());
            }
            let status = match state {
                State::Idle => String::new(),
                State::Checking => "Recherche en cours…".into(),
                State::UpToDate => "Calcurust est à jour.".into(),
                State::Downloading(v) => format!("Téléchargement de la version {v}…"),
                State::Ready(v) => format!("Version {v} installée, redémarrez pour l'utiliser."),
                State::Failed(e) => format!("Échec : {e}."),
            };
            ui.colored_label(p.dim, status);
            ui.horizontal(|ui| {
                ui.colored_label(p.dim, concat!("Calcurust ", env!("CARGO_PKG_VERSION")));
                ui.hyperlink_to("GitHub", format!("https://github.com/{}", crate::update::REPO));
            });
        });
    }

    fn update_banner(&self, ui: &mut Ui, r: Rect, version: &str) {
        let label = format!("Version {version} installée · Redémarrer");
        if Key::new(&label, "", Kind::Accent, 14.0).show(ui, r)
            && let Ok(exe) = std::env::current_exe()
            && std::process::Command::new(exe).spawn().is_ok()
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn calculator(&mut self, ui: &mut Ui, mut r: Rect) {
        // Fenêtre large : l'historique s'affiche à côté du clavier.
        let wide = r.width() >= 620.0;
        if wide {
            let side = r.split_off_right(280.0);
            self.side(ui, side.shrink2(vec2(8.0, 0.0)));
        }
        let programmer = self.mode == Mode::Programmer;
        let display = r.split_off_top((r.height() * 0.2).clamp(84.0, 170.0));
        let (expr, value, error, parens) = if programmer {
            (self.int.expression(), self.int.display(), self.int.error(), self.int.open_parens())
        } else {
            (self.real.expression(), self.real.display(), self.real.error(), self.real.open_parens())
        };
        draw_display(ui, display, &expr, &value, error.is_some());
        if programmer {
            let rows = r.split_off_top(100.0);
            self.bases(ui, rows);
        }
        let mem = r.split_off_top(32.0);
        self.memory_row(ui, mem);
        if self.side_open && !wide {
            self.side(ui, r);
        } else if programmer {
            self.programmer_keys(ui, r, parens);
        } else if self.mode == Mode::Scientific {
            self.scientific_keys(ui, r, parens);
        } else {
            self.standard_keys(ui, r);
        }
    }

    fn memory_row(&mut self, ui: &mut Ui, r: Rect) {
        let has = if self.mode == Mode::Programmer {
            !self.int.memory.is_empty()
        } else {
            !self.real.memory.is_empty()
        };
        let items = [
            ("MC", "Effacer la mémoire (Ctrl+L)", Act::MemClear, has),
            ("MR", "Rappeler la mémoire (Ctrl+R)", Act::MemRecall, has),
            ("M+", "Ajouter à la mémoire (Ctrl+P)", Act::MemAdd, true),
            ("M−", "Soustraire de la mémoire (Ctrl+Q)", Act::MemSub, true),
            ("MS", "Stocker en mémoire (Ctrl+M)", Act::MemStore, true),
        ];
        for (i, (l, n, a, on)) in items.into_iter().enumerate() {
            if Key::new(l, n, Kind::Flat, 13.0).enabled(on).show(ui, cell(r, 5, 1, i, 0)) {
                self.act(a);
            }
        }
    }

    fn grid(&mut self, ui: &mut Ui, r: Rect, rows: &[&[K]]) {
        let cols = rows[0].len();
        let h = r.height() / rows.len() as f32;
        for (y, row) in rows.iter().enumerate() {
            for (x, k) in row.iter().enumerate() {
                let size = (h * 0.42).clamp(12.0, 24.0) * k.scale;
                let key = Key::new(k.label, k.name, k.kind, size).enabled(k.enabled).selected(k.selected);
                if key.show(ui, cell(r, cols, rows.len(), x, y)) {
                    self.act(k.act);
                }
            }
        }
    }

    fn standard_keys(&mut self, ui: &mut Ui, r: Rect) {
        self.grid(
            ui,
            r,
            &[
                &[
                    f("%", "Pourcentage", Act::Pct),
                    f("CE", "Effacer l'entrée (Suppr)", Act::ClearEntry),
                    f("C", "Tout effacer (Échap)", Act::Clear),
                    f(icon::BACKSPACE, "Retour arrière", Act::Back),
                ],
                &[
                    f("1/x", "Inverse", Act::Fun(Fun::Inv)),
                    f("x²", "Carré", Act::Fun(Fun::Square)),
                    f("√x", "Racine carrée", Act::Fun(Fun::Sqrt)),
                    op(Op::Div, "Diviser"),
                ],
                &[d('7'), d('8'), d('9'), op(Op::Mul, "Multiplier")],
                &[d('4'), d('5'), d('6'), op(Op::Sub, "Soustraire")],
                &[d('1'), d('2'), d('3'), op(Op::Add, "Additionner")],
                &[NEG, d('0'), POINT, EQ],
            ],
        );
    }

    fn scientific_keys(&mut self, ui: &mut Ui, r: Rect, parens: usize) {
        let (inv, hyp) = (self.second, self.hyp);
        let angle = match self.real.arith.angle {
            Angle::Deg => "DEG",
            Angle::Rad => "RAD",
            Angle::Grad => "GRAD",
        };
        let trig = |t| f(trig_name(t, inv, hyp), "", Act::Fun(Fun::Trig(t)));
        fn pick<'a>(inv: bool, a: K<'a>, b: K<'a>) -> K<'a> {
            if inv { b } else { a }
        }
        let open = if parens > 0 { format!("( {parens}") } else { "(".into() };
        self.grid(
            ui,
            r,
            &[
                &[
                    f(angle, "Unité d'angle", Act::Angle),
                    f("2nd", "Fonctions inverses", Act::Second).on(inv),
                    f("hyp", "Fonctions hyperboliques", Act::Hyp).on(hyp),
                    f("F-E", "Notation scientifique", Act::ForceExp).on(self.real.arith.force_exp),
                    f("rand", "Nombre aléatoire entre 0 et 1", Act::Rand),
                ],
                &[
                    trig(Trig::Sin),
                    trig(Trig::Cos),
                    trig(Trig::Tan),
                    f("π", "Pi", Act::Pi),
                    f("e", "Nombre d'Euler", Act::E),
                ],
                &[
                    f("floor", "Arrondi inférieur", Act::Fun(Fun::Floor)),
                    f("ceil", "Arrondi supérieur", Act::Fun(Fun::Ceil)),
                    f("CE", "Effacer l'entrée (Suppr)", Act::ClearEntry),
                    f("C", "Tout effacer (Échap)", Act::Clear),
                    f(icon::BACKSPACE, "Retour arrière", Act::Back),
                ],
                &[
                    pick(
                        inv,f("x²", "Carré", Act::Fun(Fun::Square)), f("x³", "Cube", Act::Fun(Fun::Cube))),
                    f("1/x", "Inverse", Act::Fun(Fun::Inv)),
                    f("|x|", "Valeur absolue", Act::Fun(Fun::Abs)),
                    f("exp", "Saisir un exposant (puissance de 10)", Act::Exp),
                    f("mod", "Modulo", Act::Op(Op::Mod)),
                ],
                &[
                    pick(
                        inv,
                        f("√x", "Racine carrée", Act::Fun(Fun::Sqrt)),
                        f("∛x", "Racine cubique", Act::Fun(Fun::Cbrt)),
                    ),
                    f(&open, "Ouvrir une parenthèse", Act::Open),
                    f(")", "Fermer la parenthèse", Act::Close),
                    f("n!", "Factorielle", Act::Fun(Fun::Fact)),
                    op(Op::Div, "Diviser"),
                ],
                &[
                    pick(
                        inv,
                        f("xʸ", "x puissance y", Act::Op(Op::Pow)),
                        f("ʸ√x", "Racine y-ième de x", Act::Op(Op::Root)),
                    ),
                    d('7'),
                    d('8'),
                    d('9'),
                    op(Op::Mul, "Multiplier"),
                ],
                &[
                    pick(
                        inv,
                        f("10ˣ", "10 puissance x", Act::Fun(Fun::Exp10)),
                        f("2ˣ", "2 puissance x", Act::Fun(Fun::Exp2)),
                    ),
                    d('4'),
                    d('5'),
                    d('6'),
                    op(Op::Sub, "Soustraire"),
                ],
                &[
                    pick(
                        inv,
                        f("log", "Logarithme décimal", Act::Fun(Fun::Log)),
                        f("logᵧx", "Logarithme de x en base y", Act::Op(Op::LogBase)),
                    ),
                    d('1'),
                    d('2'),
                    d('3'),
                    op(Op::Add, "Additionner"),
                ],
                &[
                    pick(
                        inv,
                        f("ln", "Logarithme népérien", Act::Fun(Fun::Ln)),
                        f("eˣ", "e puissance x", Act::Fun(Fun::ExpE)),
                    ),
                    NEG,
                    d('0'),
                    POINT,
                    EQ,
                ],
            ],
        );
    }

    fn bases(&mut self, ui: &mut Ui, r: Rect) {
        let p = palette(ui.ctx());
        let v = *self.int.value();
        for (i, b) in Base::ALL.into_iter().enumerate() {
            let row = cell(r, 1, 4, 0, i);
            let selected = self.int.arith.base == b;
            let text = self.int.arith.format_in(v, b);
            if Key::new("", b.name(), Kind::Flat, 13.0).show(ui, row) {
                self.int.commit_input();
                self.int.arith.base = b;
            }
            let color = if selected { p.accent } else { p.dim };
            let mid = row.center().y;
            let painter = ui.painter();
            painter.text(pos2(row.left() + 8.0, mid), Align2::LEFT_CENTER, b.name(), FontId::proportional(13.0), color);
            let font = fit(ui, &text, 14.0, row.width() - 60.0);
            painter.text(pos2(row.left() + 52.0, mid), Align2::LEFT_CENTER, text, font, p.text);
        }
    }

    fn programmer_keys(&mut self, ui: &mut Ui, mut r: Rect, parens: usize) {
        let top = r.split_off_top(r.height() / 8.0);
        let word = self.int.arith.word_name();
        if Key::new(word, "Taille de mot", Kind::Func, 14.0).show(ui, cell(top, 2, 1, 0, 0)) {
            let bits = if self.int.arith.bits == 8 { 64 } else { self.int.arith.bits / 2 };
            self.int.arith.bits = bits;
            let a = Int { base: Base::Dec, bits };
            self.int.map_values(|v| a.wrap(*v));
        }
        if Key::new("Bits", "Basculer les bits un par un", Kind::Func, 14.0)
            .selected(self.bits_open)
            .show(ui, cell(top, 2, 1, 1, 0))
        {
            self.bits_open = !self.bits_open;
        }
        if self.bits_open {
            return self.bit_grid(ui, r);
        }
        let logic = r.split_off_top(r.height() / 7.0);
        self.grid(
            ui,
            logic,
            &[&[
                f("AND", "ET", Act::Op(Op::And)).small(),
                f("OR", "OU", Act::Op(Op::Or)).small(),
                f("XOR", "OU exclusif", Act::Op(Op::Xor)).small(),
                f("NOT", "NON", Act::Not).small(),
                f("NAND", "NON-ET", Act::Op(Op::Nand)).small(),
                f("NOR", "NON-OU", Act::Op(Op::Nor)).small(),
                f("RoL", "Rotation à gauche", Act::RotL).small(),
                f("RoR", "Rotation à droite", Act::RotR).small(),
            ]],
        );
        let base = self.int.arith.base as u32;
        let d = |c: char| d(c).enable(c.is_digit(base));
        let open = if parens > 0 { format!("( {parens}") } else { "(".into() };
        self.grid(
            ui,
            r,
            &[
                &[
                    d('A'),
                    f("<<", "Décalage à gauche", Act::Op(Op::Shl)),
                    f(">>", "Décalage à droite", Act::Op(Op::Shr)),
                    if self.int.has_entry() {
                        f("CE", "Effacer l'entrée (Suppr)", Act::ClearEntry)
                    } else {
                        f("C", "Tout effacer (Échap)", Act::Clear)
                    },
                    f(icon::BACKSPACE, "Retour arrière", Act::Back),
                ],
                &[
                    d('B'),
                    f(&open, "Ouvrir une parenthèse", Act::Open),
                    f(")", "Fermer la parenthèse", Act::Close),
                    f("mod", "Modulo", Act::Op(Op::Mod)),
                    op(Op::Div, "Diviser"),
                ],
                &[d('C'), d('7'), d('8'), d('9'), op(Op::Mul, "Multiplier")],
                &[d('D'), d('4'), d('5'), d('6'), op(Op::Sub, "Soustraire")],
                &[d('E'), d('1'), d('2'), d('3'), op(Op::Add, "Additionner")],
                &[d('F'), NEG, d('0'), POINT.enable(false), EQ],
            ],
        );
    }

    fn bit_grid(&mut self, ui: &mut Ui, r: Rect) {
        let p = palette(ui.ctx());
        let v = *self.int.value();
        let u = self.int.arith.unsigned(v);
        // 8 lignes d'un octet, chacune coupée en deux quartets.
        for byte in 0..8u32 {
            let row = cell(r, 1, 8, 0, 7 - byte as usize);
            ui.painter().text(
                pos2(row.left() + 6.0, row.center().y),
                Align2::LEFT_CENTER,
                (byte * 8).to_string(),
                FontId::proportional(11.0),
                p.dim,
            );
            for i in 0..8u32 {
                let bit = byte * 8 + 7 - i;
                let gap = if i >= 4 { 10.0 } else { 0.0 };
                let w = (row.width() - 42.0) / 8.0;
                let x = row.left() + 30.0 + i as f32 * w + gap;
                let c = Rect::from_min_size(pos2(x, row.top()), vec2(w, row.height())).shrink(1.0);
                let on = u >> bit & 1 == 1;
                let name = format!("Bit {bit}");
                if Key::new(if on { "1" } else { "0" }, &name, Kind::Func, 14.0)
                    .enabled(bit < self.int.arith.bits && self.int.error().is_none())
                    .selected(on)
                    .show(ui, c)
                {
                    let v = self.int.arith.toggle_bit(v, bit);
                    self.int.set_value(v, None);
                }
            }
        }
    }

    fn side(&mut self, ui: &mut Ui, mut r: Rect) {
        let tabs = r.split_off_top(36.0);
        for (i, (t, n)) in [(SideTab::History, "Historique"), (SideTab::Memory, "Mémoire")].into_iter().enumerate() {
            if Key::new(n, "", Kind::Flat, 15.0).selected(self.side_tab == t).show(ui, cell(tabs, 2, 1, i, 0)) {
                self.side_tab = t;
            }
        }
        let tab = self.side_tab;
        let mut ui = ui.new_child(UiBuilder::new().max_rect(r));
        if self.mode == Mode::Programmer {
            side_list(&mut ui, &mut self.int, tab);
        } else {
            side_list(&mut ui, &mut self.real, tab);
        }
    }

    fn converted(&self, cat: usize) -> String {
        let c = &CATEGORIES[cat];
        let (a, b) = self.conv_units[cat];
        let v: f64 = self.conv_input.parse().unwrap_or(0.0);
        convert::format(convert::convert(v, &c.units[a], &c.units[b]))
    }

    fn converter(&mut self, ui: &mut Ui, mut r: Rect, cat: usize) {
        let p = palette(ui.ctx());
        let result = self.converted(cat);
        let mut top = r.split_off_top((r.height() * 0.44).max(190.0));
        let first = top.split_off_top(top.height() / 2.0);
        let input = crate::real::localize(&self.conv_input);
        let mut units = self.conv_units[cat];
        for (area, text, color, unit, id) in [
            (first, input, p.text, &mut units.0, "de"),
            (top, result, p.accent, &mut units.1, "vers"),
        ] {
            let area = area.shrink2(vec2(10.0, 4.0));
            let font = fit(ui, &text, 38.0, area.width());
            ui.painter().text(area.left_top() + vec2(0.0, 24.0), Align2::LEFT_CENTER, text, font, color);
            let combo = Rect::from_min_size(area.left_top() + vec2(0.0, 50.0), vec2(area.width(), 32.0));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(combo));
            ComboBox::from_id_salt((cat, id))
                .width(combo.width().min(240.0))
                .height(320.0)
                .selected_text(CATEGORIES[cat].units[*unit].name)
                .show_ui(&mut ui, |ui| {
                    for (i, u) in CATEGORIES[cat].units.iter().enumerate() {
                        ui.selectable_value(unit, i, u.name);
                    }
                });
        }
        self.conv_units[cat] = units;

        let rows: [&[K]; 5] = [
            &[
                f("C", "Effacer", Act::Clear),
                f(icon::SWAP, "Inverser les unités", Act::Swap),
                f(icon::BACKSPACE, "Retour arrière", Act::Back),
            ],
            &[d('7'), d('8'), d('9')],
            &[d('4'), d('5'), d('6')],
            &[d('1'), d('2'), d('3')],
            &[NEG, d('0'), POINT],
        ];
        self.grid(ui, r, &rows);
    }

    fn dates(&mut self, ui: &mut Ui) {
        let p = palette(ui.ctx());
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.date_shift, false, "Écart entre deux dates");
            ui.selectable_value(&mut self.date_shift, true, "Ajouter ou soustraire");
        });
        ui.add_space(6.0);
        ui.weak(if self.date_shift { "À partir du" } else { "Du" });
        date_picker(ui, "a", &mut self.date_a);
        let (title, detail) = if self.date_shift {
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.date_add, true, "Ajouter");
                ui.radio_value(&mut self.date_add, false, "Soustraire");
            });
            let (y, m, d) = &mut self.date_delta;
            ui.horizontal(|ui| {
                for (v, name) in [(y, " ans"), (m, " mois"), (d, " jours")] {
                    ui.add(DragValue::new(v).range(0..=9999).suffix(name).speed(0.1));
                }
            });
            let (y, m, d) = self.date_delta;
            match convert::date_shift(self.date_a, self.date_add, y, m, d) {
                Some(d) => (convert::long_date(d), String::new()),
                None => ("Date hors limites".into(), String::new()),
            }
        } else {
            ui.weak("Au");
            date_picker(ui, "b", &mut self.date_b);
            let (y, m, d, total) = convert::date_diff(self.date_a, self.date_b);
            let plural = |n: i64| if n > 1 { "s" } else { "" };
            let mut parts = Vec::new();
            if y > 0 {
                parts.push(format!("{y} an{}", plural(y as i64)));
            }
            if m > 0 {
                parts.push(format!("{m} mois"));
            }
            if d > 0 {
                parts.push(format!("{d} jour{}", plural(d as i64)));
            }
            if parts.is_empty() {
                ("Dates identiques".into(), String::new())
            } else {
                (parts.join(", "), format!("{total} jour{} au total", plural(total)))
            }
        };
        ui.add_space(10.0);
        ui.add(egui::Label::new(egui::RichText::new(title).size(26.0).color(p.accent)).wrap());
        ui.colored_label(p.dim, detail);
    }
}

impl App {
    fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.keyboard(&ctx);
        let p = palette(&ctx);
        CentralPanel::default().frame(Frame::new().fill(p.bg).inner_margin(Margin::same(4))).show(ui, |ui| {
            let mut r = ui.max_rect();
            let header = r.split_off_top(42.0);
            self.header(ui, header);
            if let State::Ready(v) = self.updater.state() {
                let banner = r.split_off_top(34.0);
                self.update_banner(ui, banner.shrink(2.0), &v);
            }
            if self.menu_open {
                self.menu(&mut ui.new_child(UiBuilder::new().max_rect(r.shrink(8.0))));
                return;
            }
            self.changed = false;
            match self.mode {
                Mode::Dates => self.dates(&mut ui.new_child(UiBuilder::new().max_rect(r.shrink(12.0)))),
                Mode::Convert(i) => self.converter(ui, r, i),
                _ => self.calculator(ui, r),
            }
            if self.changed {
                // Le résultat est dessiné avant les touches : on refait l'image tout de
                // suite pour que le clic soit visible sans attendre la suivante.
                ctx.request_discard("touche cliquée");
            }
        });
    }
}

impl eframe::App for App {
    /// Sans synchronisation verticale, une souris rapide demanderait jusqu'à 1000 images
    /// par seconde : on espace ces images-là, jamais celles d'un clic ou d'une frappe.
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if input.events.iter().all(|e| matches!(e, Event::PointerMoved(_) | Event::MouseMoved(_))) {
            std::thread::sleep(MOVE_INTERVAL.saturating_sub(self.last_frame.elapsed()));
        }
        self.last_frame = Instant::now();
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn save(&mut self, s: &mut dyn eframe::Storage) {
        s.set_string("mode", self.mode.name().into());
        let theme = match self.theme {
            ThemePreference::Light => "light",
            ThemePreference::Dark => "dark",
            ThemePreference::System => "system",
        };
        s.set_string("theme", theme.into());
        s.set_string("auto_update", self.auto_update.to_string());
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

// --- Définition des touches ---

#[derive(Clone, Copy)]
struct K<'a> {
    label: &'a str,
    name: &'a str,
    kind: Kind,
    act: Act,
    enabled: bool,
    selected: bool,
    scale: f32,
}

impl K<'_> {
    fn on(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    fn enable(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    fn small(mut self) -> Self {
        self.scale = 0.7;
        self
    }
}

const fn k<'a>(label: &'a str, name: &'a str, kind: Kind, act: Act, scale: f32) -> K<'a> {
    K { label, name, kind, act, enabled: true, selected: false, scale }
}

const NEG: K = k("±", "Changer de signe (F9)", Kind::Digit, Act::Neg, 1.0);
const POINT: K = k(",", "Séparateur décimal", Kind::Digit, Act::Point, 1.0);
const EQ: K = k("=", "Égal (Entrée)", Kind::Accent, Act::Eq, 1.2);

fn f<'a>(label: &'a str, name: &'a str, act: Act) -> K<'a> {
    k(label, name, Kind::Func, act, 0.8)
}

fn op(o: Op, name: &str) -> K<'_> {
    k(o.symbol(), name, Kind::Func, Act::Op(o), 1.2)
}

fn d(c: char) -> K<'static> {
    const DIGITS: &str = "0123456789ABCDEF";
    let i = c.to_digit(16).unwrap() as usize;
    k(&DIGITS[i..=i], "", Kind::Digit, Act::Digit(c), 1.0)
}

fn trig_name(t: Trig, inv: bool, hyp: bool) -> &'static str {
    match (t, inv, hyp) {
        (Trig::Sin, false, false) => "sin",
        (Trig::Cos, false, false) => "cos",
        (Trig::Tan, false, false) => "tan",
        (Trig::Sin, true, false) => "asin",
        (Trig::Cos, true, false) => "acos",
        (Trig::Tan, true, false) => "atan",
        (Trig::Sin, false, true) => "sinh",
        (Trig::Cos, false, true) => "cosh",
        (Trig::Tan, false, true) => "tanh",
        (Trig::Sin, true, true) => "asinh",
        (Trig::Cos, true, true) => "acosh",
        (Trig::Tan, true, true) => "atanh",
    }
}

/// Actions identiques dans tous les modes ; renvoie `false` si l'action n'en fait pas partie.
fn act_common<A: Arith>(e: &mut Engine<A>, a: Act) -> bool {
    match a {
        Act::Op(o) => e.op(o),
        Act::Eq => e.equals(),
        Act::Neg => e.negate(),
        Act::Back => e.backspace(),
        Act::Clear => e.clear(),
        Act::ClearEntry => e.clear_entry(),
        Act::Open => e.open_paren(),
        Act::Close => e.close_paren(),
        Act::MemClear => e.memory.clear(),
        Act::MemRecall => e.memory_recall(e.memory.len().wrapping_sub(1)),
        Act::MemAdd => e.memory_add(Op::Add),
        Act::MemSub => e.memory_add(Op::Sub),
        Act::MemStore => e.memory_store(),
        _ => return false,
    }
    true
}

fn random() -> f64 {
    use std::hash::{BuildHasher, RandomState};
    // RandomState est réinitialisé avec une graine aléatoire à chaque création.
    let bits = RandomState::new().hash_one(std::time::Instant::now());
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

// --- Aides de dessin ---

/// Plus grande police (jusqu'à `max`) avec laquelle le texte tient en largeur.
fn fit(ui: &Ui, text: &str, max: f32, width: f32) -> FontId {
    let w = ui
        .painter()
        .layout_no_wrap(text.into(), FontId::proportional(max), egui::Color32::WHITE)
        .size()
        .x;
    let size = if w > width { (max * width / w * 0.98).floor().max(8.0) } else { max };
    FontId::proportional(size)
}

fn draw_display(ui: &mut Ui, r: Rect, expr: &str, value: &str, error: bool) {
    let p = palette(ui.ctx());
    let inner = r.shrink2(vec2(12.0, 2.0));
    let value_rect = Rect::from_min_max(pos2(inner.left(), inner.top() + 26.0), inner.max);
    let resp = ui.interact(value_rect, ui.scope_id().with("affichage"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, value));
    let painter = ui.painter().with_clip_rect(inner);
    // Aligné à droite et coupé à gauche : la fin de l'expression reste visible.
    painter.text(
        pos2(inner.right(), inner.top() + 13.0),
        Align2::RIGHT_CENTER,
        expr.trim_end(),
        FontId::proportional(14.0),
        p.dim,
    );
    let max = if error { 24.0 } else { (value_rect.height() * 0.75).clamp(30.0, 64.0) };
    let font = fit(ui, value, max, value_rect.width());
    painter.text(value_rect.right_center(), Align2::RIGHT_CENTER, value, font, p.text);
    if !error {
        if resp.clicked() {
            ui.ctx().copy_text(value.replace('\u{a0}', ""));
        }
        resp.on_hover_text("Cliquer pour copier");
    }
}

fn side_list<A: Arith>(ui: &mut Ui, e: &mut Engine<A>, tab: SideTab) {
    let p = palette(ui.ctx());
    let count = match tab {
        SideTab::History => e.history.len(),
        SideTab::Memory => e.memory.len(),
    };
    if count == 0 {
        ui.add_space(12.0);
        ui.colored_label(p.dim, match tab {
            SideTab::History => "Aucun calcul pour l'instant.",
            SideTab::Memory => "Rien en mémoire. Utilisez MS.",
        });
        return;
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let label = format!("{}  Tout effacer", icon::DELETE);
    if Key::new(&label, "", Kind::Flat, 13.0).show(ui, r) {
        match tab {
            SideTab::History => e.history.clear(),
            SideTab::Memory => e.memory.clear(),
        }
        return;
    }
    let height = if tab == SideTab::History { 58.0 } else { 40.0 };
    // Seules les lignes visibles sont mises en forme et dessinées.
    ScrollArea::vertical().auto_shrink(false).show_rows(ui, height, count, |ui, rows| {
        for i in rows.map(|row| count - 1 - row) {
            let (expr, v) = match tab {
                SideTab::History => (e.history[i].expr.clone(), e.history[i].value.clone()),
                SideTab::Memory => (String::new(), e.memory[i].clone()),
            };
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
            let text = e.arith.format(&v);
            let name = format!("{expr} {text}");
            if ui.push_id(i, |ui| Key::new("", &name, Kind::Flat, 14.0).show(ui, r)).inner {
                e.set_value(v, None);
                ui.ctx().request_discard("valeur rappelée");
            }
            let clip = r.shrink2(vec2(10.0, 4.0));
            let font = fit(ui, &text, 20.0, clip.width());
            let painter = ui.painter().with_clip_rect(clip);
            if !expr.is_empty() {
                painter.text(clip.right_top(), Align2::RIGHT_TOP, expr, FontId::proportional(13.0), p.dim);
            }
            painter.text(clip.right_bottom(), Align2::RIGHT_BOTTOM, text, font, p.text);
        }
    });
}

fn date_picker(ui: &mut Ui, id: &str, date: &mut NaiveDate) {
    let (mut y, mut m, mut d) = (date.year(), date.month(), date.day());
    ui.horizontal(|ui| {
        ui.add(DragValue::new(&mut d).range(1..=31).speed(0.1));
        ComboBox::from_id_salt(id).width(110.0).height(400.0).selected_text(convert::MONTHS[m as usize - 1]).show_ui(
            ui,
            |ui| {
                for (i, name) in convert::MONTHS.iter().enumerate() {
                    ui.selectable_value(&mut m, i as u32 + 1, *name);
                }
            },
        );
        ui.add(DragValue::new(&mut y).range(1..=9999).speed(0.1));
        if ui.button("Aujourd'hui").clicked() {
            let t = Local::now().date_naive();
            (y, m, d) = (t.year(), t.month(), t.day());
        }
    });
    // 31 février -> dernier jour valide du mois.
    if let Some(new) = (d.saturating_sub(3)..=d).rev().find_map(|d| NaiveDate::from_ymd_opt(y, m, d)) {
        *date = new;
    }
}

/// Découpe un rectangle en retirant une bande.
trait Split {
    fn split_off_top(&mut self, h: f32) -> Rect;
    fn split_off_right(&mut self, w: f32) -> Rect;
}

impl Split for Rect {
    fn split_off_top(&mut self, h: f32) -> Rect {
        let (a, b) = self.split_top_bottom_at_y(self.top() + h);
        *self = b;
        a
    }
    fn split_off_right(&mut self, w: f32) -> Rect {
        let (a, b) = self.split_left_right_at_x(self.right() - w);
        *self = a;
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Modifiers, OutputCommand, PointerButton, Pos2, RawInput, Shape};

    struct Screen {
        ctx: egui::Context,
        app: App,
        time: f64,
    }

    fn texts(shape: &Shape, out: &mut Vec<(String, Pos2)>) {
        match shape {
            Shape::Text(t) => out.push((t.galley.text().into(), t.visual_bounding_rect().center())),
            Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }

    impl Screen {
        fn new(mode: Mode) -> Self {
            let ctx = egui::Context::default();
            let app = App::build(&ctx, |k| (k == "mode").then(|| mode.name().into()));
            let mut s = Self { ctx, app, time: 0.0 };
            s.frame(vec![]);
            s
        }

        /// Dessine une image ; renvoie les textes affichés et ce qui a été copié.
        fn frame(&mut self, events: Vec<Event>) -> (Vec<(String, Pos2)>, Option<String>) {
            self.time += 0.1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(360.0, 600.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(input, |ui| app.draw(ui));
            let mut found = Vec::new();
            out.shapes.iter().for_each(|s| texts(&s.shape, &mut found));
            out.textures_delta.clear();
            let copied = out.platform_output.commands.into_iter().find_map(|c| match c {
                OutputCommand::CopyText(t) => Some(t),
                _ => None,
            });
            (found, copied)
        }

        /// Clique sur un texte ; renvoie l'image du relâchement, sans en attendre une autre.
        fn click(&mut self, label: &str) -> (Vec<(String, Pos2)>, Option<String>) {
            let (found, _) = self.frame(vec![]);
            let pos = found.iter().rfind(|(t, _)| t == label).unwrap_or_else(|| panic!("{label} : {found:?}")).1;
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(pos), button(true)]);
            self.frame(vec![button(false)])
        }
    }

    fn shows(found: &[(String, Pos2)], text: &str) -> bool {
        found.iter().any(|(t, _)| t == text)
    }

    #[test]
    fn click_is_visible_in_the_same_frame() {
        let mut s = Screen::new(Mode::Standard);
        for (key, display) in [("8", "8"), ("7", "87"), ("×", "87"), ("2", "2"), ("=", "174")] {
            assert!(shows(&s.click(key).0, display), "{key}");
        }
        assert_eq!(s.app.real.display(), "174");
        assert_eq!(s.click("174").1.as_deref(), Some("174"));
    }

    #[test]
    fn typed_keys_are_handled_once() {
        let mut s = Screen::new(Mode::Standard);
        let (found, _) = s.frame("12+3".chars().map(|c| Event::Text(c.into())).collect());
        assert!(shows(&found, "12 +") && shows(&found, "3"));
    }

    #[test]
    fn long_history_draws_only_visible_rows() {
        let mut s = Screen::new(Mode::Standard);
        for i in 0..200 {
            s.frame(format!("{i}+1000=").chars().map(|c| Event::Text(c.into())).collect());
        }
        s.app.side_open = true;
        s.frame(vec![]);
        let (found, _) = s.frame(vec![]);
        assert!(shows(&found, "199 + 1\u{a0}000 ="));
        assert!(found.iter().filter(|(t, _)| t.ends_with('=')).count() < 20);
        assert!(shows(&s.click("198 + 1\u{a0}000 =").0, "1\u{a0}198"));
        assert_eq!(s.app.real.display(), "1\u{a0}198");
    }

    #[test]
    fn every_mode_draws() {
        for mode in Mode::all() {
            let mut s = Screen::new(mode);
            assert!(shows(&s.frame(vec![]).0, mode.name()));
            s.app.menu_open = true;
            assert!(shows(&s.frame(vec![]).0, "Menu"));
        }
        let mut s = Screen::new(Mode::Scientific);
        s.click("5");
        assert!(shows(&s.click("n!").0, "120"));
        let mut s = Screen::new(Mode::Programmer);
        s.click("7");
        assert!(shows(&s.click("NOT").0, "-8"));
    }
}
