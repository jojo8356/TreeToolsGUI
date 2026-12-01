# STACK.md — Stack technique d'Arbor

> Documentation complète de la stack technique, de l'architecture et du modèle de données d'**Arbor**, éditeur d'arbres (mind-map binaire) desktop natif.

---

## 1. Vue d'ensemble

Arbor est une application **desktop native 100 % Rust**. Aucun moteur web (Chromium, WebView), aucun Electron, aucun Tauri, aucun Node.js, aucun serveur : l'interface est dessinée en **immediate mode** par [egui](https://github.com/emilk/egui) et rendue directement en **OpenGL** par le backend `glow`.

```
┌──────────────────────────────────────────────────────┐
│                   Arbor (app Rust)                   │
│                                                      │
│  src/main.rs   Fenêtre + thème sombre + style        │
│  src/app.rs    UI immediate mode + canvas custom     │
│  src/tree.rs   Modèle de données + layout + tests    │
├──────────────────────────────────────────────────────┤
│  eframe 0.31   Framework app (boucle, viewports)     │
│  egui 0.31     Bibliothèque GUI immediate mode       │
│  epaint 0.31   Primitives de rendu (formes, texte)   │
├──────────────────────────────────────────────────────┤
│  egui_glow 0.31  Backend de rendu                    │
│  glow 0.16       Liaisons OpenGL (API brute)         │
│  glutin 0.32     Contexte OpenGL                     │
│  winit 0.30      Fenêtres + événements OS            │
├──────────────────────────────────────────────────────┤
│  OS : X11 / Wayland / Windows / macOS                │
└──────────────────────────────────────────────────────┘
```

---

## 2. Dépendances (versions exactes du `Cargo.lock`)

### Socle applicatif

