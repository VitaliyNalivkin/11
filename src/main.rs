#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod glass;

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, ColorImage, FontData, FontDefinitions, FontFamily, FontId, Id, Key, Mesh,
    Painter, Pos2, Rect, Rounding, Sense, Shape, Stroke, TextureHandle, TextureOptions, Vec2,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::f32::consts::TAU;
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

const C: Color32 = Color32::from_rgb(44, 201, 255);
const TEXT: Color32 = Color32::from_rgb(205, 243, 255);
const DANGER: Color32 = Color32::from_rgb(255, 90, 77);

const BOOT_LINES: [&str; 4] = [
    "ИНИЦИАЛИЗАЦИЯ ЯДРА…",
    "ЗАГРУЗКА МОДУЛЕЙ…",
    "ПРОВЕРКА СИСТЕМ…",
    "ДОБРО ПОЖАЛОВАТЬ, СЭР.",
];
const BOOT_STEP: f32 = 0.75;
const SPLASH_END: f32 = 4.1; // когда заставка начинает растворяться

// ---------------------------------------------------------------- рисование

fn st(w: f32, c: Color32) -> Stroke {
    Stroke::new(w, c)
}

fn a8(v: f32) -> u8 {
    v.clamp(0.0, 255.0) as u8
}

fn arc(c: Pos2, r: f32, a0: f32, a1: f32, rot: f32) -> Vec<Pos2> {
    let n = ((((a1 - a0).abs().to_radians()) * r) / 2.5).ceil().max(4.0) as usize;
    (0..=n)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f32 / n as f32 + rot).to_radians();
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

/// Линия со свечением: три прохода разной толщины
fn glow(p: &Painter, pts: Vec<Pos2>, w: f32, col: Color32, a: f32) {
    for (mul, wm) in [(0.10, 4.0), (0.22, 2.2), (1.0, 1.0)] {
        p.add(Shape::line(pts.clone(), st(w * wm, col.gamma_multiply(a * mul))));
    }
}

/// Окружность из штрихов по шаблону [штрих, пропуск, ...] (в пикселях)
fn pattern_circle(p: &Painter, c: Pos2, r: f32, pattern: &[f32], rot_deg: f32, stroke: Stroke) {
    let total = TAU * r;
    let mut pos = 0.0;
    let mut i = 0;
    while pos < total {
        let len = pattern[i % pattern.len()].max(0.5);
        if i % 2 == 0 {
            let a0 = (pos / r).to_degrees();
            let a1 = ((pos + len).min(total) / r).to_degrees();
            p.add(Shape::line(arc(c, r, a0, a1, rot_deg), stroke));
        }
        pos += len;
        i += 1;
    }
}

fn spaced_text(p: &Painter, center: Pos2, text: &str, font: FontId, col: Color32, spacing: f32) {
    let widths: Vec<f32> = text.chars().map(|ch| p.fonts(|f| f.glyph_width(&font, ch))).collect();
    let total: f32 = widths.iter().sum::<f32>() + spacing * (widths.len().saturating_sub(1)) as f32;
    let mut x = center.x - total / 2.0;
    for (ch, w) in text.chars().zip(widths) {
        // мягкое свечение
        for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
            p.text(pos2(x, center.y) + d, Align2::LEFT_CENTER, ch, font.clone(), col.gamma_multiply(0.18));
        }
        p.text(pos2(x, center.y), Align2::LEFT_CENTER, ch, font.clone(), col);
        x += w + spacing;
    }
}

