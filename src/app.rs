use crate::tree::{Document, Node};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Key, Layout, Pos2, Rect, Sense, Stroke, Vec2,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const PURPLE: Color32 = Color32::from_rgb(165, 138, 250);
const ORANGE: Color32 = Color32::from_rgb(243, 166, 96);
const MUTED: Color32 = Color32::from_rgb(133, 147, 170);
const BG: Color32 = Color32::from_rgb(17, 21, 30);

const NODE_W: f32 = 174.0;
const NODE_H: f32 = 76.0;

fn color(name: &str) -> Color32 {
    match name {
        "orange" => ORANGE,
        "blue" => Color32::from_rgb(117, 167, 248),
        "green" => Color32::from_rgb(122, 200, 161),
        "pink" => Color32::from_rgb(230, 140, 184),
        "gray" => Color32::from_rgb(165, 173, 190),
        _ => PURPLE,
    }
}

/// Interrupteur iOS-style : piste arrondie + curseur animé.
/// Utilisé pour afficher ou masquer la description dans le panneau propriétés.
fn switch_ui(ui: &mut egui::Ui, on: &mut bool, id: egui::Id) -> egui::Response {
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
            PURPLE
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

/// Petite icône poubelle dessinée avec des primitives : nette à toutes les tailles,
/// contrairement à une police emoji qui peut manquer au rendu.
fn draw_trash_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let s = size / 15.0;
    let p = |dx: f32, dy: f32| Pos2::new(center.x + dx * s, center.y + dy * s);
    let stroke = Stroke::new((1.7 * s).max(1.0), color);
    // Poignée
    painter.line(vec![p(-2.5, -7.5), p(-2.5, -4.0)], stroke);
    painter.line(vec![p(2.5, -7.5), p(2.5, -4.0)], stroke);
    painter.line(vec![p(-2.5, -7.5), p(2.5, -7.5)], stroke);
    // Couvercle
    painter.line(vec![p(-7.5, -4.0), p(7.5, -4.0)], stroke);
    // Corps
    painter.rect_stroke(
        Rect::from_min_max(p(-5.5, -4.0), p(5.5, 7.5)),
        1.5 * s,
        stroke,
        egui::epaint::StrokeKind::Inside,
    );
    // Rainures
    painter.line(vec![p(-1.9, -1.2), p(-1.9, 4.8)], stroke);
    painter.line(vec![p(1.9, -1.2), p(1.9, 4.8)], stroke);
}

/// Bouton destructif plein largeur : fond rouge, texte blanc et icône poubelle.
/// Suivant les bonnes pratiques de design (shadcn/ui, Material Design) :
/// le rouge est réservé aux actions destructives, le texte est blanc pour un
/// contraste maximal, et l'icône poubelle rend l'action immédiatement reconnaissable.
fn danger_button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    let size = Vec2::new(ui.available_width(), 32.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let hover = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let fill = if !enabled {
        Color32::from_rgb(56, 62, 76)
    } else if pressed {
        Color32::from_rgb(165, 47, 56)
    } else if hover {
        Color32::from_rgb(215, 72, 81)
    } else {
        Color32::from_rgb(197, 62, 71)
    };
    let fg = if enabled { Color32::WHITE } else { MUTED };
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, fill);
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(13.5), fg);
    let icon_r = 7.5;
    let gap = 8.0;
    let total = icon_r * 2.0 + gap + galley.size().x;
    let cx = rect.center().x - total * 0.5 + icon_r;
    let cy = rect.center().y;
    draw_trash_icon(painter, Pos2::new(cx, cy), icon_r * 2.0, fg);
    painter.text(
        Pos2::new(cx + icon_r + gap, cy),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.5),
        fg,
    );
    response
}

/// Sous-titre affiché sous le titre d'un nœud (hors mode « titres seuls »).
fn node_subtitle(n: &Node, root_id: &str) -> String {
    if n.id == root_id {
        "Le point de départ".into()
    } else if n.children().is_empty() {
        "Nœud feuille".into()
    } else {
        format!("{} nœud(s) enfant(s)", n.children().len())
    }
}

/// Édition inline du titre d'un nœud (double-clic sur le canvas).
#[derive(Clone)]
struct EditState {
    node: String,
    buffer: String,
}

struct Drag {
    node: Option<String>,
    start: Pos2,
    origin: Pos2,
    moved: bool,
}

