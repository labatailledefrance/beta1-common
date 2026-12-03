# beta1-common

Code partagé de la beta 1 de **La Bataille de France** : le serveur ([beta1-server](https://github.com/labatailledefrance/beta1-server)), le client ([beta1-client](https://github.com/labatailledefrance/beta1-client)) et la chaîne de données ([beta1-datachain](https://github.com/labatailledefrance/beta1-datachain)) en dépendent, épinglés sur le même tag.

| Module | Contenu |
|---|---|
| `geo` | Positions : tile de 1 km (zone de projection, ix, iy) + position locale f32 centrée |
| `catalogue` | Catalogue compilé par le serveur depuis les mods (ressources de RESOURCES.md (unité de compte, masse, volume ; munitions des armes par ordre de préférence, chacune avec son rayon d'effet et son efficacité (dotation par munition) ; stocks partiels des lieux d'une catégorie dans le scénario (G-06) ; fret des véhicules logistiques : charge utile, volume, citerne, débit de manutention ; seuils d'alerte des armes et du carburant ; munitions, carburants, coûts et stocks y renvoient par `IdRessource`), types de zombies, classes d'itinéraire, armes, types d'unités (et motorisation des véhicules terrestres : places, carburant, consommation, bruit du moteur), types d'aéronefs, types de constructions (catégorie, gabarit, niveaux d'empilement, matériaux, bâtisseurs et leur nombre minimum, durée du travail), scénarios, leurs groupes de départ, leurs aéronefs posés, leurs dépôts et leurs tiles sans zombie, textes Fluent), envoyé tel quel au client dans le `Welcome` ; hash BLAKE3 de l'encodage (graine du hash d'état). Décodage strict (identifiants valides et triés, indices dans les bornes, réels finis), fuzzé |
| `affichage` | Affichage compilé par le serveur depuis les objets `style` des mods : **styles régionaux** des bâtiments par département (teintes des murs et des toits par matériau de la BD TOPO ; façades : largeur des travées, taille des fenêtres, couleurs des volets, parts de volets fermés, vitres brisées, fenêtres murées, balcons filants, en petits entiers ; style `defaut` obligatoire, un département dans un seul style) et **modèle 3D** de chaque type d'unité ou d'aéronef (nom dans `modeles/vehicules.p24v` de beta1-assets) et de chaque construction (`modeles/constructions.p24v`). Envoyé tel quel dans le `Welcome`, à côté du catalogue ; **hors du hash d'état** (hash d'affichage à part : changer un style ne remet pas le monde à zéro, B-02, E-02). Décodage strict, fuzzé |
| `emprise` | Emprise au sol d'une construction : rectangle orienté (centre, cap au 1/256 de tour, longueur, largeur), point dedans, distance, places de travail au bord, recouvrement de deux emprises (axes séparateurs, éléments accolés permis), cases de 2 m des tiles touchées. Même code au serveur (chantiers refusés, cases fermées) et au client (accroche du fantôme) |
| `codec` | `Reader` et `Writer` binaires ; le `Reader` ne panique jamais |
| `protocol` | Messages client ↔ serveur : handshake (heure UTC du tick, caméra de départ, catalogue, affichage), météo au centre de la vue (`Meteo` : vent, rafales, température, humidité, nébulosité, pluie, neige en 8 octets, envoyée quand elle change ; visibilité estimée de la même façon des deux côtés), état (`State` : tick et joueurs connectés), vue du client, ordres aux unités et aux aéronefs (`Ordre` : 1 à 256 numéros croissants, consigne `Tenir`, `Rejoindre` (un aéronef y vole et s'y pose), `Embarquer` à bord d'un aéronef ou d'un véhicule, `Debarquer` ses passagers, ou `Patrouiller` un circuit en cercle ou en huit, de 200 m à 20 km de rayon, parcouru à vitesse constante (`Patrouille::point`, même géométrie pour le serveur et le client), `Construire` (poser un chantier, le seul ordre possible sans unité), `Batir` (les chantiers d'une zone) `Charger` (véhicule logistique : charger une ressource à un dépôt, la décharger à un dépôt, au sol en un point ou auprès d'une unité ; une fois, ou en navette sans fin ; D-03, D-05) et `Ravitailler` (ordre permanent : tenir ravitaillé le groupe d'une unité depuis un dépôt)), constructions et chantiers des tiles proches de la vue qui ont changé (`Constructions` : type, centre au 1/64 m, cap, niveau, avancement, attentes), dépôts proches et leurs stocks quand ils changent (`Depots`), cargaison des véhicules suivis quand elle change (`Cargaisons`), alertes communes « munitions basses » et « carburant bas » à tous les clients quand la liste change (`Alertes`, D-04), positions de toutes les unités et de tous les aéronefs du monde pour la carte et le globe (`Positions`, C-02 : par tile, case de 3,9 m, environ 6 octets par unité, toutes les 2 s, le même message pour tous ; 16 384 au plus), itinéraires des unités que le client suit (`Suivre` : 32 au plus ; `Itineraires` : état aucun, en calcul, prêt ou échec, pas restants simplifiés au 1/10 m avec la vitesse de chaque segment, envoyés quand ils changent), unités (et, pour un véhicule, carburant et passagers ; munitions en 1/255 de la dotation), aéronefs (hauteur, phase du vol, carburant, passagers, circuit patrouillé ; une unité à bord n'est pas envoyée) à moins de 5 km de la vue et tirs récents (`Unites`, à 10 Hz), état des zombies (errance, chasse) dans leur estime, état, zombies proches par navigation à l'estime (retraits, poses au 1/10 m, corrections des estimes trop fausses ; 6 ko par état, 60 ko/s à 10 Hz), densité par case de 50 m autour de la vue (12 ko toutes les 2 s ; par tile, encodage plein en ville ou creux ailleurs, le plus court). Population de **toutes les tiles** : le client la calcule au départ depuis l'index national (`Depart` du `Welcome` : publication, densité, zones peuplées, tiles sans zombie comme la FOB Ouessant ; même fonction `Depart::zombies` que le serveur), puis ne reçoit que les niveaux qui ont changé (`Comptes`, 4 ko toutes les 2 s). Décodage strict : chaque message n'a qu'une écriture (varints minimaux, bornes) |
| `rng` | Aléatoire déterministe, indépendant de l'ordre et des threads |
| `tile` | Format des tiles : en-tête, sections compressées (zstd en Rust pur, sans bibliothèque C), empreinte BLAKE3, paquets de 16 × 16 ; relief (base 2 m + complément 1 m) ; décodeur de chaque section ; codes des énumérations de la BD TOPO |
| `graph` | Graphe routier national (`graphe.bin`) : nœuds, tronçons recousus, attributs, ouvrages et charges, géométrie, **ordre CCH** ; `RoadGraph::csr` : graphe orienté en CSR, entrée de la CCH, même rangement à la chaîne et au serveur |
| `index` | Index national des tiles (`index.bin`) : drapeaux, part de bâti et habitants de chaque tile de la publication ; lu par le serveur (population des tiles inertes) et par le client (la France vue de loin) |
| `carte` | Carte de fond (`carte/` de la publication) : pyramide de tuiles de 250 × 250 pixels, 11 niveaux de 1 à 1 024 km ; classe, commune et altitudes de chaque tuile, réduction par quatre, ombrage ; lue par le client |
| `geodesie` | GRS80, ECEF, Lambert-93 et UTM (série de Krüger) des six territoires, nord de la grille et facteur d'échelle : passage d'une zone à l'autre, carte posée sur le globe (C-01, C-03). Portée de P-26, valeurs de PROJ |
| `astres` | Soleil et lune (position, part éclairée) pour l'heure et le lieu réels, formules de basse précision de l'*Astronomical Almanac* : cycle jour-nuit réel (A-11) |
| `meteo` | Prévisions météo (`meteo.bin`, chaîne → serveur) : modèle ARPEGE de Météo-France (Licence Ouverte 2.0), une grille en latitude et longitude par territoire, une échéance par heure, 8 octets par point ; interpolation bilinéaire et dans le temps (A-11). Décodage strict, fuzzé |
| `monde` | Masque des terres du monde (`monde.bin`, Natural Earth, 1 bit par pixel en équirectangulaire) : le globe du client, terres étrangères en gris |
| `marees` | Marées (`marees.bin`, chaîne → serveur et client) : constantes harmoniques de FES2022 par tile côtière (amplitude et retard de phase des 34 ondes, niveau moyen dans le système d'altitude du relief), arguments astronomiques et corrections nodales calculés une fois par tick (`Arguments`), hauteur d'eau d'une tile (`Marees::hauteur` : une case d'estran plus basse est sous l'eau), pleines et basses mers pour l'annuaire (`extremes`) (G-02, A-11) |
| `lieux` | Lieux d'intérêt de la carte (`lieux.bin`) : catégorie, position, nom ; affichés par le client sur la carte et le globe, un bouton par catégorie |
| `communes` | Communes (`communes.bin`) : mairie, centrale (CNPE ou barrage) et usine d'eau potable qui l'alimentent, voisines (symétriques) ; lues par le serveur et le client |
| `paquets` | Liste des paquets de tiles de chaque département (`paquets.bin`) : le client y trouve où lire une tile par plages HTTP |

## Fingerprint du protocole

`build.rs` calcule le hash BLAKE3 des sources du protocole (`codec.rs`, `geo.rs`, `protocol.rs`). Client et serveur le comparent au handshake : toute modification du protocole impose de les livrer ensemble, ce qui est la règle (une mise à jour du serveur remet le monde à zéro).

## Catalogue

Le serveur compile les fichiers TOML des mods ([beta1-server](https://github.com/labatailledefrance/beta1-server), E-02) en types indexés par entiers, définis ici pour que le client lise les mêmes : zombies, classes d'itinéraire, armes, unités (et motorisation des véhicules : places, carburant, réservoir, consommation au mètre, débit du plein, bruit du moteur, écart en formation, gabarit au sol), aéronefs (vitesse, hauteur de croisière, places, carburant et consommation, bruit du rotor), constructions (gabarit, empilement, matériaux, bâtisseurs, durée), scénarios (tiles actives et sans zombie, groupes, aéronefs posés, dépôts et leurs stocks), textes Fluent. Hors du fingerprint : le format a sa propre version (`catalogue::FORMAT`) ; un catalogue différent ne refuse pas la connexion, il est simplement celui du serveur.

## Format des tiles

Produit par [beta1-datachain](https://github.com/labatailledefrance/beta1-datachain), lu par le serveur et le client. Le décodage ne panique jamais et refuse toute section qui ne se lit pas jusqu'au dernier octet ; la taille décompressée est bornée (pas de bombe zstd). Vérifié sur les 18 323 tiles du Finistère ; fuzzé avec le protocole.

## Index national

Produit une fois par publication par la chaîne, qui lit l'en-tête de chaque tile ; lu par le serveur au démarrage et téléchargé une fois par le client (immuable, gardé en cache). Les en-têtes lus un par un demandent 5 à 6 min à froid sur srv ; l'index de la France tient en un fichier d'environ 1 Mo. Tiles triées, en colonnes de plages consécutives ; drapeaux, part de bâti et habitants en colonnes ; corps zstd et empreinte BLAKE3. Une seule écriture possible, fuzzée comme le protocole. Hors du fingerprint : ce n'est pas un message.

## Masque du monde, liste des paquets

Produits une fois par publication par la chaîne, lus par le client, dans la même enveloppe que l'index national (signature, version, corps zstd, empreinte BLAKE3). Une seule écriture possible, fuzzés. Hors du fingerprint.

## Graphe routier

Produit une fois par publication par la chaîne (étape la plus longue : l'ordre CCH, par dissection imbriquée), lu par le serveur qui construit la hiérarchie et la personnalise par classe d'itinéraire ([A-07](https://github.com/labatailledefrance/documentation/blob/main/OPEN-PROBLEMS.md#a-07--recherche-de-chemin), [B-03](https://github.com/labatailledefrance/documentation/blob/main/OPEN-PROBLEMS.md#b-03--charge-limite-des-ponts)). Format de P-26 (`P26G`), mêmes octets : sections zstd et empreinte BLAKE3. Le décodage vérifie tout ce dont le serveur dépend (indices dans les bornes, ordre qui est une permutation) et ne panique jamais ; fuzzé.

## Développer

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo deny check
cargo +nightly fuzz run decoders   # fuzzing (cargo install cargo-fuzz)
```

Règles de contribution : [CONTRIBUTING.md](https://github.com/labatailledefrance/.github/blob/main/CONTRIBUTING.md). Licence : AGPL-3.0-or-later.
