// En release no se abre ventana de consola.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod calc;
mod config;
mod history;
mod indexer;
mod platform;
mod rates;
mod update;

use config::Config;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Key, Layout, Modifiers, RichText, Sense, TextEdit,
    ViewportCommand,
};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use global_hotkey::hotkey::{Code, HotKey, Modifiers as HkMods};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use history::History;
use indexer::{Entry, Kind};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

const WIDTH: f32 = 680.0;
const ROW_H: f32 = 50.0;
const MAX_RESULTS: usize = 8;
const REINDEX_AFTER: Duration = Duration::from_secs(10 * 60);
const RATES_TTL: Duration = Duration::from_secs(15 * 60);

fn main() -> eframe::Result<()> {
    if !platform::acquire_single_instance() {
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("WinSpot")
            .with_inner_size([WIDTH, 70.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "WinSpot",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

/// Estado compartido con el manejador del atajo global.
struct Shared {
    hwnd: AtomicIsize,
    visible: AtomicBool,
    just_shown: AtomicBool,
}

enum Action {
    Open(String),
    Copy(String),
    RefreshRates,
    Reindex,
    Update,
    Settings,
    Quit,
}

struct ResultItem {
    icon: &'static str,
    title: String,
    subtitle: String,
    tag: &'static str,
    action: Action,
}

struct App {
    shared: Arc<Shared>,
    _hotkeys: Option<GlobalHotKeyManager>,
    hotkey_label: &'static str,
    index: Arc<RwLock<Vec<Entry>>>,
    index_version: Arc<AtomicU64>,
    indexing: Arc<AtomicBool>,
    last_index: Instant,
    seen_version: u64,
    rates: Arc<RwLock<Option<rates::Rates>>>,
    rates_error: Arc<RwLock<Option<String>>>,
    rates_loading: Arc<AtomicBool>,
    /// Versión nueva publicada en GitHub, si la hay.
    update_available: Arc<RwLock<Option<String>>>,
    update_checking: Arc<AtomicBool>,
    /// Se pulsó «Buscar actualizaciones ahora» (para mostrar el resultado).
    update_checked: bool,
    config: Config,
    autostart: bool,
    settings_open: bool,
    matcher: SkimMatcherV2,
    history: History,
    query: String,
    last_query: Option<String>,
    results: Vec<ResultItem>,
    selected: usize,
    was_focused: bool,
    last_height: f32,
    /// `--query "texto"`: arranca con esa búsqueda y no se oculta al perder el foco
    /// (útil para capturas y para probar cambios).
    pinned_query: Option<String>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let hwnd = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => 0,
        };

        let ctx = cc.egui_ctx.clone();
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_fill = Color32::TRANSPARENT;
        visuals.selection.bg_fill = Color32::from_rgb(10, 100, 220);
        ctx.set_visuals(visuals);

        let shared = Arc::new(Shared {
            hwnd: AtomicIsize::new(hwnd),
            visible: AtomicBool::new(true),
            just_shown: AtomicBool::new(true),
        });

        // Mostrar/ocultar la ventana (lo usan los dos atajos).
        let toggle = {
            let shared = shared.clone();
            let ctx = ctx.clone();
            Arc::new(move || {
                let hwnd = shared.hwnd.load(SeqCst);
                if shared.visible.load(SeqCst) {
                    platform::hide_window(hwnd);
                    shared.visible.store(false, SeqCst);
                } else {
                    shared.just_shown.store(true, SeqCst);
                    shared.visible.store(true, SeqCst);
                    platform::show_window(hwnd, WIDTH);
                    ctx.request_repaint();
                }
            })
        };

        let config = Config::load();

        // Atajo principal: Win+Espacio (hook de teclado, ver platform.rs).
        let win_space = config.win_space && {
            let toggle = toggle.clone();
            platform::install_win_space_hook(move || toggle())
        };

        // Atajo de respaldo: Alt+Espacio (o Ctrl+Alt+Espacio si está ocupado).
        let mut backup = None;
        let manager = GlobalHotKeyManager::new().ok();
        if let Some(m) = &manager {
            if m.register(HotKey::new(Some(HkMods::ALT), Code::Space))
                .is_ok()
            {
                backup = Some("Alt+Espacio");
            } else if m
                .register(HotKey::new(
                    Some(HkMods::ALT | HkMods::CONTROL),
                    Code::Space,
                ))
                .is_ok()
            {
                backup = Some("Ctrl+Alt+Espacio");
            }
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state == HotKeyState::Pressed {
                    toggle();
                }
            }));
        }
        let hotkey_label = match (win_space, backup) {
            (true, _) => "Win+Espacio",
            (false, Some(b)) => b,
            (false, None) => "sin atajo",
        };

        let mut app = Self {
            shared,
            _hotkeys: manager,
            hotkey_label,
            index: Arc::new(RwLock::new(Vec::new())),
            index_version: Arc::new(AtomicU64::new(0)),
            indexing: Arc::new(AtomicBool::new(false)),
            last_index: Instant::now(),
            seen_version: 0,
            rates: Arc::new(RwLock::new(None)),
            rates_error: Arc::new(RwLock::new(None)),
            rates_loading: Arc::new(AtomicBool::new(false)),
            update_available: Arc::new(RwLock::new(None)),
            update_checking: Arc::new(AtomicBool::new(false)),
            update_checked: false,
            autostart: config::autostart_enabled(),
            config,
            // `--settings`: abre directamente los ajustes (y no se oculta al perder el foco).
            settings_open: std::env::args().any(|a| a == "--settings"),
            matcher: SkimMatcherV2::default(),
            history: History::load(),
            query: String::new(),
            last_query: None,
            results: Vec::new(),
            selected: 0,
            was_focused: false,
            last_height: 0.0,
            pinned_query: {
                let args: Vec<String> = std::env::args().collect();
                args.iter()
                    .position(|a| a == "--query")
                    .and_then(|i| args.get(i + 1).cloned())
                    .or_else(|| args.iter().any(|a| a == "--settings").then(String::new))
            },
        };
        app.start_indexing(&ctx);
        app.refresh_rates(&ctx, false);
        if app.config.check_updates {
            app.check_updates(&ctx);
        }
        app
    }

    /// Descarga las tasas en segundo plano si no hay o están viejas.
    fn refresh_rates(&self, ctx: &egui::Context, force: bool) {
        let fresh = self
            .rates
            .read()
            .unwrap()
            .as_ref()
            .is_some_and(|r| r.fetched_at.elapsed() < RATES_TTL);
        if !self.config.currency || (fresh && !force) || self.rates_loading.swap(true, SeqCst) {
            return;
        }
        let (rates, error, loading, version, ctx) = (
            self.rates.clone(),
            self.rates_error.clone(),
            self.rates_loading.clone(),
            self.index_version.clone(),
            ctx.clone(),
        );
        std::thread::spawn(move || {
            match rates::fetch() {
                Ok(r) => {
                    *rates.write().unwrap() = Some(r);
                    *error.write().unwrap() = None;
                }
                Err(e) => *error.write().unwrap() = Some(e),
            }
            loading.store(false, SeqCst);
            version.fetch_add(1, SeqCst); // fuerza recalcular resultados
            ctx.request_repaint();
        });
    }

    /// Consulta GitHub Releases en segundo plano.
    fn check_updates(&self, ctx: &egui::Context) {
        if self.update_checking.swap(true, SeqCst) {
            return;
        }
        let (slot, checking, version, ctx) = (
            self.update_available.clone(),
            self.update_checking.clone(),
            self.index_version.clone(),
            ctx.clone(),
        );
        std::thread::spawn(move || {
            *slot.write().unwrap() = update::check();
            checking.store(false, SeqCst);
            version.fetch_add(1, SeqCst);
            ctx.request_repaint();
        });
    }

    fn update_item(&self) -> Option<ResultItem> {
        let v = self.update_available.read().unwrap().clone()?;
        Some(ResultItem {
            icon: "⬆",
            title: format!("Actualizar WinSpot a v{v}"),
            subtitle: format!("Tienes v{} · Enter para instalar", update::CURRENT),
            tag: "Actualización",
            action: Action::Update,
        })
    }

    fn rate_results(&self, q: &str, out: &mut Vec<ResultItem>) {
        if !self.config.currency {
            return;
        }
        let Some(query) = rates::parse(q) else { return };
        let guard = self.rates.read().unwrap();
        let Some(r) = guard.as_ref() else {
            let msg = match self.rates_error.read().unwrap().as_ref() {
                Some(e) if !self.rates_loading.load(SeqCst) => format!("Error: {e}"),
                _ => "Consultando ve.dolarapi.com…".into(),
            };
            out.push(ResultItem {
                icon: "💱",
                title: "Cargando tasas de cambio…".into(),
                subtitle: msg,
                tag: "Divisas",
                action: Action::RefreshRates,
            });
            return;
        };
        use rates::Which;
        let fmt = rates::fmt_ve;
        let rate_info = |w: Which, rate: rates::Rate| {
            format!(
                "Tasa {}: {} Bs · {}",
                w.label(),
                fmt(rate.value),
                rate.date()
            )
        };
        let mut row = |icon, title: String, subtitle: String, tag, copy: f64| {
            out.push(ResultItem {
                icon,
                title,
                subtitle: format!("{subtitle} · Enter copia {}", rates::fmt_copy(copy)),
                tag,
                action: Action::Copy(rates::fmt_copy(copy)),
            });
        };

        match query {
            rates::Query::ToBs(amount, w) => {
                let Some(rate) = w.get(r) else { return };
                let cur = w.currency();
                let bs = amount * rate.value;

                // 1. Divisa → Bs
                row(
                    "💵",
                    format!("{} {cur} = {} Bs", fmt(amount), fmt(bs)),
                    rate_info(w, rate),
                    w.label(),
                    bs,
                );

                // 2. Al contrario: Bs → divisa
                let back = amount / rate.value;
                row(
                    "🔁",
                    format!("{} Bs = {} {cur}", fmt(amount), fmt(back)),
                    format!("Al contrario · {}", rate_info(w, rate)),
                    w.label(),
                    back,
                );

                // 3 y 4. Cruce con la otra tasa y diferencia.
                let other = match w {
                    Which::Bcv => Some(Which::Usdt),
                    Which::Usdt => Some(Which::Bcv),
                    Which::Eur => None,
                };
                if let Some((o, orate)) = other.and_then(|o| o.get(r).map(|x| (o, x))) {
                    let equiv = bs / orate.value;
                    row(
                        "💱",
                        format!(
                            "{} {} = {} {}",
                            fmt(amount),
                            w.label(),
                            fmt(equiv),
                            o.label()
                        ),
                        format!("Esos {} Bs a {}", fmt(bs), rate_info(o, orate)),
                        o.label(),
                        equiv,
                    );

                    let diff = (amount - equiv).abs();
                    let diff_bs = (amount * orate.value - bs).abs();
                    // Brecha cambiaria: cuánto más caro está el paralelo respecto al BCV.
                    let (lo, hi) = (rate.value.min(orate.value), rate.value.max(orate.value));
                    let pct = (hi / lo - 1.0) * 100.0;
                    row(
                        "Δ",
                        format!("Diferencia: {} USD", fmt(diff)),
                        format!("{} Bs · brecha {}%", fmt(diff_bs), fmt(pct)),
                        "Diferencia",
                        diff,
                    );
                }
            }
            rates::Query::FromBs(bs) => {
                let (Some(bcv), Some(usdt)) = (r.bcv, r.usdt) else {
                    return;
                };
                let (a, b) = (bs / bcv.value, bs / usdt.value);
                row(
                    "💵",
                    format!("{} Bs = {} USD", fmt(bs), fmt(a)),
                    rate_info(Which::Bcv, bcv),
                    "BCV",
                    a,
                );
                row(
                    "💵",
                    format!("{} Bs = {} USDT", fmt(bs), fmt(b)),
                    rate_info(Which::Usdt, usdt),
                    "USDT",
                    b,
                );
                row(
                    "Δ",
                    format!("Diferencia: {} USD", fmt((a - b).abs())),
                    "Entre la tasa BCV y la USDT".into(),
                    "Diferencia",
                    (a - b).abs(),
                );
            }
        }
    }

    fn start_indexing(&mut self, ctx: &egui::Context) {
        if self.indexing.swap(true, SeqCst) {
            return;
        }
        self.last_index = Instant::now();
        let index_files = self.config.index_files;
        let (index, version, indexing, ctx) = (
            self.index.clone(),
            self.index_version.clone(),
            self.indexing.clone(),
            ctx.clone(),
        );
        std::thread::spawn(move || {
            let entries = indexer::build_index(index_files);
            *index.write().unwrap() = entries;
            version.fetch_add(1, SeqCst);
            indexing.store(false, SeqCst);
            ctx.request_repaint();
        });
    }

    fn hide(&mut self) {
        platform::hide_window(self.shared.hwnd.load(SeqCst));
        self.shared.visible.store(false, SeqCst);
        self.was_focused = false;
        self.query.clear();
    }

    fn search(&self) -> Vec<ResultItem> {
        let q = self.query.trim();
        if q.is_empty() {
            return self.update_item().into_iter().collect();
        }
        let ql = q.to_lowercase();
        let mut out = Vec::new();

        self.rate_results(q, &mut out);

        if let Some(v) = calc::eval(q) {
            let s = calc::format(v);
            out.push(ResultItem {
                icon: "🖩",
                title: format!("= {s}"),
                subtitle: "Enter para copiar el resultado".into(),
                tag: "Cálculo",
                action: Action::Copy(s),
            });
        }

        if looks_like_url(q) {
            let url = if q.contains("://") {
                q.to_string()
            } else {
                format!("https://{q}")
            };
            out.push(ResultItem {
                icon: "🌐",
                title: format!("Abrir {url}"),
                subtitle: "Abrir en el navegador".into(),
                tag: "Web",
                action: Action::Open(url),
            });
        } else if std::path::Path::new(q).is_absolute() && std::path::Path::new(q).exists() {
            out.push(ResultItem {
                icon: "📂",
                title: q.to_string(),
                subtitle: "Abrir ruta".into(),
                tag: "Ruta",
                action: Action::Open(q.to_string()),
            });
        }

        for (cmd, action, title) in [
            ("salir", Action::Quit, "Salir de WinSpot"),
            ("ajustes", Action::Settings, "Ajustes de WinSpot"),
            ("configurar", Action::Settings, "Ajustes de WinSpot"),
            ("opciones", Action::Settings, "Ajustes de WinSpot"),
            (
                "reindexar",
                Action::Reindex,
                "Volver a indexar aplicaciones y archivos",
            ),
        ] {
            if ql.len() >= 3 && cmd.starts_with(&ql) {
                out.push(ResultItem {
                    icon: "⚡",
                    title: title.into(),
                    subtitle: format!("Comando «{cmd}»"),
                    tag: "WinSpot",
                    action,
                });
            }
        }

        if ql.len() >= 3 && "actualizar".starts_with(&ql) {
            out.push(self.update_item().unwrap_or_else(|| ResultItem {
                icon: "⬆",
                title: format!(
                    "WinSpot v{} — reinstalar la última versión",
                    update::CURRENT
                ),
                subtitle:
                    "No se detectaron versiones nuevas · Enter para ejecutar el instalador".into(),
                tag: "WinSpot",
                action: Action::Update,
            }));
        }

        let index = self.index.read().unwrap();
        let mut scored: Vec<(i64, &Entry)> = index
            .iter()
            .filter_map(|e| self.score(e, &ql).map(|s| (s, e)))
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        let room = MAX_RESULTS.saturating_sub(out.len() + 1);
        out.extend(scored.into_iter().take(room).map(|(_, e)| ResultItem {
            icon: e.kind.icon(),
            title: e.name.clone(),
            subtitle: e.detail.clone(),
            tag: e.kind.label(),
            action: Action::Open(e.target.clone()),
        }));

        out.push(ResultItem {
            icon: "🔍",
            title: format!("Buscar «{q}» en la web"),
            subtitle: "Google".into(),
            tag: "Web",
            action: Action::Open(format!("https://www.google.com/search?q={}", url_encode(q))),
        });
        out
    }

    fn score(&self, e: &Entry, ql: &str) -> Option<i64> {
        // Para archivos exigimos coincidencia literal: hay muchísimos y el fuzzy mete ruido.
        if matches!(e.kind, Kind::File | Kind::Folder) && !e.name_lower.contains(ql) {
            return None;
        }
        let mut s = self.matcher.fuzzy_match(&e.name_lower, ql)?;
        if e.name_lower == ql {
            s += 300;
        } else if e.name_lower.starts_with(ql) {
            s += 150;
        } else if e.name_lower.contains(&format!(" {ql}")) {
            s += 80;
        }
        s += match e.kind {
            Kind::App => 60,
            Kind::Setting => 40,
            Kind::Folder => 10,
            Kind::File => 0,
        };
        Some(s + self.history.bonus(&e.target))
    }

    fn activate(&mut self, ctx: &egui::Context, idx: usize, reveal: bool) {
        let Some(item) = self.results.get(idx) else {
            return;
        };
        match &item.action {
            Action::Open(target) => {
                let target = target.clone();
                if reveal && std::path::Path::new(&target).exists() {
                    platform::reveal(&target);
                } else {
                    platform::open(&target);
                }
                self.history.bump(&target);
                self.hide();
            }
            Action::Copy(text) => {
                ctx.copy_text(text.clone());
                self.hide();
            }
            Action::RefreshRates => self.refresh_rates(ctx, true),
            Action::Reindex => {
                self.start_indexing(ctx);
                self.refresh_rates(ctx, true);
                self.query.clear();
            }
            Action::Update => {
                update::run_installer();
                self.hide();
            }
            Action::Settings => {
                self.query.clear();
                self.settings_open = true;
            }
            Action::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }
}

