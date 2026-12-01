//! Icônes **Lucide officielles** : les fichiers SVG du dépôt
//! [lucide-icons/lucide](https://github.com/lucide-icons/lucide) v0.265.0
//! (licence ISC) sont **embarqués tels quels** (`include_str!`) et rendus par
//! [usvg](https://crates.io/crates/usvg) — le parseur SVG de resvg — puis
//! rastérisés en courbes réelles par tiny-skia.
//!
//! Aucun tokeniseur maison, aucune approximation en polylignes : les arcs,
//! cubiques et caps ronds du SVG sont interprétés par le même moteur que le
//! rendu SVG industriel. À l'écran, chaque icône est rendue une seule fois en
//! blanc (64 px, mipmaps) puis **teintée** par egui au moment du dessin ;
//! à l'export, elle est re-rastérisée à la taille exacte avec la couleur réelle.

use eframe::egui::{
    self, Color32, Pos2, Rect, TextureFilter, TextureHandle, TextureOptions, Vec2,
};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tiny_skia::{Pixmap, Transform};

/// Les 25 icônes embarquées, telles que publiées par Lucide.
pub static ICON_SVGS: &[(&str, &str)] = &[
    ("git-fork", include_str!("../assets/lucide/git-fork.svg")),
    ("lightbulb", include_str!("../assets/lucide/lightbulb.svg")),
    ("calendar", include_str!("../assets/lucide/calendar.svg")),
    ("sparkles", include_str!("../assets/lucide/sparkles.svg")),
    ("shapes", include_str!("../assets/lucide/shapes.svg")),
    ("layers", include_str!("../assets/lucide/layers.svg")),
    ("flag", include_str!("../assets/lucide/flag.svg")),
    ("book-open", include_str!("../assets/lucide/book-open.svg")),
    ("image", include_str!("../assets/lucide/image.svg")),
    ("circle", include_str!("../assets/lucide/circle.svg")),
    ("mouse-pointer", include_str!("../assets/lucide/mouse-pointer.svg")),
    ("hand", include_str!("../assets/lucide/hand.svg")),
    ("plus", include_str!("../assets/lucide/plus.svg")),
    ("undo-2", include_str!("../assets/lucide/undo-2.svg")),
    ("redo-2", include_str!("../assets/lucide/redo-2.svg")),
    ("shuffle", include_str!("../assets/lucide/shuffle.svg")),
    ("maximize", include_str!("../assets/lucide/maximize.svg")),
    ("download", include_str!("../assets/lucide/download.svg")),
    ("upload", include_str!("../assets/lucide/upload.svg")),
    ("help-circle", include_str!("../assets/lucide/help-circle.svg")),
    ("file-plus", include_str!("../assets/lucide/file-plus.svg")),
    ("chevron-down", include_str!("../assets/lucide/chevron-down.svg")),
    ("trash-2", include_str!("../assets/lucide/trash-2.svg")),
    ("arrow-down-left", include_str!("../assets/lucide/arrow-down-left.svg")),
    ("arrow-down-right", include_str!("../assets/lucide/arrow-down-right.svg")),
];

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

fn svg_of(name: &str) -> Option<&'static str> {
    ICON_SVGS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, svg)| *svg)
}

// ---------------------------------------------------------------------------
// Rastérisation usvg → tiny-skia
// ---------------------------------------------------------------------------

/// Rend l'icône `name` dans un Pixmap RGBA **premultiplié** `px × px`, avec le
/// trait dans la couleur `hex` (« #RRGGBB ») substituée à `currentColor`.
pub fn render_pixmap(name: &str, hex: &str, px: u32) -> Option<Pixmap> {
    let Some(color) = parse_hex(hex) else {
        return None;
    };
    let svg = svg_of(name)?.replace("currentColor", hex);
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let scale = px as f32 / tree.size().width();
    let mut pixmap = Pixmap::new(px, px)?;
    render_group(tree.root(), scale, color, &mut pixmap);
    Some(pixmap)
}

