# Arbor — Éditeur d’arbres natif en Rust

Arbor est une application **desktop native** réalisée avec **egui / eframe**. Aucun moteur web, Chromium, Electron, Tauri, Node.js ou serveur n’est utilisé. Le canvas est dessiné avec le moteur de rendu OpenGL natif d’egui.

## Lancer

Installez Rust et Cargo via https://rustup.rs, puis décompressez l’archive et lancez :

```sh
unzip arbor-rust-native.zip
cd arbor-rust-native
cargo run --release
```

Sur Windows (PowerShell) :

```powershell
Expand-Archive arbor-rust-native.zip -DestinationPath .
cd arbor-rust-native
cargo run --release
```

Pour lancer en mode développement (compilation plus rapide) :

```sh
cargo run
```

L’exécutable compilé en release est créé dans `target/release/arbor-native` (`target\release\arbor-native.exe` sur Windows).

## Dépendances système

- Windows : Visual Studio Build Tools avec les outils C++.
- macOS : outils de développement Apple (`xcode-select --install`).
- Linux Debian / Ubuntu : `sudo apt install libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev libasound2-dev libwayland-dev`.
- Linux Fedora : `sudo dnf install gtk3-devel libxcb-devel libxkbcommon-devel wayland-devel openssl-devel alsa-lib-devel`.

## Utilisation

- Cliquez sur un nœud pour le sélectionner.
- Utilisez **À gauche** / **À droite** ou les touches directionnelles pour insérer un enfant. Si une branche existe déjà, le nouveau nœud est inséré entre le parent et l’ancien enfant, sans perdre de données.
- Glissez un nœud pour le déplacer.
- Glissez le fond du canvas, ou maintenez Espace, pour déplacer la vue.
- La molette zoome autour du curseur.
- Double-cliquez sur un nœud pour le renommer.
- Modifiez le nom, la description et la couleur dans le panneau Propriétés.
- **F** ajuste l’arbre à l’écran ; **Ctrl/Cmd Z** annule ; **Ctrl/Cmd Maj Z** rétablit.
- **Ctrl/Cmd S** exporte le projet en JSON. **Ctrl/Cmd O** ouvre un fichier JSON.
- **Supprimer** supprime le nœud sélectionné et sa branche. La racine est conservée.

## Sauvegarde et compatibilité

L’arbre est sauvegardé automatiquement dans le dossier de données utilisateur (`arbor/arbor.json`). Le format JSON est compatible avec l’éditeur de démonstration Arbor : vous pouvez exporter un projet dans l’un et l’importer dans l’autre.

## Tests

```sh
cargo test
```

## Architecture

- `src/main.rs` : fenêtre native et thème.
- `src/tree.rs` : modèle, validation, insertion, suppression, layout et tests.
- `src/app.rs` : canvas, interactions, panneaux et sauvegarde.

Les dépendances Rust sont gérées exclusivement par Cargo. Le dossier `native/` est indépendant du projet React utilisé pour la prévisualisation web.

## Exporter une image sans ouvrir l'interface (CLI)

Tout argument au lancement déclenche le mode CLI : le JSON est validé et rendu en image directement.

```sh
arbor-native --export mon-arbre.json                       # PNG « optimale » → mon-arbre.png
arbor-native mon-arbre.json --format jpg --qualite max     # JPG haute qualité
arbor-native mon-arbre.json --titres-seuls --out fiche.png # fiche compacte (cours)
```

Options : `--format png|jpg`, `--qualite optimale|max`, `--out <fichier>`, `--titres-seuls`, `--icones`, `--help`.