| Crate | Version | Rôle |
|---|---|---|
| [`eframe`](https://docs.rs/eframe/0.31.1) | 0.31.1 | Framework applicatif egui : boucle d'événements, viewport natif, intégration plateforme. Features activées : `glow`, `default_fonts`, `wayland`, `x11` (default-features désactivées pour alléger) |
| [`egui`](https://docs.rs/egui/0.31.1) | 0.31.1 | GUI immediate mode : panneaux, widgets, layout, gestion des entrées |
| [`epaint`](https://docs.rs/epaint/0.31.1) | 0.31.1 | Tessellation et primitives de peinture (rectangles arrondis, courbes de Bézier, galley de texte) |
| [`ab_glyph`](https://docs.rs/ab_glyph) | 0.2.32 | Rastérisation des polices pour l'export image (même police qu'egui) |

### Rendu graphique

| Crate | Version | Rôle |
|---|---|---|
| `egui_glow` | 0.31.1 | Pont egui → OpenGL (peint les tessellations d'epaint) |
| [`glow`](https://crates.io/crates/glow) | 0.16.0 | Liaisons OpenGL sûres (gl-rs) |
| `glutin` | 0.32.3 | Création du contexte OpenGL multiplateforme |
| [`winit`](https://crates.io/crates/winit) | 0.30.13 | Fenêtres, entrées clavier/souris, événements OS |

### Sérialisation et données

| Crate | Version | Rôle |
|---|---|---|
| [`serde`](https://docs.rs/serde) | 1.0.229 | Dérive `Serialize` / `Deserialize` du modèle (`derive` feature) |
| [`serde_json`](https://docs.rs/serde_json) | 1.0.154 | Lecture/écriture des documents `.json` + sauvegarde auto |
| [`uuid`](https://docs.rs/uuid) | 1.29.3 | Génération des identifiants de nœuds (feature `v4`) |

### Intégration bureau et export

| Crate | Version | Rôle |
|---|---|---|
| [`clap`](https://docs.rs/clap/4) | 4.6 | Gestion des arguments CLI (API **derive**) : le standard des plus grands projets Rust — `--help`/`--version` générés, validation, suggestions d'erreurs |
| [`tiny-skia`](https://docs.rs/tiny-skia/0.11) | 0.11.4 | Rastérisation vectorielle de l'export image : le moteur de rendu de resvg (antialiasing, traits à caps ronds, courbes de Bézier) — features `std` + `simd` uniquement |
| [`usvg`](https://docs.rs/usvg/0.45.1) | 0.45.1 | Parseur SVG officiel de resvg : interprète les **vrais fichiers Lucide** (shapes, arcs, cubiques, héritage stroke) — `default-features = false` (pas de rendu de texte) |
| [`rfd`](https://docs.rs/rfd/0.15.4) | 0.15.4 | Boîtes de dialogue de fichiers **natives** (import/export JSON et image) |
| [`directories`](https://docs.rs/directories/6.0.0) | 6.0.0 | Chemin de données conforme à la plateforme (XDG / `%APPDATA%` / `Application Support`) |
| [`image`](https://docs.rs/image/0.25) | 0.25.10 | Encodage PNG / JPG de l'export image (features `png` + `jpeg` uniquement) |

> **Aucune dépendance réseau, aucun moteur JS, aucune embed DB** : tout le state est en mémoire, persisté dans un unique fichier JSON.

> **Distribution** : release GitHub au tag `v*` via `.github/workflows/release.yml` — build Rust sur ubuntu-22.04 + empaquetage **AppImage** (linuxdeploy pré-extrait pour le déploiement des libs, appimagetool standalone pré-extrait pour l'empaquetage, aucun FUSE requis ; `APPIMAGE_EXTRACT_AND_RUN` proscrit car il casse la phase de copie de linuxdeploy). Artefact : `Arbor-<version>-x86_64.AppImage`.

---

## 3. Langage & compilation

| Élément | Valeur |
|---|---|
| Langage | Rust (édition **2021**) |
| Canaux stabilisateurs récents | 1.85+ recommandé |
| Profile `[profile.release]` | `opt-level = 3`, `lto = true`, `strip = true`, `codegen-units = 1` |
| Binaire produit | `target/release/arbor-native` (`.exe` sous Windows) |
| Plateformes cibles | Windows, macOS, Linux (X11 **et** Wayland) |

Le `strip = true` + `codegen-units = 1` + LTO donnent un binaire unique, petit et rapide — distribution sans installeur ni runtime externe.

---

## 4. Architecture du code (~2 300 lignes, 10 fichiers)

```
src/
├── main.rs     (58 lignes)   Point d'entrée, mode CLI, fenêtre, thème sombre
├── cli.rs      (~150 lignes) Args CLI via clap (derive) + export headless
├── app.rs     (~460 lignes)  État ArborApp + logique métier + orchestration
├── canvas.rs  (~600 lignes)  Canvas interactif + barre d'outils
├── panels.rs  (~480 lignes)  Panneaux latéraux, en-tête, fenêtres
├── widgets.rs (~200 lignes)  Switch, boutons à icône, bouton destructif
├── icons.rs   (~200 lignes)  Icônes Lucide : SVG officiels embarqués + rendu usvg/tiny-skia
├── export.rs  (~430 lignes)  Export image : rasteriseur logiciel + PNG/JPG
├── theme.rs   (~60 lignes)   Palette et constantes visuelles
└── tree.rs    (~440 lignes)  Modèle de données, règles, layout, tests

assets/
└── Ubuntu-Light.ttf         Police d'export (identique à egui, licence UFL 1.0)
```

Les implémentations `impl ArborApp` sont réparties entre `app.rs` (état + orchestration), `canvas.rs` (zone de dessin) et `panels.rs` (panneaux) — autorisé au sein d'une même crate, les champs sont `pub(crate)`.

### `main.rs` — point d'entrée
- Crée la fenêtre native **1440 × 900** (min 900 × 620) titrée « Arbor — Éditeur d'arbres » via `eframe::run_native`.
- Applique le **thème sombre** (`egui::Visuals::dark()`) et une palette de style personnalisée :
  - fond des panneaux `#171C25`, widgets inactifs `#202836`, survol `#2B3549`,
  - sélection violette `#9B7BF5`,
  - espacement d'items uniforme 8 px.

### `app.rs` — interface (immediate mode)

| Bloc | Contenu |
|---|---|
| `ArborApp` (`app.rs`) | État global : document, nœud sélectionné, pan/zoom, historique undo/redo (50 pas), recherche, options d'affichage, autosave |
| `canvas.rs` | Zone centrale dessinée à la main : fond + grille de points, courbes de Bézier cubiques (24 segments) pour les liens, nœuds (rectangle arrondi **auto-ajusté au texte**, icône Lucide dans sa tuile colorée, titre, sous-titre), ports « + » gauche/droite du nœud sélectionné, édition inline du titre |
| `panels.rs` | En-tête (logo, actions), barre de statut, explorateur (recherche filtrante + arborescence), propriétés (nom, description, couleurs, hiérarchie, suppression), fenêtre d'aide, **dialogue d'export image** |
| `widgets.rs` | Widgets dessinés à la main : **switch iOS-style** animé (`animate_value_with_time`), **boutons à icône vectorielle**, **bouton destructif** (fond rouge, texte blanc, poubelle) |
| `icons.rs` | Icônes **Lucide v0.265.0 officielles** : les 25 fichiers SVG du dépôt lucide sont embarqués **tels quels** (`include_str!`, licence ISC) dans `assets/lucide/` et interprétés par **usvg** (parseur de resvg). À l'écran : rastérisation une fois en blanc (64 px, mipmaps) puis teinte egui ; à l'export : re-rastérisation à la taille exacte avec la couleur réelle. Courbes, arcs et caps ronds réels — aucun tokeniseur ni approximation maison |
| `export.rs` | **Export image 100 % logiciel** : bounds calculés, rastérisation **tiny-skia** (moteur resvg — antialiasing, traits caps ronds, Bézier natifs), texte rasterisé avec ab_glyph (Ubuntu-Light), encodage PNG / JPG |
| `fit()` | Recadrage automatique de la vue sur l'arbre (touche `F` / bouton « Ajuster ») |
| Gestes | Drag de nœuds, pan du fond, zoom molette centré curseur, double-clic = renommer sur le canvas (Entrée valide, Échap annule) |

**Barre d'outils du canvas** : Sélection / Déplacer (icônes Lucide), Gauche / Droite, undo / redo, zoom %, switches **« Titres seuls »**, **« Icônes »**, **« Grille »**, **« Bulles »**, Réorganiser, Ajuster.

**Modes d'affichage** :
- *Titres seuls* (switch général) : compacte les nœuds (hauteur 76 → 46), masque sous-titres et descriptions — idéal pour des supports de cours épurés ;
- *Icônes* (switch) : affiche/masque les icônes dans les tuiles des nœuds (masquées par défaut pour des boîtes compactes) ;
- *Description* (switch local du panneau) : affiche/masque l'éditeur de description indépendamment.

### `tree.rs` — modèle & règles

| Élément | Description |
|---|---|
| `Node` | `id`, `label`, `description`, `color` (6 teintes), `icon`, `x`, `y`, `parentId`, `side` (`left`/`right`), `left`, `right` (liens enfants) |
| `Document` | `version` (1), `name`, `rootId`, `nodes[]` |
| `validate()` | Garde-fou complet : taille (1…1000 nœuds), unicité des ids, racine sans parent, parents/liens valides, couleurs connues, coordonnées finies, **acyclicité + connexité** (parcours depuis la racine) |
| `add()` | Insertion gauche/droite : le nouvel enfant **intercale** à la place occupée, l'ancien descendant devient enfant du nouveau |
| `remove()` | Suppression récursive de la branche (descendants calculés), racine protégée |
| `layout()` / `layout_with()` | Réorganisation automatique **tidy-tree** : chaque sous-arbre expose ses demi-extensions gauche/droite réelles (largeur de boîtes exacte), le parent est posé à la jonction de ses deux sous-arbres, fils unique directement dessous, niveaux espacés de 150 px verticalement. **Gap horizontal garanti ≥ 48 px entre toute paire de boîtes voisines**, quelles que soient les longueurs de titres. `layout()` utilise une estimation prudente hors egui ; le GUI passe les largeurs mesurées (`node_w`) à `layout_with()` depuis « Réorganiser » |
| Tests unitaires | 6 tests `#[cfg(test)]` : validité de l'exemple, préservation de l'arbre à l'insertion, direction des branches, round-trip JSON, préservation à la suppression, **non-chevauchement du layout** |

---

## 5. Modèle de données (JSON)

Format de fichier d'échange et de persistance :

```json
{
  "version": 1,
  "name": "Mon premier arbre",
  "rootId": "root",
  "nodes": [
    {
      "id": "ideas",
      "label": "Idées",
      "description": "Les premières étincelles du projet.",
      "color": "orange",
      "icon": "bulb",
      "x": 260.0,
      "y": 250.0,
      "parentId": "root",
      "side": "left",
      "left": "inspiration",
      "right": "concept"
    }
  ]
}
```

- Couleurs valides : `purple` `orange` `blue` `green` `pink` `gray`.
- Chaque nœud a **au plus 2 enfants** (`left`, `right`) — arbre binaire étiqueté gauche/droite.
- Les id des nouveaux nœuds sont des UUID v4.

### Persistance

| Emplacement | Chemin |
|---|---|
| Linux | `$XDG_DATA_HOME/arbor/arbor.json` (≈ `~/.local/share/arbor/arbor.json`) |
| macOS | `~/Library/Application Support/Arbor/arbor.json` |
| Windows | `%APPDATA%\Arbor\arbor\arbor.json` |

- **Autosave** débouncée à **450 ms** après chaque modification.
- **Export/Import** via boîte de dialogue native (filtre `*.json`), raccourcis `Ctrl/Cmd+S` / `Ctrl/Cmd+O`.

---

## 6. Fonctionnalités clés

- ✅ Arbre binaire gauche/droite, ajout par boutons, **ports « + » cliquables** sur les côtés du nœud sélectionné, ou raccourcis `←` / `→`
- ✅ Canvas : déplacement des nœuds, pan, **zoom molette centré** (20 % – 200 %), grille de points, ajustement auto (`F`)
- ✅ **Undo / Redo** (50 niveaux, `Ctrl/Cmd+Z` / `Ctrl/Cmd+Maj+Z`) couvrant édition, suppression, déplacement, réorganisation, import
- ✅ Recherche filtrante dans l'explorateur (remonte dans les sous-arbres)
- ✅ 6 couleurs de nœud, liens colorés sur le chemin sélectionné
- ✅ Double-clic sur un nœud : **renommage directement sur le canvas** (champ inline avec curseur clignotant, `Entrée` valide, `Échap` annule, clic ailleurs valide ; la boîte s'élargit pendant la frappe)
- ✅ Mode **« Titres seuls »** (affichage compact épuré)
- ✅ Switch **« Icônes »** : masque les icônes des nœuds pour des boîtes minimales
- ✅ Switch **« Bulles »** : affichage classique d'arbre binaire — cercles (titre centré dedans, sous-titre dessous) reliés par des segments droits, couleur par parent conservée ; ports « + », clics, drag et édition inline fonctionnent sur le cercle
- ✅ **Icônes vectorielles Lucide** partout (barre d'outils, nœuds, boutons) — aucun glyphe de police émoji, rendu identique sur toutes les machines
- ✅ **Export en image** : PNG (sans perte) ou JPG, qualité Optimale (1×) ou Haute qualité (2×, JPG quasi sans compression), rendu logiciel déterministe
- ✅ Bouton destructif normalisé (rouge plein, poubelle Lucide, texte blanc)
- ✅ Toasts de notification temporaires, autosave silencieuse, statut « Enregistré localement »
- ✅ Fenêtre d'aide (`H`)

### Raccourcis clavier

| Action | Raccourci |
|---|---|
| Ajouter un enfant à gauche / droite | `←` / `→` |
| Renommer | Double-clic sur le nœud |
| Supprimer la branche | `Suppr` |
| Ajuster la vue | `F` |
| Annuler / Rétablir | `Ctrl/Cmd+Z` / `Ctrl/Cmd+Maj+Z` |
| Exporter / Importer | `Ctrl/Cmd+S` / `Ctrl/Cmd+O` |
| Aide | `H` |
| Pan clavier | `Espace` + glisser |

---

## 7. Build & exécution

### Prérequis
- [Rust](https://rustup.rs) (rustup, toolchain stable).

### Linux — dépendances système (rendering natif)

```sh
# Debian / Ubuntu
sudo apt install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig1-dev

# Fedora
sudo dnf install libxcb-devel libxkbcommon-devel wayland-devel fontconfig-devel
```

### Lancer

```sh
cargo run --release          # production (LTO)
cargo run                    # dev (compile plus vite)
cargo test                   # 5 tests unitaires du modèle
```

### Export image en ligne de commande (sans interface)

Tout argument déclenche le **mode CLI** : le JSON est chargé, validé, rendu et
encodé sans ouvrir de fenêtre — idéal pour générer des planches en lot ou depuis
un script.

```sh
# PNG « optimale » → cours.png
arbor-native --export cours.json

# JPG haute qualité avec nom de sortie
arbor-native cours.json --format jpg --qualite max --out planche.jpg

# Fiche compacte pour les cours (sans descriptions ni sous-titres)
arbor-native cours.json --titres-seuls --out fiche.png
```

Options (parsing **clap 4**, API derive — `--help` et `--version` générés
automatiquement, alias acceptés : `jpeg`, `maximale`, `quality`) :

| Option | Valeurs | Défaut |
|---|---|---|
| `ARBRE_JSON` (positionnel) ou `--export`, `-e` | fichier JSON Arbor | requis |
| `--format`, `-f` | `png` \| `jpg` | `png` |
| `--qualite`, `-q` | `optimale` \| `max` | `optimale` |
| `--out`, `-o` | chemin de sortie | `<arbre>.<ext>` |
| `--titres-seuls` | drapeau | désactivé |
| `--icones` | drapeau | désactivé |
| `--help`, `-h` / `--version`, `-V` | drapeau | — |

Code de sortie : 0 si l'image est écrite, 1 sinon (message sur stderr). Note : sur
Windows, l'exécutable release est sans console (sous-système `windows`) — le
fichier est créé silencieusement ; sous Linux/macOS la sortie s'affiche normalement.

| Plateforme | Binaire |
|---|---|
| Linux | `target/release/arbor-native` |
| Windows | `target\release\arbor-native.exe` (sous-système `windows`, pas de console) |
| macOS | `target/release/arbor-native` (bundle .app possible via `cargo-bundle`) |

---

## 8. Décisions de design (pourquoi cette stack)

| Décision | Justification |
|---|---|
| **Rust natif, egui + glow** | Un exécutable unique, pas de runtime web, démarrage instantané, empreinte mémoire minimale |
| **Immediate mode** | Pas d'état d'UI dupliqué : l'UI reflète directement le modèle ; idéal pour un canvas interactif (drag, zoom, ports) |
| **Canvas dessiné à la main** (Bézier, ports, icônes) | Contrôle total du rendu, style cohérent, aucune dépendance d'icônes/polices externes |
| **Widgets custom** (switch, bouton destructif) | egui 0.31 n'a pas de `Switch` natif (arrive en 0.32) ; un bouton destructif suit les conventions des design systems (rouge réservé aux actions destructives, texte blanc pour le contraste, icône poubelle) |
| **clap 4 (API derive) pour le CLI** | Le choix des plus grands projets Rust (cargo, ripgrep, bat, fd) : `--help`/`--version` auto, validation typée, suggestions d'erreurs ; ajouter une option = ajouter un champ — scale sans effort, sous-commandes possibles ensuite |
| **tiny-skia pour l'export image** | Le « PIL ImageDraw » de Rust : moteur éprouvé de resvg (antialiasing de haut niveau, caps/joints ronds natifs, Bézier natifs) à la place d'un rasteriseur SDF maison ; `image` reste pour l'encodage PNG/JPG |
| **usvg pour les icônes** | Les vrais SVG Lucide interprétés par le parseur SVG de référence (resvg) : zéro conversion maison, les arcs/cubiques/caps sont exacts par construction ; usvg et tiny-skia partagent `tiny-skia-path` (0.11.4) donc les paths se passent directement |
| **JSON comme format** | Format lisible, importable/exportable, réutilisable dans d'autres outils ; validation stricte au chargement |
| **Autosave débouncée** | Zéro bouton « sauvegarder », zéro perte (450 ms après la dernière modification) |
| **Undo par snapshots clonés** | Simple et sûr pour ≤ 1000 nœuds ; coût mémoire négligeable |
| **default-features d'eframe désactivées** | Évite de tirer `wgpu`/`accessibility` inutiles au build, garde glow + x11 + wayland uniquement |

---

## 9. Limites connues & évolutions possibles

- ≤ 1 000 nœuds par document (garde-fou de `validate()`).
- Un seul document ouvert à la fois (onglets multi-documents à prévoir).
- État d'affichage (grille, titres seuls, zoom) non persisté entre les sessions.
- Pistes envisageables : migration egui 0.32+ (widget `Switch` natif), ouverture multi-fichiers récents, thème clair, export SVG.

---

*Dernière mise à jour : novembre 2025 — branche `arena/098de2b6-treetoolsgui` (commits `c56385c`, `d49df67`).*
