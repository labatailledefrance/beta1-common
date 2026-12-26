//! Mods de La Bataille de France (F-03) : un dossier de fichiers TOML et de leurs assets.
//!
//! - [`manifeste`] : `mod.toml` et ordre de chargement ;
//! - [`assets`] : `assets.toml`, ce que le mod apporte ou remplace à l'écran et au son.
//!
//! Le serveur valide les deux au démarrage ; l'outil de beta1-assets lit les mêmes pour convertir et
//! publier. Un seul code pour les deux : ce que l'un accepte, l'autre sait le publier.

pub mod assets;
pub mod manifeste;

use std::path::PathBuf;

/// Un refus : le fichier, et pourquoi.
pub type Faute = (PathBuf, String);
