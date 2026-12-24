//! Local panel art, labels and controls. Titles are drawn only in memory.
use fontdue::{Font, FontSettings};
use std::{f32::consts::TAU, path::PathBuf};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

const MINT: u32 = 0x72f9de;
const WHITE: u32 = 0xecf6fd;
const MUTED: u32 = 0x96afc3;
const BASE: u32 = 0x101d2c;

fn paint(rgb: u32, alpha: u8) -> Paint<'static> {
    let [_, r, g, b] = rgb.to_be_bytes();
    let mut p = Paint::default();
    p.set_color_rgba8(r, g, b, alpha);
    p.anti_alias = true;
    p
}

fn rect(pic: &mut Pixmap, bounds: [f32; 4], color: u32, alpha: u8) {
    let [x, y, w, h] = bounds;
    pic.fill_rect(
        Rect::from_xywh(x, y, w, h).unwrap(),
        &paint(color, alpha),
        Transform::identity(),
        None,
    );
}

fn circle(pic: &mut Pixmap, x: f32, y: f32, r: f32, color: u32, alpha: u8) {
    let path = PathBuilder::from_circle(x, y, r).unwrap();
    pic.fill_path(
        &path,
        &paint(color, alpha),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

fn line(pic: &mut Pixmap, points: &[(f32, f32)], color: u32, alpha: u8, width: f32) {
    let mut path = PathBuilder::new();
    path.move_to(points[0].0, points[0].1);
    for &(x, y) in &points[1..] {
        path.line_to(x, y);
    }
    let stroke = Stroke {
        width,
        ..Default::default()
    };
    pic.stroke_path(
        &path.finish().unwrap(),
        &paint(color, alpha),
        &stroke,
        Transform::identity(),
        None,
    );
}

fn text(pic: &mut Pixmap, font: &Font, pos: (i32, i32), size: f32, color: u32, value: &str) {
    let [_, r, g, b] = color.to_be_bytes();
    let (mut pen, baseline) = pos;
    let (width, height) = (pic.width() as i32, pic.height() as i32);
    let data = pic.data_mut();
    for ch in value.chars() {
        let (m, mask) = font.rasterize(ch, size);
        for (i, alpha) in mask.into_iter().enumerate().filter(|(_, a)| *a != 0) {
            let x = pen + m.xmin + (i % m.width) as i32;
            let y = baseline - m.ymin - m.height as i32 + (i / m.width) as i32;
            if x < 0 || x >= width || y < 0 || y >= height {
                continue;
            }
            let start = ((y * width + x) * 4) as usize;
            for (dst, src) in data[start..start + 4].iter_mut().zip([r, g, b, 255]) {
                *dst =
                    ((*dst as u16 * (255 - alpha as u16) + src as u16 * alpha as u16) / 255) as u8;
            }
        }
        pen += m.advance_width.round() as i32;
    }
}

fn header(pic: &mut Pixmap, font: &Font, label: &str, accent: u32) {
    rect(pic, [0., 0., 1200., 86.], BASE, 255);
    rect(pic, [0., 85., 1200., 1.], WHITE, 42);
    circle(pic, 51., 43., 11., accent, 255);
    text(pic, font, (84, 57), 39., WHITE, label);
    for i in 0..3 {
        circle(pic, 1093. + 27. * i as f32, 43., 5., MUTED, 220);
    }
}

fn editor(font: &Font, mono: &Font) -> Pixmap {
    let mut p = Pixmap::new(1200, 820).unwrap();
    p.fill(Color::from_rgba8(15, 22, 39, 255));
    header(&mut p, font, "Editor   /   scene.rs", 0xb39aff);
    rect(&mut p, [0., 86., 100., 734.], 0x080e20, 150);
    rect(&mut p, [100., 315., 1100., 59.], 0x9374ff, 31);
    rect(&mut p, [100., 315., 5., 59.], 0xb39aff, 225);
    for (i, (color, value)) in [
        (0x899bba, "// Cámara cilíndrica"),
        (0xd5abff, "fn panel(angle: f32) {"),
        (WHITE, "    let x = angle.sin();"),
        (WHITE, "    let z = -angle.cos();"),
        (WHITE, "    let y = 0.0;"),
        (WHITE, ""),
        (0x83d8ff, "    let center = vec3("),
        (MINT, "        x, y, z"),
        (0x83d8ff, "    );"),
        (WHITE, "}"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 173 + i as i32 * 61;
        text(
            &mut p,
            mono,
            (22, y),
            35.,
            0x687999,
            &format!("{:>2}", i + 1),
        );
        text(&mut p, mono, (139, y), 44., color, value);
    }
    p
}

fn orbit(font: &Font, mono: &Font) -> Pixmap {
    let mut p = Pixmap::new(1200, 820).unwrap();
    p.fill(Color::from_rgba8(6, 19, 30, 255));
    for x in (0..1200).step_by(50) {
        rect(&mut p, [x as f32, 86., 1., 734.], MINT, 18);
    }
    for y in (100..820).step_by(50) {
        rect(&mut p, [0., y as f32, 1200., 1.], MINT, 18);
    }
    for i in (0..80).rev() {
        circle(&mut p, 600., 446., 5. * i as f32 + 1., 0x097e90, 3);
    }
    for i in 0..120 {
        let (s, c) = (i as f32 * TAU / 120.).sin_cos();
        let r = if i % 5 == 0 { 326. } else { 320. };
        line(
            &mut p,
            &[
                (600. + c * 315., 445. + s * 315.),
                (600. + c * r, 445. + s * r),
            ],
            MINT,
            117,
            2.,
        );
    }
    for i in 0..96 {
        let a = i as f32 * TAU / 96.;
        let (s, c) = a.sin_cos();
        let bend = 2. * a + 0.7;
        let points: Vec<_> = (0..=96)
            .map(|j| {
                let (u, v) = (j as f32 * TAU / 96.).sin_cos();
                let r = 212. + 95. * v * bend.cos() - 44. * u * bend.sin();
                let h = 95. * v * bend.sin() + 44. * u * bend.cos();
                let x = r * c;
                let y = r * s * 0.63 + h * 0.85;
                (600. + x * 0.93 + y * 0.37, 445. + y * 0.93 - x * 0.37)
            })
            .collect();
        let color = if c + s > 0.5 {
            0xadffe0
        } else if s < -0.6 {
            0x73a4ff
        } else {
            0x4cead9
        };
        line(&mut p, &points, color, 24, 7.);
        line(&mut p, &points, color, 185, 2.3);
    }
    header(&mut p, font, "Estudio   /   Órbita", MINT);
    text(&mut p, mono, (42, 154), 25., MUTED, "FIG. 02");
    text(&mut p, mono, (42, 776), 25., MINT, "X  Y  Z");
    text(&mut p, mono, (982, 776), 25., MUTED, "MALLA  3D");
    p
}

fn landscape(font: &Font) -> Pixmap {
    let mut p = Pixmap::new(1200, 820).unwrap();
    for y in 0..820 {
        let t = (y as f32 / 580.).min(1.);
        let rgb = (99 + (156. * t) as u32) << 16 | (82 + (108. * t) as u32) << 8 | 151;
        rect(&mut p, [0., y as f32, 1200., 1.], rgb, 255);
    }
    circle(&mut p, 792., 377., 168., 0xffdbac, 65);
    circle(&mut p, 792., 377., 125., 0xffedbf, 255);
    for (i, color) in [0xcd7c87, 0x995679, 0x613f6d, 0x38315a, 0x171e3a]
        .into_iter()
        .enumerate()
    {
        let mut path = PathBuilder::new();
        path.move_to(0., 820.);
        let k = i as f32;
        for x in (0..=1200).step_by(3) {
            let u = x as f32;
            let wave = (u * 0.006 + k * 1.7).sin() * 65.
                + (u * 0.015 - k).cos() * 27.
                + (u * 0.062 + k).cos() * 6.
                + (u * 0.13).sin() * 3.;
            path.line_to(u, 420. + k * 78. - wave);
        }
        path.line_to(1200., 820.);
        path.close();
        p.fill_path(
            &path.finish().unwrap(),
            &paint(color, 255),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    header(&mut p, font, "Galería   /   Atardecer", 0xffba8a);
    p
}

pub const GEAR: [f32; 4] = [1514., 28., 58., 58.];
pub const DRAWER: [f32; 4] = [1144., 98., 428., 778.];
pub const PROFILE: [f32; 4] = [1170., 155., 376., 44.];
pub const GLASS: [f32; 4] = [1170., 337., 168., 44.];
pub const RESET: [f32; 4] = [1350., 337., 196., 44.];
pub const SHORTCUT: [f32; 4] = [1170., 394., 376., 44.];
pub const UNDO: [f32; 4] = [1170., 448., 376., 44.];
pub const CONFIRM: [f32; 4] = [670., 812., 260., 54.];
pub const CLEAR: [f32; 4] = [980., 32., 55., 50.];
pub const SEARCH: [f32; 4] = [565., 32., 470., 50.];
pub const ALL: [f32; 4] = [635., 416., 330., 68.];

use crate::{
    controls::{Appearance, Slider},
    filter::Profile,
};
#[derive(Default, PartialEq, Eq)]
pub struct Hud {
    pub live: bool,
    pub settings: bool,
    pub shortcut: &'static str,
    pub marks: usize,
    pub history: usize,
    pub notice: Option<&'static str>,
    pub appearance: Appearance,
    pub query: String,
    pub profile: Profile,
    pub results: usize,
}

pub struct Fonts {
    regular: Font,
    bold: Font,
}

fn rounded(p: &mut Pixmap, b: [f32; 4], r: f32, c: u32, a: u8) {
    let [x, y, w, h] = b;
    let mut path = PathBuilder::new();
    path.move_to(x + r, y);
    path.line_to(x + w - r, y);
    path.quad_to(x + w, y, x + w, y + r);
    path.line_to(x + w, y + h - r);
    path.quad_to(x + w, y + h, x + w - r, y + h);
    path.line_to(x + r, y + h);
    path.quad_to(x, y + h, x, y + h - r);
    path.line_to(x, y + r);
    path.quad_to(x, y, x + r, y);
    path.close();
    p.fill_path(
        &path.finish().unwrap(),
        &paint(c, a),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

fn width(font: &Font, size: f32, value: &str) -> i32 {
    value
        .chars()
        .map(|c| font.metrics(c, size).advance_width.round() as i32)
        .sum()
}
fn fit(font: &Font, size: f32, value: &str, limit: i32) -> String {
    if width(font, size, value) <= limit {
        return value.into();
    }
    let mut remaining = limit - width(font, size, "…");
    let mut s: String = value
        .chars()
        .take_while(|&c| {
            remaining -= font.metrics(c, size).advance_width.round() as i32;
            remaining >= 0
        })
        .collect();
    s.push('…');
    s
}
fn center(p: &mut Pixmap, font: &Font, at: (i32, i32), size: f32, color: u32, s: &str) {
    text(
        p,
        font,
        (at.0 - width(font, size, s) / 2, at.1),
        size,
        color,
        s,
    );
}

impl Fonts {
    pub fn hud(&self, state: &Hud) -> Pixmap {
        hud(&self.regular, &self.bold, state)
    }
    pub fn card(&self, title: &str, app: &str, minimized: bool) -> Pixmap {
        let mut p = Pixmap::new(600, 410).unwrap();
        p.fill(Color::from_rgba8(11, 24, 39, 255));
        for i in 0..4 {
            circle(&mut p, 300., 138., 102. - i as f32 * 15., 0x34cbcc, 7);
        }
        rounded(&mut p, [255., 95., 90., 84.], 20., 0x174151, 255);
        let initial = app.chars().next().unwrap_or('?').to_uppercase().to_string();
        center(&mut p, &self.bold, (300, 153), 48., MINT, &initial);
        center(
            &mut p,
            &self.bold,
            (300, 235),
            34.,
            WHITE,
            &fit(&self.bold, 34., app, 534),
        );
        center(
            &mut p,
            &self.regular,
            (300, 282),
            25.,
            0xc7d9e7,
            &fit(&self.regular, 25., title, 534),
        );
        if minimized {
            line(&mut p, &[(209., 342.), (226., 342.)], MINT, 255, 3.);
            text(&mut p, &self.bold, (240, 350), 23., MINT, "Minimizada");
        } else {
            center(
                &mut p,
                &self.regular,
                (300, 350),
                20.,
                MUTED,
                "Vista previa",
            );
        }
        p
    }
}

fn gear(p: &mut Pixmap, open: bool) {
    let (x, y) = (1543., 57.);
    let bg = if open { 0x164347 } else { 0x0b1929 };
    circle(p, x, y, 29., 0x385564, 255);
    circle(p, x, y, 28., bg, 253);
    if open {
        for dx in [-9., 9.] {
            line(p, &[(x - dx, y - 9.), (x + dx, y + 9.)], MINT, 255, 2.8);
        }
    } else {
        for i in 0..8 {
            let (s, c) = (TAU * i as f32 / 8.).sin_cos();
            line(
                p,
                &[(x + c * 10., y + s * 10.), (x + c * 15., y + s * 15.)],
                WHITE,
                255,
                4.6,
            );
        }
        circle(p, x, y, 12., WHITE, 255);
        circle(p, x, y, 9., bg, 255);
        circle(p, x, y, 5.5, WHITE, 255);
        circle(p, x, y, 3., bg, 255);
    }
}

fn drawer(p: &mut Pixmap, f: &Font, b: &Font, s: &Hud) {
    rounded(p, DRAWER, 24., 0x395467, 255);
    rounded(p, [1145., 99., 426., 776.], 23., 0x0a1625, 255);
    text(p, b, (1172, 137), 25., WHITE, "Ajustes");
    text(p, b, (1452, 134), 15., MINT, "HoloDesk");
    for area in [PROFILE, GLASS, RESET, SHORTCUT, UNDO] {
        rounded(p, area, 10., 0x162a3b, 255);
    }
    let profile = if s.live { s.profile.label() } else { "Demo" };
    text(p, f, (1184, 184), 18., MUTED, "Perfil");
    text(p, b, (1260, 184), 19., WHITE, profile);
    if s.live {
        text(p, b, (1504, 184), 16., MINT, "F2");
    }
    for slider in Slider::BOTH {
        let [x, y, w, _] = slider.bounds();
        let color = match slider {
            Slider::Opacity => MINT,
            Slider::Sharpness => 0x8ac8ff,
        };
        text(p, b, (x as i32, y as i32 + 20), 18., WHITE, slider.label());
        let v = format!("{} %", slider.value(s.appearance));
        text(
            p,
            b,
            ((x + w) as i32 - width(b, 18., &v), y as i32 + 20),
            18.,
            color,
            &v,
        );
        let pos = slider.fraction(s.appearance) * w;
        rect(p, [x, y + 35., w, 4.], 0x32485b, 255);
        if pos > 0. {
            rect(p, [x, y + 35., pos, 4.], color, 255);
        }
        circle(p, x + pos, y + 37., 7., color, 255);
        circle(p, x + pos, y + 37., 3., BASE, 255);
    }
    text(p, b, (1184, 365), 16., MINT, "F3");
    text(p, f, (1216, 365), 18., WHITE, "Cristal");
    rounded(
        p,
        [1289., 350., 36., 18.],
        9.,
        if s.appearance.glass { MINT } else { 0x455c70 },
        255,
    );
    circle(
        p,
        if s.appearance.glass { 1316. } else { 1298. },
        359.,
        6.,
        if s.appearance.glass { BASE } else { WHITE },
        255,
    );
    text(p, b, (1365, 365), 16., MINT, "F4");
    text(p, f, (1401, 365), 18., WHITE, "Restablecer");
    text(p, f, (1184, 422), 18., WHITE, "Atajo global");
    text(
        p,
        b,
        (1513 - width(b, 17., s.shortcut), 422),
        17.,
        MINT,
        s.shortcut,
    );
    text(p, b, (1521, 422), 19., MUTED, "›");
    text(
        p,
        f,
        (1184, 476),
        18.,
        if s.history == 0 { MUTED } else { WHITE },
        &format!("Deshacer ({})", s.history),
    );
    text(p, b, (1472, 476), 17., MINT, "Ctrl+Z");
    text(p, b, (1172, 528), 16., MINT, "ATAJOS");
    rect(p, [1260., 522., 285., 1.], 0x335062, 255);
    for (i, (key, label)) in [
        ("Clic", "Maximizar"),
        ("Ctrl+clic", "Marcar"),
        ("Enter", "Confirmar"),
        ("Tab", "Siguiente"),
        ("←  →", "Elegir"),
        ("↑  ↓", "Zoom"),
        ("Ctrl+← →", "Opacidad"),
        ("Ctrl+↑ ↓", "Nitidez"),
        ("Escribir", "Buscar"),
        ("Retroceso", "Borrar"),
        ("F5", "Actualizar"),
        ("F8", "Excluir"),
        ("Inicio", "Centrar"),
        ("F11", "Alternar vista"),
        ("Esc", "Volver"),
        ("Ctrl+Q", "Salir"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 1172 + 194 * (i % 2) as i32;
        let y = 556 + 34 * (i / 2) as i32;
        let k = width(b, 15., key);
        rounded(
            p,
            [x as f32, y as f32 - 17., (k + 14) as f32, 24.],
            6.,
            0x1a3043,
            255,
        );
        text(p, b, (x + 7, y), 15., 0xa2eae0, key);
        text(p, f, (x + 22 + k, y), 16., WHITE, label);
    }
    rect(p, [1172., 817., 372., 1.], 0x335062, 255);
    text(p, b, (1172, 850), 16., MINT, "Ctrl+Alt+Mayús+F11");
    text(p, f, (1366, 850), 16., WHITE, "Salida global");
}

fn hud(font: &Font, bold: &Font, state: &Hud) -> Pixmap {
    let mut p = Pixmap::new(1600, 900).unwrap();
    if state.live && state.results == 0 {
        rounded(&mut p, ALL, 18., 0x0b1929, 247);
        let label = if !state.query.is_empty() || state.profile != Profile::All {
            "Mostrar todas"
        } else {
            "Actualizar ventanas"
        };
        center(&mut p, bold, (800, 458), 23., MINT, label);
    }
    if !state.query.is_empty() {
        rounded(&mut p, SEARCH, 19., 0x0b1929, 255);
        let q = &state.query;
        let mut start = 0;
        while width(font, 21., &q[start..]) > 380 {
            start += q[start..].chars().next().unwrap().len_utf8();
        }
        text(&mut p, font, (590, 65), 21., WHITE, &q[start..]);
        text(&mut p, bold, (996, 65), 22., MINT, "×");
    }
    if let Some(notice) = state.notice {
        let w = width(font, 19., notice) + 48;
        rounded(
            &mut p,
            [800. - w as f32 / 2., 811., w as f32, 54.],
            18.,
            0x0b1929,
            255,
        );
        center(&mut p, font, (800, 845), 19., WHITE, notice);
    } else if state.live && state.marks == 2 {
        rounded(&mut p, CONFIRM, 17., MINT, 255);
        center(&mut p, bold, (800, 847), 21., BASE, "Dividir   ·   Enter");
    }
    if state.settings {
        drawer(&mut p, font, bold, state);
    }
    gear(&mut p, state.settings);
    p
}

fn standby(font: &Font, bold: &Font) -> Pixmap {
    let mut p = Pixmap::new(1200, 820).unwrap();
    p.fill(Color::from_rgba8(7, 20, 34, 255));
    for (index, width) in [112., 74., 44.].into_iter().enumerate() {
        rect(
            &mut p,
            [540., 276. + index as f32 * 26., width, 8.],
            MINT,
            230,
        );
    }
    text(&mut p, bold, (347, 427), 52., WHITE, "Esperando ventana");
    text(
        &mut p,
        font,
        (239, 503),
        34.,
        MUTED,
        "Abre una ventana visible y pulsa F5 para actualizar.",
    );
    p
}

pub fn textures() -> Result<([Pixmap; 5], Fonts), String> {
    let root =
        PathBuf::from(std::env::var_os("SystemRoot").ok_or("Falta SystemRoot")?).join("Fonts");
    let load = |name: &str| -> Result<Font, String> {
        let bytes = std::fs::read(root.join(name)).map_err(|e| format!("{name}: {e}"))?;
        Font::from_bytes(bytes, FontSettings::default()).map_err(str::to_owned)
    };
    let regular = load("segoeui.ttf")?;
    let bold = load("segoeuib.ttf").unwrap_or_else(|_| regular.clone());
    let mono = load("consola.ttf").unwrap_or_else(|_| regular.clone());
    Ok((
        [
            hud(&regular, &bold, &Hud::default()),
            editor(&regular, &mono),
            orbit(&regular, &mono),
            landscape(&regular),
            standby(&regular, &bold),
        ],
        Fonts { regular, bold },
    ))
}
