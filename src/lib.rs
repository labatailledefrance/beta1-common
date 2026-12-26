//! La Bataille de France, beta 1 : code partagé par le serveur, le client et la
//! chaîne de données.
//!
//! - [`asset`] : identifiants des assets des mods et leur place dans la publication (F-03) ;
//! - [`astres`] : soleil et lune pour l'heure et le lieu réels (A-11, jour et nuit) ;
//! - [`catalogue`] : catalogue compilé (types, scénarios, textes), serveur → client au handshake ;
//! - [`affichage`] : affichage compilé (styles régionaux), hors du hash d'état, serveur → client au handshake ;
//! - [`emprise`] : emprise au sol d'une construction, recouvrements, cases touchées (serveur et client) ;
//! - [`pont`] : ponts du génie, où ils tiennent et ce qui les suit (serveur et client, A-08) ;
//! - [`terrassement`] : relief d'un fossé ou d'un talus du génie (serveur et client, B-05) ;
//! - [`carte`] : carte de fond, pyramide de tuiles de 250 × 250 pixels (chaîne → client) ;
//! - [`geo`] : positions (tile de 1 km + position locale f32 centrée, C-01) ;
//! - [`codec`] : `Reader` et `Writer` binaires, bornés : une entrée hostile ne
//!   fait jamais paniquer le décodeur, elle rend une erreur ;
//! - [`protocol`] : messages entre le client et le serveur, handshake ;
//! - [`messages`] : leurs noms, pour les compter sans les décoder (H-08) ;
//! - [`rng`] : aléatoire déterministe, indépendant de l'ordre et des threads ;
//! - [`tile`] : format des tiles produites par la chaîne de données ;
//! - [`graph`] : graphe routier national, ordre CCH compris (chaîne → serveur) ;
//! - [`index`] : index national des tiles (habitants, drapeaux), chaîne → serveur et client ;
//! - [`geodesie`] : GRS80, ECEF, projections des territoires (globe, passage d'une zone à l'autre) ;
//! - [`lieux`] : lieux d'intérêt de la carte, par catégorie (chaîne → client) ;
//! - [`communes`] : communes, mairies, centrales et usines d'eau qui les alimentent, voisines (chaîne → serveur et client) ;
//! - [`monde`] : masque des terres du monde, pour le globe (chaîne → client) ;
//! - [`nucleaire`] : lois physiques d'une explosion nucléaire aérienne (serveur et client, G-05) ;
//! - [`meteo`] : prévisions météo réelles d'ARPEGE (`meteo.bin`), chaîne → serveur (A-11) ;
//! - [`paquets`] : liste des paquets de tiles de chaque département (chaîne → client) ;
//! - [`piste`] : pistes en dur des tiles et rattachement des emplacements d'avion (serveur et client).
//! - [`heure`] : heure légale des territoires (serveur et client, A-11) ;
//! - [`identifiant`] : forme des identifiants d'objets et de mods ;
//! - [`batiment`] : porte et capacité des bâtiments contenants (serveur et client, B-02) ;
//! - [`surcharges`] : bâtiments d'une tile retouchés par les mods et le scénario (serveur et client, B-02) ;
//! - [`tempete`] : vents convergents d'un grand incendie (serveur et client, A-06) ;
//! - [`vue`] : conditions de vue, du jour, de la nuit et de la météo (serveur et client, A-11).

pub mod affichage;
pub mod allumage;
pub mod arbres;
pub mod asset;
pub mod assise;
pub mod astres;
pub mod batiment;
pub mod carte;
pub mod catalogue;
pub mod codec;
pub mod communes;
pub mod crateres;
pub mod emprise;
pub mod epaves;
mod fichier;
pub mod formation;
pub mod fragments;
pub mod fumee;
pub mod geo;
pub mod geodesie;
pub mod graph;
pub mod gravats;
pub mod heure;
pub mod identifiant;
pub mod index;
pub mod lieux;
pub mod marees;
pub mod messages;
pub mod meteo;
pub mod monde;
pub mod nucleaire;
pub mod paquets;
pub mod piste;
pub mod pont;
pub mod protocol;
pub mod rails;
pub mod rng;
pub mod surcharges;
pub mod tempete;
pub mod terrassement;
pub mod tile;
pub mod voies;
pub mod vue;
