//! Fingerprint du protocole : hash BLAKE3 des sources qui définissent les
//! messages, et le catalogue et l'affichage envoyés au handshake ; de celle
//! qui sème les épaves et de celle qui retouche la liste des bâtiments d'une
//! tile, qu'un message désigne par leur rang. Toute
//! modification du protocole change le fingerprint ; un client et
//! un serveur de fingerprints différents refusent de se parler (H-01 : même
//! version partout).

// Un script de build qui échoue arrête la compilation : paniquer est le bon comportement.
#![allow(clippy::panic)]

use std::fs;
use std::path::Path;

const SOURCES: [&str; 9] = [
    "src/affichage.rs",
    "src/catalogue.rs",
    "src/codec.rs",
    "src/epaves.rs",
    "src/geo.rs",
    "src/geodesie.rs",
    "src/piste/vue.rs",
    "src/protocol.rs",
    "src/surcharges.rs",
];
/// Dossiers des sous-modules de l'affichage, du catalogue et du protocole : tous leurs fichiers
/// comptent.
const DOSSIERS: [&str; 3] = ["src/affichage", "src/catalogue", "src/protocol"];

fn main() {
    let mut fichiers: Vec<String> = SOURCES.iter().map(|s| s.to_string()).collect();
    for d in DOSSIERS {
        println!("cargo::rerun-if-changed={d}");
        let mut dedans: Vec<String> = fs::read_dir(d)
            .unwrap_or_else(|e| panic!("{d} : {e}"))
            .map(|e| e.unwrap_or_else(|e| panic!("{d} : {e}")).file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".rs"))
            .map(|n| format!("{d}/{n}"))
            .collect();
        // Même ordre partout (le système rend les fichiers dans un ordre quelconque).
        dedans.sort();
        fichiers.extend(dedans);
    }
    let mut hasher = blake3::Hasher::new();
    for s in &fichiers {
        println!("cargo::rerun-if-changed={s}");
        let mut bytes = fs::read(s).unwrap_or_else(|e| panic!("{s} : {e}"));
        // Sans les CR : Git pour Windows extrait en CRLF (core.autocrlf), cargo aussi pour
        // une dépendance git. Le même protocole doit donner le même fingerprint partout,
        // sinon un client compilé sous Windows serait refusé par le serveur.
        bytes.retain(|&o| o != b'\r');
        hasher.update(s.as_bytes());
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    let hash = hasher.finalize();
    let out = Path::new(&std::env::var("OUT_DIR").unwrap_or_else(|e| panic!("OUT_DIR : {e}"))).join("fingerprint.rs");
    fs::write(
        out,
        format!(
            "/// Fingerprint BLAKE3 du protocole (calculé par build.rs).\npub const FINGERPRINT: [u8; 32] = {:?};\n",
            hash.as_bytes()
        ),
    )
    .unwrap_or_else(|e| panic!("fingerprint.rs : {e}"));
}