/// HUD-кольца (как в SVG-версии, viewBox 400)
fn draw_hud(p: &Painter, c: Pos2, diameter: f32, t: f32, a: f32, label: &str, font_size: f32) {
    let k = diameter / 400.0;
    let s = |v: f32| v * k;
    let col = |al: f32| C.gamma_multiply(a * al);
    let hair = (1.0 * k.max(0.8)).max(1.0);

    p.circle_stroke(c, s(190.0), st(s(1.5).max(1.0), col(0.9)));

    // spin-a: по часовой, 22 c
    let ra = t * 360.0 / 22.0;
    for (a0, a1, w) in [(10.0, 70.0, 7.0), (130.0, 150.0, 7.0), (220.0, 300.0, 3.0)] {
        glow(p, arc(c, s(178.0), a0, a1, ra), s(w).max(1.0), C, a);
    }

    // spin-b: против часовой, 14 c
    let rb = -t * 360.0 / 14.0;
    pattern_circle(p, c, s(160.0), &[s(2.0), s(8.0)], rb, st(hair, col(1.0)));
    for (a0, a1, w) in [(200.0, 250.0, 4.0), (320.0, 350.0, 4.0)] {
        glow(p, arc(c, s(160.0), a0, a1, rb), s(w).max(1.0), C, a);
    }

    // spin-c: риски, 36 c
    let rc = t * 360.0 / 36.0;
    for i in 0..120 {
        let ang = (i as f32 / 120.0 * 360.0 + rc).to_radians();
        let d = vec2(ang.cos(), ang.sin());
        p.line_segment([c + d * s(142.0), c + d * s(150.0)], st(hair, col(0.8)));
    }

    // spin-d: штрихи 14 6 3 6, против часовой, 9 c
    let rd = -t * 360.0 / 9.0;
    pattern_circle(p, c, s(124.0), &[s(14.0), s(6.0), s(3.0), s(6.0)], rd, st(s(2.0).max(1.0), col(1.0)));

    p.circle_stroke(c, s(100.0), st(s(2.0).max(1.0), col(1.0)));

    // внутренние дуги, 30 c
    let re = t * 360.0 / 30.0;
    for (a0, a1) in [(0.0, 100.0), (180.0, 280.0)] {
        glow(p, arc(c, s(90.0), a0, a1, re), s(3.0).max(1.0), C, a);
    }

    p.circle_filled(c, s(72.0), C.gamma_multiply(a * 0.06));
    spaced_text(p, c, label, FontId::proportional(s(font_size)), col(1.0), s(3.0));
}

fn gradient_quad(p: &Painter, r: Rect, tl: Color32, tr: Color32, br: Color32, bl: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), tl);
    m.colored_vertex(r.right_top(), tr);
    m.colored_vertex(r.right_bottom(), br);
    m.colored_vertex(r.left_bottom(), bl);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

fn panel(p: &Painter, r: Rect, a: f32) {
    let rd = Rounding::same(16.0);
    p.rect_filled(r, rd, Color32::from_white_alpha(a8(15.0 * a)));
    p.rect_stroke(r, rd, st(1.0, Color32::from_white_alpha(a8(36.0 * a))));
    p.line_segment(
        [pos2(r.left() + 14.0, r.top() + 1.0), pos2(r.right() - 14.0, r.top() + 1.0)],
        st(1.0, Color32::from_white_alpha(a8(70.0 * a))),
    );
}

fn header(p: &Painter, r: Rect, text: &str, a: f32) {
    let mut x = r.left() + 18.0;
    for ch in text.chars() {
        let rect = p.text(pos2(x, r.top() + 16.0), Align2::LEFT_TOP, ch, FontId::proportional(12.0), C.gamma_multiply(a));
        x = rect.right() + 3.5;
    }
    p.line_segment(
        [pos2(r.left() + 18.0, r.top() + 38.0), pos2(r.right() - 18.0, r.top() + 38.0)],
        st(1.0, C.gamma_multiply(a * 0.14)),
    );
}

