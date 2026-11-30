//! Icônes vectorielles [Lucide](https://lucide.dev) embarquées (licence ISC).
//!
//! Les icônes sont stockées sous forme de données de path SVG (voir `icons/data.rs`,
//! généré depuis lucide-icons/lucide v0.265.0) puis converties en polylignes à
//! l'exécution et dessinées avec des primitives egui. Aucune dépendance aux polices
//! d'émojis du système : le rendu est identique partout et net à toutes les tailles.

mod data;

use eframe::egui::{Color32, Painter, Pos2, Stroke};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Polylignes normalisées d'une icône (espace 24 × 24, trait de largeur 2).
static PARSED: OnceLock<HashMap<&'static str, Vec<Vec<(f32, f32)>>>> = OnceLock::new();

fn parsed() -> &'static HashMap<&'static str, Vec<Vec<(f32, f32)>>> {
    PARSED.get_or_init(|| {
        data::ICON_PATHS
            .iter()
            .map(|(name, d)| (*name, parse_path(d)))
            .collect()
    })
}

/// Polylignes normalisées (espace 24 × 24) d'une icône, pour les rendus
/// personnalisés (export image logiciel, par exemple).
pub fn polylines(name: &str) -> &'static [Vec<(f32, f32)>] {
    static EMPTY: Vec<Vec<(f32, f32)>> = Vec::new();
    parsed().get(name).map(|v| v.as_slice()).unwrap_or(&EMPTY)
}

/// Traduit le champ `icon` d'un nœud (valeurs du modèle) vers un nom d'icône Lucide.
pub fn map_icon(raw: &str) -> &'static str {
    match raw {
        "branch" | "git-fork" | "git-branch" => "git-fork",
        "bulb" | "lightbulb" => "lightbulb",
        "calendar" => "calendar",
        "sparkles" => "sparkles",
        "shapes" => "shapes",
        "layers" => "layers",
        "flag" => "flag",
        "book" | "book-open" => "book-open",
        "image" => "image",
        "node" | "dot" | "circle" => "circle",
        _ => "circle",
    }
}

