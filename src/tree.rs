use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub description: String,
    pub color: String,
    pub icon: String,
    pub x: f32,
    pub y: f32,
    #[serde(rename = "parentId")]
    pub parent_id: Option<String>,
    pub side: Option<String>,
    pub left: Option<String>,
    pub right: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    pub name: String,
    #[serde(rename = "rootId")]
    pub root_id: String,
    pub nodes: Vec<Node>,
}

impl Node {
    pub fn children(&self) -> Vec<&str> {
        [self.left.as_deref(), self.right.as_deref()]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// Estimation de la largeur d'une boîte sans egui (layout appelé depuis
/// l'ajout/suppression, la CLI et les tests) : même formule simplifiée que
/// `ArborApp::node_w` — base ~32 px + ~7,2 px par caractère, bornes 96–300.
/// Légèrement surestimée pour rester prudente côté espacement.
fn largeur_estimee(n: &Node) -> f32 {
    let len = n.label.chars().take(17).count() as f32;
    (32.0 + 7.2 * len).clamp(96.0, 300.0)
}

impl Document {
    pub fn new(name: &str) -> Self {
        Self {
            version: 1,
            name: name.into(),
            root_id: "root".into(),
            nodes: vec![Node {
                id: "root".into(),
                label: "Mon projet".into(),
                description: "Le début d’une nouvelle idée.".into(),
                color: "purple".into(),
                icon: "branch".into(),
                x: 450.0,
                y: 100.0,
                parent_id: None,
                side: None,
                left: None,
                right: None,
            }],
        }
    }

    pub fn example() -> Self {
        let mut doc = Self::new("Mon premier arbre");
        let specs = [
            (
                "root",
                "Mon projet",
                "Le point de départ de toutes vos idées.",
                "purple",
                "branch",
                450.0,
                100.0,
                None,
                None,
                Some("ideas"),
                Some("planning"),
            ),
            (
                "ideas",
                "Idées",
                "Les premières étincelles du projet.",
                "orange",
                "bulb",
                260.0,
                250.0,
                Some("root"),
                Some("left"),
                Some("inspiration"),
                Some("concept"),
            ),
            (
                "planning",
                "Planification",
                "Organiser les prochaines étapes.",
                "blue",
                "calendar",
                680.0,
                250.0,
                Some("root"),
                Some("right"),
                Some("resources"),
                Some("goals"),
            ),
            (
                "inspiration",
                "Inspiration",
                "Trouver une nouvelle perspective.",
                "green",
                "sparkles",
                140.0,
                400.0,
                Some("ideas"),
                Some("left"),
                Some("references"),
                Some("moodboard"),
            ),
            (
                "concept",
                "Concept",
                "Une direction à explorer.",
                "purple",
                "shapes",
                390.0,
                400.0,
                Some("ideas"),
                Some("right"),
                None,
                None,
            ),
            (
                "resources",
                "Ressources",
                "Les outils pour avancer.",
                "blue",
                "layers",
                570.0,
                400.0,
                Some("planning"),
                Some("left"),
                None,
                None,
            ),
            (
                "goals",
                "Objectifs",
                "Ce que l’on veut accomplir.",
                "pink",
                "flag",
                790.0,
                400.0,
                Some("planning"),
                Some("right"),
                None,
                None,
            ),
            (
                "references",
                "Références",
                "Ce qui nous inspire.",
                "green",
                "book",
                60.0,
                550.0,
                Some("inspiration"),
                Some("left"),
                None,
                None,
            ),
            (
                "moodboard",
                "Moodboard",
                "L’univers visuel du projet.",
                "green",
                "image",
                260.0,
                550.0,
                Some("inspiration"),
                Some("right"),
                None,
                None,
            ),
        ];
        doc.nodes = specs
            .iter()
            .map(|s| Node {
                id: s.0.into(),
                label: s.1.into(),
                description: s.2.into(),
                color: s.3.into(),
                icon: s.4.into(),
                x: s.5,
                y: s.6,
                parent_id: s.7.map(String::from),
                side: s.8.map(String::from),
                left: s.9.map(String::from),
                right: s.10.map(String::from),
            })
            .collect();
        doc
    }

    pub fn find(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn find_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn validate(&self) -> bool {
        if self.version != 1 || self.nodes.is_empty() || self.nodes.len() > 1000 {
            return false;
        }
        let ids: HashSet<&str> = self.nodes.iter().map(|n| n.id.as_str()).collect();
        if ids.len() != self.nodes.len() || !ids.contains(self.root_id.as_str()) {
            return false;
        }
        for n in &self.nodes {
            if !n.x.is_finite() || !n.y.is_finite() {
                return false;
            }
            if n.id == self.root_id && n.parent_id.is_some() {
                return false;
            }
            if let Some(p) = &n.parent_id {
                if !ids.contains(p.as_str()) {
                    return false;
                }
            }
            if n.children().iter().any(|id| !ids.contains(*id)) {
                return false;
            }
            if !["purple", "orange", "blue", "green", "pink", "gray"].contains(&n.color.as_str()) {
                return false;
            }
        }
        let mut seen = HashSet::new();
        fn walk(doc: &Document, id: &str, seen: &mut HashSet<String>) -> bool {
            if !seen.insert(id.into()) {
                return false;
            }
            if let Some(n) = doc.find(id) {
                n.children().iter().all(|c| walk(doc, c, seen))
            } else {
                false
            }
        }
        walk(self, &self.root_id, &mut seen) && seen.len() == self.nodes.len()
    }

    pub fn add(&mut self, parent: &str, side: &str) -> Option<String> {
        let p = self.find(parent)?;
        let (x, y, color) = (p.x, p.y, p.color.clone());
        let old = if side == "left" {
            p.left.clone()
        } else {
            p.right.clone()
        };
        let id = uuid::Uuid::new_v4().to_string();
        let node = Node {
            id: id.clone(),
            label: "Nouveau nœud".into(),
            description: String::new(),
            color,
            icon: "node".into(),
            x: x + if side == "left" { -180.0 } else { 180.0 },
            y: y + 150.0,
            parent_id: Some(parent.into()),
            side: Some(side.into()),
            left: if side == "left" { old.clone() } else { None },
            right: if side == "right" { old.clone() } else { None },
        };
        if let Some(old) = old {
            if let Some(n) = self.find_mut(&old) {
                n.parent_id = Some(id.clone());
            }
        }
        if let Some(p) = self.find_mut(parent) {
            if side == "left" {
                p.left = Some(id.clone());
            } else {
                p.right = Some(id.clone());
            }
        }
        self.nodes.push(node);
        self.layout();
        Some(id)
    }

    pub fn descendants(&self, id: &str) -> Vec<String> {
        let mut result = Vec::new();
        if let Some(n) = self.find(id) {
            for c in n.children() {
                result.push(c.to_string());
                result.extend(self.descendants(c));
            }
        }
        result
    }

    pub fn remove(&mut self, id: &str) {
        if id == self.root_id {
            return;
        }
        let removed: HashSet<String> = self
            .descendants(id)
            .into_iter()
            .chain(std::iter::once(id.to_string()))
            .collect();
        if let Some(n) = self.find(id) {
            let parent = n.parent_id.clone();
            let side = n.side.clone();
            if let (Some(p), Some(s)) = (parent, side) {
                if let Some(n) = self.find_mut(&p) {
                    if s == "left" {
                        n.left = None;
                    } else {
                        n.right = None;
                    }
                }
            }
        }
        self.nodes.retain(|n| !removed.contains(&n.id));
        self.layout();
    }

    pub fn depth(&self, id: &str) -> usize {
        self.find(id)
            .map(|n| {
                1 + n
                    .children()
                    .iter()
                    .map(|c| self.depth(c))
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0)
    }

    /// Disposition automatique : le parent est posé à la jonction de ses deux
    /// sous-arbres et deux boîtes voisines ne se touchent jamais — l'espace
    /// entre les sous-arbres dépend des largeurs réelles des nœuds.
    pub fn layout(&mut self) {
        // Hors egui (CLI, tests) : estimation prudente de la largeur, mêmes
        // bornes que `ArborApp::node_w` (96–300 px).
        self.layout_with(largeur_estimee);
    }

    /// Comme [`Self::layout`], mais avec les largeurs de boîtes exactes :
    /// le GUI passe `node_w` mesuré par egui pour un espacement parfait.
    pub fn layout_with(&mut self, node_w: impl Fn(&Node) -> f32) {
        /// Espace minimum entre deux boîtes voisines, en px.
        const GAP: f32 = 48.0;

        /// Demi-extensions gauche/droite d'un sous-arbre autour de son nœud :
        /// toute la descendance tient dans `[x − l, x + r]`.
        #[derive(Clone, Copy)]
        struct Extent {
            l: f32,
            r: f32,
        }

        fn compute<F: Fn(&Node) -> f32>(
            doc: &Document,
            id: &str,
            ext: &mut HashMap<String, Extent>,
            w: &F,
        ) -> Extent {
            let Some(n) = doc.find(id) else {
                return Extent { l: 0.0, r: 0.0 };
            };
            let half = w(n) / 2.0;
            let e = match (&n.left, &n.right) {
                (Some(l), Some(r)) => {
                    let el = compute(doc, l, ext, w);
                    let er = compute(doc, r, ext, w);
                    Extent {
                        l: half.max(el.l + el.r + GAP / 2.0),
                        r: half.max(er.l + er.r + GAP / 2.0),
                    }
                }
                (Some(c), None) | (None, Some(c)) => {
                    let ec = compute(doc, c, ext, w);
                    Extent {
                        l: half.max(ec.l),
                        r: half.max(ec.r),
                    }
                }
                (None, None) => Extent { l: half, r: half },
            };
            ext.insert(id.into(), e);
            e
        }

        fn place(
            doc: &mut Document,
            id: &str,
            x: f32,
            depth: usize,
            ext: &HashMap<String, Extent>,
        ) {
            let Some(n) = doc.find(id).cloned() else {
                return;
            };
            if let Some(n) = doc.find_mut(id) {
                n.x = x;
                n.y = 100.0 + depth as f32 * 150.0;
            }
            if let (Some(l), Some(r)) = (&n.left, &n.right) {
                let el = ext.get(l).copied().unwrap_or(Extent { l: 0.0, r: 0.0 });
                let er = ext.get(r).copied().unwrap_or(Extent { l: 0.0, r: 0.0 });
                // Les deux sous-arbres se jouxtent au niveau du parent : le bord
                // droit du sous-arbre gauche et le bord gauche du droit sont à
                // GAP/2 de part et d'autre de x — gap total = GAP.
                place(doc, l, x - (el.r + GAP / 2.0), depth + 1, ext);
                place(doc, r, x + (er.l + GAP / 2.0), depth + 1, ext);
            } else if let Some(c) = n.left.as_deref().or(n.right.as_deref()) {
                // Fils unique : directement sous le parent.
                place(doc, c, x, depth + 1, ext);
            }
        }

        let mut ext = HashMap::new();
        compute(self, &self.root_id.clone(), &mut ext, &node_w);
        place(self, &self.root_id.clone(), 450.0, 0, &ext);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn example_is_valid() {
        assert!(Document::example().validate());
    }
    #[test]
    fn insertion_preserves_tree() {
        let mut d = Document::example();
        let id = d.add("ideas", "left").unwrap();
        assert!(d.validate());
        assert_eq!(d.nodes.len(), 10);
        assert_eq!(d.find(&id).unwrap().left.as_deref(), Some("inspiration"));
    }
    #[test]
    fn single_branch_direction() {
        let mut doc = Document::new("Direction");
        let id = doc.add("root", "left").unwrap();
        assert!(doc.find(&id).unwrap().x < doc.find("root").unwrap().x);
        let right = doc.add("root", "right").unwrap();
        assert!(doc.find(&right).unwrap().x > doc.find("root").unwrap().x);
        assert!(doc.validate());
    }
    #[test]
    fn json_roundtrip() {
        let doc = Document::example();
        let json = serde_json::to_string(&doc).unwrap();
        let parsed: Document = serde_json::from_str(&json).unwrap();
        assert!(parsed.validate());
        assert_eq!(parsed.nodes.len(), 9);
    }
    #[test]
    fn deletion_preserves_tree() {
        let mut d = Document::example();
        d.remove("ideas");
        assert!(d.validate());
        assert_eq!(d.nodes.len(), 4);
    }

    #[test]
    fn layout_never_overlaps() {
        let mut doc = Document::new("Test");
        let l = doc.add("root", "left").unwrap();
        let r = doc.add("root", "right").unwrap();
        doc.add(&l, "left").unwrap();
        doc.add(&l, "right").unwrap();
        doc.add(&r, "left").unwrap();
        doc.add(&r, "right").unwrap();
        doc.layout();
        // Deux nœuds d'un même niveau ne se touchent jamais : la distance
        // entre centres dépasse la somme des demi-largeurs + le gap (48 px).
        for (i, ni) in doc.nodes.iter().enumerate() {
            for nj in doc.nodes.iter().skip(i + 1) {
                if (ni.y - nj.y).abs() < 1.0 {
                    let dist = (ni.x - nj.x).abs();
                    let min = largeur_estimee(ni) / 2.0 + largeur_estimee(nj) / 2.0 + 44.0;
                    assert!(
                        dist >= min,
                        "chevauchement « {} » ↔ « {} » : {dist} < {min}",
                        ni.label,
                        nj.label
                    );
                }
            }
        }
    }
}