impl App {
    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new("⚙  Ajustes de WinSpot").size(20.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Volver (Esc)").clicked() {
                    self.settings_open = false;
                }
            });
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 10.0;

        let mut auto = self.autostart;
        if ui
            .checkbox(&mut auto, RichText::new("Iniciar con Windows").size(15.0))
            .changed()
            && config::set_autostart(auto)
        {
            self.autostart = auto;
        }

        let before = self.config.clone();
        let opt = |ui: &mut egui::Ui, v: &mut bool, title: &str, hint: &str| {
            ui.checkbox(v, RichText::new(title).size(15.0));
            ui.add_space(-8.0);
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.label(
                    RichText::new(hint)
                        .size(12.0)
                        .color(Color32::from_gray(140)),
                );
            });
        };
        opt(
            ui,
            &mut self.config.win_space,
            "Abrir con Win+Espacio",
            "Si lo desactivas se usa Alt+Espacio. Requiere reiniciar WinSpot.",
        );
        opt(
            ui,
            &mut self.config.index_files,
            "Buscar en mis archivos",
            "Escritorio, Documentos, Descargas, Imágenes, Música y Vídeos.",
        );
        opt(
            ui,
            &mut self.config.currency,
            "Conversor de bolívares",
            "Tasas BCV, USDT y EUR desde ve.dolarapi.com (escribe «bcv 100»).",
        );
        opt(
            ui,
            &mut self.config.check_updates,
            "Buscar actualizaciones al iniciar",
            "Consulta las releases de GitHub y avisa si hay una versión nueva.",
        );

        if self.config != before {
            self.config.save();
            if self.config.index_files != before.index_files {
                self.start_indexing(&ctx);
            }
            if self.config.currency && !before.currency {
                self.refresh_rates(&ctx, true);
            }
            self.index_version.fetch_add(1, SeqCst);
        }

        ui.separator();
        let pending = self.update_available.read().unwrap().clone();
        ui.horizontal(|ui| {
            if self.update_checking.load(SeqCst) {
                ui.spinner();
                ui.label("Buscando actualizaciones…");
            } else if let Some(v) = pending {
                if ui.button(format!("⬆  Instalar v{v}")).clicked() {
                    update::run_installer();
                    self.settings_open = false;
                    self.hide();
                }
            } else {
                if ui.button("Buscar actualizaciones ahora").clicked() {
                    self.update_checked = true;
                    self.check_updates(&ctx);
                }
                if self.update_checked {
                    ui.label(
                        RichText::new("✔ Tienes la última versión").color(Color32::from_gray(160)),
                    );
                }
            }
            if ui.button("↻  Reiniciar WinSpot").clicked() {
                platform::restart();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("v{} · por kattae23", update::CURRENT))
                        .size(12.0)
                        .color(Color32::from_gray(120)),
                );
            });
        });
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Recién mostrada: limpiar y centrar en el tercio superior de la pantalla.
        if self.shared.just_shown.swap(false, SeqCst) {
            self.query = self.pinned_query.clone().unwrap_or_default();
            self.selected = 0;
            self.was_focused = false;
            // Abrir en el monitor donde está el cursor (no siempre en el principal).
            platform::place_on_cursor_monitor(self.shared.hwnd.load(SeqCst), WIDTH);
            if self.last_index.elapsed() > REINDEX_AFTER {
                self.start_indexing(ctx);
            }
            self.refresh_rates(ctx, false);
        }

        // Ocultar al perder el foco, como Spotlight.
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if self.shared.visible.load(SeqCst) {
            if focused {
                self.was_focused = true;
            } else if self.was_focused && self.pinned_query.is_none() {
                self.hide();
            }
        }

        // Recalcular resultados si cambió la consulta o el índice.
        let version = self.index_version.load(SeqCst);
        if self.last_query.as_deref() != Some(self.query.as_str()) || version != self.seen_version {
            self.results = self.search();
            self.selected = 0;
            self.last_query = Some(self.query.clone());
            self.seen_version = version;
        }

        // Teclado (antes de que el TextEdit se coma las teclas).
        let (down, up, reveal, enter, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::CTRL, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if self.settings_open {
            if esc {
                self.settings_open = false;
            }
        } else {
            let n = self.results.len();
            if n > 0 {
                if down {
                    self.selected = (self.selected + 1) % n;
                }
                if up {
                    self.selected = (self.selected + n - 1) % n;
                }
            }
            if esc {
                if self.query.is_empty() {
                    self.hide();
                } else {
                    self.query.clear();
                }
            }
            if enter || reveal {
                self.activate(ctx, self.selected, reveal);
            }
        }

        let mut clicked = None;
        let mut hovered = None;
        let hint = format!(
            "Buscar apps, archivos o calcular…   ({})",
            self.hotkey_label
        );
        let indexing = self.indexing.load(SeqCst);

        let panel = egui::CentralPanel::default().frame(egui::Frame::new());
        let inner = panel.show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(28, 28, 32))
                .stroke((1.0, Color32::from_gray(65)))
                .corner_radius(14)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if self.settings_open {
                        self.settings_ui(ui);
                        return;
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("🔍")
                                .size(22.0)
                                .color(Color32::from_gray(160)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let gear = ui
                                .add(egui::Button::new(RichText::new("⚙").size(18.0)).frame(false))
                                .on_hover_text("Ajustes");
                            if gear.clicked() {
                                self.query.clear();
                                self.settings_open = true;
                            }
                            let resp = ui.add(
                                TextEdit::singleline(&mut self.query)
                                    .hint_text(hint)
                                    .font(FontId::proportional(24.0))
                                    .frame(false)
                                    .desired_width(f32::INFINITY),
                            );
                            if !resp.has_focus() && !gear.clicked() {
                                resp.request_focus();
                            }
                        });
                    });

                    if self.results.is_empty() {
                        if indexing && !self.query.trim().is_empty() {
                            ui.label(RichText::new("Indexando…").weak());
                        }
                        return;
                    }
                    ui.add_space(4.0);
                    ui.separator();

                    let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
                    for (idx, item) in self.results.iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), ROW_H),
                            Sense::click(),
                        );
                        if resp.hovered() && moved {
                            hovered = Some(idx);
                        }
                        if resp.clicked() {
                            clicked = Some(idx);
                        }
                        let sel = idx == self.selected;
                        let p = ui.painter();
                        if sel {
                            p.rect_filled(rect, 8.0, Color32::from_rgb(10, 100, 220));
                        }
                        let sub_color = if sel {
                            Color32::from_gray(220)
                        } else {
                            Color32::from_gray(140)
                        };
                        p.text(
                            rect.left_center() + egui::vec2(12.0, 0.0),
                            Align2::LEFT_CENTER,
                            item.icon,
                            FontId::proportional(22.0),
                            Color32::WHITE,
                        );
                        p.text(
                            rect.left_top() + egui::vec2(48.0, 7.0),
                            Align2::LEFT_TOP,
                            truncate(&item.title, 60),
                            FontId::proportional(16.0),
                            Color32::WHITE,
                        );
                        p.text(
                            rect.left_top() + egui::vec2(48.0, 29.0),
                            Align2::LEFT_TOP,
                            truncate(&item.subtitle, 85),
                            FontId::proportional(12.0),
                            sub_color,
                        );
                        p.text(
                            rect.right_center() - egui::vec2(12.0, 0.0),
                            Align2::RIGHT_CENTER,
                            item.tag,
                            FontId::proportional(12.0),
                            sub_color,
                        );
                    }
                })
                .response
                .rect
                .height()
        });

        if let Some(i) = hovered {
            self.selected = i;
        }
        if let Some(i) = clicked {
            self.activate(ctx, i, false);
        }

        // Ajustar la altura de la ventana al contenido.
        let h = inner.inner.ceil() + 2.0;
        if (h - self.last_height).abs() > 0.5 {
            self.last_height = h;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(WIDTH, h)));
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        s.to_string()
    } else {
        // Recortamos por el principio: en las rutas lo importante es el final.
        let tail: String = s.chars().skip(count - max + 1).collect();
        format!("…{tail}")
    }
}

fn looks_like_url(q: &str) -> bool {
    if q.contains(' ') {
        return false;
    }
    if q.starts_with("http://") || q.starts_with("https://") {
        return true;
    }
    let host = q.split('/').next().unwrap_or("");
    let tld = host.rsplit('.').next().unwrap_or("");
    const TLDS: &[&str] = &[
        "com", "org", "net", "io", "dev", "app", "ai", "co", "es", "mx", "ar", "cl", "pe", "uy",
        "edu", "gov", "me", "tv", "info", "uk", "de", "fr", "it", "br",
    ];
    host.contains('.') && TLDS.contains(&tld.to_lowercase().as_str())
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