/// Dessine une icône centrée sur `center`, de taille `size` px (côté du carré).
/// Largeur de trait proportionnelle à l'icône, caps ronds (style Lucide).
pub fn draw(painter: &Painter, center: Pos2, size: f32, color: Color32, name: &str) {
    let s = size / 24.0;
    let stroke_width = (2.0 * s).max(1.0);
    let stroke = Stroke::new(stroke_width, color);
    if let Some(subs) = parsed().get(name) {
        for sub in subs {
            let points: Vec<Pos2> = sub
                .iter()
                .map(|(x, y)| Pos2::new(center.x + (x - 12.0) * s, center.y + (y - 12.0) * s))
                .collect();
            painter.line(points, stroke);
            // Caps ronds (comme `stroke-linecap: round` en SVG).
            for p in sub.iter().map(|(x, y)| {
                Pos2::new(center.x + (x - 12.0) * s, center.y + (y - 12.0) * s)
            }) {
                painter.circle_filled(p, stroke_width * 0.5, color);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Parseur de données de path SVG → polylignes aplaties.
// Supporte M/L/H/V/C/S/Q/T/A/Z et leurs équivalents relatifs. Les arcs (A)
// sont convertis en points échantillonnés (spécification SVG, appendice A).
// ---------------------------------------------------------------------------

fn parse_path(d: &str) -> Vec<Vec<(f32, f32)>> {
    let mut tokens = Vec::new();
    let bytes: Vec<char> = d.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_alphabetic() {
            tokens.push(Token::Cmd(c));
            i += 1;
        } else if c.is_ascii_digit() || c == '-' || c == '.' {
            let start = i;
            // Un nombre ne contient qu'au plus un point décimal : dans « .7.7 »
            // (deux nombres 0.7), le second point démarre un nouveau nombre.
            let mut seen_dot = c == '.';
            // Premier caractère consommé (chiffre, signe ou point décimal).
            i += 1;
            while i < bytes.len() {
                let n = bytes[i];
                if n.is_ascii_digit() {
                    i += 1;
                } else if n == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else if n == 'e' || n == 'E' {
                    // Exposant : suivi (optionnel) d'un signe puis de chiffres.
                    let mut j = i + 1;
                    if j < bytes.len() && (bytes[j] == '+' || bytes[j] == '-') {
                        j += 1;
                    }
                    if j < bytes.len() && bytes[j].is_ascii_digit() {
                        while j < bytes.len() && bytes[j].is_ascii_digit() {
                            j += 1;
                        }
                        i = j;
                    } else {
                        break; // 'e' isolé : n'appartient pas au nombre
                    }
                } else {
                    // Un '-' démarre un nouveau nombre (ex. « 2-3 » → 2 et -3) :
                    // c'est la convention des données de path SVG.
                    break;
                }
            }
            let s: String = bytes[start..i].iter().collect();
            if let Ok(v) = s.parse::<f64>() {
                tokens.push(Token::Num(v as f32));
            }
        } else {
            i += 1; // séparateurs ignorés
        }
    }

    let mut subs: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut prev_c: Option<(f32, f32)> = None;
    let mut prev_q: Option<(f32, f32)> = None;
    let mut last: char = '\0';
    let mut ti = 0;

    macro_rules! num {
        () => {{
            let v = match tokens.get(ti) {
                Some(Token::Num(n)) => *n,
                _ => return subs,
            };
            ti += 1;
            v
        }};
    }
    macro_rules! add {
        ($x:expr, $y:expr) => {
            cur.push(($x, $y))
        };
    }

    while ti < tokens.len() {
        let c = match tokens[ti] {
            Token::Cmd(c) => {
                ti += 1;
                c
            }
            Token::Num(_) => {
                // Commande implicite : L après M/m, répétition de la dernière sinon.
                if last == '\0' {
                    continue;
                } else if last == 'M' {
                    'L'
                } else if last == 'm' {
                    'l'
                } else {
                    last
                }
            }
        };
        let rel = c.is_ascii_lowercase();
        let up = c.to_ascii_uppercase();

        match up {
            'M' => {
                let (mut x, mut y) = (num!(), num!());
                if rel {
                    x += cx;
                    y += cy;
                }
                if !cur.is_empty() {
                    subs.push(std::mem::take(&mut cur));
                }
                cx = x;
                cy = y;
                sx = x;
                sy = y;
                add!(x, y);
            }
            'L' => {
                let (mut x, mut y) = (num!(), num!());
                if rel {
                    x += cx;
                    y += cy;
                }
                cx = x;
                cy = y;
                add!(x, y);
            }
            'H' => {
                let mut x = num!();
                if rel {
                    x += cx;
                }
                cx = x;
                add!(cx, cy);
            }
            'V' => {
                let mut y = num!();
                if rel {
                    y += cy;
                }
                cy = y;
                add!(cx, cy);
            }
            'C' => {
                let a = [num!(), num!(), num!(), num!(), num!(), num!()];
                let (x1, y1, x2, y2, x, y) = if rel {
                    (a[0] + cx, a[1] + cy, a[2] + cx, a[3] + cy, a[4] + cx, a[5] + cy)
                } else {
                    (a[0], a[1], a[2], a[3], a[4], a[5])
                };
                for k in 1..=16 {
                    let t = k as f32 / 16.0;
                    let q = 1.0 - t;
                    add!(
                        q * q * q * cx + 3.0 * q * q * t * x1 + 3.0 * q * t * t * x2 + t * t * t * x,
                        q * q * q * cy + 3.0 * q * q * t * y1 + 3.0 * q * t * t * y2 + t * t * t * y
                    );
                }
                prev_c = Some((x2, y2));
                cx = x;
                cy = y;
            }
            'S' => {
                let a = [num!(), num!(), num!(), num!()];
                let (x2, y2, x, y) = if rel {
                    (a[0] + cx, a[1] + cy, a[2] + cx, a[3] + cy)
                } else {
                    (a[0], a[1], a[2], a[3])
                };
                let (x1, y1) = match prev_c {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                for k in 1..=16 {
                    let t = k as f32 / 16.0;
                    let q = 1.0 - t;
                    add!(
                        q * q * q * cx + 3.0 * q * q * t * x1 + 3.0 * q * t * t * x2 + t * t * t * x,
                        q * q * q * cy + 3.0 * q * q * t * y1 + 3.0 * q * t * t * y2 + t * t * t * y
                    );
                }
                prev_c = Some((x2, y2));
                cx = x;
                cy = y;
            }
            'Q' => {
                let a = [num!(), num!(), num!(), num!()];
                let (x1, y1, x, y) = if rel {
                    (a[0] + cx, a[1] + cy, a[2] + cx, a[3] + cy)
                } else {
                    (a[0], a[1], a[2], a[3])
                };
                for k in 1..=12 {
                    let t = k as f32 / 13.0;
                    let q = 1.0 - t;
                    add!(
                        q * q * cx + 2.0 * q * t * x1 + t * t * x,
                        q * q * cy + 2.0 * q * t * y1 + t * t * y
                    );
                }
                prev_q = Some((x1, y1));
                cx = x;
                cy = y;
            }
            'T' => {
                let a = [num!(), num!()];
                let (x, y) = if rel { (a[0] + cx, a[1] + cy) } else { (a[0], a[1]) };
                let (x1, y1) = match prev_q {
                    Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                    None => (cx, cy),
                };
                for k in 1..=12 {
                    let t = k as f32 / 13.0;
                    let q = 1.0 - t;
                    add!(
                        q * q * cx + 2.0 * q * t * x1 + t * t * x,
                        q * q * cy + 2.0 * q * t * y1 + t * t * y
                    );
                }
                prev_q = Some((x1, y1));
                cx = x;
                cy = y;
            }
            'A' => {
                let (rx0, ry0, rot, fa, fs) = (num!(), num!(), num!(), num!(), num!());
                let (mut x, mut y) = (num!(), num!());
                if rel {
                    x += cx;
                    y += cy;
                }
                draw_arc(&mut cur, cx, cy, rx0, ry0, rot, fa, fs, x, y);
                cx = x;
                cy = y;
            }
            'Z' => {
                if !cur.is_empty() {
                    cur.push((sx, sy));
                    subs.push(std::mem::take(&mut cur));
                }
                cx = sx;
                cy = sy;
                prev_c = None;
                prev_q = None;
            }
            _ => {}
        }
        if up != 'Z' {
            prev_c = if matches!(up, 'C' | 'S') { prev_c } else { None };
            prev_q = if matches!(up, 'Q' | 'T') { prev_q } else { None };
        }
        last = c;
    }
    if !cur.is_empty() {
        subs.push(cur);
    }
    subs
}

enum Token {
    Cmd(char),
    Num(f32),
}

/// Échantillonne un arc elliptique (conversion point final → paramétrique centre).
#[allow(clippy::too_many_arguments)]
fn draw_arc(
    cur: &mut Vec<(f32, f32)>,
    cx: f32,
    cy: f32,
    rx0: f32,
    ry0: f32,
    rot: f32,
    fa: f32,
    fs: f32,
    x: f32,
    y: f32,
) {
    if rx0 == 0.0 || ry0 == 0.0 {
        cur.push((x, y));
        return;
    }
    let (mut rx, mut ry) = (rx0.abs(), ry0.abs());
    let phi = (rot % 360.0).to_radians();
    let (cos_phi, sin_phi) = (phi.cos(), phi.sin());
    let dx = (cx - x) / 2.0;
    let dy = (cy - y) / 2.0;
    let x1p = cos_phi * dx + sin_phi * dy;
    let y1p = -sin_phi * dx + cos_phi * dy;
    let lam = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }
    let sign = if fa != fs { 1.0 } else { -1.0 };
    let numr = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let co = if den != 0.0 {
        sign * (numr / den).max(0.0).sqrt()
    } else {
        0.0
    };
    let cxp = co * rx * y1p / ry;
    let cyp = -co * ry * x1p / rx;
    let cx0 = cos_phi * cxp - sin_phi * cyp + (cx + x) / 2.0;
    let cy0 = sin_phi * cxp + cos_phi * cyp + (cy + y) / 2.0;

    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let l = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
        let mut a = (dot / l).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            a = -a;
        }
        a
    };
    let th1 = ang(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dth = ang(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if fs == 0.0 && dth > 0.0 {
        dth -= std::f32::consts::TAU;
    }
    if fs != 0.0 && dth < 0.0 {
        dth += std::f32::consts::TAU;
    }
    for k in 1..=16 {
        let t = k as f32 / 16.0;
        let th = th1 + dth * t;
        cur.push((
            cx0 + rx * th.cos() * cos_phi - ry * th.sin() * sin_phi,
            cy0 + rx * th.cos() * sin_phi + ry * th.sin() * cos_phi,
        ));
    }
}
