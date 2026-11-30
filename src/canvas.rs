//! Zone de dessin centrale : canvas interactif (nœuds, liens, ports, édition
//! inline) et barre d'outils associée.

use crate::app::{node_subtitle, ArborApp};
use crate::icons;
use crate::theme;
use crate::widgets::{icon_button, icon_selectable, icon_text_button, switch_with_label};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Key, Layout, Pos2, Rect, Sense, Stroke, Vec2,
};
use std::collections::HashMap;
use std::time::Instant;

/// Édition inline du titre d'un nœud (double-clic sur le canvas).
#[derive(Clone)]
pub(crate) struct EditState {
    pub(crate) node: String,
    pub(crate) buffer: String,
}

pub(crate) struct Drag {
    pub(crate) node: Option<String>,
    pub(crate) start: Pos2,
    pub(crate) origin: Pos2,
    pub(crate) moved: bool,
}

impl ArborApp {
    /// Panneau central : en-tête d'outils + canvas.
    pub(crate) fn central_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("Arbre principal").size(13.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_text_button(ui, "maximize", "Ajuster", true).clicked() {
                        self.initialized = false;
                    }
                    if icon_text_button(ui, "shuffle", "Réorganiser", true).clicked() {
                        self.remember();
                        // Largeurs de boîtes réelles mesurées par egui : le
                        // layout espace les nœuds sans jamais les faire se
                        // toucher, même avec des titres de longueurs mixtes.
                        let ws: HashMap<String, f32> = self
                            .doc
                            .nodes
                            .iter()
                            .map(|n| (n.id.clone(), self.node_w(&ctx, n)))
                            .collect();
                        self.doc
                            .layout_with(|n| ws.get(&n.id).copied().unwrap_or(theme::NODE_W));
                        self.initialized = false;
                    }
                    switch_with_label(
                        ui,
                        &mut self.grid,
                        egui::Id::new("grid-switch"),
                        "Grille",
                        "Afficher la grille de points",
                    );
                    switch_with_label(
                        ui,
                        &mut self.bubbles,
                        egui::Id::new("bubbles-switch"),
                        "Bulles",
                        "Affichage classique d'arbre binaire : cercles reliés par des lignes droites",
                    );
                    switch_with_label(
                        ui,
                        &mut self.show_icons,
                        egui::Id::new("show-icons-switch"),
                        "Icônes",
                        "Afficher les icônes dans les nœuds",
                    );
                    switch_with_label(
                        ui,
                        &mut self.titles_only,
                        egui::Id::new("titles-only-switch"),
                        "Titres seuls",
                        "N'afficher que les titres des nœuds (masque les descriptions)",
                    );
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                if icon_selectable(ui, "mouse-pointer", "Sélection", !self.hand).clicked() {
                    self.hand = false;
                }
                if icon_selectable(ui, "hand", "Déplacer", self.hand).clicked() {
                    self.hand = true;
                }
                ui.separator();
                if icon_text_button(ui, "plus", "Gauche", true).clicked() {
                    self.add("left");
                }
                if icon_text_button(ui, "plus", "Droite", true).clicked() {
                    self.add("right");
                }
                ui.separator();
                if icon_button(ui, "undo-2", "Annuler (Ctrl Z)", !self.undo.is_empty()).clicked() {
                    self.undo();
                }
                if icon_button(ui, "redo-2", "Rétablir (Ctrl Maj Z)", !self.redo.is_empty()).clicked() {
                    self.redo();
                }
                ui.label(format!("{} %", (self.zoom * 100.0).round()));
            });
            self.canvas(ui);
        });
    }

    pub(crate) fn canvas(&mut self, ui: &mut egui::Ui) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        // Largeur de chaque nœud pour cette frame (texte adaptatif).
        let widths: HashMap<String, f32> = self
            .doc
            .nodes
            .iter()
            .map(|n| (n.id.clone(), self.node_w(&ctx, n)))
            .collect();
        if !self.initialized {
            self.fit(&ctx, rect);
        }
        // Édition inline du titre : saisie clavier manuelle (Entrée valide, Échap annule).
        let mut commit = false;
        let mut cancel = false;
        if let Some(edit) = self.edit.as_mut() {
            ui.input(|i| {
                for ev in &i.events {
                    match ev {
                        egui::Event::Text(t) | egui::Event::Paste(t) => {
                            for c in t.chars().filter(|c| *c != '\n' && *c != '\r') {
                                if edit.buffer.chars().count() < 100 {
                                    edit.buffer.push(c);
                                }
                            }
                        }
                        egui::Event::Key { key, pressed: true, .. } => match key {
                            Key::Enter => commit = true,
                            Key::Escape => cancel = true,
                            Key::Backspace => {
                                edit.buffer.pop();
                            }
                            _ => {}
                        },
                        _ => {}
                    }
                }
            });
        }
        if commit {
            self.commit_edit();
        } else if cancel {
            self.edit = None;
        }
        let blink_on = ui.input(|i| ((i.time * 2.0) as i64) % 2 == 0);
        let (pointer, pressed, released, delta, scroll, space) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                i.pointer.delta(),
                i.raw_scroll_delta.y,
                i.key_down(Key::Space),
            )
        });
        let hovered = response.hovered();
        if hovered && scroll != 0.0 {
            let center = pointer.unwrap_or(rect.center());
            let old = self.zoom;
            self.zoom = (self.zoom * (scroll * 0.002).exp()).clamp(0.2, 2.0);
            self.pan = Vec2::new(
                center.x - (center.x - self.pan.x) * self.zoom / old,
                center.y - (center.y - self.pan.y) * self.zoom / old,
            );
        }
        if hovered && pressed {
            if let Some(p) = pointer {
                // Clic en dehors du nœud en cours d'édition : valider le titre.
                if let Some(e) = self.edit.clone() {
                    let inside = self
                        .doc
                        .find(&e.node)
                        .map(|n| {
                            let w = widths.get(&n.id).copied().unwrap_or(theme::NODE_W);
                            self.node_hit_rect(n.x, n.y, w).contains(p)
                        })
                        .unwrap_or(false);
                    if !inside {
                        self.commit_edit();
                    }
                }
                let mut port_clicked = false;
                if !self.hand && !space {
                    if let Some(sel) = self.doc.find(&self.selected).cloned() {
                        let sw = widths.get(&sel.id).copied().unwrap_or(theme::NODE_W);
                        let r = self.node_hit_rect(sel.x, sel.y, sw);
                        let port_radius = (11.0 * self.zoom).max(9.0);
                        let left_port = Pos2::new(r.left(), r.center().y);
                        let right_port = Pos2::new(r.right(), r.center().y);
                        if p.distance(left_port) <= port_radius {
                            self.add("left");
                            port_clicked = true;
                        } else if p.distance(right_port) <= port_radius {
                            self.add("right");
                            port_clicked = true;
                        }
                    }
                }
                if !port_clicked {
                    let hit = self
                        .doc
                        .nodes
                        .iter()
                        .rev()
                        .find(|n| {
                            let w = widths.get(&n.id).copied().unwrap_or(theme::NODE_W);
                            self.node_hit_rect(n.x, n.y, w).contains(p)
                        })
                        .cloned();
                    if let Some(n) = hit.filter(|_| !self.hand && !space) {
                        self.selected = n.id.clone();
                        self.drag = Some(Drag {
                            node: Some(n.id),
                            start: p,
                            origin: Pos2::new(n.x, n.y),
                            moved: false,
                        });
                    } else {
                        self.drag = Some(Drag {
                            node: None,
                            start: p,
                            origin: Pos2::new(self.pan.x, self.pan.y),
                            moved: false,
                        });
                    }
                }
            }
        }
        if let Some(d) = &mut self.drag {
            if let Some(p) = pointer {
                let dx = p.x - d.start.x;
                let dy = p.y - d.start.y;
                if dx.abs() + dy.abs() > 3.0 && !d.moved {
                    d.moved = true;
                    if d.node.is_some() {
                        self.undo.push(self.doc.clone());
                        self.redo.clear();
                        self.dirty = true;
                    }
                }
                if d.moved {
                    if let Some(id) = &d.node {
                        if let Some(n) = self.doc.find_mut(id) {
                            n.x = d.origin.x + dx / self.zoom;
                            n.y = d.origin.y + dy / self.zoom;
                            self.dirty = true;
                            self.changed = Instant::now();
                        }
                    } else {
                        self.pan = Vec2::new(d.origin.x + dx, d.origin.y + dy);
                    }
                }
            }
        }
        if released {
            self.drag = None;
        }
        if response.double_clicked() {
            if let Some(p) = pointer {
                let hit = self
                    .doc
                    .nodes
                    .iter()
                    .find(|n| {
                        let w = widths.get(&n.id).copied().unwrap_or(theme::NODE_W);
                        self.node_hit_rect(n.x, n.y, w).contains(p)
                    })
                    .cloned()
                    .filter(|_| !self.hand);
                self.commit_edit();
                if let Some(n) = hit {
                    self.selected = n.id.clone();
                    self.edit = Some(EditState {
                        node: n.id.clone(),
                        buffer: n.label.clone(),
                    });
                }
            }
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::BG);
        if self.grid {
            let step = (24.0 * self.zoom).max(16.0);
            let mut x = self.pan.x.rem_euclid(step);
            while x < rect.width() {
                let mut y = self.pan.y.rem_euclid(step);
                while y < rect.height() {
                    painter.circle_filled(rect.min + Vec2::new(x, y), 0.8, theme::GRID_DOT);
                    y += step;
                }
                x += step;
            }
        }
        let node_h = self.node_h();
        for n in &self.doc.nodes {
            for child in n.children() {
                if let Some(c) = self.doc.find(child) {
                    // Mode « Bulles » : segment droit centre-à-centre — les
                    // cercles opaques dessinés après recouvrent les extrémités.
                    if self.bubbles {
                        let a = self.world(n.x, n.y);
                        let b = self.world(c.x, c.y);
                        let base = theme::color(&n.color);
                        let on_path = n.id == self.selected || c.id == self.selected;
                        let main_c = if on_path {
                            base
                        } else {
                            base.gamma_multiply(0.62)
                        };
                        painter.line_segment(
                            [a, b],
                            Stroke::new(if on_path { 2.0_f32 } else { 1.4_f32 }, main_c),
                        );
                        continue;
                    }
                    let a = self.world(n.x, n.y + node_h / 2.0);
                    let b = self.world(c.x, c.y - node_h / 2.0);
                    let control = ((b.y - a.y) * 0.6).max(35.0);
                    let p1 = Pos2::new(a.x, a.y + control);
                    let p2 = Pos2::new(b.x, b.y - control);
                    // Chaque branche prend la couleur du nœud parent : lisibilité
                    // immédiate de la structure, même sans sélection.
                    let base = theme::color(&n.color);
                    let on_path = n.id == self.selected || c.id == self.selected;
                    let main_c = if on_path {
                        base
                    } else {
                        base.gamma_multiply(0.62)
                    };
                    let w_main = if on_path { 2.6_f32 } else { 2.2_f32 };
                    // Halo lumineux sous la ligne (lisibilité sur fond sombre).
                    let halo = Stroke::new(w_main + 2.8, base.gamma_multiply(0.22));
                    // 1) Bézier natif d'egui (tessellation adaptative).
                    painter.add(egui::Shape::CubicBezier(
                        egui::epaint::CubicBezierShape::from_points_stroke(
                            [a, p1, p2, b],
                            false,
                            Color32::TRANSPARENT,
                            halo,
                        ),
                    ));
                    painter.add(egui::Shape::CubicBezier(
                        egui::epaint::CubicBezierShape::from_points_stroke(
                            [a, p1, p2, b],
                            false,
                            Color32::TRANSPARENT,
                            Stroke::new(w_main, main_c),
                        ),
                    ));
                    // 2) Redondance volontaire : la même courbe en polyligne de
                    // segments droits (variante de forme indépendante) — si l'un
                    // des deux rendus échouait un jour, l'autre reste visible.
                    let pts: Vec<Pos2> = (0..=24)
                        .map(|i| {
                            let t = i as f32 / 24.0;
                            let u = 1.0 - t;
                            a.to_vec2() * (u * u * u)
                                + p1.to_vec2() * (3.0 * u * u * t)
                                + p2.to_vec2() * (3.0 * u * t * t)
                                + b.to_vec2() * (t * t * t)
                        })
                        .map(|v| Pos2::new(v.x, v.y))
                        .collect();
                    for seg in pts.windows(2) {
                        painter.line_segment([seg[0], seg[1]], Stroke::new(w_main * 0.7_f32, main_c));
                    }
                    let dot_c = base.gamma_multiply(0.85);
                    painter.circle_filled(a, 3.2, dot_c);
                    painter.circle_filled(b, 3.2, dot_c);
                }
            }
        }
        let compact = self.titles_only;
        for n in &self.doc.nodes {
            let w = widths.get(&n.id).copied().unwrap_or(theme::NODE_W);
            let r = self.node_rect_w(n.x, n.y, w);
            let selected = n.id == self.selected;
            let c = theme::color(&n.color);
            // ----- Mode « Bulles » : cercle + titre dedans, sous-titre dessous.
            if self.bubbles {
                let rb = self.bubble_r();
                let center = self.world(n.x, n.y);
                painter.circle_filled(
                    center + Vec2::splat(1.5 * self.zoom),
                    rb,
                    Color32::from_black_alpha(45),
                );
                painter.circle_filled(
                    center,
                    rb,
                    if selected {
                        theme::NODE_FILL_SELECTED
                    } else {
                        theme::NODE_FILL
                    },
                );
                painter.circle_stroke(
                    center,
                    rb,
                    Stroke::new(
                        if selected { 1.8_f32 } else { 1.0_f32 },
                        if selected || n.id == self.doc.root_id {
                            c
                        } else {
                            theme::NODE_STROKE
                        },
                    ),
                );
                let editing_this = self
                    .edit
                    .as_ref()
                    .map(|e| e.node == n.id)
                    .unwrap_or(false);
                let label: String = n.label.chars().take(4).collect();
                let font = FontId::proportional(
                    (if label.chars().count() <= 2 { 13.0 } else { 10.0 }) * self.zoom,
                );
                if editing_this {
                    let e = self.edit.as_ref().unwrap();
                    if e.buffer.is_empty() {
                        painter.text(center, Align2::CENTER_CENTER, "Titre…", font, theme::MUTED);
                    } else {
                        let galley =
                            painter.layout_no_wrap(e.buffer.clone(), font, theme::TEXT_EDIT);
                        let gsize = galley.size();
                        painter.galley(center - gsize * 0.5, galley, theme::TEXT_EDIT);
                        if blink_on {
                            let cx = center.x + gsize.x * 0.5 + 2.0 * self.zoom;
                            painter.line_segment(
                                [
                                    Pos2::new(cx, center.y - 7.0 * self.zoom),
                                    Pos2::new(cx, center.y + 7.0 * self.zoom),
                                ],
                                Stroke::new(1.3_f32, theme::ORANGE),
                            );
                        }
                    }
                } else {
                    painter.text(center, Align2::CENTER_CENTER, label, font, theme::TEXT);
                }
                if !compact {
                    let subtitle = node_subtitle(n, &self.doc.root_id);
                    let sub: String = subtitle.chars().take(16).collect();
                    painter.text(
                        Pos2::new(center.x, center.y + rb + 10.0 * self.zoom),
                        Align2::CENTER_TOP,
                        sub,
                        FontId::proportional(10.0 * self.zoom),
                        theme::MUTED,
                    );
                }
                if n.id == self.doc.root_id {
                    painter.text(
                        Pos2::new(center.x, center.y - rb - 12.0 * self.zoom),
                        Align2::CENTER_BOTTOM,
                        "RACINE",
                        FontId::proportional(9.0),
                        theme::PURPLE,
                    );
                }
                if selected {
                    let port_r = (10.0 * self.zoom).max(8.0);
                    for port in [
                        Pos2::new(center.x - rb, center.y),
                        Pos2::new(center.x + rb, center.y),
                    ] {
                        painter.circle_filled(port, port_r, theme::PORT_BG);
                        painter.circle_stroke(port, port_r, Stroke::new(1.4_f32, c));
                        icons::draw(
                            &painter,
                            port,
                            (13.0 * self.zoom).max(11.0),
                            c,
                            "plus",
                        );
                    }
                }
                continue;
            }
            // ----- Mode standard : boîtes rectangulaires adaptatives.
            painter.rect_filled(r.expand(3.0), 11.0, Color32::from_black_alpha(45));
            painter.rect_filled(
                r,
                11.0,
                if selected {
                    theme::NODE_FILL_SELECTED
                } else {
                    theme::NODE_FILL
                },
            );
            painter.rect_stroke(
                r,
                11.0,
                Stroke::new(
                    if selected { 1.8_f32 } else { 1.0_f32 },
                    if selected || n.id == self.doc.root_id {
                        c
                    } else {
                        theme::NODE_STROKE
                    },
                ),
                egui::epaint::StrokeKind::Middle,
            );
            // Icône vectorielle Lucide dans sa tuile colorée (masquable).
            if self.show_icons {
                let icon_dy = if compact { 9.0 } else { 13.0 };
                let icon = Rect::from_min_size(
                    r.min + Vec2::new(13.0 * self.zoom, icon_dy * self.zoom),
                    Vec2::splat(28.0 * self.zoom),
                );
                painter.rect_filled(icon, 7.0, c.gamma_multiply(0.15));
                let name = if n.id == self.doc.root_id {
                    "git-fork"
                } else {
                    icons::map_icon(&n.icon)
                };
                icons::draw(&painter, icon.center(), 17.0 * self.zoom, c, name);
            }
            let label_dy = if compact { 23.0 } else { 27.0 };
            let label_x = if self.show_icons { 50.0 } else { 14.0 };
            let editing_this = self
                .edit
                .as_ref()
                .map(|e| e.node == n.id)
                .unwrap_or(false);
            if editing_this {
                let e = self.edit.as_ref().unwrap();
                let ly = r.min.y + label_dy * self.zoom;
                let field = Rect::from_min_max(
                    Pos2::new(r.left() + label_x * self.zoom, ly - 12.0 * self.zoom),
                    Pos2::new(r.right() - 12.0 * self.zoom, ly + 12.0 * self.zoom),
                );
                painter.rect_filled(
                    field,
                    (5.0 * self.zoom).max(3.0),
                    Color32::from_rgb(20, 25, 34),
                );
                painter.rect_stroke(
                    field,
                    (5.0 * self.zoom).max(3.0),
                    Stroke::new(1.2_f32, Color32::from_rgb(96, 106, 132)),
                    egui::epaint::StrokeKind::Inside,
                );
                let font = FontId::proportional(13.0 * self.zoom);
                let tx = field.left() + 6.0 * self.zoom;
                if e.buffer.is_empty() {
                    painter.text(Pos2::new(tx, ly), Align2::LEFT_CENTER, "Titre…", font, theme::MUTED);
                } else {
                    let galley = painter.layout_no_wrap(e.buffer.clone(), font, theme::TEXT_EDIT);
                    let gsize = galley.size();
                    painter.galley(
                        Pos2::new(tx, ly - gsize.y * 0.5),
                        galley,
                        theme::TEXT_EDIT,
                    );
                    if blink_on {
                        let cx = tx + gsize.x + 1.5 * self.zoom;
                        painter.line_segment(
                            [
                                Pos2::new(cx, ly - 8.0 * self.zoom),
                                Pos2::new(cx, ly + 8.0 * self.zoom),
                            ],
                            Stroke::new(1.3_f32, theme::ORANGE),
                        );
                    }
                }
            } else {
                let label: String = n.label.chars().take(17).collect();
                painter.text(
                    r.min + Vec2::new(label_x * self.zoom, label_dy * self.zoom),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(13.0 * self.zoom),
                    theme::TEXT,
                );
            }
            if !compact {
                let subtitle = node_subtitle(n, &self.doc.root_id);
                painter.text(
                    r.min + Vec2::new(14.0 * self.zoom, 58.0 * self.zoom),
                    Align2::LEFT_CENTER,
                    subtitle,
                    FontId::proportional(10.0 * self.zoom),
                    theme::MUTED,
                );
            }
            if n.id == self.doc.root_id {
                painter.text(
                    r.center_top() - Vec2::new(0.0, 18.0),
                    Align2::CENTER_CENTER,
                    "RACINE",
                    FontId::proportional(9.0),
                    theme::PURPLE,
                );
            }
            if selected {
                painter.circle_filled(r.right_top() + Vec2::new(-13.0, 0.0), 6.0, c);
                let port_r = (10.0 * self.zoom).max(8.0);
                for port in [
                    Pos2::new(r.left(), r.center().y),
                    Pos2::new(r.right(), r.center().y),
                ] {
                    painter.circle_filled(port, port_r, theme::PORT_BG);
                    painter.circle_stroke(port, port_r, Stroke::new(1.4_f32, c));
                    icons::draw(
                        &painter,
                        port,
                        (13.0 * self.zoom).max(11.0),
                        c,
                        "plus",
                    );
                }
            }
        }
        if hovered && (self.hand || space) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if let Some(d) = &self.drag {
            if d.moved {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
        }
        let _ = delta;
    }
}
