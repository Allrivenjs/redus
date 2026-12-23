use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::{Align, Orientation, gdk, glib, pango};
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};

use crate::Args;
use crate::model::{Page, Urgency};

const GUTTER: i32 = 52; // columna de las horas
const PADDING: i32 = 2 * 22 + 2 + 12; // marco, borde y barra de desplazamiento
const TOP_PAD: i32 = 8; // para que la primera hora no se corte

/// Widgets que cambian con el reloj, sin reconstruir la vista.
struct Live {
    page: Page,
    clock: gtk::Label,
    synced: gtk::Label,
    next: gtk::Box,
    next_label: gtk::Label,
    next_what: gtk::Label,
    join: gtk::Button,
    events: Vec<(gtk::Button, gtk::Label)>,
    grid: gtk::Fixed,
    now_line: gtk::Box,
    scroll: gtk::ScrolledWindow,
}

type Shared = Rc<RefCell<Option<Live>>>;

pub fn refocus(w: &gtk::Window) {
    if w.is_layer_window() {
        w.set_keyboard_mode(KeyboardMode::OnDemand);
    }
    w.present();
}

pub fn open(app: &gtk::Application, args: Rc<Args>) {
    let win = gtk::ApplicationWindow::new(app);
    win.set_title(Some("redus · agenda"));
    win.add_css_class("redus");
    win.set_decorated(false);
    // no más alto que la pantalla más baja, dejando sitio a la barra
    let max_h = monitor_heights().into_iter().min().unwrap_or(i32::MAX);
    win.set_default_size(args.width, args.height.min(max_h.saturating_sub(80)));

    if gtk4_layer_shell::is_supported() {
        win.init_layer_shell();
        win.set_namespace(Some("redus-agenda"));
        win.set_layer(Layer::Top);
        win.set_keyboard_mode(if args.focus { KeyboardMode::OnDemand } else { KeyboardMode::None });
    } else {
        eprintln!("redus-panel: sin layer-shell; se abre como ventana normal");
    }

    let css = gtk::CssProvider::new();
    if let Some(d) = gdk::Display::default() {
        // por encima del gtk.css del usuario, que si no pisa los colores
        gtk::style_context_add_provider_for_display(&d, &css, gtk::STYLE_PROVIDER_PRIORITY_USER + 1);
    }

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(glib::clone!(
        #[weak]
        win,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |_, key, _, _| {
            if key == gdk::Key::Escape || key == gdk::Key::q {
                win.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
    ));
    win.add_controller(keys);

    // abierto sin foco: el primer clic dentro del panel habilita el teclado
    let click = gtk::GestureClick::new();
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    click.connect_pressed(glib::clone!(
        #[weak]
        win,
        move |_, _, _, _| if win.is_layer_window() {
            win.set_keyboard_mode(KeyboardMode::OnDemand)
        }
    ));
    win.add_controller(click);

    let live: Shared = Rc::default();
    refresh(&win, &args, &css, &live);
    win.present();

    glib::timeout_add_local(
        Duration::from_secs(2),
        glib::clone!(
            #[weak]
            win,
            #[upgrade_or]
            glib::ControlFlow::Break,
            move || {
                refresh(&win, &args, &css, &live);
                glib::ControlFlow::Continue
            }
        ),
    );
}

/// Relee los datos y reconstruye la vista solo si cambió su contenido.
fn refresh(win: &gtk::ApplicationWindow, args: &Rc<Args>, css: &gtk::CssProvider, live: &Shared) {
    let read = std::fs::read(&args.file)
        .map_err(|e| e.to_string())
        .and_then(|b| serde_json::from_slice::<Page>(&b).map_err(|e| e.to_string()));
    let mut cur = live.borrow_mut();
    match read {
        Ok(page) => match cur.as_mut() {
            Some(l) if l.page.same_content(&page) => {
                l.synced.set_text(&synced_text(&page));
                l.page = page;
            }
            _ => {
                let pos = cur.as_ref().map(|l| l.scroll.vadjustment().value());
                css.load_from_string(&stylesheet(&page));
                *cur = Some(build(win, args, page, pos));
            }
        },
        Err(e) if cur.is_none() => {
            eprintln!("redus-panel: leyendo {}: {e}", args.file.display());
            win.set_child(Some(&label("No se pudo leer la agenda. Prueba: redus sync", "err")));
        }
        Err(_) => {} // conserva lo último que se mostró
    }
    if let Some(l) = cur.as_ref() {
        l.tick();
    }
}

fn build(win: &gtk::ApplicationWindow, args: &Rc<Args>, page: Page, pos: Option<f64>) -> Live {
    let root = gtk::Box::new(Orientation::Vertical, 10);
    root.add_css_class("frame");

    // encabezado
    let head = gtk::Box::new(Orientation::Horizontal, 14);
    let titles = gtk::Box::new(Orientation::Vertical, 2);
    titles.set_hexpand(true);
    titles.append(&ellipsized(&page.date_label, "date"));
    titles.append(&ellipsized(&page.summary, "dim"));
    head.append(&titles);
    let clock = label("", "clock");
    clock.set_valign(Align::Center);
    head.append(&clock);
    let close = gtk::Button::with_label("✕");
    close.add_css_class("close");
    close.set_valign(Align::Center);
    close.set_tooltip_text(Some("Cerrar (Esc)"));
    close.connect_clicked(glib::clone!(
        #[weak]
        win,
        move |_| win.close()
    ));
    head.append(&close);
    root.append(&head);

    for e in &page.errors {
        root.append(&ellipsized(&format!("⚠ {e}"), "err"));
    }

    // próxima reunión
    let next = gtk::Box::new(Orientation::Horizontal, 12);
    next.add_css_class("next");
    let texts = gtk::Box::new(Orientation::Vertical, 2);
    texts.set_hexpand(true);
    let next_label = ellipsized("", "dim");
    let next_what = ellipsized("", "what");
    texts.append(&next_label);
    texts.append(&next_what);
    next.append(&texts);
    let join = gtk::Button::with_label("Unirse");
    join.add_css_class("join");
    join.set_valign(Align::Center);
    next.append(&join);
    root.append(&next);

    if !page.all_day.is_empty() {
        let flow = gtk::FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::None);
        flow.set_max_children_per_line(4);
        for a in &page.all_day {
            let l = ellipsized(&a.title, "chip");
            l.add_css_class(&color_class(&a.color));
            flow.append(&l);
        }
        root.append(&flow);
    }

    // grilla del día
    let grid = gtk::Fixed::new();
    let grid_w = args.width - PADDING - GUTTER;
    grid.set_size_request(args.width - PADDING, page.grid_height + 2 * TOP_PAD);
    let now_line = bar("now-line", grid_w + 6, 2);
    let mut events = Vec::new();
    if page.blocks.is_empty() {
        let l = label("Sin reuniones con hora para hoy.", "dim");
        l.set_halign(Align::Center);
        l.set_margin_top(40);
        l.set_vexpand(true);
        l.set_valign(Align::Start);
        root.append(&l);
    } else {
        for h in &page.hours {
            grid.put(&label(&h.label, "hour"), 0.0, h.top as f64);
            grid.put(&bar("hour-line", grid_w, 1), GUTTER as f64, (h.top + TOP_PAD) as f64);
        }
        for b in &page.blocks {
            let badge = label("", "m");
            let inner = gtk::Box::new(if b.short { Orientation::Horizontal } else { Orientation::Vertical }, if b.short { 8 } else { 0 });
            inner.set_valign(if b.short { Align::Center } else { Align::Start });
            inner.append(&ellipsized(&b.title, "t"));
            badge.set_ellipsize(pango::EllipsizeMode::End);
            badge.set_xalign(0.0);
            badge.set_max_width_chars(if b.short { 44 } else { 1 });
            inner.append(&badge);

            let btn = gtk::Button::new();
            btn.set_child(Some(&inner));
            btn.add_css_class("ev");
            btn.add_css_class(&color_class(&b.color));
            if b.short {
                btn.add_css_class("short");
            }
            btn.set_overflow(gtk::Overflow::Hidden);
            btn.set_tooltip_text(Some(&format!("{} · {} · {}", b.title, b.time_text, b.account)));
            btn.set_size_request((grid_w as f64 * b.width / 100.0) as i32 - 4, b.height - 1);
            if b.link.is_empty() {
                btn.set_can_focus(false);
            } else {
                connect_open(&btn, win, args, b.link.clone(), b.account.clone());
            }
            let x = GUTTER as f64 + grid_w as f64 * b.left / 100.0 + 2.0;
            grid.put(&btn, x, (b.top + TOP_PAD) as f64);
            events.push((btn, badge));
        }
        now_line.set_can_target(false);
        grid.put(&now_line, 0.0, 0.0);
    }
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroll.set_child(Some(&grid));
    scroll.set_vexpand(true);
    if !page.blocks.is_empty() {
        root.append(&scroll);
    }

    // pie
    root.append(&bar("rule", -1, 1));
    root.append(&ellipsized(&page.tomorrow_label, "dim"));
    if page.tomorrow.is_empty() {
        root.append(&ellipsized("Sin reuniones.", "faint"));
    }
    let list = gtk::Box::new(Orientation::Vertical, 3);
    for t in page.tomorrow.iter().take(6) {
        let row = gtk::Box::new(Orientation::Horizontal, 8);
        row.append(&label(&t.time, "hour"));
        row.append(&dot(&t.color));
        row.append(&ellipsized(&t.title, "up"));
        list.append(&row);
    }
    if page.tomorrow.len() > 6 {
        list.append(&ellipsized(&format!("y {} más", page.tomorrow.len() - 6), "faint"));
    }
    root.append(&list);

    let meta = gtk::Box::new(Orientation::Horizontal, 14);
    if page.multi_account {
        for a in &page.legend {
            let one = gtk::Box::new(Orientation::Horizontal, 6);
            one.append(&dot(&a.color));
            one.append(&label(&a.account, "faint"));
            meta.append(&one);
        }
    }
    let synced = label(&synced_text(&page), "faint");
    meta.append(&synced);
    root.append(&meta);

    // el enlace se busca al pulsar: la próxima reunión cambia con la hora
    join.connect_clicked(glib::clone!(
        #[weak]
        win,
        #[strong]
        args,
        #[strong]
        page,
        move |_| {
            if let Some(b) = page.next(now_ms()).filter(|b| !b.join.is_empty()) {
                launch(&win, &args, &b.join, &b.account);
            }
        }
    ));

    win.set_child(Some(&root));
    let live = Live {
        page, clock, synced, next, next_label, next_what, join, events, grid, now_line, scroll,
    };
    scroll_to(&live, pos);
    live
}

impl Live {
    fn tick(&self) {
        let now = now_ms();
        if let Ok(t) = glib::DateTime::now_local().and_then(|d| d.format("%H:%M")) {
            self.clock.set_text(&t);
        }
        for ((btn, meta), b) in self.events.iter().zip(&self.page.blocks) {
            toggle(btn, "past", b.end_ms <= now);
            let mut s = String::new();
            if b.is_live(now) {
                s.push_str("EN CURSO · ");
            }
            s.push_str(&b.time_text);
            if self.page.multi_account {
                s.push_str(&format!(" · {}", b.account));
            }
            if b.join.is_empty() {
                s.push_str(" · sin enlace");
            }
            meta.set_text(&s);
        }
        match self.page.now_top(now) {
            Some(y) if !self.events.is_empty() => {
                self.now_line.set_visible(true);
                self.grid.move_(&self.now_line, GUTTER as f64 - 6.0, y + TOP_PAD as f64);
            }
            _ => self.now_line.set_visible(false),
        }
        let Some(b) = self.page.next(now) else {
            self.next.set_visible(false);
            return;
        };
        self.next.set_visible(true);
        let u = b.urgency(now);
        toggle(&self.next, "soon", u == Urgency::Soon);
        toggle(&self.next, "now", u == Urgency::Now);
        self.next_label.set_text(&b.next_label(now));
        self.next_what.set_text(&format!("{} · {}", b.title, b.time_text));
        self.join.set_visible(!b.join.is_empty());
    }
}

fn connect_open(btn: &gtk::Button, win: &gtk::ApplicationWindow, args: &Rc<Args>, link: String, account: String) {
    btn.connect_clicked(glib::clone!(
        #[weak]
        win,
        #[strong]
        args,
        move |_| launch(&win, &args, &link, &account)
    ));
}

/// Abre el enlace con redus, que elige el perfil del navegador de la cuenta,
/// y cierra el panel para no tapar la reunión.
fn launch(win: &gtk::ApplicationWindow, args: &Args, link: &str, account: &str) {
    match std::process::Command::new(&args.redus).args(["open", link, account]).status() {
        Ok(s) if s.success() => win.close(),
        Ok(s) => eprintln!("redus-panel: redus open terminó con {s}"),
        Err(e) => eprintln!("redus-panel: abriendo el enlace: {e}"),
    }
}

/// Deja la hora actual a la vista, o la posición previa si se reconstruyó.
fn scroll_to(l: &Live, pos: Option<f64>) {
    let target = pos.or(l.page.now_top(now_ms()).map(|y| (y - 200.0).max(0.0)));
    let Some(y) = target else { return };
    let adj = l.scroll.vadjustment();
    // el rango real se conoce con la primera distribución: se aplica una vez ahí
    let pending = std::cell::Cell::new(true);
    adj.connect_changed(move |adj| {
        if adj.page_size() > 0.0 && adj.upper() > 1.0 && pending.replace(false) {
            // fuera de la distribución en curso, que volvería a fijar el valor
            let adj = adj.clone();
            glib::idle_add_local_once(move || adj.set_value(y));
        }
    });
}

fn stylesheet(page: &Page) -> String {
    let mut css = String::from(include_str!("style.css"));
    let colors: BTreeSet<&str> = (page.blocks.iter().map(|b| b.color.as_str()))
        .chain(page.all_day.iter().map(|a| a.color.as_str()))
        .chain(page.tomorrow.iter().map(|t| t.color.as_str()))
        .chain(page.legend.iter().map(|l| l.color.as_str()))
        .collect();
    for c in colors {
        let k = color_class(c);
        css.push_str(&format!(
            ".redus .{k} {{ border-left-color: {c}; }}\n\
             .redus .ev.{k} {{ background: mix(#181825, {c}, .22); }}\n\
             .redus .ev.{k}:hover {{ background: mix(#181825, {c}, .34); }}\n\
             .redus .dot.{k} {{ color: {c}; }}\n"
        ));
    }
    css
}

fn color_class(hex: &str) -> String {
    format!("c{}", hex.trim_start_matches('#'))
}

fn synced_text(p: &Page) -> String {
    if p.synced.is_empty() { "Sin sincronizar".into() } else { format!("Sincronizado {}", p.synced) }
}

// Los textos van siempre con set_text (nunca markup): vienen de invitaciones.
fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class(class);
    l
}

fn ellipsized(text: &str, class: &str) -> gtk::Label {
    let l = label(text, class);
    l.set_ellipsize(pango::EllipsizeMode::End);
    l.set_xalign(0.0);
    l.set_hexpand(true);
    l.set_max_width_chars(1); // que un título largo no ensanche el panel
    l
}

fn dot(color: &str) -> gtk::Label {
    let l = label("●", "dot");
    l.add_css_class(&color_class(color));
    l
}

fn bar(class: &str, w: i32, h: i32) -> gtk::Box {
    let b = gtk::Box::new(Orientation::Horizontal, 0);
    b.add_css_class(class);
    b.set_size_request(w, h);
    b
}

fn toggle(w: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    if on { w.add_css_class(class) } else { w.remove_css_class(class) }
}

fn monitor_heights() -> Vec<i32> {
    let Some(d) = gdk::Display::default() else { return vec![] };
    let ms = d.monitors();
    (0..ms.n_items())
        .filter_map(|i| ms.item(i)?.downcast::<gdk::Monitor>().ok())
        .map(|m| m.geometry().height())
        .collect()
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
