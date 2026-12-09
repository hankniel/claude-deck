//! A pannable, zoomable drawing surface for diagram models.

use super::draw::{self, set};
use super::inspector::{Inspect, Panel};
use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub enum Reaction {
    None,
    Redraw,
    /// Open a file (path, line) or URL.
    Open(String, Option<u32>),
    /// Redraw and bring this content point to the middle of the view.
    Center(f64, f64),
    /// Put this text in the prompt of the Claude session the diagram belongs to.
    Ask(String),
    /// The content changed a lot (another zoom level): fit it to the view again.
    Refit,
    /// Ask for a line of text (title, initial text), then run the action with the text appended.
    Input(String, String, String),
}

/// Prefix of an `on_open` call that is really an Ask (keeps `Diagram::new`'s signature).
pub const ASK: &str = "claude-ask:";

pub trait Model: 'static {
    /// Content size in diagram units.
    fn size(&self) -> (f64, f64);
    fn draw(&self, cr: &cairo::Context, w: &gtk::DrawingArea);
    fn hover(&mut self, _p: Option<(f64, f64)>) -> bool {
        false
    }
    fn tooltip(&self, _p: (f64, f64)) -> Option<String> {
        None
    }
    fn click(&mut self, _p: (f64, f64), _n: i32, _mods: gdk::ModifierType) -> Reaction {
        Reaction::None
    }
    /// Start dragging an item under p (true) instead of panning.
    fn grab(&mut self, _p: (f64, f64)) -> bool {
        false
    }
    fn drag(&mut self, _dx: f64, _dy: f64) {}
    fn release(&mut self) {}
    /// True while the model has a transition running (the view keeps redrawing).
    fn animating(&self) -> bool {
        false
    }
    /// Details of the selection for the side panel (None hides it).
    fn inspect(&self) -> Option<Inspect> {
        None
    }
    /// Run an action from the side panel ("clear" is sent by Esc and the panel's close button).
    fn act(&mut self, _action: &str) -> Reaction {
        Reaction::None
    }
    /// The agent just used these files; true when something should light up.
    fn activity(&mut self, _acts: &[claude_deck::canvas::store::Activity]) -> bool {
        false
    }
}