fn render_group(group: &usvg::Group, scale: f32, color: tiny_skia::Color, pixmap: &mut Pixmap) {
    for node in group.children() {
        let usvg::Node::Path(p) = node else {
            if let usvg::Node::Group(g) = node {
                render_group(g, scale, color, pixmap);
            }
            continue;
        };
        let Some(stroke) = p.stroke() else { continue };
        // Transformations appliquées séquentiellement (sémantique sans ambiguïté) :
        // d'abord la transform absolue résolue par usvg, puis la mise à l'échelle.
        let Some(path) = p
            .data()
            .clone()
            .transform(node.abs_transform())
            .and_then(|path| path.transform(Transform::from_scale(scale, scale)))
        else {
            continue;
        };
        let paint = tiny_skia::Paint {
            shader: tiny_skia::Shader::SolidColor(color),
            anti_alias: true,
            ..Default::default()
        };
        let stroke_params = tiny_skia::Stroke {
            width: (stroke.width().get() * scale).max(0.1),
            line_cap: match stroke.linecap() {
                usvg::LineCap::Butt => tiny_skia::LineCap::Butt,
                usvg::LineCap::Round => tiny_skia::LineCap::Round,
                usvg::LineCap::Square => tiny_skia::LineCap::Square,
            },
            line_join: match stroke.linejoin() {
                usvg::LineJoin::Miter => tiny_skia::LineJoin::Miter,
                usvg::LineJoin::MiterClip => tiny_skia::LineJoin::MiterClip,
                usvg::LineJoin::Round => tiny_skia::LineJoin::Round,
                usvg::LineJoin::Bevel => tiny_skia::LineJoin::Bevel,
            },
            ..Default::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke_params, Transform::identity(), None);
    }
}

fn parse_hex(hex: &str) -> Option<tiny_skia::Color> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 && hex.len() != 8 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    let a = if hex.len() == 8 {
        u8::from_str_radix(&hex[6..8], 16).ok()?
    } else {
        255
    };
    Some(tiny_skia::Color::from_rgba8(r, g, b, a))
}

// ---------------------------------------------------------------------------
// Rendu à l'écran : texture blanche 64 px (mipmaps) + teinte egui
// ---------------------------------------------------------------------------

/// Résolution de la texture maître : assez grande pour rester nette en
/// sur-zoom, assez petite pour des mipmaps propres en dé-zoom.
const TEX_PX: u32 = 64;

fn textures() -> &'static Mutex<HashMap<&'static str, TextureHandle>> {
    static CACHE: OnceLock<Mutex<HashMap<&'static str, TextureHandle>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn ui_texture(painter: &egui::Painter, name: &'static str) -> Option<TextureHandle> {
    if let Some(handle) = textures().lock().unwrap().get(name) {
        return Some(handle.clone());
    }
    let pixmap = render_pixmap(name, "#FFFFFF", TEX_PX)?;
    let image = egui::ColorImage::from_rgba_premultiplied(
        [TEX_PX as usize, TEX_PX as usize],
        pixmap.data(),
    );
    let handle = painter.ctx().load_texture(
        format!("lucide/{name}"),
        image,
        TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
    );
    textures()
        .lock()
        .unwrap()
        .insert(name, handle.clone());
    Some(handle)
}

/// Dessine une icône Lucide centrée sur `center`, de côté `size` px, teintée
/// `color`. Rendu vectoriel réel : courbes et caps ronds du SVG officiels.
pub fn draw(painter: &egui::Painter, center: Pos2, size: f32, color: Color32, name: &str) {
    let Some(name) = ICON_SVGS.iter().find(|(n, _)| *n == name).map(|(n, _)| *n) else {
        return;
    };
    let Some(handle) = ui_texture(painter, name) else {
        return;
    };
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    painter.image(
        handle.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        color,
    );
}