fn bar(p: &Painter, r: Rect, ratio: f32, a: f32) {
    p.rect_filled(r, Rounding::same(2.0), C.gamma_multiply(a * 0.14));
    let w = r.width() * ratio.clamp(0.0, 1.0);
    if w > 0.5 {
        let f = Rect::from_min_size(r.min, vec2(w, r.height()));
        p.rect_filled(f.expand(2.0), Rounding::same(4.0), C.gamma_multiply(a * 0.12));
        p.rect_filled(f, Rounding::same(2.0), C.gamma_multiply(a));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Pin,
    Min,
    Max,
    Close,
}

/// Круглая кнопка в стиле JARVIS. Возвращает true при клике.
fn hud_button(ui: &mut egui::Ui, center: Pos2, icon: Icon, active: bool, t: f32, id: &str) -> bool {
    let size = 34.0;
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    let resp = ui.interact(rect, Id::new(id), Sense::click());
    let hov = resp.hovered();
    let danger = hov && icon == Icon::Close;
    let col = if danger { DANGER } else { C };
    let k = size / 32.0;
    let pt = |x: f32, y: f32| center + vec2(x - 16.0, y - 16.0) * k;
    let p = ui.painter();

    let fill = if danger {
        Color32::from_rgba_unmultiplied(255, 90, 77, 52)
    } else if active {
        Color32::from_rgba_unmultiplied(44, 201, 255, 90)
    } else if hov {
        Color32::from_rgba_unmultiplied(44, 201, 255, 56)
    } else {
        Color32::from_rgba_unmultiplied(44, 201, 255, 15)
    };
    let scale = if hov { 1.1 } else { 1.0 };
    p.circle_filled(center, 12.0 * k * scale, fill);
    p.circle_stroke(center, 12.0 * k * scale, st(1.4, col));
    p.circle_stroke(center, 12.0 * k * scale + 2.0, st(3.0, col.gamma_multiply(0.10)));

    let speed = if hov { 360.0 / 1.6 } else { 360.0 / 8.0 };
    pattern_circle(p, center, 15.0 * k * scale, &[3.0 * k, 7.0 * k], t * speed, st(1.6, col.gamma_multiply(0.7)));

    let main_st = st(1.8, col);
    let line = |pts: &[Pos2]| {
        p.add(Shape::line(pts.to_vec(), st(4.0, col.gamma_multiply(0.15))));
        p.add(Shape::line(pts.to_vec(), main_st));
    };
    match icon {
        Icon::Pin => {
            line(&[pt(16.0, 9.0), pt(16.0, 17.0)]);
            line(&[pt(12.0, 17.0), pt(20.0, 17.0)]);
            line(&[pt(16.0, 17.0), pt(16.0, 23.0)]);
        }
        Icon::Min => line(&[pt(10.0, 16.0), pt(22.0, 16.0)]),
        Icon::Max => {
            line(&[pt(10.0, 13.0), pt(10.0, 10.0), pt(13.0, 10.0)]);
            line(&[pt(19.0, 10.0), pt(22.0, 10.0), pt(22.0, 13.0)]);
            line(&[pt(22.0, 19.0), pt(22.0, 22.0), pt(19.0, 22.0)]);
            line(&[pt(13.0, 22.0), pt(10.0, 22.0), pt(10.0, 19.0)]);
        }
        Icon::Close => {
            line(&[pt(11.0, 11.0), pt(21.0, 21.0)]);
            line(&[pt(21.0, 11.0), pt(11.0, 21.0)]);
        }
    }
    if hov {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

// ---------------------------------------------------------------- данные

fn ru_weekday(i: u32) -> &'static str {
    ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"][(i % 7) as usize]
}
fn ru_month(i: u32) -> &'static str {
    [
        "января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября",
        "декабря",
    ][(i % 12) as usize]
}

fn load_logo() -> Option<ColorImage> {
    let mut paths = vec![std::path::PathBuf::from("logo.png")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.insert(0, dir.join("logo.png"));
        }
    }
    for p in paths {
        if let Ok(img) = image::open(&p) {
            let mut rgba = img.to_rgba8();
            // чёрный фон -> прозрачный (яркость становится альфой)
            for px in rgba.pixels_mut() {
                let m = px[0].max(px[1]).max(px[2]);
                px[3] = m;
            }
            let size = [rgba.width() as usize, rgba.height() as usize];
            return Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()));
        }
    }
    None
}

/// Обои рабочего стола, уменьшенные и размытые (запасное стекло)
fn load_wallpaper() -> Option<ColorImage> {
    let appdata = std::env::var("APPDATA").ok()?;
    let path = std::path::Path::new(&appdata).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let w = 480u32;
    let h = ((img.height() as f32 / img.width() as f32) * w as f32).max(1.0) as u32;
    let small = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
    let blurred = image::imageops::blur(&small, 5.0);
    Some(ColorImage::from_rgba_unmultiplied([w as usize, h as usize], blurred.as_raw()))
}

// ---------------------------------------------------------------- приложение

