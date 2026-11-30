//! Mode ligne de commande : export image direct d'un fichier JSON, sans ouvrir
//! l'interface. Pratique pour générer des planches d'exercices en lot.

use crate::export::{self, ImgFormat, ImgOptions, ImgQuality};

const USAGE: &str = "\
Arbor — export image en ligne de commande

UTILISATION
  arbor-native [options] [arbre.json]

OPTIONS
  --export, -e <fichier>   Arbre Arbor au format JSON à exporter
  --format, -f <png|jpg>   Format de l'image (défaut : png)
  --qualite, -q <niveau>   optimale | max (défaut : optimale)
  --out, -o <fichier>      Chemin de sortie (défaut : <arbre>.<ext>)
  --titres-seuls           Export compact, sans descriptions ni sous-titres
  --icones                 Inclure les icônes dans les nœuds
  --help, -h               Cette aide

EXEMPLES
  arbor-native --export cours.json
  arbor-native cours.json --format jpg --qualite max --out planche.jpg
  arbor-native cours.json --titres-seuls --out fiche.png";

/// Point d'entrée du mode CLI. Renvoie le message à afficher, ou une erreur.
pub fn run(args: &[String]) -> Result<String, String> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(USAGE.to_string());
    }

    let mut input: Option<&str> = None;
    let mut format = ImgFormat::Png;
    let mut quality = ImgQuality::Optimale;
    let mut out: Option<String> = None;
    let mut titles_only = false;
    let mut show_icons = false;

    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--export" | "-e" | "--input" | "-i" => {
                input = Some(next(args, &mut i, a)?);
            }
            "--format" | "-f" => {
                let v = next(args, &mut i, a)?;
                format = match v.to_lowercase().as_str() {
                    "png" => ImgFormat::Png,
                    "jpg" | "jpeg" => ImgFormat::Jpeg,
                    other => return Err(format!("format inconnu « {other} » (png ou jpg)")),
                };
            }
            "--qualite" | "--quality" | "-q" => {
                let v = next(args, &mut i, a)?;
                quality = match v.to_lowercase().as_str() {
                    "optimale" | "optimal" | "1" => ImgQuality::Optimale,
                    "max" | "maximale" | "haute" | "2" => ImgQuality::Max,
                    other => return Err(format!("qualité inconnue « {other} » (optimale ou max)")),
                };
            }
            "--out" | "-o" => {
                out = Some(next(args, &mut i, a)?.to_string());
            }
            "--titres-seuls" => titles_only = true,
            "--icones" => show_icons = true,
            other if other.starts_with('-') => {
                return Err(format!("option inconnue « {other} » — voir --help"));
            }
            other => {
                if input.is_none() {
                    input = Some(other);
                } else {
                    return Err(format!("argument inattendu « {other} »"));
                }
            }
        }
        i += 1;
    }

    let Some(input) = input else {
        return Err("aucun fichier JSON fourni — ex. : arbor-native --export mon-arbre.json".into());
    };

    let json = std::fs::read_to_string(input)
        .map_err(|e| format!("lecture impossible de « {input} » : {e}"))?;
    let doc: crate::tree::Document =
        serde_json::from_str(&json).map_err(|e| format!("JSON invalide : {e}"))?;
    if !doc.validate() {
        return Err("arbre invalide : vérifiez les ids, parents, liens et couleurs du document.".into());
    }

    let ext = format.extension();
    let out_path = out.unwrap_or_else(|| {
        let stem = std::path::Path::new(input)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "arbre".into());
        format!("{stem}.{ext}")
    });

    let opts = ImgOptions { format, quality };
    let img = export::export_image(&doc, titles_only, show_icons, &opts)?;
    std::fs::write(&out_path, &img.bytes)
        .map_err(|e| format!("écriture impossible de « {out_path} » : {e}"))?;
    Ok(format!(
        "Image écrite : {out_path} ({} × {} px, {} Ko)",
        img.width,
        img.height,
        img.bytes.len() / 1024
    ))
}

/// Consomme la valeur qui suit une option.
fn next<'a>(args: &'a [String], i: &mut usize, flag: &str) -> Result<&'a str, String> {
    *i += 1;
    args.get(*i)
        .map(|s| s.as_str())
        .ok_or_else(|| format!("valeur manquante après {flag}"))
}
