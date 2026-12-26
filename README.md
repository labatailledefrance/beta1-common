# beta1-common

Bibliothèque Rust partagée par les programmes de [La Bataille de France](https://labatailledefrance.fr), jeu de reconquête de la France face aux zombies : le [serveur](https://github.com/labatailledefrance/beta1-server), le [client](https://github.com/labatailledefrance/beta1-client) (éditeur de scénario compris) et la [chaîne de données](https://github.com/labatailledefrance/beta1-datachain), qui la fixent tous sur le même tag. Elle contient ce que tous doivent comprendre de la même façon : positions et projections géographiques, protocole réseau entre client et serveur, formats des fichiers produits par la chaîne de données (tiles, graphe routier, carte, météo…).

Ses décodeurs lisent des données venues du réseau ou d'Internet : ils ne paniquent jamais, refusent toute entrée mal formée et n'acceptent qu'une seule écriture de chaque message. Ils sont fuzzés.

## Structure

```
src/
  protocol.rs, protocol/          protocole réseau : messages, par famille
  codec.rs, geo.rs                encodage binaire, positions
  catalogue.rs, catalogue/        contenu du jeu envoyé au handshake, par famille d'objets
  tile/                           format des tiles (relief, bâtiments, routes, occupation du sol…)
  *.rs                            un module par autre sujet (voir ci-dessous)
build.rs                          calcule le fingerprint du protocole
tests/                            tests d'intégration (protocole, tiles, graphe, catalogue)
mods/                             crate `beta1-mods` : lecture de mod.toml et d'assets.toml
fuzz/                             fuzzing des décodeurs (espace de travail séparé)
```

`build.rs` calcule à la compilation une empreinte BLAKE3 (le *fingerprint*) des sources du protocole : `protocol.rs` et `protocol/`, `codec.rs` et `geo.rs`, et de ce qui est envoyé au handshake : `catalogue.rs`, `catalogue/`, `affichage.rs` et `affichage/`. Client et serveur la comparent au handshake et refusent de se parler si elle diffère. Toute modification de ces fichiers impose donc de livrer le serveur et le client ensemble.

## Utilisation

Les autres dépôts en dépendent par son tag Git :

```toml
beta1-common = { git = "https://github.com/labatailledefrance/beta1-common", tag = "vX.Y.Z" }
```

Le serveur et [beta1-assets](https://github.com/labatailledefrance/beta1-assets) prennent au même tag `beta1-mods`, qui lit les mods : ordre de chargement, assets déclarés, leurs fichiers et leurs licences.

Modules publics principaux (`cargo doc --open` pour le détail) :

- **Réseau** : `protocol` (messages entre client et serveur, handshake), `messages` (leurs noms, pour les compter sans les décoder), `codec` (`Reader` et `Writer` binaires ; chaque type décrit son écriture et sa lecture côte à côte, les messages champ par champ), `catalogue` et `affichage` (contenu du jeu compilé par le serveur depuis les mods, envoyé au client au handshake).
- **Géographie** : `geo` (position = tile de 1 km + position locale), `geodesie` (Lambert-93, UTM, ECEF, globe), `astres` (soleil et lune à l'heure et au lieu réels), `heure` (heure légale des territoires).
- **Fichiers de la chaîne de données** : `tile`, `graph` (graphe routier national), `rails` (réseau ferré national), `index` (index national des tiles), `carte` (carte de fond), `lieux` (lieux d'intérêt), `communes` (noms, mairies, voisines), `fragments` (communes et habitants de chaque tile, pour le serveur), `paquets` (où lire chaque tile), `monde` (masque des terres, pour le globe), `meteo` (prévisions réelles), `marees`.
- **Simulation** : `emprise` (emprise au sol des constructions), `terrassement` (relief des fossés et des talus), `batiment` (porte et capacité des bâtiments où l'on entre, degrés de leurs dégâts), `surcharges` (bâtiments que les mods et le scénario retirent, ajoutent ou endommagent), `piste` (pistes en dur et rattachement des emplacements d'avion), `vue` (ce que le jour, la nuit, la lune et la météo laissent voir), `tile::passage` (cases praticables et constructibles) et `formation` (places d'un groupe du scénario, dispositif d'une formation et groupes qu'elle pose), `nucleaire` (lois physiques d'une explosion : bombe, obus ou arme nucléaire) et `allumage` (cases allumées par son éclair), même calcul au serveur et au client (éditeur compris) ; `rng` (aléatoire déterministe, indépendant de l'ordre et des threads).
- **Assets** : `asset` (identifiant `mod:nom` d'un asset et sa place dans la publication que sert le serveur de données).

Fuzzing des décodeurs, avec une chaîne nightly et [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) :

```
rustup toolchain install nightly
cargo install cargo-fuzz
cargo +nightly fuzz run decoders -- -max_total_time=60
```

Une entrée qui fait échouer un décodeur est enregistrée dans `fuzz/artifacts/`.

## Compilation

Prérequis : Rust, installé par [rustup](https://rustup.rs). La version exacte de la chaîne (avec rustfmt et clippy) est fixée par `rust-toolchain.toml` ; rustup l'installe seul au premier `cargo`. Aucune bibliothèque système n'est nécessaire (zstd est décodé en Rust pur), seulement un compilateur C pour l'édition de liens, et C++ pour le fuzzing (paquet `build-essential` sous Debian ou Ubuntu).

```
cargo build --release
cargo test --workspace
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
```

## Licence

AGPL-3.0-or-later ([LICENSE](LICENSE)). Pour contribuer : [CONTRIBUTING.md](https://github.com/labatailledefrance/.github/blob/main/CONTRIBUTING.md).
