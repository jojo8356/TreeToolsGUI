//! État applicatif et logique métier d'Arbor.
//!
//! Découpage des modules :
//! - [`theme`] : palette et constantes visuelles ;
//! - [`icons`] : icônes vectorielles Lucide ;
//! - [`widgets`] : widgets dessinés à la main (switch, boutons) ;
//! - [`canvas`] : zone de dessin centrale et sa barre d'outils ;
//! - [`panels`] : panneaux latéraux, en-tête, fenêtres ;
//! - [`export`] : export de l'arbre en image (rendu logiciel) ;
//! - [`tree`] : modèle de données et règles.

use crate::export;
use crate::theme;
use crate::tree::{Document, Node};
use eframe::egui::{self, Key, Pos2, Rect, Vec2};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Sous-titre affiché sous le titre d'un nœud (hors mode « titres seuls »).
pub(crate) fn node_subtitle(n: &Node, root_id: &str) -> String {
    if n.id == root_id {
        "Le point de départ".into()
    } else if n.children().is_empty() {
        "Nœud feuille".into()
    } else {
        format!("{} nœud(s) enfant(s)", n.children().len())
    }
}

pub struct ArborApp {
    pub(crate) doc: Document,
    pub(crate) selected: String,
    pub(crate) pan: Vec2,
    pub(crate) zoom: f32,
    pub(crate) initialized: bool,
    pub(crate) drag: Option<crate::canvas::Drag>,
    pub(crate) edit: Option<crate::canvas::EditState>,
    pub(crate) undo: Vec<Document>,
    pub(crate) redo: Vec<Document>,
    pub(crate) search: String,
    pub(crate) grid: bool,
    pub(crate) hand: bool,
    pub(crate) help: bool,
    pub(crate) show_description: bool,
    pub(crate) titles_only: bool,
    pub(crate) show_icons: bool,
    pub(crate) bubbles: bool,
    pub(crate) img_dialog: bool,
    pub(crate) img_format: export::ImgFormat,
    pub(crate) img_quality: export::ImgQuality,
    pub(crate) dirty: bool,
    pub(crate) changed: Instant,
    pub(crate) toast: String,
    pub(crate) toast_at: Instant,
    pub(crate) path: PathBuf,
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
            // Les icônes des nœuds sont masquées par défaut : boîtes compactes.
            show_icons: false,
            bubbles: false,
            img_dialog: false,
            img_format: export::ImgFormat::Png,
            img_quality: export::ImgQuality::Optimale,
            dirty: false,
            changed: Instant::now(),
            toast: String::new(),
            toast_at: Instant::now(),
            path,
        }
    }

    pub(crate) fn remember(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
        self.changed = Instant::now();
    }

    pub(crate) fn notify(&mut self, text: &str) {
        self.toast = text.into();
        self.toast_at = Instant::now();
    }

    pub(crate) fn undo(&mut self) {
        if let Some(doc) = self.undo.pop() {
            self.redo.push(self.doc.clone());
            self.doc = doc;
            self.dirty = true;
            self.changed = Instant::now();
            self.selected = self.doc.root_id.clone();
        }
    }

    pub(crate) fn redo(&mut self) {
        if let Some(doc) = self.redo.pop() {
            self.undo.push(self.doc.clone());
            self.doc = doc;
            self.dirty = true;
            self.changed = Instant::now();
            self.selected = self.doc.root_id.clone();
        }
    }

    pub(crate) fn add(&mut self, side: &str) {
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

    pub(crate) fn delete(&mut self) {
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
    pub(crate) fn commit_edit(&mut self) {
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

    pub(crate) fn save(&mut self) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.doc) {
            if std::fs::write(&self.path, json).is_ok() {
                self.dirty = false;
            }
        }
    }

    pub(crate) fn export(&mut self) {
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

    pub(crate) fn import(&mut self) {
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

    pub(crate) fn fit(&mut self, ctx: &egui::Context, rect: Rect) {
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

    pub(crate) fn world(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(x * self.zoom + self.pan.x, y * self.zoom + self.pan.y)
    }

    /// Hauteur d'un nœud : réduite en mode « titres seuls ».
    pub(crate) fn node_h(&self) -> f32 {
        if self.titles_only {
            theme::NODE_H_COMPACT
        } else {
            theme::NODE_H
        }
    }

    /// Largeur d'un nœud : épouse le texte affiché (titre, et sous-titre hors mode
    /// compact), avec bornes pour rester lisible. La mesure est mémoïsée par egui :
    /// coût par frame négligeable.
    pub(crate) fn node_w(&self, ctx: &egui::Context, n: &Node) -> f32 {
        use eframe::egui::{Color32, FontId};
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
        let base = if self.show_icons { 50.0 } else { 14.0 };
        let mut w = base + title_w + 18.0 + extra;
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

    pub(crate) fn node_rect_w(&self, x: f32, y: f32, w: f32) -> Rect {
        Rect::from_center_size(
            self.world(x, y),
            Vec2::new(w * self.zoom, self.node_h() * self.zoom),
        )
    }

    /// Rayon (px écran) du cercle en mode « Bulles ».
    pub(crate) fn bubble_r(&self) -> f32 {
        17.0 * self.zoom
    }

    /// Rect d'interaction d'un nœud : la boîte rectangulaire standard, ou le
    /// carré englobant le cercle en mode « Bulles » (clics, ports, double-clic).
    pub(crate) fn node_hit_rect(&self, x: f32, y: f32, w: f32) -> Rect {
        if self.bubbles {
            Rect::from_center_size(self.world(x, y), Vec2::splat(2.0 * self.bubble_r()))
        } else {
            self.node_rect_w(x, y, w)
        }
    }
}

impl eframe::App for ArborApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Garde-fou : si le nœud sélectionné n'existe plus (nouvel arbre, undo…),
        // on revient sur la racine pour que l'UI reste cohérente.
        if self.doc.find(&self.selected).is_none() {
            self.selected = self.doc.root_id.clone();
        }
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
        self.top_bar(ctx);
        self.status_bar(ctx);
        self.explorer_panel(ctx);
        self.properties_panel(ctx);
        self.central_panel(ctx);
        self.help_window(ctx);
        self.image_export_dialog(ctx);
        let show_toast = !self.toast.is_empty() && self.toast_at.elapsed() < Duration::from_secs(3);
        if show_toast {
            egui::Window::new("notification")
                .title_bar(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -45.0))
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