struct Jarvis {
    start: Instant,
    hwnd: Option<isize>,
    sys: sysinfo::System,
    last_stats: Instant,
    cpu: f32,
    ram: f32,
    cpu_show: f32,
    ram_show: f32,
    host: String,
    logo: Option<TextureHandle>,
    wall: Option<TextureHandle>,
    wall_rx: Receiver<Option<ColorImage>>,
    log: Vec<(bool, String)>,
    input: String,
    welcomed: bool,
    pinned: bool,
    was_max: bool,
    settle_until: f32,
    reapply_at: Option<f32>,
    focus_input: bool,
}

impl Jarvis {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Шрифты: DIN-подобные из Windows, если есть (кириллица поддерживается)
        let mut fonts = FontDefinitions::default();
        for (name, file, fam) in [
            ("bahn", r"C:\Windows\Fonts\bahnschrift.ttf", FontFamily::Proportional),
            ("consola", r"C:\Windows\Fonts\consola.ttf", FontFamily::Monospace),
        ] {
            if let Ok(data) = std::fs::read(file) {
                fonts.font_data.insert(name.into(), FontData::from_owned(data));
                fonts.families.entry(fam).or_default().insert(0, name.into());
            }
        }
        cc.egui_ctx.set_fonts(fonts);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let hwnd = cc.window_handle().ok().and_then(|h| match h.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get() as isize),
            _ => None,
        });
        if let Some(h) = hwnd {
            glass::set_backdrop(h, 3); // Acrylic
        }

        let logo = load_logo().map(|img| cc.egui_ctx.load_texture("logo", img, TextureOptions::LINEAR));

        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(load_wallpaper());
        });

        let mut sys = sysinfo::System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();

        Self {
            start: Instant::now(),
            hwnd,
            sys,
            last_stats: Instant::now(),
            cpu: 0.0,
            ram: 0.0,
            cpu_show: 0.0,
            ram_show: 0.0,
            host: sysinfo::System::host_name().unwrap_or_else(|| "—".into()),
            logo,
            wall: None,
            wall_rx: rx,
            log: Vec::new(),
            input: String::new(),
            welcomed: false,
            pinned: false,
            was_max: false,
            settle_until: 0.0,
            reapply_at: None,
            focus_input: true,
        }
    }

    fn say(&mut self, t: &str) {
        self.log.push((true, format!("JARVIS: {t}")));
    }

    fn reply(&self, q: &str) -> String {
        let s = q.to_lowercase();
        let has = |keys: &[&str]| keys.iter().any(|k| s.contains(k));
        let now = chrono::Local::now();
        if has(&["привет", "здравствуй", "hello", "hi"]) {
            "Приветствую, сэр.".into()
        } else if has(&["врем", "час", "time"]) {
            format!("Сейчас {}.", now.format("%H:%M:%S"))
        } else if has(&["дат", "число", "date"]) {
            format!("Сегодня {}.", now.format("%d.%m.%Y"))
        } else if has(&["помощ", "help"]) {
            "Доступно: привет, время, дата, очистить.".into()
        } else {
            "Команда не распознана. Напишите «помощь».".into()
        }
    }

    fn submit(&mut self) {
        let q = self.input.trim().to_string();
        self.input.clear();
        if q.is_empty() {
            return;
        }
        let l = q.to_lowercase();
        if l == "очистить" || l == "clear" {
            self.log.clear();
            return;
        }
        self.log.push((false, format!("> {q}")));
        let r = self.reply(&q);
        self.say(&r);
    }
}

