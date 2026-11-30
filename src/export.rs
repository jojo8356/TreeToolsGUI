//! Export de l'arbre en image (PNG / JPG), rendu **100 % logiciel** : aucun
//! reproche GPU ni capture d'écran, le résultat est identique sur toutes les
//! plateformes.
//!
//! La rastérisation vectorielle (formes antialiasées, traits à caps ronds,
//! courbes de Bézier) est déléguée à [tiny-skia](https://crates.io/crates/tiny-skia)
//! — le moteur de rendu derrière resvg. Le texte reste rasterisé par
//! [ab_glyph](https://crates.io/crates/ab_glyph) avec la même police qu'egui
//! (Ubuntu-Light, embarquée dans `assets/`), l'encodage PNG/JPG par `image`.

use crate::icons;
use crate::theme::{self, color};
use crate::tree::{Document, Node};
use ab_glyph::{FontRef, Glyph, GlyphId, Point, PxScaleFont, ScaleFont as _};
use eframe::egui::Color32;
use image::{ExtendedColorType, ImageEncoder};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};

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

/// Résultat d'un export image : octets encodés + dimensions en pixels.
pub struct ExportedImage {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Rend l'arbre et encode l'image. `titles_only` / `show_icons` reflètent les
/// réglages d'affichage de l'application pour un rendu fidèle.
pub fn export_image(
    doc: &Document,
    titles_only: bool,
    show_icons: bool,
    opts: &ImgOptions,
) -> Result<ExportedImage, String> {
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
    let img_w = ((world_w * s) as u32).max(2);
    let img_h = ((world_h * s) as u32).max(2);
    let t = |x: f32, y: f32| -> (f32, f32) { ((x - min_x + MARGIN) * s, (y - min_y + MARGIN) * s) };

    let mut pixmap = Pixmap::new(img_w, img_h).ok_or_else(|| "dimensions invalides".to_string())?;
    pixmap.fill(Color::from_rgba8(theme::BG.r(), theme::BG.g(), theme::BG.b(), 255));

    // ---- liens (courbes de Bézier, couleur du parent + halo) ----
    for n in &doc.nodes {
        for child in n.children() {
            let Some(c) = doc.find(child) else { continue };
            let (ax, ay) = t(n.x, n.y + node_h / 2.0);
            let (bx, by) = t(c.x, c.y - node_h / 2.0);
            let control = ((by - ay) * 0.6).max(35.0 * s);
            let p1 = (ax, ay + control);
            let p2 = (bx, by - control);
            let mut pb = PathBuilder::new();
            pb.move_to(ax, ay);
            pb.cubic_to(p1.0, p1.1, p2.0, p2.1, bx, by);
            let Some(path) = pb.finish() else { continue };
            let base = color(&n.color);
            let main_c = base.gamma_multiply(0.62);
            let w_main = 2.2 * s;
            // Halo lumineux sous la ligne, comme à l'écran.
            let halo = stroke(w_main + 2.8 * s);
            pixmap.stroke_path(&path, &paint(main_c, 255), &halo, Transform::identity(), None);
            pixmap.stroke_path(
                &path,
                &paint(main_c, 255),
                &stroke(w_main),
                Transform::identity(),
                None,
            );
            let dot_c = base.gamma_multiply(0.85);
            for (dx, dy) in [(ax, ay), (bx, by)] {
                if let Some(dot) = circle_path(dx, dy, 3.2 * s) {
                    pixmap.fill_path(
                        &dot,
                        &paint(dot_c, 255),
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
    }

    // ---- nœuds ----
    for (n, w) in doc.nodes.iter().zip(&widths) {
        let (x0f, y0f) = t(n.x - w / 2.0, n.y - node_h / 2.0);
        let (x1f, y1f) = t(n.x + w / 2.0, n.y + node_h / 2.0);
        let rad = 11.0 * s;
        let c = color(&n.color);
        // Ombre portée.
        if let Some(shadow) = round_rect(x0f - 3.0 * s, y0f - 3.0 * s, x1f + 3.0 * s, y1f + 3.0 * s, rad) {
            pixmap.fill_path(
                &shadow,
                &paint(Color32::BLACK, 45),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        // Fond du nœud.
        if let Some(body) = round_rect(x0f, y0f, x1f, y1f, rad) {
            pixmap.fill_path(
                &body,
                &paint(theme::NODE_FILL, 255),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
            let (stroke_c, stroke_w) = if n.id == doc.root_id {
                (c, 1.4 * s)
            } else {
                (theme::NODE_STROKE, 1.0 * s)
            };
            pixmap.stroke_path(
                &body,
                &paint(stroke_c, 255),
                &stroke(stroke_w),
                Transform::identity(),
                None,
            );
        }

        // Icône Lucide dans sa tuile colorée.
        if show_icons {
            let icon_dy = if titles_only { 9.0 } else { 13.0 };
            let (icx, icy) = (x0f + 27.0 * s, y0f + (icon_dy + 14.0) * s);
            if let Some(tile) = round_rect(icx - 14.0 * s, icy - 14.0 * s, icx + 14.0 * s, icy + 14.0 * s, 7.0 * s) {
                pixmap.fill_path(
                    &tile,
                    &paint(c, 38), // teinte à 15 %, composée par tiny-skia
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
            let name = if n.id == doc.root_id {
                "git-fork"
            } else {
                icons::map_icon(&n.icon)
            };
            let k = 17.0 * s / 24.0;
            for sub in icons::polylines(name) {
                if sub.len() < 2 {
                    continue;
                }
                let mut pb = PathBuilder::new();
                pb.move_to(icx + (sub[0].0 - 12.0) * k, icy + (sub[0].1 - 12.0) * k);
                for (x, y) in &sub[1..] {
                    pb.line_to(icx + (x - 12.0) * k, icy + (y - 12.0) * k);
                }
                if let Some(path) = pb.finish() {
                    pixmap.stroke_path(
                        &path,
                        &paint(c, 255),
                        &stroke(2.0 * k),
                        Transform::identity(),
                        None,
                    );
                }
            }
        }

        // Titre.
        let base = if show_icons { 50.0 } else { 14.0 };
        let label_dy = if titles_only { 23.0 } else { 27.0 };
        let title: String = n.label.chars().take(TRUNC).collect();
        draw_text(&mut pixmap, &font, 13.0 * s, x0f + base * s, y0f + label_dy * s, &title, theme::TEXT);

        // Sous-titre.
        if !titles_only {
            let sub = node_subtitle_text(n, &doc.root_id);
            draw_text(&mut pixmap, &font, 10.0 * s, x0f + 14.0 * s, y0f + 58.0 * s, &sub, theme::MUTED);
        }

        // Étiquette « RACINE » au-dessus du nœud racine.
        if n.id == doc.root_id {
            let (cx, cy) = t(n.x, n.y - node_h / 2.0 - 18.0);
            draw_text_centered(&mut pixmap, &font, 9.0 * s, cx, cy, "RACINE", theme::PURPLE);
        }
    }

    // ---- encodage (le pixmap est opaque : RVB = les 3 premiers octets) ----
    let mut rgb = Vec::with_capacity((img_w as usize) * (img_h as usize) * 3);
    for px in pixmap.data_mut().chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    let mut out = Vec::new();
    let cursor = std::io::Cursor::new(&mut out);
    match opts.format {
        ImgFormat::Png => PngEncoderImpl::new(cursor)
            .write_image(&rgb, img_w, img_h, ExtendedColorType::Rgb8)
            .map_err(|e| format!("PNG : {e}"))?,
        ImgFormat::Jpeg => JpegEncoderImpl::new_with_quality(cursor, opts.quality.jpeg_quality())
            .write_image(&rgb, img_w, img_h, ExtendedColorType::Rgb8)
            .map_err(|e| format!("JPG : {e}"))?,
    }
    Ok(ExportedImage {
        bytes: out,
        width: img_w,
        height: img_h,
    })
}

fn node_subtitle_text(n: &Node, root_id: &str) -> String {
    crate::app::node_subtitle(n, root_id)
}

// ---------------------------------------------------------------------------
// Helpers tiny-skia
// ---------------------------------------------------------------------------

/// Couleur de peinture solide avec antialiasing.
fn paint(c: Color32, alpha: u8) -> Paint<'static> {
    Paint {
        shader: tiny_skia::Shader::SolidColor(Color::from_rgba8(c.r(), c.g(), c.b(), alpha)),
        anti_alias: true,
        ..Default::default()
    }
}

/// Trait avec caps et jointures ronds (style Lucide / mind-map).
fn stroke(width: f32) -> Stroke {
    Stroke {
        width: width.max(0.1),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }
}

/// Chemin d'un cercle (4 arcs cubiques, kappa standard).
fn circle_path(cx: f32, cy: f32, r: f32) -> Option<Path> {
    let k = r * 0.552_284_75_f32;
    let mut pb = PathBuilder::new();
    pb.move_to(cx + r, cy);
    pb.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
    pb.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
    pb.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
    pb.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
    pb.close();
    pb.finish()
}

/// Chemin d'un rectangle arrondi (coins en cubiques, kappa standard).
fn round_rect(x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) -> Option<Path> {
    let rad = radius.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    let k = rad * 0.552_284_75_f32;
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + rad, y0);
    pb.line_to(x1 - rad, y0);
    pb.cubic_to(x1 - rad + k, y0, x1, y0 + rad - k, x1, y0 + rad);
    pb.line_to(x1, y1 - rad);
    pb.cubic_to(x1, y1 - rad + k, x1 - rad + k, y1, x1 - rad, y1);
    pb.line_to(x0 + rad, y1);
    pb.cubic_to(x0 + rad - k, y1, x0, y1 - rad + k, x0, y1 - rad);
    pb.line_to(x0, y0 + rad);
    pb.cubic_to(x0, y0 + rad - k, x0 + rad - k, y0, x0 + rad, y0);
    pb.close();
    pb.finish()
}

// ---------------------------------------------------------------------------
// Texte (ab_glyph → blending direct dans le pixmap, fond opaque)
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
    pixmap: &mut Pixmap,
    font: &F,
    px: f32,
    x: f32,
    y_center: f32,
    text: &str,
    color: Color32,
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
            let (cr, cg, cb) = (color.r(), color.g(), color.b());
            og.draw(|gx, gy, cov| {
                blend_px(pixmap, b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64, cov, [cr, cg, cb]);
            });
        }
        pen += scaled.h_advance(gid);
        prev = Some(gid);
    }
}

/// Texte centré horizontalement et verticalement (`Align2::CENTER_CENTER`).
fn draw_text_centered<F: ab_glyph::Font>(
    pixmap: &mut Pixmap,
    font: &F,
    px: f32,
    cx: f32,
    cy: f32,
    text: &str,
    color: Color32,
) {
    let w = text_width(font, px, text);
    draw_text(pixmap, font, px, cx - w / 2.0, cy, text, color);
}

/// Composite une couleur opaque avec couverture `cov` sur un pixel du pixmap
/// (fond opaque → l'alpha du pixmap reste 255, invariant premultiplié respecté).
fn blend_px(pixmap: &mut Pixmap, x: i64, y: i64, cov: f32, c: [u8; 3]) {
    if cov <= 0.0 || x < 0 || y < 0 {
        return;
    }
    let (w, h) = (pixmap.width() as i64, pixmap.height() as i64);
    if x >= w || y >= h {
        return;
    }
    let a = cov.clamp(0.0, 1.0);
    let data = pixmap.data_mut();
    let idx = ((y * w + x) * 4) as usize;
    for k in 0..3 {
        let dst = data[idx + k] as f32;
        data[idx + k] = (c[k] as f32 * a + dst * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
    }
}

// Alias pour rester lisible (les types image 0.25).
use image::codecs::jpeg::JpegEncoder as JpegEncoderImpl;
use image::codecs::png::PngEncoder as PngEncoderImpl;
