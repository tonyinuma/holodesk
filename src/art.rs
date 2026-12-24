//! Synthetic textures only. No desktop, clipboard or window content is read.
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

pub const UNDO: [f32; 4] = [1210., 38., 330., 72.];
pub const CONFIRM: [f32; 4] = [567., 121., 466., 60.];
pub const PROFILE: [f32; 4] = [60., 38., 290., 72.];
pub const SEARCH: [f32; 4] = [366., 38., 555., 72.];
pub const CLEAR: [f32; 4] = [860., 38., 61., 72.];
pub const GROUP: [f32; 4] = [937., 38., 257., 72.];
pub const TOOLBAR: [f32; 4] = [104., 725., 1392., 147.];
pub const GLASS: [f32; 4] = [961., 741., 239., 55.];
pub const RESET: [f32; 4] = [1216., 741., 238., 55.];
const AMBER: u32 = 0xffba61;
use crate::{
    controls::{Appearance, Slider},
    filter::Profile,
};

#[derive(Default, PartialEq, Eq)]
pub struct Hud {
    pub live: bool,
    pub marks: usize,
    pub history: usize,
    pub page: usize,
    pub pages: usize,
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

impl Fonts {
    pub fn hud(&self, state: &Hud) -> Pixmap {
        hud(&self.regular, &self.bold, state)
    }
}

fn title(p: &mut Pixmap, bold: &Font, left: i32, live: bool) {
    let x = left as f32;
    rect(p, [x, 38., 330., 72.], 0x091422, 245);
    for i in 0..3 {
        let x = x + 24. + 10. * i as f32;
        line(p, &[(x, 59.), (x, 86.), (x + 6., 89.)], MINT, 255, 3.);
    }
    text(p, bold, (left + 69, 84), 31., WHITE, "HoloDesk");
    text(
        p,
        bold,
        (left + 228, 81),
        18.,
        MINT,
        if live { "EN VIVO" } else { "DEMO" },
    );
}

fn search_bar(p: &mut Pixmap, font: &Font, bold: &Font, state: &Hud) {
    rect(p, PROFILE, 0x10303b, 255);
    rect(p, [60., 38., 4., 72.], MINT, 255);
    text(p, bold, (83, 82), 22., MINT, "F2");
    text(p, bold, (130, 82), 23., WHITE, state.profile.label());
    line(p, &[(309., 69.), (316., 76.), (323., 69.)], MINT, 255, 2.5);
    rect(p, SEARCH, 0x091422, 250);
    rect(p, [366., 108., 555., 2.], MINT, 210);
    circle(p, 398., 71., 11., MINT, 255);
    circle(p, 398., 71., 8., 0x091422, 255);
    line(p, &[(405., 78.), (414., 87.)], MINT, 255, 3.);
    if state.query.is_empty() {
        text(
            p,
            font,
            (435, 82),
            22.,
            MUTED,
            "Escribe un título o una aplicación",
        );
    } else {
        // Keep the latest characters visible without spilling into the clear button.
        let mut width = 0.;
        let mut start = state.query.len();
        for (i, ch) in state.query.char_indices().rev() {
            let w = font.metrics(ch, 24.).advance_width.round();
            if width + w > 318. {
                break;
            }
            width += w;
            start = i;
        }
        let shift = if start > 0 { 25 } else { 0 };
        if start > 0 {
            text(p, font, (435, 82), 24., MUTED, "…");
        }
        text(
            p,
            font,
            (435 + shift, 82),
            24.,
            WHITE,
            &state.query[start..],
        );
        rect(p, [438. + shift as f32 + width, 60., 2., 29.], MINT, 255);
        text(p, bold, (881, 82), 25., MINT, "×");
    }
    let count = state.results.to_string();
    let width = (count.len() * 14 + 22) as f32;
    let x = 860. - width;
    rect(p, [x, 56., width, 36.], 0x153644, 255);
    text(p, bold, (x as i32 + 11, 81), 21., MINT, &count);

    rect(p, GROUP, 0x091422, 245);
    text(
        p,
        bold,
        (959, 82),
        22.,
        WHITE,
        &format!("Grupo {} / {}", state.page + 1, state.pages.max(1)),
    );
    text(
        p,
        bold,
        (1132, 82),
        21.,
        if state.pages > 1 { MINT } else { MUTED },
        "Tab",
    );

    if state.results == 0 {
        rect(p, [455., 374., 690., 152.], 0x091422, 253);
        text(p, bold, (643, 437), 34., WHITE, "Sin coincidencias");
        let msg = if !state.query.is_empty() {
            "Esc  Borrar búsqueda       F2  Cambiar perfil"
        } else {
            "F2  Cambiar perfil       F5  Actualizar ventanas"
        };
        text(p, font, (559, 486), 23., MINT, msg);
    }
}

fn toolbar(p: &mut Pixmap, font: &Font, bold: &Font, state: &Hud) {
    rect(p, TOOLBAR, 0x091422, 252);
    rect(p, [147., 810., 1307., 1.], 0x304457, 255);
    for slider in Slider::BOTH {
        let [x, _, width, _] = slider.bounds();
        let fraction = slider.fraction(state.appearance);
        let pos = x + fraction * width;
        let color = match slider {
            Slider::Opacity => MINT,
            Slider::Sharpness => 0x8ac8ff,
        };
        text(p, bold, (x as i32, 763), 22., WHITE, slider.label());
        text(
            p,
            bold,
            (x as i32 + 291, 763),
            22.,
            color,
            &format!("{} %", slider.value(state.appearance)),
        );
        rect(p, [x, 783., width, 5.], 0x344758, 255);
        if pos > x {
            rect(p, [x, 783., pos - x, 5.], color, 255);
        }
        circle(p, pos, 785.5, 9., color, 255);
        circle(p, pos, 785.5, 4., 0x091422, 255);
    }
    let glass = state.appearance.glass;
    rect(p, GLASS, if glass { 0x174139 } else { 0x152737 }, 255);
    text(p, bold, (982, 776), 20., MINT, "F3");
    text(p, font, (1021, 776), 22., WHITE, "Cristal");
    rect(
        p,
        [1117., 757., 52., 23.],
        if glass { MINT } else { 0x435969 },
        255,
    );
    circle(
        p,
        if glass { 1157. } else { 1129. },
        768.5,
        8.,
        if glass { BASE } else { WHITE },
        255,
    );
    rect(p, RESET, 0x152737, 255);
    text(p, bold, (1238, 776), 20., MINT, "F4");
    text(p, font, (1280, 776), 22., WHITE, "Restablecer");

    if state.live {
        for (x, offset, key, label) in [
            (
                147,
                55,
                "Clic",
                if state.marks > 0 {
                    "Marcar"
                } else {
                    "Maximizar"
                },
            ),
            (360, 113, "Ctrl + clic", "Elegir par"),
            (
                610,
                73,
                "Enter",
                if state.marks > 0 {
                    "Dividir"
                } else {
                    "Maximizar"
                },
            ),
            (849, 41, "F5", "Actualizar"),
            (1051, 41, "F8", "Excluir"),
            (
                1229,
                51,
                "Esc",
                if state.query.is_empty() {
                    "Bandeja"
                } else {
                    "Borrar búsqueda"
                },
            ),
        ] {
            text(p, bold, (x, 850), 21., MINT, key);
            text(p, font, (x + offset, 850), 21., WHITE, label);
        }
    } else {
        for (x, offset, key, label) in [
            (149, 53, "Clic", "Enfocar"),
            (362, 76, "Rueda", "Zoom"),
            (580, 55, "F11", "Ventanas y búsqueda"),
            (966, 74, "Inicio", "Centrar"),
            (1229, 51, "Esc", "Bandeja"),
        ] {
            text(p, bold, (x, 850), 22., MINT, key);
            text(p, font, (x + offset, 850), 22., WHITE, label);
        }
    }
}

fn hud(font: &Font, bold: &Font, state: &Hud) -> Pixmap {
    let live = state.live;
    let mut p = Pixmap::new(1600, 900).unwrap();
    if live {
        search_bar(&mut p, font, bold, state);
        if state.history == 0 {
            title(&mut p, bold, 1210, true);
        }
    } else {
        title(&mut p, bold, 635, false);
    }
    toolbar(&mut p, font, bold, state);
    if state.history > 0 {
        rect(&mut p, UNDO, 0x102e37, 255);
        rect(&mut p, [UNDO[0], UNDO[1], 4., UNDO[3]], MINT, 255);
        text(
            &mut p,
            bold,
            (1233, 83),
            26.,
            WHITE,
            &format!("Deshacer ({})", state.history),
        );
        text(&mut p, bold, (1433, 82), 21., MINT, "Ctrl+Z");
    }
    let hint = if live && state.marks == 0 {
        match state.profile {
            Profile::Work => {
                Some("Primero código y documentos. Se ocultan apps de ocio conocidas.")
            }
            Profile::Web => Some("Solo navegadores reconocidos"),
            Profile::Chat => {
                Some("Mensajería, correo y reuniones en aplicaciones o en el navegador")
            }
            Profile::Front => Some("Solo las tres primeras ventanas del escritorio al actualizar"),
            Profile::All => None,
        }
    } else {
        None
    };
    if let Some(msg) = state.notice.or(hint) {
        let width = msg
            .chars()
            .map(|ch| font.metrics(ch, 25.).advance_width.round())
            .sum::<f32>();
        let left = (1600. - width) * 0.5;
        rect(&mut p, [left - 24., 121., width + 48., 60.], 0x0b1d2b, 255);
        text(&mut p, font, (left as i32, 159), 25., WHITE, msg);
    } else if live && state.marks == 2 {
        rect(&mut p, CONFIRM, MINT, 255);
        text(
            &mut p,
            bold,
            (619, 160),
            26.,
            0x092131,
            "Enter   Dividir pantalla  50 / 50",
        );
    } else if live && state.marks == 1 {
        rect(&mut p, [466., 121., 668., 60.], 0x0b1d2b, 255);
        text(&mut p, bold, (493, 160), 24., MINT, "Izquierda lista");
        text(
            &mut p,
            font,
            (689, 160),
            24.,
            AMBER,
            "Elige la ventana de la derecha",
        );
    }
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
