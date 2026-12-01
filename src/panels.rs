//! Panneaux latéraux, en-tête, barre de statut, fenêtres (aide, export image).

use crate::export;
use crate::theme;
use crate::tree::Document;
use crate::widgets::{color_dot_button, danger_button, icon_text_button, switch_ui};
use crate::app::ArborApp;
use eframe::egui::{self, Align, Align2, Color32, Layout, Sense, Vec2};

impl ArborApp {
    /// Bandeau supérieur : logo, nom du document, actions globales.
    pub(crate) fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header")
            .exact_height(62.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(8.0);
                    ui.heading(egui::RichText::new("arbor.").size(27.0).color(theme::PURPLE));
                    ui.add_space(22.0);
                    ui.separator();
                    ui.add_space(14.0);
                    ui.label(egui::RichText::new(&self.doc.name).size(13.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_text_button(ui, "download", "Exporter", true).clicked() {
                            self.export();
                        }
                        let img_btn = icon_text_button(ui, "image", "Image", true)
                            .on_hover_text("Exporter l'arbre en image (PNG / JPG)");
                        if img_btn.clicked() {
                            self.img_dialog = true;
                        }
                        if icon_text_button(ui, "upload", "Importer", true).clicked() {
                            self.import();
                        }
                        if icon_text_button(ui, "help-circle", "Aide", true).clicked() {
                            self.help = !self.help;
                        }
                        if icon_text_button(ui, "file-plus", "Nouvel arbre", true).clicked() {
                            self.remember();
                            self.doc = Document::new("Mon nouvel arbre");
                            self.selected = self.doc.root_id.clone();
                            self.initialized = false;
                        }
                        // Point de statut dessiné (aucun glyphe « ● » de police).
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(rect.center(), 3.0, theme::STATUS_GREEN);
                        ui.label(
                            egui::RichText::new("Enregistré localement")
                                .size(10.0)
                                .color(theme::STATUS_GREEN),
                        );
                    });
                });
            });
    }

    /// Barre de statut inférieure.
    pub(crate) fn status_bar(&mut self, ctx: &egui::Context) {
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
                        .color(theme::MUTED),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("Rust natif · Sans moteur web · v1.1.0")
                                .size(10.0)
                                .color(theme::MUTED),
                        );
                        ui.label(
                            egui::RichText::new("Glisser pour déplacer · Molette pour zoomer")
                                .size(10.0)
                                .color(theme::MUTED),
                        );
                    });
                });
            });
    }

    /// Panneau gauche : recherche + arborescence.
    pub(crate) fn explorer_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("explorer")
            .exact_width(220.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(10.0);
                ui.heading(egui::RichText::new("EXPLORATEUR").size(11.0).color(theme::MUTED));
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
                    let root = self.doc.root_id.clone();
                    self.explorer(ui, &root, 0);
                });
            });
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
                // Chevron vectoriel (remplace le glyphe « ⌄ »).
                let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 16.0), Sense::hover());
                crate::icons::draw(ui.painter(), rect.center(), 11.0, theme::MUTED, "chevron-down");
            } else {
                ui.add_space(12.0);
            }
            let active = self.selected == id;
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(&n.label)
                            .color(if active {
                                theme::ORANGE
                            } else {
                                theme::EXPLORER_TEXT
                            })
                            .size(12.0),
                    )
                    .fill(if active {
                        theme::EXPLORER_ACTIVE_BG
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

    fn matches(&self, id: &str) -> bool {
        self.doc
            .find(id)
            .map(|n| {
                n.label.to_lowercase().contains(&self.search.to_lowercase())
                    || n.children().iter().any(|c| self.matches(c))
            })
            .unwrap_or(false)
    }

    /// Panneau droit : propriétés du nœud sélectionné.
    pub(crate) fn properties_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("properties")
            .exact_width(260.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(10.0);
                self.inspector(ui);
            });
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
                .color(theme::color(&n.color)),
        );
        ui.label(
            egui::RichText::new(if n.id == self.doc.root_id {
                "Nœud racine"
            } else {
                "Nœud sélectionné"
            })
            .color(theme::MUTED)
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
                .color(theme::MUTED),
            );
        }
        ui.add_space(12.0);
        ui.label("Couleur");
        ui.horizontal(|ui| {
            for name in ["purple", "orange", "blue", "green", "pink", "gray"] {
                if color_dot_button(ui, theme::color(name), n.color == name).clicked() {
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
            if icon_text_button(ui, "arrow-down-left", "À gauche", true).clicked() {
                self.add("left");
            }
            if icon_text_button(ui, "arrow-down-right", "À droite", true).clicked() {
                self.add("right");
            }
        });
        ui.label(
            egui::RichText::new(
                "Un enfant à gauche, un enfant à droite.\nÀ vous de construire votre arbre.",
            )
            .size(11.0)
            .color(theme::MUTED),
        );
        ui.add_space(16.0);
        ui.separator();
        ui.add_space(12.0);
        ui.label("Hiérarchie");
        if let Some(parent) = &n.parent_id {
            if let Some(p) = self.doc.find(parent).cloned() {
                ui.label(egui::RichText::new("Nœud parent").size(10.0).color(theme::MUTED));
                if ui.button(&p.label).clicked() {
                    self.selected = p.id;
                }
            }
        }
        ui.label(egui::RichText::new("Nœuds enfants").size(10.0).color(theme::MUTED));
        for (side, child) in [
            ("Gauche", n.left.as_deref()),
            ("Droite", n.right.as_deref()),
        ] {
            let child = child
                .and_then(|id| self.doc.find(id))
                .map(|c| (c.id.clone(), c.label.clone()));
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(side).size(10.0).color(theme::MUTED));
                match child {
                    Some((id, label)) => {
                        if ui.button(label).clicked() {
                            self.selected = id;
                        }
                    }
                    None => {
                        ui.label(egui::RichText::new("— vide").size(10.0).color(theme::MUTED));
                    }
                }
            });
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
                    .color(theme::MUTED),
            );
        });
    }

    /// Fenêtre d'aide.
    pub(crate) fn help_window(&mut self, ctx: &egui::Context) {
        if !self.help {
            return;
        }
        egui::Window::new("Faites grandir vos idées.")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label("Sélectionnez un nœud, puis ajoutez un enfant à gauche ou à droite.");
                ui.add_space(12.0);
                ui.label("← / → : ajouter un enfant\nGlisser un nœud : déplacer\nDouble-clic : renommer le nœud (Entrée valide, Échap annule)\nGlisser le fond / Espace : déplacer le canvas\nMolette : zoomer\nF : ajuster la vue\nCtrl/Cmd Z : annuler\nCtrl/Cmd Maj Z : rétablir\nCtrl/Cmd S : exporter\nCtrl/Cmd O : importer\nSuppr : supprimer la branche");
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("100 % Rust natif. Aucun moteur web, aucun Node.js.")
                        .color(theme::PURPLE),
                );
                if ui.button("Fermer").clicked() {
                    self.help = false;
                }
            });
    }

    /// Dialogue d'export en image (format + qualité).
    pub(crate) fn image_export_dialog(&mut self, ctx: &egui::Context) {
        if !self.img_dialog {
            return;
        }
        let mut open = self.img_dialog;
        egui::Window::new("Exporter en image")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label(egui::RichText::new("Format").size(11.0).color(theme::MUTED));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.img_format, export::ImgFormat::Png, "PNG (sans perte)");
                    ui.radio_value(&mut self.img_format, export::ImgFormat::Jpeg, "JPG (compressé)");
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Qualité").size(11.0).color(theme::MUTED));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.img_quality, export::ImgQuality::Optimale, "Optimale");
                    ui.radio_value(&mut self.img_quality, export::ImgQuality::Max, "Haute qualité");
                });
                ui.label(
                    egui::RichText::new(match self.img_quality {
                        export::ImgQuality::Max => "Image 2× plus grande, plus nette ; JPG quasi sans compression.",
                        export::ImgQuality::Optimale => "Taille naturelle, bon compromis poids / netteté.",
                    })
                    .size(10.5)
                    .color(theme::MUTED),
                );
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(
                            egui::RichText::new("Enregistrer…").color(theme::PURPLE),
                        ))
                        .clicked()
                    {
                        self.save_image();
                    }
                    if ui.button("Annuler").clicked() {
                        self.img_dialog = false;
                    }
                });
            });
        self.img_dialog = open;
    }

    /// Génère l'image via le dialogue de fichier natif, puis écrit le fichier.
    fn save_image(&mut self) {
        let ext = self.img_format.extension();
        let filter_name = if ext == "png" { "Image PNG" } else { "Image JPG" };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("{}.{}", self.doc.name, ext))
            .add_filter(filter_name, &[ext])
            .save_file()
        else {
            return;
        };
        let mut path = path;
        if path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() != Some(ext) {
            path.set_extension(ext);
        }
        let opts = export::ImgOptions {
            format: self.img_format,
            quality: self.img_quality,
        };
        match export::export_image(&self.doc, self.titles_only, self.show_icons, &opts) {
            Ok(img) => match std::fs::write(&path, &img.bytes) {
                Ok(_) => self.notify(&format!(
                    "Image exportée : {} ({} × {} px)",
                    path.display(),
                    img.width,
                    img.height
                )),
                Err(e) => self.notify(&format!("Écriture impossible : {e}")),
            },
            Err(e) => self.notify(&format!("Échec de l'export : {e}")),
        }
        self.img_dialog = false;
    }
}
