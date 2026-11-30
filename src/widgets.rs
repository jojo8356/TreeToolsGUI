//! Widgets dessinés à la main (immediate mode) : interrupteur, boutons à icône
//! vectorielle, bouton destructif. Aucun glyphe de police « emoji » n'est utilisé :
//! toutes les icônes viennent de [`crate::icons`] (Lucide, vecteurs).

use crate::icons;
use crate::theme;
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Sense, Stroke, Vec2,
};

/// Interrupteur iOS-style : piste arrondie + curseur animé.
pub(crate) fn switch_ui(ui: &mut egui::Ui, on: &mut bool, id: egui::Id) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(34.0, 19.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let hover = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let track = if *on {
        if pressed {
            Color32::from_rgb(133, 106, 217)
        } else if hover {
            Color32::from_rgb(180, 158, 252)
        } else {
            theme::PURPLE
        }
    } else if pressed {
        Color32::from_rgb(58, 65, 80)
    } else if hover {
        Color32::from_rgb(96, 104, 122)
    } else {
        Color32::from_rgb(80, 87, 104)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 9.5, track);
    let t = ui
        .ctx()
        .animate_value_with_time(id, if *on { 1.0 } else { 0.0 }, 0.14);
    let knob_r = 7.0;
    let margin = 2.5;
    let x = egui::lerp(
        (rect.left() + margin + knob_r)..=(rect.right() - margin - knob_r),
        t,
    );
    painter.circle_filled(
        Pos2::new(x, rect.center().y),
        knob_r,
        Color32::from_rgb(250, 251, 253),
    );
    response
}

/// Interrupteur + libellé compact (barre d'outils).
pub(crate) fn switch_with_label(ui: &mut egui::Ui, on: &mut bool, id: egui::Id, label: &str, tip: &str) {
    let toggle = switch_ui(ui, on, id);
    let _ = toggle.on_hover_text(tip);
    ui.label(egui::RichText::new(label).size(11.0));
}

/// Bouton rond plein + anneau de sélection (sélecteur de couleur de nœud).
pub(crate) fn color_dot_button(ui: &mut egui::Ui, color: Color32, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 6.5, color);
    if selected {
        painter.circle_stroke(rect.center(), 9.0, Stroke::new(1.6, theme::TEXT));
    } else if response.hovered() {
        painter.circle_stroke(rect.center(), 9.0, Stroke::new(1.0, theme::NODE_STROKE));
    }
    response
}

/// Petit bouton carré avec icône seule (undo / redo…).
pub(crate) fn icon_button(ui: &mut egui::Ui, icon: &str, tip: &str, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), Sense::click());
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let visuals = ui.style().interact(&response);
    let painter = ui.painter();
    if response.hovered() || response.is_pointer_button_down_on() {
        painter.rect_filled(rect, visuals.corner_radius, visuals.bg_fill);
    }
    let fg = if enabled {
        visuals.fg_stroke.color
    } else {
        theme::MUTED.gamma_multiply(0.5)
    };
    icons::draw(painter, rect.center(), 15.0, fg, icon);
    let _ = response.on_hover_text(tip);
    response
}

/// Bouton avec icône vectorielle + texte (en-tête, barre d'outils, inspecteur).
pub(crate) fn icon_text_button(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    enabled: bool,
) -> egui::Response {
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(12.5), Color32::WHITE);
    let (icon_px, gap, pad_x) = (14.0_f32, 7.0_f32, 10.0_f32);
    let w = pad_x * 2.0 + icon_px + gap + galley.size().x;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let visuals = ui.style().interact(&response);
    let painter = ui.painter();
    if response.hovered() || response.is_pointer_button_down_on() {
        painter.rect_filled(rect, visuals.corner_radius, visuals.bg_fill);
    }
    let fg = if enabled {
        visuals.fg_stroke.color
    } else {
        theme::MUTED.gamma_multiply(0.5)
    };
    let icon_c = Pos2::new(rect.left() + pad_x + icon_px * 0.5, rect.center().y);
    icons::draw(painter, icon_c, icon_px, fg, icon);
    painter.text(
        Pos2::new(rect.right() - pad_x, rect.center().y),
        Align2::RIGHT_CENTER,
        label,
        FontId::proportional(12.5),
        fg,
    );
    response
}

/// Élément sélectionnable avec icône (choix d'outil Sélection / Déplacer).
pub(crate) fn icon_selectable(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    active: bool,
) -> egui::Response {
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(label.to_owned(), FontId::proportional(12.5), Color32::WHITE);
    let (icon_px, gap, pad_x) = (14.0_f32, 7.0_f32, 9.0_f32);
    let w = pad_x * 2.0 + icon_px + gap + galley.size().x;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    if active {
        painter.rect_filled(rect, 6.0, theme::PURPLE.gamma_multiply(0.35));
    } else if response.hovered() {
        painter.rect_filled(rect, 6.0, Color32::from_rgb(43, 53, 73));
    }
    let fg = if active { theme::TEXT } else { theme::EXPLORER_TEXT };
    let icon_c = Pos2::new(rect.left() + pad_x + icon_px * 0.5, rect.center().y);
    icons::draw(painter, icon_c, icon_px, if active { theme::PURPLE } else { fg }, icon);
    painter.text(
        Pos2::new(rect.right() - pad_x, rect.center().y),
        Align2::RIGHT_CENTER,
        label,
        FontId::proportional(12.5),
        fg,
    );
    response
}

/// Bouton destructif plein largeur : fond rouge, texte blanc et icône poubelle
/// Lucide. Le rouge est réservé aux actions destructives, le texte est blanc pour
/// un contraste maximal (bonnes pratiques design systems).
pub(crate) fn danger_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    let size = Vec2::new(ui.available_width(), 32.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let hover = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let fill = if !enabled {
        theme::DANGER_DISABLED
    } else if pressed {
        theme::DANGER_PRESS
    } else if hover {
        theme::DANGER_HOVER
    } else {
        theme::DANGER
    };
    let fg = if enabled { Color32::WHITE } else { theme::MUTED };
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, fill);
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(13.5), fg);
    let icon_px = 15.0;
    let gap = 8.0;
    let total = icon_px + gap + galley.size().x;
    let icon_c = Pos2::new(
        rect.center().x - total * 0.5 + icon_px * 0.5,
        rect.center().y,
    );
    icons::draw(painter, icon_c, icon_px, fg, "trash-2");
    painter.text(
        Pos2::new(icon_c.x + icon_px * 0.5 + gap, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.5),
        fg,
    );
    response
}
