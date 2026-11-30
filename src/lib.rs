//! La Bataille de France, beta 1 : code partagé par le serveur, le client et la
//! chaîne de données.
//!
//! - [`catalogue`] : catalogue compilé (types, scénarios, textes), serveur → client au handshake ;
//! - [`affichage`] : affichage compilé (styles régionaux), hors du hash d'état, serveur → client au handshake ;
//! - [`carte`] : carte de fond, pyramide de tuiles de 250 × 250 pixels (chaîne → client) ;
//! - [`geo`] : positions (tile de 1 km + position locale f32 centrée, C-01) ;
//! - [`codec`] : `Reader` et `Writer` binaires, bornés : une entrée hostile ne
//!   fait jamais paniquer le décodeur, elle rend une erreur ;
//! - [`protocol`] : messages entre le client et le serveur, handshake ;
//! - [`rng`] : aléatoire déterministe, indépendant de l'ordre et des threads ;
//! - [`tile`] : format des tiles produites par la chaîne de données ;
//! - [`graph`] : graphe routier national, ordre CCH compris (chaîne → serveur) ;
//! - [`index`] : index national des tiles (habitants, drapeaux), chaîne → serveur et client ;
//! - [`geodesie`] : GRS80, ECEF, projections des territoires (globe, passage d'une zone à l'autre) ;
//! - [`lieux`] : lieux d'intérêt de la carte, par catégorie (chaîne → client) ;
//! - [`monde`] : masque des terres du monde, pour le globe (chaîne → client) ;
//! - [`paquets`] : liste des paquets de tiles de chaque département (chaîne → client).

pub mod affichage;
pub mod carte;
pub mod catalogue;
pub mod codec;
mod fichier;
pub mod geo;
pub mod geodesie;
pub mod graph;
pub mod index;
pub mod lieux;
pub mod monde;
pub mod paquets;
pub mod protocol;
pub mod rng;
pub mod tile;