impl eframe::App for Jarvis {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0] // полностью прозрачно: сквозь окно виден acrylic
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let t = self.start.elapsed().as_secs_f32();
        let vp = ctx.input(|i| i.viewport().clone());
        let maximized = vp.maximized.unwrap_or(false);
        let fullscreen = vp.fullscreen.unwrap_or(false);
        let focused = vp.focused.unwrap_or(true) || t < 1.0;
        let minimized = vp.minimized.unwrap_or(false);

        // Обои пришли
        if self.wall.is_none() {
            if let Ok(Some(img)) = self.wall_rx.try_recv() {
                self.wall = Some(ctx.load_texture("wall", img, TextureOptions::LINEAR));
            }
        }

        // Windows ломает acrylic после разворота и возврата (фон чернеет) — включаем заново
        let big = maximized || fullscreen;
        if self.was_max && !big {
            self.settle_until = t + 0.45;
            if let Some(h) = self.hwnd {
                glass::set_backdrop(h, 1);
                self.reapply_at = Some(t + 0.12);
            }
        }
        if let (Some(at), Some(h)) = (self.reapply_at, self.hwnd) {
            if t >= at {
                glass::set_backdrop(h, 3);
                self.reapply_at = None;
            }
        }
        self.was_max = big;

        // Запасное стекло: когда acrylic отключён системой
        let fake = big || !focused || t < self.settle_until;
        let fake_a = ctx.animate_bool_with_time(Id::new("fake"), fake, 0.12);

        // Статистика раз в секунду
        if self.last_stats.elapsed().as_secs_f32() >= 1.0 {
            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();
            self.cpu = self.sys.global_cpu_usage();
            let total = self.sys.total_memory().max(1) as f32;
            self.ram = self.sys.used_memory() as f32 / total * 100.0;
            self.last_stats = Instant::now();
        }
        self.cpu_show += (self.cpu - self.cpu_show) * 0.08;
        self.ram_show += (self.ram - self.ram_show) * 0.08;

        // Таймлайн заставки
        let splash_out = ((t - SPLASH_END) / 0.8).clamp(0.0, 1.0);
        let main_a = ((t - (SPLASH_END + 0.3)) / 0.9).clamp(0.0, 1.0);
        let logo_a = ((t - 0.2) / 1.4).clamp(0.0, 1.0) * (1.0 - splash_out);
        if t >= SPLASH_END && !self.welcomed {
            self.welcomed = true;
            self.say("Системы в норме. Чем могу помочь?");
        }

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let full = ctx.screen_rect();
            let p = ui.painter().clone();

            // ---------- стекло ----------
            if fake_a > 0.01 {
                let mon = vp.monitor_size.unwrap_or(full.size());
                let origin = vp.outer_rect.map(|r| r.min).unwrap_or(Pos2::ZERO);
                let wr = Rect::from_min_size(pos2(-origin.x, -origin.y), mon);
                let tint = Color32::from_white_alpha(a8(255.0 * fake_a));
                if let Some(w) = &self.wall {
                    let sz = w.size_vec2();
                    let (ia, ma) = (sz.x / sz.y, mon.x / mon.y);
                    let uv = if ia > ma {
                        let u = (1.0 - ma / ia) / 2.0;
                        Rect::from_min_max(pos2(u, 0.0), pos2(1.0 - u, 1.0))
                    } else {
                        let v = (1.0 - ia / ma) / 2.0;
                        Rect::from_min_max(pos2(0.0, v), pos2(1.0, 1.0 - v))
                    };
                    p.image(w.id(), wr, uv, tint);
                } else {
                    p.rect_filled(full, Rounding::ZERO, Color32::from_rgba_unmultiplied(10, 21, 32, a8(255.0 * fake_a)));
                }
                // серая матовая накидка, как у родного стекла
                p.rect_filled(full, Rounding::ZERO, Color32::from_rgba_unmultiplied(60, 68, 80, a8(107.0 * fake_a)));
            }
            // тёмно-синяя тонировка
            p.rect_filled(full, Rounding::same(8.0), Color32::from_rgba_unmultiplied(6, 14, 24, 97));
            // зеркальные блики
            let shine = 0.8 + 0.2 * (t / 9.0 * std::f32::consts::PI).sin();
            gradient_quad(
                &p,
                full,
                Color32::from_white_alpha(a8(56.0 * shine)),
                Color32::TRANSPARENT,
                Color32::from_white_alpha(a8(22.0 * shine)),
                Color32::TRANSPARENT,
            );
            p.rect_stroke(full.shrink(0.5), Rounding::same(8.0), st(1.0, Color32::from_white_alpha(40)));
            p.line_segment(
                [pos2(full.left() + 12.0, full.top() + 1.0), pos2(full.right() - 12.0, full.top() + 1.0)],
                st(1.0, Color32::from_white_alpha(80)),
            );

            // ---------- верхняя панель ----------
            let title = Rect::from_min_size(full.min, vec2(full.width(), 54.0));
            let btn_w = 34.0 + 8.0;
            let drag = ui.interact(
                Rect::from_min_max(title.min, pos2(title.max.x - btn_w * 4.0 - 14.0, title.max.y)),
                Id::new("drag"),
                Sense::click_and_drag(),
            );
            if drag.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }

            let dot_a = 0.65 + 0.35 * (t * 3.14).sin();
            let dc = pos2(full.left() + 24.0, title.center().y);
            p.circle_filled(dc, 7.0, C.gamma_multiply(0.12 * dot_a));
            p.circle_filled(dc, 4.0, C.gamma_multiply(dot_a));
            let mut x = full.left() + 40.0;
            for ch in "J.A.R.V.I.S".chars() {
                let r = p.text(pos2(x, title.center().y), Align2::LEFT_CENTER, ch, FontId::proportional(14.0), C);
                x = r.right() + 3.5;
            }
            p.text(
                pos2(x + 10.0, title.center().y + 1.0),
                Align2::LEFT_CENTER,
                "// SYSTEM ONLINE",
                FontId::proportional(10.0),
                C.gamma_multiply(0.55),
            );

            let by = title.center().y;
            let bx = |i: usize| full.right() - 14.0 - 17.0 - btn_w * i as f32;
            if hud_button(ui, pos2(bx(0), by), Icon::Close, false, t, "b_close") {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if hud_button(ui, pos2(bx(1), by), Icon::Max, false, t, "b_max") {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            if hud_button(ui, pos2(bx(2), by), Icon::Min, false, t, "b_min") {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            if hud_button(ui, pos2(bx(3), by), Icon::Pin, self.pinned, t, "b_pin") {
                self.pinned = !self.pinned;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.pinned {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
            }

            // ---------- заставка ----------
            if splash_out < 1.0 {
                let c = pos2(full.center().x, full.center().y - 14.0);
                let d = 360.0 * (1.0 + 0.15 * splash_out);
                if let Some(logo) = &self.logo {
                    let r = Rect::from_center_size(c, Vec2::splat(d));
                    p.image(
                        logo.id(),
                        r,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::from_white_alpha(a8(255.0 * logo_a)),
                    );
                } else {
                    draw_hud(&p, c, d, t, logo_a, "J.A.R.V.I.S", 34.0);
                }
                let k = ((t / BOOT_STEP) as usize).min(BOOT_LINES.len());
                if k > 0 {
                    p.text(
                        pos2(c.x, c.y + d / 2.0 + 22.0),
                        Align2::CENTER_CENTER,
                        BOOT_LINES[k - 1],
                        FontId::monospace(12.0),
                        C.gamma_multiply(1.0 - splash_out),
                    );
                }
            }

            // ---------- основной интерфейс ----------
            if main_a > 0.01 {
                let a = main_a;
                let body = Rect::from_min_max(full.min + vec2(18.0, 54.0), full.max - vec2(18.0, 18.0));
                let left = Rect::from_min_size(body.min, vec2(220.0, body.height()));
                let right = Rect::from_min_max(pos2(body.max.x - 280.0, body.min.y), body.max);
                let center = Rect::from_min_max(pos2(left.max.x + 16.0, body.min.y), pos2(right.min.x - 16.0, body.max.y));

                // левая панель
                panel(&p, left, a);
                header(&p, left, "СИСТЕМА", a);
                let lx = left.left() + 18.0;
                let rx = left.right() - 18.0;
                let mut y = left.top() + 54.0;
                for (name, val, shown) in [("CPU", self.cpu, self.cpu_show), ("RAM", self.ram, self.ram_show)] {
                    p.text(pos2(lx, y), Align2::LEFT_TOP, name, FontId::proportional(13.0), TEXT.gamma_multiply(a * 0.9));
                    p.text(pos2(rx, y), Align2::RIGHT_TOP, format!("{:.0}%", val), FontId::proportional(13.0), C.gamma_multiply(a));
                    bar(&p, Rect::from_min_size(pos2(lx, y + 22.0), vec2(rx - lx, 4.0)), shown / 100.0, a);
                    y += 40.0;
                }
                p.text(pos2(lx, y), Align2::LEFT_TOP, "УЗЕЛ", FontId::proportional(13.0), TEXT.gamma_multiply(a * 0.9));
                p.text(pos2(rx, y), Align2::RIGHT_TOP, &self.host, FontId::proportional(13.0), C.gamma_multiply(a));

                use chrono::Datelike;
                let now = chrono::Local::now();
                p.text(
                    pos2(lx, left.bottom() - 52.0),
                    Align2::LEFT_BOTTOM,
                    now.format("%H:%M:%S").to_string(),
                    FontId::proportional(34.0),
                    C.gamma_multiply(a),
                );
                let date = format!(
                    "{}, {} {} {}",
                    ru_weekday(now.weekday().num_days_from_monday()),
                    now.day(),
                    ru_month(now.month0()),
                    now.year()
                )
                .to_uppercase();
                p.text(pos2(lx, left.bottom() - 40.0), Align2::LEFT_TOP, date, FontId::proportional(11.0), TEXT.gamma_multiply(a * 0.65));

                // ядро
                let d = center.width().min(center.height()).min(440.0);
                draw_hud(&p, center.center(), d, t, a, "J.A.R.V.I.S", 30.0);

                // консоль
                panel(&p, right, a);
                header(&p, right, "КОНСОЛЬ", a);
                let input_r = Rect::from_min_max(
                    pos2(right.left() + 14.0, right.bottom() - 14.0 - 38.0),
                    pos2(right.right() - 14.0, right.bottom() - 14.0),
                );
                let log_r = Rect::from_min_max(
                    pos2(right.left() + 18.0, right.top() + 48.0),
                    pos2(right.right() - 18.0, input_r.top() - 10.0),
                );
                let lp = p.with_clip_rect(log_r);
                let mut yb = log_r.bottom();
                for (ai, text) in self.log.iter().rev() {
                    let col = if *ai { C.gamma_multiply(a) } else { TEXT.gamma_multiply(a * 0.6) };
                    let g = lp.layout(text.clone(), FontId::monospace(12.0), col, log_r.width());
                    yb -= g.size().y + 5.0;
                    lp.galley(pos2(log_r.left(), yb), g, col);
                    if yb < log_r.top() - 40.0 {
                        break;
                    }
                }

                // поле ввода
                let focused_in = ctx.memory(|m| m.has_focus(Id::new("cmd")));
                p.rect_filled(input_r, Rounding::same(12.0), Color32::from_black_alpha(a8(50.0 * a)));
                if focused_in {
                    p.rect_stroke(input_r.expand(2.0), Rounding::same(13.0), st(3.0, C.gamma_multiply(a * 0.14)));
                }
                p.rect_stroke(input_r, Rounding::same(12.0), st(1.0, C.gamma_multiply(a * 0.45)));
                p.text(
                    pos2(input_r.left() + 12.0, input_r.center().y),
                    Align2::LEFT_CENTER,
                    ">",
                    FontId::monospace(14.0),
                    C.gamma_multiply(a),
                );
                let te = egui::TextEdit::singleline(&mut self.input)
                    .id(Id::new("cmd"))
                    .frame(false)
                    .hint_text("Введите команду…")
                    .font(FontId::monospace(13.0))
                    .text_color(TEXT);
                let resp = ui.put(
                    Rect::from_min_max(pos2(input_r.left() + 30.0, input_r.top() + 4.0), pos2(input_r.right() - 10.0, input_r.bottom() - 4.0)),
                    te,
                );
                if self.focus_input && main_a > 0.95 {
                    resp.request_focus();
                    self.focus_input = false;
                }
                if resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                    self.submit();
                    resp.request_focus();
                }
            }
        });

        if !minimized {
            ctx.request_repaint(); // анимация колец
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("J.A.R.V.I.S")
            .with_inner_size([1040.0, 680.0])
            .with_min_inner_size([760.0, 520.0])
            .with_decorations(false)
            .with_transparent(true),
        vsync: true,
        ..Default::default()
    };
    eframe::run_native("J.A.R.V.I.S", options, Box::new(|cc| Ok(Box::new(Jarvis::new(cc)))))
}
