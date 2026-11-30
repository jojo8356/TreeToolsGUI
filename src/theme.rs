//! Palette et constantes visuelles partagées par toute l'interface.

use eframe::egui::Color32;

pub const PURPLE: Color32 = Color32::from_rgb(165, 138, 250);
pub const ORANGE: Color32 = Color32::from_rgb(243, 166, 96);
pub const MUTED: Color32 = Color32::from_rgb(133, 147, 170);
pub const BG: Color32 = Color32::from_rgb(17, 21, 30);

/// Texte standard des titres de nœuds.
pub const TEXT: Color32 = Color32::from_rgb(230, 233, 241);
/// Texte en cours d'édition.
pub const TEXT_EDIT: Color32 = Color32::from_rgb(235, 238, 245);
pub const LINK: Color32 = Color32::from_rgb(66, 75, 93);
pub const LINK_DOT: Color32 = Color32::from_rgb(122, 200, 161);
pub const GRID_DOT: Color32 = Color32::from_rgb(48, 57, 73);
pub const NODE_FILL: Color32 = Color32::from_rgb(30, 37, 49);
pub const NODE_FILL_SELECTED: Color32 = Color32::from_rgb(43, 35, 36);
pub const NODE_STROKE: Color32 = Color32::from_rgb(61, 70, 88);
pub const PORT_BG: Color32 = Color32::from_rgb(35, 31, 44);
pub const EXPLORER_TEXT: Color32 = Color32::from_rgb(183, 195, 216);
pub const EXPLORER_ACTIVE_BG: Color32 = Color32::from_rgb(49, 37, 31);
pub const STATUS_GREEN: Color32 = Color32::from_rgb(122, 200, 161);

/// Bouton destructif (convention design : rouge réservé aux actions destructives,
/// texte blanc pour un contraste maximal).
pub const DANGER: Color32 = Color32::from_rgb(197, 62, 71);
pub const DANGER_HOVER: Color32 = Color32::from_rgb(215, 72, 81);
pub const DANGER_PRESS: Color32 = Color32::from_rgb(165, 47, 56);
pub const DANGER_DISABLED: Color32 = Color32::from_rgb(56, 62, 76);

/// Dimensions de référence d'un nœud (unités « monde », zoom = 1).
pub const NODE_W: f32 = 174.0;
pub const NODE_H: f32 = 76.0;
/// Hauteur d'un nœud en mode « titres seuls ».
pub const NODE_H_COMPACT: f32 = 46.0;

/// Couleur d'accent d'un nœud d'après son champ `color`.
pub fn color(name: &str) -> Color32 {
    match name {
        "orange" => ORANGE,
        "blue" => Color32::from_rgb(117, 167, 248),
        "green" => Color32::from_rgb(122, 200, 161),
        "pink" => Color32::from_rgb(230, 140, 184),
        "gray" => Color32::from_rgb(165, 173, 190),
        _ => PURPLE,
    }
}
