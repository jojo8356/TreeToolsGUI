//! Mode ligne de commande, bâti sur [clap](https://docs.rs/clap) 4 (API derive) —
//! le parseur d'arguments standard des plus grands projets Rust (cargo lui-même,
//! ripgrep, bat, fd…).
//!
//! Ajouter un champ au struct [`Cli`] ajoute automatiquement l'option au
//! `--help`, la validation, les valeurs par défaut et les suggestions d'erreur
//! (« did you mean… ») : le CLI scale sans effort. Pour des sous-commandes
//! futures (`arbor export …`, `arbor serve …`), ajouter un enum `#[derive(Subcommand)]`.

use crate::export::{self, ImgFormat, ImgOptions, ImgQuality};
use clap::{error::ErrorKind, Parser, ValueEnum};
use std::path::PathBuf;

/// Exemples affichés sous l'aide automatique.
const EXEMPLES: &str = "\
EXEMPLES :
  arbor-native --export cours.json
  arbor-native cours.json --format jpg --qualite max --out planche.jpg
  arbor-native cours.json --titres-seuls --out fiche.png
  arbor-native --version";

/// Arguments du mode CLI (déclenché dès qu'au moins un argument est présent).
/// Sans argument, l'application ouvre l'interface graphique.
#[derive(Debug, Parser)]
#[command(
    name = "arbor-native",
    version,
    about = "Éditeur d'arbres natif — export image headless d'un arbre Arbor",
    long_about = "Sans argument : ouvre l'interface graphique Arbor.\n\
                  Avec un fichier JSON : exporte l'arbre en image (PNG / JPG) \
                  sans ouvrir de fenêtre.",
    after_help = EXEMPLES
)]
pub struct Cli {
    /// Arbre Arbor au format JSON à exporter
    #[arg(value_name = "ARBRE_JSON")]
    pub input: Option<PathBuf>,

    /// Alias de l'argument positionnel : --export arbre.json
    #[arg(short = 'e', long = "export", value_name = "JSON", conflicts_with = "input")]
    pub export: Option<PathBuf>,

    /// Format de l'image
    #[arg(short = 'f', long = "format", value_enum, default_value_t = FormatArg::Png)]
    pub format: FormatArg,

    /// Niveau de qualité
    #[arg(
        short = 'q',
        long = "qualite",
        alias = "quality",
        value_enum,
        default_value_t = QualityArg::Optimale
    )]
    pub qualite: QualityArg,

    /// Chemin de sortie (défaut : <arbre>.<ext>)
    #[arg(short = 'o', long = "out", value_name = "FICHIER")]
    pub out: Option<PathBuf>,

    /// Fiche compacte : sans descriptions ni sous-titres
    #[arg(long = "titres-seuls")]
    pub titres_seuls: bool,

    /// Inclure les icônes dans les nœuds
    #[arg(long = "icones")]
    pub icones: bool,
}

/// Format de sortie du mode CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FormatArg {
    /// Image sans perte (défaut)
    Png,
    /// Image compressée
    #[value(alias = "jpeg")]
    Jpg,
}

/// Niveau de qualité du rendu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum QualityArg {
    /// Taille naturelle, bon compromis poids / netteté (JPG q92)
    #[value(alias = "optimal")]
    Optimale,
    /// Image 2× plus grande et plus nette (JPG q100)
    #[value(alias = "maximale")]
    Max,
}

/// Point d'entrée du mode CLI. `--help`, `--version` et les erreurs de syntaxe
/// sont gérés par clap : messages typés, suggestions, code de sortie correct.
pub fn run(args: &[String]) -> Result<String, String> {
    let cli = match Cli::try_parse_from(args.iter().map(String::as_str)) {
        Ok(cli) => cli,
        Err(e) => {
            return match e.kind() {
                // --help / --version : texte propre sur stdout, sortie 0.
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => Ok(e.to_string()),
                _ => Err(e.to_string()),
            };
        }
    };

    let Some(input) = cli.input.or(cli.export) else {
        return Err(
            "aucun fichier JSON fourni — ex. : arbor-native --export mon-arbre.json (voir --help)"
                .into(),
        );
    };

    let format = match cli.format {
        FormatArg::Png => ImgFormat::Png,
        FormatArg::Jpg => ImgFormat::Jpeg,
    };
    let quality = match cli.qualite {
        QualityArg::Optimale => ImgQuality::Optimale,
        QualityArg::Max => ImgQuality::Max,
    };

    let json = std::fs::read_to_string(&input)
        .map_err(|e| format!("lecture impossible de « {} » : {e}", input.display()))?;
    let doc: crate::tree::Document =
        serde_json::from_str(&json).map_err(|e| format!("JSON invalide : {e}"))?;
    if !doc.validate() {
        return Err(
            "arbre invalide : vérifiez les ids, parents, liens et couleurs du document.".into(),
        );
    }

    let out_path = cli
        .out
        .unwrap_or_else(|| input.with_extension(format.extension()));

    let opts = ImgOptions { format, quality };
    let img = export::export_image(&doc, cli.titres_seuls, cli.icones, &opts)?;
    std::fs::write(&out_path, &img.bytes)
        .map_err(|e| format!("écriture impossible de « {} » : {e}", out_path.display()))?;
    Ok(format!(
        "Image écrite : {} ({} × {} px, {} Ko)",
        out_path.display(),
        img.width,
        img.height,
        img.bytes.len() / 1024
    ))
}