pub struct ArborApp {
    doc: Document,
    selected: String,
    pan: Vec2,
    zoom: f32,
    initialized: bool,
    drag: Option<Drag>,
    edit: Option<EditState>,
    undo: Vec<Document>,
    redo: Vec<Document>,
    search: String,
    grid: bool,
    hand: bool,
    help: bool,
    show_description: bool,
    titles_only: bool,
    dirty: bool,
    changed: Instant,
    toast: String,
    toast_at: Instant,
    path: PathBuf,
}

impl ArborApp {
    pub fn new() -> Self {
        let path = directories::ProjectDirs::from("dev", "arbor", "Arbor")
            .map(|p| p.data_dir().join("arbor.json"))
            .unwrap_or_else(|| std::env::temp_dir().join("arbor.json"));
        let doc = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Document>(&s).ok())
            .filter(Document::validate)
            .unwrap_or_else(Document::example);
        let selected = doc
            .find("ideas")
            .map(|_| "ideas".to_string())
            .unwrap_or_else(|| doc.root_id.clone());
        Self {
            doc,
            selected,
            pan: Vec2::ZERO,
            zoom: 1.0,
            initialized: false,
            drag: None,
            edit: None,
            undo: Vec::new(),
            redo: Vec::new(),
            search: String::new(),
            grid: true,
            hand: false,
            help: false,
            show_description: true,
            titles_only: false,
            dirty: false,
            changed: Instant::now(),
            toast: String::new(),
            toast_at: Instant::now(),
            path,
        }
    }

    fn remember(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
        self.changed = Instant::now();
    }
    fn notify(&mut self, text: &str) {
        self.toast = text.into();
        self.toast_at = Instant::now();
    }
    fn undo(&mut self) {
        if let Some(doc) = self.undo.pop() {
            self.redo.push(self.doc.clone());
            self.doc = doc;
            self.dirty = true;
            self.changed = Instant::now();
            self.selected = self.doc.root_id.clone();
        }
    }
    fn redo(&mut self) {
        if let Some(doc) = self.redo.pop() {
            self.undo.push(self.doc.clone());
            self.doc = doc;
            self.dirty = true;
            self.changed = Instant::now();
            self.selected = self.doc.root_id.clone();
        }
    }
    fn add(&mut self, side: &str) {
        self.remember();
        let parent = self.selected.clone();
        if let Some(id) = self.doc.add(&parent, side) {
            self.selected = id;
            self.initialized = false;
            self.notify(if side == "left" {
                "Nœud ajouté à gauche"
            } else {
                "Nœud ajouté à droite"
            });
        }
    }
    fn delete(&mut self) {
        if self.selected != self.doc.root_id {
            let edited_gone = self
                .edit
                .as_ref()
                .map(|e| {
                    e.node == self.selected
                        || self.doc.descendants(&self.selected).contains(&e.node)
                })
                .unwrap_or(false);
            if edited_gone {
                self.edit = None;
            }
            self.remember();
            let parent = self
                .doc
                .find(&self.selected)
                .and_then(|n| n.parent_id.clone());
            self.doc.remove(&self.selected.clone());
            self.selected = parent.unwrap_or_else(|| self.doc.root_id.clone());
            self.notify("Nœud supprimé — Ctrl Z pour annuler");
        }
    }
    /// Valide l'édition inline du titre (Entrée, ou clic ailleurs).
    fn commit_edit(&mut self) {
        if let Some(e) = self.edit.take() {
            let new_label = e.buffer.trim().to_string();
            if !new_label.is_empty() {
                let changed = self
                    .doc
                    .find(&e.node)
                    .map(|n| n.label != new_label)
                    .unwrap_or(false);
                if changed {
                    self.remember();
                    if let Some(n) = self.doc.find_mut(&e.node) {
                        n.label = new_label;
                    }
                }
            }
        }
    }
    fn save(&mut self) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.doc) {
            if std::fs::write(&self.path, json).is_ok() {
                self.dirty = false;
            }
        }
    }
    fn export(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("{}.json", self.doc.name))
            .add_filter("Arbre Arbor", &["json"])
            .save_file()
        {
            if let Ok(json) = serde_json::to_string_pretty(&self.doc) {
                if std::fs::write(path, json).is_ok() {
                    self.notify("Arbre exporté en JSON");
                }
            }
        }
    }
    fn import(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Arbre Arbor", &["json"])
            .pick_file()
        {
            if let Ok(json) = std::fs::read_to_string(path) {
                if let Ok(doc) = serde_json::from_str::<Document>(&json) {
                    if doc.validate() {
                        self.remember();
                        self.selected = doc.root_id.clone();
                        self.doc = doc;
                        self.initialized = false;
                        self.notify("Arbre importé");
                        return;
                    }
                }
            }
            self.notify("Fichier invalide : importez un arbre Arbor au format JSON.");
        }
    }
    fn fit(&mut self, ctx: &egui::Context, rect: Rect) {
        let half_w = |n: &Node| self.node_w(ctx, n) / 2.0;
        let min_x = self
            .doc
            .nodes
            .iter()
            .map(|n| n.x - half_w(n))
            .fold(f32::INFINITY, f32::min);
        let max_x = self
            .doc
            .nodes
            .iter()
            .map(|n| n.x + half_w(n))
            .fold(f32::NEG_INFINITY, f32::max);
        let half_h = self.node_h() / 2.0;
        let min_y = self
            .doc
            .nodes
            .iter()
            .map(|n| n.y - half_h)
            .fold(f32::INFINITY, f32::min);
        let max_y = self
            .doc
            .nodes
            .iter()
            .map(|n| n.y + half_h)
            .fold(f32::NEG_INFINITY, f32::max);
        self.zoom = ((rect.width() - 90.0) / (max_x - min_x))
            .min((rect.height() - 130.0) / (max_y - min_y))
            .clamp(0.2, 1.15);
        self.pan = Vec2::new(
            rect.center().x - (min_x + max_x) * 0.5 * self.zoom,
            rect.center().y - (min_y + max_y) * 0.5 * self.zoom - 15.0,
        );
        self.initialized = true;
    }
    fn world(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(x * self.zoom + self.pan.x, y * self.zoom + self.pan.y)
    }
    /// Hauteur d'un nœud : réduite en mode « titres seuls ».
    fn node_h(&self) -> f32 {
        if self.titles_only { 46.0 } else { NODE_H }
    }

    /// Largeur d'un nœud : épouse le texte affiché (titre, et sous-titre hors mode compact),
    /// avec bornes pour rester lisible. La mesure est mémoïsée par egui : coût par frame négligeable.
    fn node_w(&self, ctx: &egui::Context, n: &Node) -> f32 {
        let editing = self.edit.as_ref().filter(|e| e.node == n.id);
        let mut extra = 0.0;
        let cap = if editing.is_some() { 460.0 } else { 300.0 };
        let text = match editing {
            Some(e) => {
                extra = 14.0; // place pour le curseur
                e.buffer.clone()
            }
            None => n.label.chars().take(17).collect(),
        };
        let title_w = ctx
            .fonts(|f| {
                f.layout_no_wrap(text, FontId::proportional(13.0), Color32::WHITE)
                    .size()
                    .x
            });
        let mut w = 50.0 + title_w + 18.0 + extra;
        if !self.titles_only {
            let sub = node_subtitle(n, &self.doc.root_id);
            let sub_w = ctx
                .fonts(|f| {
                    f.layout_no_wrap(sub, FontId::proportional(10.0), Color32::WHITE)
                        .size()
                        .x
                });
            w = w.max(14.0 + sub_w + 16.0);
        }
        w.clamp(96.0, cap)
    }

    fn node_rect_w(&self, x: f32, y: f32, w: f32) -> Rect {
        Rect::from_center_size(
            self.world(x, y),
            Vec2::new(w * self.zoom, self.node_h() * self.zoom),
        )
    }
    fn matches(&self, id: &str) -> bool {
        self.doc
            .find(id)
            .map(|n| {
                n.label.to_lowercase().contains(&self.search.to_lowercase())
                    || n.children().iter().any(|c| self.matches(c))
            })
            .unwrap_or(false)
    }

    fn explorer(&mut self, ui: &mut egui::Ui, id: &str, level: usize) {
        let Some(n) = self.doc.find(id).cloned() else {
            return;
        };
        if !self.search.is_empty() && !self.matches(id) {
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(level as f32 * 16.0);
            if !n.children().is_empty() {
                ui.label("⌄");
            } else {
                ui.add_space(12.0);
            }
            let active = self.selected == id;
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(&n.label)
                            .color(if active {
                                ORANGE
                            } else {
                                Color32::from_rgb(183, 195, 216)
                            })
                            .size(12.0),
                    )
                    .fill(if active {
                        Color32::from_rgb(49, 37, 31)
                    } else {
                        Color32::TRANSPARENT
                    })
                    .frame(active),
                )
                .clicked()
            {
                self.selected = id.into();
            }
        });
        for child in n.children() {
            self.explorer(ui, child, level + 1);
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some(n) = self.doc.find(&self.selected).cloned() else {
            return;
        };
        ui.horizontal(|ui| {
            ui.heading("Propriétés");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(format!(
                    "#{:02}",
                    self.doc
                        .nodes
                        .iter()
                        .position(|v| v.id == n.id)
                        .unwrap_or(0)
                        + 1
                ));
            });
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(15.0);
        ui.label(
            egui::RichText::new(&n.label)
                .size(19.0)
                .color(color(&n.color)),
        );
        ui.label(
            egui::RichText::new(if n.id == self.doc.root_id {
                "Nœud racine"
            } else {
                "Nœud sélectionné"
            })
            .color(MUTED)
            .size(11.0),
        );
        ui.add_space(18.0);
        ui.label("Nom du nœud");
        let mut label = n.label.clone();
        if ui
            .add(
                egui::TextEdit::singleline(&mut label)
                    .id(egui::Id::new("node-name"))
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            self.remember();
            if let Some(n) = self.doc.find_mut(&self.selected) {
                n.label = label;
            }
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label("Description");
            if !self.titles_only {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let toggle = switch_ui(
                        ui,
                        &mut self.show_description,
                        egui::Id::new("description-switch"),
                    );
                    let _ = toggle.on_hover_text("Afficher ou masquer la description");
                });
            }
        });
        if self.show_description && !self.titles_only {
            let mut description = n.description.clone();
            if ui
                .add(
                    egui::TextEdit::multiline(&mut description)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                self.remember();
                if let Some(n) = self.doc.find_mut(&self.selected) {
                    n.description = description;
                }
            }
        } else {
            ui.label(
                egui::RichText::new(if self.titles_only {
                    "Description masquée — mode titres seuls"
                } else {
                    "Description masquée"
                })
                .size(11.0)
                .color(MUTED),
            );
        }
        ui.add_space(12.0);
        ui.label("Couleur");
        ui.horizontal(|ui| {
            for name in ["purple", "orange", "blue", "green", "pink", "gray"] {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(if n.color == name { "✓" } else { "●" })
                                .color(color(name)),
                        )
                        .frame(n.color == name),
                    )
                    .clicked()
                {
                    self.remember();
                    if let Some(n) = self.doc.find_mut(&self.selected) {
                        n.color = name.into();
                    }
                }
            }
        });
        ui.add_space(16.0);
        ui.separator();
        ui.add_space(12.0);
        ui.label("Ajouter un nœud");
        ui.horizontal(|ui| {
            if ui.button("↙ À gauche").clicked() {
                self.add("left");
            }
            if ui.button("↘ À droite").clicked() {
                self.add("right");
            }
        });
        ui.label(
            egui::RichText::new(
                "Un enfant à gauche, un enfant à droite.\nÀ vous de construire votre arbre.",
            )
            .size(11.0)
            .color(MUTED),
        );
        ui.add_space(16.0);
        ui.separator();
        ui.add_space(12.0);
        ui.label("Hiérarchie");
        if let Some(parent) = &n.parent_id {
            if let Some(p) = self.doc.find(parent).cloned() {
                ui.label(egui::RichText::new("Nœud parent").size(10.0).color(MUTED));
                if ui.button(&p.label).clicked() {
                    self.selected = p.id;
                }
            }
        }
        ui.label(egui::RichText::new("Nœuds enfants").size(10.0).color(MUTED));
        for child in n.children() {
            if let Some(c) = self.doc.find(child).cloned() {
                if ui.button(format!("↳ {}", c.label)).clicked() {
                    self.selected = c.id;
                }
            }
        }
        ui.add_space(20.0);
        ui.separator();
        ui.add_space(10.0);
        let can_delete = n.id != self.doc.root_id;
        if danger_button(ui, can_delete, "Supprimer le nœud").clicked() && can_delete {
            self.delete();
        }
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.add_space(15.0);
            ui.label(
                egui::RichText::new("Astuce : double-cliquez sur un nœud\npour le renommer.")
                    .size(11.0)
                    .color(MUTED),
            );
        });
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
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
                            let w = widths.get(&n.id).copied().unwrap_or(NODE_W);
                            self.node_rect_w(n.x, n.y, w).contains(p)
                        })
                        .unwrap_or(false);
                    if !inside {
                        self.commit_edit();
                    }
                }
                let mut port_clicked = false;
                if !self.hand && !space {
                    if let Some(sel) = self.doc.find(&self.selected).cloned() {
                    let sw = widths.get(&sel.id).copied().unwrap_or(NODE_W);
                    let r = self.node_rect_w(sel.x, sel.y, sw);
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
                            let w = widths.get(&n.id).copied().unwrap_or(NODE_W);
                            self.node_rect_w(n.x, n.y, w).contains(p)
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
                        let w = widths.get(&n.id).copied().unwrap_or(NODE_W);
                        self.node_rect_w(n.x, n.y, w).contains(p)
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
        painter.rect_filled(rect, 0.0, BG);
        if self.grid {
            let step = (24.0 * self.zoom).max(16.0);
            let mut x = self.pan.x.rem_euclid(step);
            while x < rect.width() {
                let mut y = self.pan.y.rem_euclid(step);
                while y < rect.height() {
                    painter.circle_filled(
                        rect.min + Vec2::new(x, y),
                        0.8,
                        Color32::from_rgb(48, 57, 73),
                    );
                    y += step;
                }
                x += step;
            }
        }
        let node_h = self.node_h();
        for n in &self.doc.nodes {
            for child in n.children() {
                if let Some(c) = self.doc.find(child) {
                    let a = self.world(n.x, n.y + node_h / 2.0);
                    let b = self.world(c.x, c.y - node_h / 2.0);
                    let control = ((b.y - a.y) * 0.6).max(35.0);
                    let p1 = Pos2::new(a.x, a.y + control);
                    let p2 = Pos2::new(b.x, b.y - control);
                    let points = (0..=24)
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
                    painter.line(
                        points,
                        Stroke::new(
                            1.7_f32,
                            if n.id == self.selected || c.id == self.selected {
                                color(&n.color)
                            } else {
                                Color32::from_rgb(66, 75, 93)
                            },
                        ),
                    );
                    painter.circle_filled(a, 3.0, MUTED);
                    painter.circle_filled(b, 3.0, MUTED);
                }
            }
        }
        let compact = self.titles_only;
        for n in &self.doc.nodes {
            let w = widths.get(&n.id).copied().unwrap_or(NODE_W);
            let r = self.node_rect_w(n.x, n.y, w);
            let selected = n.id == self.selected;
            let c = color(&n.color);
            painter.rect_filled(r.expand(3.0), 11.0, Color32::from_black_alpha(45));
            painter.rect_filled(
                r,
                11.0,
                if selected {
                    Color32::from_rgb(43, 35, 36)
                } else {
                    Color32::from_rgb(30, 37, 49)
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
                        Color32::from_rgb(61, 70, 88)
                    },
                ),
                egui::epaint::StrokeKind::Middle,
            );
            let icon_dy = if compact { 9.0 } else { 13.0 };
            let icon = Rect::from_min_size(
                r.min + Vec2::new(13.0 * self.zoom, icon_dy * self.zoom),
                Vec2::splat(28.0 * self.zoom),
            );
            painter.rect_filled(icon, 7.0, c.gamma_multiply(0.15));
            painter.text(
                icon.center(),
                Align2::CENTER_CENTER,
                if n.id == self.doc.root_id {
                    "⑂"
                } else {
                    "●"
                },
                FontId::proportional(17.0 * self.zoom),
                c,
            );
            let label_dy = if compact { 23.0 } else { 27.0 };
            let editing_this = self
                .edit
                .as_ref()
                .map(|e| e.node == n.id)
                .unwrap_or(false);
            if editing_this {
                let e = self.edit.as_ref().unwrap();
                let ly = r.min.y + label_dy * self.zoom;
                let field = Rect::from_min_max(
                    Pos2::new(r.left() + 44.0 * self.zoom, ly - 12.0 * self.zoom),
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
                    Stroke::new(1.2, Color32::from_rgb(96, 106, 132)),
                    egui::epaint::StrokeKind::Inside,
                );
                let font = FontId::proportional(13.0 * self.zoom);
                let tx = field.left() + 6.0 * self.zoom;
                if e.buffer.is_empty() {
                    painter.text(
                        Pos2::new(tx, ly),
                        Align2::LEFT_CENTER,
                        "Titre…",
                        font,
                        MUTED,
                    );
                } else {
                    let galley = painter.layout_no_wrap(
                        e.buffer.clone(),
                        font,
                        Color32::from_rgb(235, 238, 245),
                    );
                    let gsize = galley.size();
                    painter.galley(
                        Pos2::new(tx, ly - gsize.y * 0.5),
                        galley,
                        Color32::from_rgb(235, 238, 245),
                    );
                    if blink_on {
                        let cx = tx + gsize.x + 1.5 * self.zoom;
                        painter.line_segment(
                            [
                                Pos2::new(cx, ly - 8.0 * self.zoom),
                                Pos2::new(cx, ly + 8.0 * self.zoom),
                            ],
                            Stroke::new(1.3, ORANGE),
                        );
                    }
                }
            } else {
                let label: String = n.label.chars().take(17).collect();
                painter.text(
                    r.min + Vec2::new(50.0 * self.zoom, label_dy * self.zoom),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(13.0 * self.zoom),
                    Color32::from_rgb(230, 233, 241),
                );
            }
            if !compact {
                let subtitle = node_subtitle(n, &self.doc.root_id);
                painter.text(
                    r.min + Vec2::new(14.0 * self.zoom, 58.0 * self.zoom),
                    Align2::LEFT_CENTER,
                    subtitle,
                    FontId::proportional(10.0 * self.zoom),
                    MUTED,
                );
            }
            if n.id == self.doc.root_id {
                painter.text(
                    r.center_top() - Vec2::new(0.0, 18.0),
                    Align2::CENTER_CENTER,
                    "RACINE",
                    FontId::proportional(9.0),
                    PURPLE,
                );
            }
            if selected {
                painter.circle_filled(r.right_top() + Vec2::new(-13.0, 0.0), 6.0, c);
                let port_r = (10.0 * self.zoom).max(8.0);
                for port in [
                    Pos2::new(r.left(), r.center().y),
                    Pos2::new(r.right(), r.center().y),
                ] {
                    painter.circle_filled(port, port_r, Color32::from_rgb(35, 31, 44));
                    painter.circle_stroke(port, port_r, Stroke::new(1.4_f32, c));
                    painter.text(
                        port,
                        Align2::CENTER_CENTER,
                        "+",
                        FontId::proportional((13.0 * self.zoom).max(11.0)),
                        c,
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

impl eframe::App for ArborApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let typing = ctx.wants_keyboard_input() || self.edit.is_some();
        let (undo, redo, save, import, left, right, fit, delete, help) = ctx.input(|i| {
            if typing || (i.keys_down.contains(&Key::Space) && !i.modifiers.command) {
                (
                    false, false, false, false, false, false, false, false, false,
                )
            } else {
                (
                    i.modifiers.command && i.key_pressed(Key::Z) && !i.modifiers.shift,
                    i.modifiers.command && i.key_pressed(Key::Z) && i.modifiers.shift,
                    i.modifiers.command && i.key_pressed(Key::S),
                    i.modifiers.command && i.key_pressed(Key::O),
                    i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowRight),
                    i.key_pressed(Key::F),
                    i.key_pressed(Key::Delete),
                    i.key_pressed(Key::H),
                )
            }
        });
        if undo {
            self.undo();
        }
        if redo {
            self.redo();
        }
        if save {
            self.export();
        }
        if import {
            self.import();
        }
        if left {
            self.add("left");
        }
        if right {
            self.add("right");
        }
        if fit {
            self.initialized = false;
        }
        if delete {
            self.delete();
        }
        if help {
            self.help = !self.help;
        }
        egui::TopBottomPanel::top("header")
            .exact_height(62.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(8.0);
                    ui.heading(egui::RichText::new("arbor.").size(27.0).color(PURPLE));
                    ui.add_space(22.0);
                    ui.separator();
                    ui.add_space(14.0);
                    ui.label(egui::RichText::new(&self.doc.name).size(13.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Exporter ↓").clicked() {
                            self.export();
                        }
                        if ui.button("Importer").clicked() {
                            self.import();
                        }
                        if ui.button("Aide").clicked() {
                            self.help = !self.help;
                        }
                        if ui.button("Nouvel arbre +").clicked() {
                            self.remember();
                            self.doc = Document::new("Mon nouvel arbre");
                            self.selected = self.doc.root_id.clone();
                            self.initialized = false;
                        }
                        ui.label(
                            egui::RichText::new("● Enregistré localement")
                                .size(10.0)
                                .color(Color32::from_rgb(122, 200, 161)),
                        );
                    });
                });
            });
        egui::TopBottomPanel::bottom("status")
            .exact_height(27.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} nœuds · {} niveaux",
                            self.doc.nodes.len(),
                            self.doc.depth(&self.doc.root_id)
                        ))
                        .size(10.0)
                        .color(MUTED),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("Rust natif · Sans moteur web · v1.0.0")
                                .size(10.0)
                                .color(MUTED),
                        );
                        ui.label(
                            egui::RichText::new("Glisser pour déplacer · Molette pour zoomer")
                                .size(10.0)
                                .color(MUTED),
                        );
                    });
                });
            });
        egui::SidePanel::left("explorer")
            .exact_width(220.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(10.0);
                ui.heading(egui::RichText::new("EXPLORATEUR").size(11.0).color(MUTED));
                ui.add_space(12.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Rechercher un nœud…")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(18.0);
                ui.label(egui::RichText::new(&self.doc.name).size(12.0));
                ui.add_space(9.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.explorer(ui, &self.doc.root_id.clone(), 0);
                });
            });
        egui::SidePanel::right("properties")
            .exact_width(260.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(10.0);
                self.inspector(ui);
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("Arbre principal").size(13.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Ajuster").clicked() {
                        self.initialized = false;
                    }
                    if ui.button("Réorganiser").clicked() {
                        self.remember();
                        self.doc.layout();
                        self.initialized = false;
                    }
                    ui.checkbox(&mut self.grid, "Grille");
                    let toggle = switch_ui(
                        ui,
                        &mut self.titles_only,
                        egui::Id::new("titles-only-switch"),
                    );
                    let _ = toggle
                        .on_hover_text("N'afficher que les titres des nœuds (masque les descriptions)");
                    ui.label(egui::RichText::new("Titres seuls").size(11.0));
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.selectable_label(!self.hand, "↖ Sélection").clicked() {
                    self.hand = false;
                }
                if ui.selectable_label(self.hand, "✋ Déplacer").clicked() {
                    self.hand = true;
                }
                ui.separator();
                if ui.button("+ Gauche").clicked() {
                    self.add("left");
                }
                if ui.button("+ Droite").clicked() {
                    self.add("right");
                }
                ui.separator();
                if ui
                    .add_enabled(!self.undo.is_empty(), egui::Button::new("↶"))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), egui::Button::new("↷"))
                    .clicked()
                {
                    self.redo();
                }
                ui.label(format!("{} %", (self.zoom * 100.0).round()));
            });
            self.canvas(ui);
        });
        if self.help {
            egui::Window::new("Faites grandir vos idées.").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| { ui.set_width(360.0); ui.label("Sélectionnez un nœud, puis ajoutez un enfant à gauche ou à droite."); ui.add_space(12.0); ui.label("← / → : ajouter un enfant\nGlisser un nœud : déplacer\nDouble-clic : renommer le nœud (Entrée valide, Échap annule)\nGlisser le fond / Espace : déplacer le canvas\nMolette : zoomer\nF : ajuster la vue\nCtrl/Cmd Z : annuler\nCtrl/Cmd Maj Z : rétablir\nCtrl/Cmd S : exporter\nCtrl/Cmd O : importer\nSuppr : supprimer la branche"); ui.add_space(12.0); ui.label(egui::RichText::new("100 % Rust natif. Aucun moteur web, aucun Node.js.").color(PURPLE)); if ui.button("Fermer").clicked() { self.help = false; } });
        }
        let show_toast = !self.toast.is_empty() && self.toast_at.elapsed() < Duration::from_secs(3);
        if show_toast {
            egui::Window::new("notification")
                .title_bar(false)
                .resizable(false)
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -45.0))
                .show(ctx, |ui| {
                    ui.label(&self.toast);
                });
        }
        if self.dirty && self.changed.elapsed() > Duration::from_millis(450) {
            self.save();
        }
        if self.drag.is_some() || self.edit.is_some() || self.dirty || show_toast {
            ctx.request_repaint();
        }
    }
}