/// Ease-out cubic over `ms` since `start`: 0 → 1.
pub fn ease(start: std::time::Instant, ms: f64) -> f64 {
    let t = (start.elapsed().as_secs_f64() * 1000.0 / ms).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

struct St {
    scale: Cell<f64>,
    ox: Cell<f64>,
    oy: Cell<f64>,
    fitted: Cell<bool>,
    dragging_item: Cell<bool>,
    start: Cell<(f64, f64)>,
    last: Cell<(f64, f64)>,
    moved: Cell<bool>,
    pointer: Cell<(f64, f64)>,
    pinch_scale: Cell<f64>,
    /// Smallest zoom a fit may choose (readability over seeing everything).
    min_fit: Cell<f64>,
    /// Where to centre after a fit when the whole content doesn't fit.
    anchor: Cell<Option<(f64, f64)>>,
    /// The user panned or zoomed: resizes no longer re-fit.
    touched: Cell<bool>,
    /// View size at the last fit.
    fit_size: Cell<(i32, i32)>,
    /// A frame clock callback is running (camera or model transition).
    ticking: Cell<bool>,
    /// Camera transition: from (scale, ox, oy) to target, started at.
    cam: Cell<Option<((f64, f64, f64), (f64, f64, f64), std::time::Instant)>>,
}

pub struct Diagram<M: Model> {
    /// The canvas (overlays go here); `widget()` is the canvas plus the side panel.
    pub root: gtk::Overlay,
    outer: gtk::Box,
    panel: Panel,
    on_open: Rc<dyn Fn(String, Option<u32>)>,
    pub area: gtk::DrawingArea,
    pub model: Rc<RefCell<M>>,
    pub tools: gtk::Box,
    st: Rc<St>,
}

impl<M: Model> Diagram<M> {
    pub fn new(model: M, on_open: Rc<dyn Fn(String, Option<u32>)>) -> Rc<Diagram<M>> {
        let area = gtk::DrawingArea::new();
        area.set_hexpand(true);
        area.set_vexpand(true);
        area.set_focusable(true);
        area.set_has_tooltip(true);
        let root = gtk::Overlay::new();
        root.set_child(Some(&area));

        let zoom = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        zoom.add_css_class("linked");
        zoom.add_css_class("osd-tools");
        zoom.set_halign(gtk::Align::End);
        zoom.set_valign(gtk::Align::End);
        zoom.set_margin_end(14);
        zoom.set_margin_bottom(14);
        let b_out = gtk::Button::from_icon_name("zoom-out-symbolic");
        let b_fit = gtk::Button::from_icon_name("zoom-fit-best-symbolic");
        let b_in = gtk::Button::from_icon_name("zoom-in-symbolic");
        b_out.set_tooltip_text(Some("Zoom out (mouse wheel)"));
        b_fit.set_tooltip_text(Some("Fit to view"));
        b_in.set_tooltip_text(Some("Zoom in"));
        for b in [&b_out, &b_fit, &b_in] {
            zoom.append(b);
        }
        root.add_overlay(&zoom);
        let tools = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        tools.set_halign(gtk::Align::Start);
        tools.set_valign(gtk::Align::Start);
        tools.set_margin_start(12);
        tools.set_margin_top(10);
        root.add_overlay(&tools);

        let panel = Panel::new();
        let outer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        root.set_hexpand(true);
        outer.append(&root);
        outer.append(&panel.root);
        let d = Rc::new(Diagram {
            root,
            outer,
            panel,
            on_open,
            area,
            model: Rc::new(RefCell::new(model)),
            tools,
            st: Rc::new(St {
                scale: Cell::new(1.0),
                ox: Cell::new(0.0),
                oy: Cell::new(0.0),
                fitted: Cell::new(false),
                dragging_item: Cell::new(false),
                start: Cell::new((0.0, 0.0)),
                last: Cell::new((0.0, 0.0)),
                moved: Cell::new(false),
                pointer: Cell::new((0.0, 0.0)),
                pinch_scale: Cell::new(1.0),
                min_fit: Cell::new(0.15),
                anchor: Cell::new(None),
                touched: Cell::new(false),
                fit_size: Cell::new((0, 0)),
                ticking: Cell::new(false),
                cam: Cell::new(None),
            }),
        });

        d.add_minimap();
        let weak_area = d.area.downgrade();
        crate::theme::watch(move || match weak_area.upgrade() {
            Some(a) => {
                a.queue_draw();
                true
            }
            None => false,
        });
        let (m, st) = (d.model.clone(), d.st.clone());
        let me = Rc::downgrade(&d);
        d.area.set_draw_func(move |a, cr, w, h| {
            let t = draw::theme();
            if !crate::theme::bg_active() {
                set(cr, t.bg, 1.0);
                let _ = cr.paint();
            }
            // a view that was resized before the user moved it fits again
            if st.fitted.get() && !st.touched.get() && st.cam.get().is_none() && st.fit_size.get() != (w, h) {
                st.fitted.set(false);
            }
            if !st.fitted.get() && w > 0 && h > 0 {
                if let Some(me) = me.upgrade() {
                    me.fit_to(w as f64, h as f64);
                }
            }
            let s = st.scale.get();
            // dot grid
            let step = 22.0 * s;
            if step > 6.0 {
                set(cr, t.fg, if t.dark { 0.10 } else { 0.13 });
                let (ox, oy) = (st.ox.get().rem_euclid(step), st.oy.get().rem_euclid(step));
                let mut y = oy;
                while y < h as f64 {
                    let mut x = ox;
                    while x < w as f64 {
                        cr.rectangle(x, y, 1.2, 1.2);
                        x += step;
                    }
                    y += step;
                }
                let _ = cr.fill();
            }
            cr.save().ok();
            cr.translate(st.ox.get(), st.oy.get());
            cr.scale(s, s);
            m.borrow().draw(cr, a);
            cr.restore().ok();
        });

        // pan / item drag
        let drag = gtk::GestureDrag::new();
        drag.set_button(1);
        let (m, st, a) = (d.model.clone(), d.st.clone(), d.area.clone());
        let to_c = Self::to_content_fn(&d.st);
        drag.connect_drag_begin(move |_, x, y| {
            st.moved.set(false);
            st.start.set((st.ox.get(), st.oy.get()));
            st.last.set((0.0, 0.0));
            st.dragging_item.set(m.borrow_mut().grab(to_c(x, y)));
            a.grab_focus();
        });
        let (m, st, a) = (d.model.clone(), d.st.clone(), d.area.clone());
        drag.connect_drag_update(move |_, dx, dy| {
            if dx.abs() + dy.abs() > 3.0 {
                st.moved.set(true);
            }
            if st.dragging_item.get() {
                let (lx, ly) = st.last.get();
                let s = st.scale.get();
                m.borrow_mut().drag((dx - lx) / s, (dy - ly) / s);
                st.last.set((dx, dy));
            } else {
                st.cam.set(None);
                st.touched.set(true);
                let (sx, sy) = st.start.get();
                st.ox.set(sx + dx);
                st.oy.set(sy + dy);
            }
            a.queue_draw();
        });
        let (m, st, a) = (d.model.clone(), d.st.clone(), d.area.clone());
        drag.connect_drag_end(move |_, _, _| {
            if st.dragging_item.get() {
                st.dragging_item.set(false);
                m.borrow_mut().release();
                a.queue_draw();
            }
        });
        d.area.add_controller(drag);

        let click = gtk::GestureClick::new();
        click.set_button(1);
        let me_click = Rc::downgrade(&d);
        let (m, st) = (d.model.clone(), d.st.clone());
        let to_c = Self::to_content_fn(&d.st);
        click.connect_released(move |g, n, x, y| {
            if st.moved.get() {
                return;
            }
            let mods = g.current_event_state();
            let r = m.borrow_mut().click(to_c(x, y), n, mods);
            if let Some(me) = me_click.upgrade() {
                me.react(r);
            }
        });
        d.area.add_controller(click);

        let keys = gtk::EventControllerKey::new();
        let me = Rc::downgrade(&d);
        keys.connect_key_pressed(move |_, key, _, _| {
            let action = match key {
                gdk::Key::Escape => "clear",
                gdk::Key::Delete => "delete",
                _ => return glib::Propagation::Proceed,
            };
            if let Some(me) = me.upgrade() {
                let r = me.model.borrow_mut().act(action);
                me.react(r);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        d.area.add_controller(keys);

        let motion = gtk::EventControllerMotion::new();
        let (m, st, a) = (d.model.clone(), d.st.clone(), d.area.clone());
        let to_c = Self::to_content_fn(&d.st);
        motion.connect_motion(move |_, x, y| {
            st.pointer.set((x, y));
            if !st.dragging_item.get() && m.borrow_mut().hover(Some(to_c(x, y))) {
                a.queue_draw();
            }
        });
        let (m, a) = (d.model.clone(), d.area.clone());
        motion.connect_leave(move |_| {
            if m.borrow_mut().hover(None) {
                a.queue_draw();
            }
        });
        d.area.add_controller(motion);

        let (m, _st) = (d.model.clone(), d.st.clone());
        let to_c = Self::to_content_fn(&d.st);
        d.area.connect_query_tooltip(move |_, x, y, _, tip| match m.borrow().tooltip(to_c(x as f64, y as f64)) {
            Some(t) => {
                tip.set_text(Some(&t));
                true
            }
            None => false,
        });

        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        let me = Rc::downgrade(&d);
        scroll.connect_scroll(move |c, dx, dy| {
            let Some(me) = me.upgrade() else { return glib::Propagation::Proceed };
            let mods = c.current_event_state();
            let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
            let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
            let px = c.unit() == gdk::ScrollUnit::Surface;
            // a mouse wheel zooms about the pointer (Shift+wheel pans sideways); a touchpad's
            // two-finger scroll pans, and zooms with Ctrl or a pinch
            if (ctrl || !px) && !shift {
                let f = if px { (1.0 - dy * 0.01).clamp(0.8, 1.25) } else { 1.15f64.powf(-dy) };
                let (x, y) = me.st.pointer.get();
                me.zoom_at(f, x, y);
            } else {
                let k = if px { 1.0 } else { 40.0 };
                // Shift+wheel: vertical wheel turns into a sideways pan
                let (dx, dy) = if shift && !px && dx == 0.0 { (dy, 0.0) } else { (dx, dy) };
                me.st.touched.set(true);
                me.st.ox.set(me.st.ox.get() - dx * k);
                me.st.oy.set(me.st.oy.get() - dy * k);
                me.area.queue_draw();
            }
            glib::Propagation::Stop
        });
        d.area.add_controller(scroll);

        let pinch = gtk::GestureZoom::new();
        let me = Rc::downgrade(&d);
        pinch.connect_begin(move |_, _| {
            if let Some(me) = me.upgrade() {
                me.st.pinch_scale.set(1.0);
            }
        });
        let me = Rc::downgrade(&d);
        pinch.connect_scale_changed(move |g, s| {
            let Some(me) = me.upgrade() else { return };
            let f = s / me.st.pinch_scale.get();
            me.st.pinch_scale.set(s);
            let (x, y) = g.bounding_box_center().unwrap_or(me.st.pointer.get());
            me.zoom_at(f, x, y);
        });
        d.area.add_controller(pinch);

        let me = Rc::downgrade(&d);
        b_in.connect_clicked(move |_| {
            if let Some(me) = me.upgrade() {
                me.zoom_center(1.25);
            }
        });
        let me = Rc::downgrade(&d);
        b_out.connect_clicked(move |_| {
            if let Some(me) = me.upgrade() {
                me.zoom_center(0.8);
            }
        });
        let me = Rc::downgrade(&d);
        b_fit.connect_clicked(move |_| {
            if let Some(me) = me.upgrade() {
                me.fit();
            }
        });
        d
    }

    /// A small overview in the corner, shown while the content is larger than the view:
    /// everything at a glance, the visible part framed; click or drag on it to move there.
    fn add_minimap(self: &Rc<Self>) {
        const MW: f64 = 190.0;
        const MH: f64 = 120.0;
        let mini = gtk::DrawingArea::new();
        mini.set_content_width(MW as i32);
        mini.set_content_height(MH as i32);
        mini.add_css_class("osd-tools");
        mini.add_css_class("minimap");
        mini.set_halign(gtk::Align::End);
        mini.set_valign(gtk::Align::End);
        mini.set_margin_end(14);
        mini.set_margin_bottom(58);
        mini.set_visible(false);
        self.root.add_overlay(&mini);
        // where the content sits inside the minimap: (scale, x offset, y offset)
        let place = {
            let m = self.model.clone();
            move || {
                let (cw, ch) = m.borrow().size();
                let k = ((MW - 12.0) / cw.max(1.0)).min((MH - 12.0) / ch.max(1.0));
                (k, (MW - cw * k) / 2.0, (MH - ch * k) / 2.0)
            }
        };
        let (m, st, a) = (self.model.clone(), self.st.clone(), self.area.clone());
        let pl = place.clone();
        mini.set_draw_func(move |mw, cr, _, _| {
            let t = draw::theme();
            let (k, x0, y0) = pl();
            draw::rounded(cr, 0.0, 0.0, MW, MH, 10.0);
            cr.clip();
            cr.save().ok();
            cr.translate(x0, y0);
            cr.scale(k, k);
            cr.push_group();
            m.borrow().draw(cr, mw);
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(0.8);
            cr.restore().ok();
            // the visible part of the main view
            let s = st.scale.get();
            let (vx, vy) = (-st.ox.get() / s, -st.oy.get() / s);
            let (vw, vh) = (a.width() as f64 / s, a.height() as f64 / s);
            set(cr, t.accent, 0.14);
            cr.rectangle(x0 + vx * k, y0 + vy * k, vw * k, vh * k);
            let _ = cr.fill_preserve();
            set(cr, t.accent, 0.9);
            cr.set_line_width(1.5);
            let _ = cr.stroke();
        });
        // follow the main view; show only when not everything is in sight
        let (m, st, a, mn) = (self.model.clone(), self.st.clone(), self.area.clone(), mini.clone());
        let last = Cell::new((0.0f64, 0.0f64, 0.0f64, 0i32, 0i32));
        let frames = Cell::new(0u32);
        self.area.add_tick_callback(move |_, _| {
            // cheap unless the camera moved (or ~twice a second, for content changes)
            let now = (st.scale.get(), st.ox.get(), st.oy.get(), a.width(), a.height());
            frames.set(frames.get().wrapping_add(1));
            if now == last.get() && frames.get() % 30 != 0 {
                return glib::ControlFlow::Continue;
            }
            last.set(now);
            let (cw, ch) = m.borrow().size();
            let s = st.scale.get();
            let (w, h) = (a.width() as f64, a.height() as f64);
            let (x0, y0) = (st.ox.get(), st.oy.get());
            let fits = x0 >= -2.0 && y0 >= -2.0 && x0 + cw * s <= w + 2.0 && y0 + ch * s <= h + 2.0;
            let want = !fits && w > 380.0 && h > 300.0;
            if mn.is_visible() != want {
                mn.set_visible(want);
            }
            if want {
                mn.queue_draw();
            }
            glib::ControlFlow::Continue
        });
        let jump = {
            let (st, a) = (self.st.clone(), self.area.clone());
            let pl = place.clone();
            move |x: f64, y: f64| {
                let (k, x0, y0) = pl();
                let (cx, cy) = ((x - x0) / k, (y - y0) / k);
                let s = st.scale.get();
                st.cam.set(None);
                st.touched.set(true);
                st.ox.set(a.width() as f64 / 2.0 - cx * s);
                st.oy.set(a.height() as f64 / 2.0 - cy * s);
                a.queue_draw();
            }
        };
        let drag = gtk::GestureDrag::new();
        let j = jump.clone();
        drag.connect_drag_begin(move |_, x, y| j(x, y));
        let j = jump.clone();
        drag.connect_drag_update(move |g, dx, dy| {
            if let Some((x, y)) = g.start_point() {
                j(x + dx, y + dy);
            }
        });
        mini.add_controller(drag);
    }

    fn to_content_fn(st: &Rc<St>) -> impl Fn(f64, f64) -> (f64, f64) + 'static {
        let st = st.clone();
        move |x, y| {
            let s = st.scale.get();
            ((x - st.ox.get()) / s, (y - st.oy.get()) / s)
        }
    }

    /// The camera (scale, ox, oy) that fits the content into w × h.
    fn fit_target(&self, w: f64, h: f64) -> (f64, f64, f64) {
        let (cw, ch) = self.model.borrow().size();
        let (cw, ch) = (cw.max(1.0), ch.max(1.0));
        let fit = ((w - 60.0) / cw).min((h - 80.0) / ch);
        let s = fit.clamp(self.st.min_fit.get().min(1.0), 1.0);
        if s > fit + 1e-6 {
            // doesn't fit at a readable size: start at the anchor (or the left middle)
            let (ax, ay) = self.st.anchor.get().unwrap_or(((w / 2.0 - 30.0) / s, ch / 2.0));
            (s, w / 2.0 - ax * s, h / 2.0 - ay * s)
        } else {
            (s, (w - cw * s) / 2.0, ((h - ch * s) / 2.0).max(16.0))
        }
    }

    fn fit_to(&self, w: f64, h: f64) {
        self.st.fit_size.set((w as i32, h as i32));
        let (s, ox, oy) = self.fit_target(w, h);
        self.st.scale.set(s);
        self.st.ox.set(ox);
        self.st.oy.set(oy);
        self.st.fitted.set(true);
    }

    /// Move the camera smoothly.
    fn glide(&self, to: (f64, f64, f64)) {
        let from = (self.st.scale.get(), self.st.ox.get(), self.st.oy.get());
        self.st.cam.set(Some((from, to, std::time::Instant::now())));
        self.kick();
    }

    /// Redraw on every frame while the camera or the model is in transition.
    pub fn kick(&self) {
        self.area.queue_draw();
        if self.st.ticking.get() {
            return;
        }
        self.st.ticking.set(true);
        let (st, m) = (self.st.clone(), self.model.clone());
        self.area.add_tick_callback(move |a, _| {
            let mut busy = m.borrow().animating();
            if let Some((from, to, at)) = st.cam.get() {
                let k = ease(at, 240.0);
                let lerp = |x: f64, y: f64| x + (y - x) * k;
                st.scale.set(lerp(from.0, to.0));
                st.ox.set(lerp(from.1, to.1));
                st.oy.set(lerp(from.2, to.2));
                if k >= 1.0 {
                    st.cam.set(None);
                } else {
                    busy = true;
                }
            }
            a.queue_draw();
            if busy {
                glib::ControlFlow::Continue
            } else {
                st.ticking.set(false);
                glib::ControlFlow::Break
            }
        });
    }

    pub fn fit(&self) {
        let (w, h) = (self.area.width() as f64, self.area.height() as f64);
        if w > 0.0 && h > 0.0 {
            self.st.fitted.set(true);
            self.st.touched.set(false);
            self.st.fit_size.set((w as i32, h as i32));
            self.glide(self.fit_target(w, h));
        } else {
            self.st.fitted.set(false);
            self.area.queue_draw();
        }
    }

    /// Fit again (smoothly) after the content changed a lot.
    pub fn refit(&self) {
        if self.area.width() > 0 && self.st.fitted.get() {
            self.fit();
        } else {
            self.st.fitted.set(false);
            self.kick();
        }
    }

    fn zoom_at(&self, f: f64, x: f64, y: f64) {
        self.st.cam.set(None);
        self.st.touched.set(true);
        let s0 = self.st.scale.get();
        let s1 = (s0 * f).clamp(0.08, 4.0);
        let k = s1 / s0;
        self.st.ox.set(x - (x - self.st.ox.get()) * k);
        self.st.oy.set(y - (y - self.st.oy.get()) * k);
        self.st.scale.set(s1);
        self.area.queue_draw();
    }

    /// Zoom buttons: an eased zoom about the middle of the view.
    fn zoom_center(&self, f: f64) {
        self.st.touched.set(true);
        let (x, y) = (self.area.width() as f64 / 2.0, self.area.height() as f64 / 2.0);
        let s0 = self.st.scale.get();
        let s1 = (s0 * f).clamp(0.08, 4.0);
        let k = s1 / s0;
        self.glide((s1, x - (x - self.st.ox.get()) * k, y - (y - self.st.oy.get()) * k));
    }

    /// Bring a content point to the middle of the view, smoothly.
    pub fn center_on(&self, x: f64, y: f64) {
        self.st.touched.set(true);
        let s = self.st.scale.get();
        self.glide((s, self.area.width() as f64 / 2.0 - x * s, self.area.height() as f64 / 2.0 - y * s));
    }

    /// Fits never zoom out below `min`; the view then starts centred on `anchor`.
    pub fn set_fit(&self, min: f64, anchor: Option<(f64, f64)>) {
        self.st.min_fit.set(min);
        self.st.anchor.set(anchor);
    }

    pub fn redraw(&self) {
        self.kick();
    }

    pub fn widget(&self) -> gtk::Widget {
        self.outer.clone().upcast()
    }

    /// Apply what the model asked for after a click or an action, and refresh the side panel.
    pub fn react(self: &Rc<Self>, r: Reaction) {
        match r {
            Reaction::None => {}
            Reaction::Redraw => self.kick(),
            Reaction::Open(p, l) => (self.on_open)(p, l),
            Reaction::Center(x, y) => {
                self.kick();
                self.center_on(x, y);
            }
            Reaction::Ask(text) => (self.on_open)(format!("{ASK}{text}"), None),
            Reaction::Refit => self.fit(),
            Reaction::Input(title, initial, action) => self.ask_text(&title, &initial, &action),
        }
        self.refresh_panel();
    }

    /// A dialog with one text field; on Enter or Apply the model runs `action` + the text.
    pub fn ask_text(self: &Rc<Self>, title: &str, initial: &str, action: &str) {
        use adw::prelude::*;
        let alert = adw::AlertDialog::new(Some(title), None);
        let entry = gtk::Entry::new();
        entry.set_text(initial);
        entry.set_width_chars(44);
        entry.set_activates_default(true);
        alert.set_extra_child(Some(&entry));
        alert.add_response("cancel", "Cancel");
        alert.add_response("apply", "Apply");
        alert.set_response_appearance("apply", adw::ResponseAppearance::Suggested);
        alert.set_default_response(Some("apply"));
        alert.set_close_response("cancel");
        let me = Rc::downgrade(self);
        let action = action.to_string();
        alert.connect_response(None, move |_, r| {
            let Some(me) = me.upgrade() else { return };
            if r == "apply" {
                let a = format!("{action}{}", entry.text());
                let r = me.model.borrow_mut().act(&a);
                me.react(r);
            }
        });
        alert.present(Some(&self.area));
    }

    /// Hand the agent's latest tool use to the model (live highlights).
    pub fn activity(&self, acts: &[claude_deck::canvas::store::Activity]) {
        if self.model.borrow_mut().activity(acts) {
            self.kick();
        }
    }

    pub fn refresh_panel(self: &Rc<Self>) {
        let ins = self.model.borrow().inspect();
        let me = Rc::downgrade(self);
        let act: Rc<dyn Fn(String)> = Rc::new(move |a: String| {
            let Some(me) = me.upgrade() else { return };
            // run after the click that triggered it: the panel is rebuilt by the action
            glib::idle_add_local_once(move || {
                let r = me.model.borrow_mut().act(&a);
                me.react(r);
            });
        });
        self.panel.show(ins, act);
    }
}
