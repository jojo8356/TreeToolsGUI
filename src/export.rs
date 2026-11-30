//! Export de l'arbre en image (PNG / JPG), rendu **100 % logiciel** : aucun
//! reproche GPU ni capture d'écran, le résultat est identique sur toutes les
//! plateformes. Formes antialiasées par champ de distance (SDF), texte rasterisé
//! avec la même police qu'egui (Ubuntu-Light, embarquée dans `assets/`).

use crate::icons;
use crate::theme::{self, color};
use crate::tree::{Document, Node};
use ab_glyph::{Font as _, FontRef, Glyph, GlyphId, Point, PxScaleFont, ScaleFont as _};
use eframe::egui::Color32;
use image::{ExtendedColorType, ImageEncoder};

/// Police embarquée : exactement celle qu'egui utilise pour l'interface
/// (Ubuntu-Light, licence Ubuntu Font Licence 1.0 — voir `assets/README.md`).
const FONT_BYTES: &[u8] = include_bytes!("../assets/Ubuntu-Light.ttf");

const TRUNC: usize = 17;
const MARGIN: f32 = 70.0;
const MAX_DIM: f32 = 8000.0;

/// Format de fichier d'export.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImgFormat {
    Png,
    Jpeg,
}

impl ImgFormat {
    pub fn label(self) -> &'static str {
        match self {
            ImgFormat::Png => "PNG (sans perte)",
            ImgFormat::Jpeg => "JPG (compressé)",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            ImgFormat::Png => "png",
            ImgFormat::Jpeg => "jpg",
        }
    }
}

/// Niveau de qualité : Optimale = taille naturelle (1×), Haute qualité = 2×
/// (image deux fois plus grande, plus nette) et JPG à compression minimale.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImgQuality {
    Optimale,
    Max,
}

impl ImgQuality {
    pub fn label(self) -> &'static str {
        match self {
            ImgQuality::Optimale => "Optimale",
            ImgQuality::Max => "Qualité maximale",
        }
    }
    pub fn scale(self) -> f32 {
        match self {
            ImgQuality::Optimale => 1.0,
            ImgQuality::Max => 2.0,
        }
    }
    pub fn jpeg_quality(self) -> u8 {
        match self {
            ImgQuality::Optimale => 92,
            ImgQuality::Max => 100,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ImgOptions {
    pub format: ImgFormat,
    pub quality: ImgQuality,
}

/// Rend l'arbre et encode l'image. `titles_only` / `show_icons` reflètent les
/// réglages d'affichage de l'application pour un rendu fidèle.
pub fn export_image(
    doc: &Document,
    titles_only: bool,
    show_icons: bool,
    opts: &ImgOptions,
) -> Result<Vec<u8>, String> {
    let font = FontRef::try_from_slice(FONT_BYTES).map_err(|e| format!("police : {e}"))?;
    let node_h = if titles_only { theme::NODE_H_COMPACT } else { theme::NODE_H };

    // ---- mesures (unités monde, zoom = 1) ----
    let measure = |text: &str, px: f32| text_width(&font, px, text);
    let mut widths = Vec::with_capacity(doc.nodes.len());
    for n in &doc.nodes {
        let title: String = n.label.chars().take(TRUNC).collect();
        let base = if show_icons { 50.0 } else { 14.0 };
        let mut w = base + measure(&title, 13.0) + 18.0;
        if !titles_only {
            let sub = node_subtitle_text(n, &doc.root_id);
            w = w.max(14.0 + measure(&sub, 10.0) + 16.0);
        }
        widths.push(w.clamp(96.0, 300.0));
    }

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (n, w) in doc.nodes.iter().zip(&widths) {
        min_x = min_x.min(n.x - w / 2.0);
        max_x = max_x.max(n.x + w / 2.0);
        min_y = min_y.min(n.y - node_h / 2.0);
        max_y = max_y.max(n.y + node_h / 2.0);
    }
    // Place pour l'étiquette « RACINE » au-dessus du nœud racine.
    if let Some(root) = doc.find(&doc.root_id) {
        min_y = min_y.min(root.y - node_h / 2.0 - 27.0);
    }
    if !min_x.is_finite() {
        return Err("arbre vide".into());
    }

    // ---- échelle et dimensions finales ----
    let mut s = opts.quality.scale();
    let world_w = (max_x - min_x) + 2.0 * MARGIN;
    let world_h = (max_y - min_y) + 2.0 * MARGIN;
    let biggest = world_w.max(world_h).max(1.0);
    if biggest * s > MAX_DIM {
        s = MAX_DIM / biggest;
    }
    let img_w = ((world_w * s) as i64).max(2);
    let img_h = ((world_h * s) as i64).max(2);
    let t = |x: f32, y: f32| -> (f32, f32) {
        ((x - min_x + MARGIN) * s, (y - min_y + MARGIN) * s)
    };

    let mut r = Raster::new(img_w, img_h, theme::BG);

    // ---- liens (courbes de Bézier, couleur du parent) ----
    for n in &doc.nodes {
        for child in n.children() {
            let Some(c) = doc.find(child) else { continue };
            let (ax, ay) = t(n.x, n.y + node_h / 2.0);
            let (bx, by) = t(c.x, c.y - node_h / 2.0);
            let control = ((by - ay) * 0.6).max(35.0 * s);
            let p1 = (ax, ay + control);
            let p2 = (bx, by - control);
            let points: Vec<(f32, f32)> = (0..=24)
                .map(|i| {
                    let u = i as f32 / 24.0;
                    let v = 1.0 - u;
                    (
                        v * v * v * ax + 3.0 * v * v * u * p1.0 + 3.0 * v * u * u * p2.0 + u * u * u * bx,
                        v * v * v * ay + 3.0 * v * v * u * p1.1 + 3.0 * v * u * u * p2.1 + u * u * u * by,
                    )
                })
                .collect();
            let lc = color(&n.color);
            r.stroke_paths(&[points], 1.7 * s, to_rgba(lc, 255));
            r.fill_circle(ax, ay, 3.0 * s, to_rgba(theme::MUTED, 255));
            r.fill_circle(bx, by, 3.0 * s, to_rgba(theme::MUTED, 255));
        }
    }

    // ---- nœuds ----
    for (n, w) in doc.nodes.iter().zip(&widths) {
        let (x0f, y0f) = t(n.x - w / 2.0, n.y - node_h / 2.0);
        let (x1f, y1f) = t(n.x + w / 2.0, n.y + node_h / 2.0);
        let rad = 11.0 * s;
        let c = color(&n.color);
        r.fill_round_rect(x0f - 3.0 * s, y0f - 3.0 * s, x1f + 3.0 * s, y1f + 3.0 * s, rad, to_rgba(Color32::from_black_alpha(45), 45));
        r.fill_round_rect(x0f, y0f, x1f, y1f, rad, to_rgba(theme::NODE_FILL, 255));
        let (stroke_c, stroke_w) = if n.id == doc.root_id {
            (c, 1.4 * s)
        } else {
            (theme::NODE_STROKE, 1.0 * s)
        };
        r.stroke_round_rect(x0f, y0f, x1f, y1f, rad, stroke_w, to_rgba(stroke_c, 255));

        // Icône Lucide dans sa tuile colorée.
        if show_icons {
            let icon_dy = if titles_only { 9.0 } else { 13.0 };
            let (icx, icy) = (x0f + 13.0 * s + 14.0 * s, y0f + icon_dy * s + 14.0 * s);
            let tile = blend_over(
                to_rgba(c, 255),
                0.15,
                to_rgba(theme::NODE_FILL, 255),
            );
            r.fill_round_rect(icx - 14.0 * s, icy - 14.0 * s, icx + 14.0 * s, icy + 14.0 * s, 7.0 * s, tile);
            let name = if n.id == doc.root_id {
                "git-fork"
            } else {
                icons::map_icon(&n.icon)
            };
            let k = 17.0 * s / 24.0;
            let subs: Vec<Vec<(f32, f32)>> = icons::polylines(name)
                .iter()
                .map(|sub| {
                    sub.iter()
                        .map(|(x, y)| (icx + (x - 12.0) * k, icy + (y - 12.0) * k))
                        .collect()
                })
                .collect();
            r.stroke_paths(&subs, 2.0 * k, to_rgba(c, 255));
        }

        // Titre.
        let base = if show_icons { 50.0 } else { 14.0 };
        let label_dy = if titles_only { 23.0 } else { 27.0 };
        let title: String = n.label.chars().take(TRUNC).collect();
        draw_text(&mut r, &font, 13.0 * s, x0f + base * s, y0f + label_dy * s, &title, to_rgba(theme::TEXT, 255));

        // Sous-titre.
        if !titles_only {
            let sub = node_subtitle_text(n, &doc.root_id);
            draw_text(&mut r, &font, 10.0 * s, x0f + 14.0 * s, y0f + 58.0 * s, &sub, to_rgba(theme::MUTED, 255));
        }

        // Étiquette « RACINE » au-dessus du nœud racine.
        if n.id == doc.root_id {
            let (cx, cy) = t(n.x, n.y - node_h / 2.0 - 18.0);
            draw_text_centered(&mut r, &font, 9.0, cx, cy, "RACINE", to_rgba(theme::PURPLE, 255));
        }
    }

    // ---- encodage ----
    let mut out = Vec::new();
    let cursor = std::io::Cursor::new(&mut out);
    match opts.format {
        ImgFormat::Png => PngEncoderImpl::new(cursor)
            .write_image(&r.px, img_w as u32, img_h as u32, ExtendedColorType::Rgb8)
            .map_err(|e| format!("PNG : {e}"))?,
        ImgFormat::Jpeg => JpegEncoderImpl::new_with_quality(cursor, opts.quality.jpeg_quality())
            .write_image(&r.px, img_w as u32, img_h as u32, ExtendedColorType::Rgb8)
            .map_err(|e| format!("JPG : {e}"))?,
    }
    Ok(out)
}

fn node_subtitle_text(n: &Node, root_id: &str) -> String {
    crate::app::node_subtitle(n, root_id)
}

// ---------------------------------------------------------------------------
// Rasteriseur logiciel
// ---------------------------------------------------------------------------

struct Raster {
    w: i64,
    h: i64,
    /// Pixels RGB (3 octets par pixel).
    px: Vec<u8>,
}

type Rgba = [f32; 4];

fn to_rgba(c: eframe::egui::Color32, a: u8) -> Rgba {
    [c.r() as f32, c.g() as f32, c.b() as f32, a as f32]
}

/// Composite `fg` à opacité `alpha` (0..1) au-dessus de `bg` (couleurs opaques).
fn blend_over(fg: Rgba, alpha: f32, bg: Rgba) -> Rgba {
    let a = alpha;
    [
        fg[0] * a + bg[0] * (1.0 - a),
        fg[1] * a + bg[1] * (1.0 - a),
        fg[2] * a + bg[2] * (1.0 - a),
        255.0,
    ]
}

impl Raster {
    fn new(w: i64, h: i64, bg: eframe::egui::Color32) -> Self {
        let mut px = Vec::with_capacity((w * h * 3) as usize);
        for _ in 0..w * h {
            px.extend_from_slice(&[bg.r(), bg.g(), bg.b()]);
        }
        Raster { w, h, px }
    }

    fn blend(&mut self, x: i64, y: i64, cov: f32, c: Rgba) {
        if cov <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let a = (c[3] / 255.0).clamp(0.0, 1.0) * cov.clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let idx = ((y * self.w + x) * 3) as usize;
        for k in 0..3 {
            self.px[idx + k] =
                (self.px[idx + k] as f32 * (1.0 - a) + c[k] * a).round().clamp(0.0, 255.0) as u8;
        }
    }

    /// Champ de distance signé d'une boîte arrondie (négatif à l'intérieur).
    fn sdf(x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, px: f32, py: f32) -> f32 {
        let hw = (x1 - x0) / 2.0;
        let hh = (y1 - y0) / 2.0;
        let cx = (x0 + x1) / 2.0;
        let cy = (y0 + y1) / 2.0;
        let r = radius.min(hw).min(hh);
        let qx = (px - cx).abs() - (hw - r);
        let qy = (py - cy).abs() - (hh - r);
        let (mx, my) = (qx.max(0.0), qy.max(0.0));
        (mx * mx + my * my).sqrt() + (qx.max(qy)).min(0.0) - r
    }

    fn fill_round_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, c: Rgba) {
        for py in (y0 as i64 - 1)..=(y1 as i64 + 1) {
            for pxx in (x0 as i64 - 1)..=(x1 as i64 + 1) {
                let sd = Self::sdf(x0, y0, x1, y1, radius, pxx as f32 + 0.5, py as f32 + 0.5);
                self.blend(pxx, py, (0.5 - sd).clamp(0.0, 1.0), c);
            }
        }
    }

    fn stroke_round_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, width: f32, c: Rgba) {
        let hw = width / 2.0;
        for py in (y0 as i64 - 2)..=(y1 as i64 + 2) {
            for pxx in (x0 as i64 - 2)..=(x1 as i64 + 2) {
                let sd = Self::sdf(x0, y0, x1, y1, radius, pxx as f32 + 0.5, py as f32 + 0.5).abs();
                self.blend(pxx, py, (hw + 0.5 - sd).clamp(0.0, 1.0), c);
            }
        }
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba) {
        let r = (radius + 1.0).ceil() as i64;
        for py in (cy as i64 - r)..=(cy as i64 + r) {
            for pxx in (cx as i64 - r)..=(cx as i64 + r) {
                let d = ((pxx as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt();
                self.blend(pxx, py, (radius + 0.5 - d).clamp(0.0, 1.0), c);
            }
        }
    }

    /// Trace des polylignes (capsules antialiasées) dans une couche de couverture
    /// locale puis composite une seule fois : pas de sur-teinte aux jointures.
    fn stroke_paths(&mut self, subs: &[Vec<(f32, f32)>], width: f32, c: Rgba) {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for sub in subs {
            for (x, y) in sub {
                min_x = min_x.min(*x);
                max_x = max_x.max(*x);
                min_y = min_y.min(*y);
                max_y = max_y.max(*y);
            }
        }
        if !min_x.is_finite() {
            return;
        }
        let pad = width * 0.5 + 2.0;
        let lx = (min_x - pad).floor() as i64;
        let ly = (min_y - pad).floor() as i64;
        let lw = ((max_x + pad).ceil() as i64 - lx).max(1);
        let lh = ((max_y + pad).ceil() as i64 - ly).max(1);
        // Reste dans le canevas.
        let lw = lw.min(self.w - lx).max(0);
        let lh = lh.min(self.h - ly).max(0);
        if lw == 0 || lh == 0 {
            return;
        }
        let mut layer = vec![0.0f32; (lw * lh) as usize];
        let hw = width / 2.0;
        let stamp = |layer: &mut [f32], lw: i64, lh: i64, ax: f32, ay: f32, bx: f32, by: f32| {
            let x0 = (ax.min(bx) - hw - 1.0).floor() as i64;
            let x1 = (ax.max(bx) + hw + 1.0).ceil() as i64;
            let y0 = (ay.min(by) - hw - 1.0).floor() as i64;
            let y1 = (ay.max(by) + hw + 1.0).ceil() as i64;
            let dx = bx - ax;
            let dy = by - ay;
            let len2 = dx * dx + dy * dy;
            for py in y0.max(0)..=y1.min(lh - 1) {
                for pxx in x0.max(0)..=x1.min(lw - 1) {
                    let px = pxx as f32 + 0.5;
                    let pyf = py as f32 + 0.5;
                    let d = if len2 > 1e-6 {
                        let t = (((px - ax) * dx + (pyf - ay) * dy) / len2).clamp(0.0, 1.0);
                        ((px - ax - t * dx).powi(2) + (pyf - ay - t * dy).powi(2)).sqrt()
                    } else {
                        ((px - ax).powi(2) + (pyf - ay).powi(2)).sqrt()
                    };
                    let cov = (hw + 0.5 - d).clamp(0.0, 1.0);
                    let idx = (py * lw + pxx) as usize;
                    if cov > layer[idx] {
                        layer[idx] = cov;
                    }
                }
            }
        };
        for sub in subs {
            if let (Some(first), Some(last)) = (sub.first(), sub.last()) {
                // Caps ronds.
                stamp(&mut layer, lw, lh, first.0, first.1, first.0, first.1 + 0.01);
                stamp(&mut layer, lw, lh, last.0, last.1, last.0, last.1 + 0.01);
            }
            for seg in sub.windows(2) {
                stamp(&mut layer, lw, lh, seg[0].0, seg[0].1, seg[1].0, seg[1].1);
            }
        }
        for py in 0..lh {
            for pxx in 0..lw {
                let cov = layer[(py * lw + pxx) as usize];
                if cov > 0.0 {
                    self.blend(lx + pxx, ly + py, cov, c);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Texte (ab_glyph)
// ---------------------------------------------------------------------------

fn text_width<F: ab_glyph::Font>(font: &F, px: f32, text: &str) -> f32 {
    let scaled: PxScaleFont<&F> = font.as_scaled(px);
    let mut w = 0.0;
    let mut prev: Option<GlyphId> = None;
    for ch in text.chars() {
        let gid = scaled.glyph_id(ch);
        if let Some(p) = prev {
            w += scaled.kern(p, gid);
        }
        w += scaled.h_advance(gid);
        prev = Some(gid);
    }
    w
}

/// Texte ancré à gauche, centré verticalement (comme `Align2::LEFT_CENTER` d'egui).
fn draw_text<F: ab_glyph::Font>(
    raster: &mut Raster,
    font: &F,
    px: f32,
    x: f32,
    y_center: f32,
    text: &str,
    color: Rgba,
) {
    let scaled: PxScaleFont<&F> = font.as_scaled(px);
    let baseline = y_center + (scaled.ascent() + scaled.descent()) / 2.0;
    let mut pen = x;
    let mut prev: Option<GlyphId> = None;
    for ch in text.chars() {
        let gid = scaled.glyph_id(ch);
        if let Some(p) = prev {
            pen += scaled.kern(p, gid);
        }
        let glyph = Glyph {
            id: gid,
            scale: px.into(),
            position: Point { x: pen, y: baseline },
        };
        if let Some(og) = font.outline_glyph(glyph) {
            let b = og.px_bounds();
            og.draw(|gx, gy, cov| {
                raster.blend(b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64, cov, color);
            });
        }
        pen += scaled.h_advance(gid);
        prev = Some(gid);
    }
}

/// Texte centré horizontalement et verticalement (`Align2::CENTER_CENTER`).
fn draw_text_centered<F: ab_glyph::Font>(
    raster: &mut Raster,
    font: &F,
    px: f32,
    cx: f32,
    cy: f32,
    text: &str,
    color: Rgba,
) {
    let w = text_width(font, px, text);
    draw_text(raster, font, px, cx - w / 2.0, cy, text, color);
}

// Alias pour rester lisible (les types image 0.25).
use image::codecs::jpeg::JpegEncoder as JpegEncoderImpl;
use image::codecs::png::PngEncoder as PngEncoderImpl;
