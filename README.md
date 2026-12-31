<div align="center">

<img src="docs/icon.png" width="112" alt="Icône de RustCalc">

# RustCalc

**Une calculatrice native et rapide pour remplacer celle de Windows, écrite en Rust.**

[![Build](https://github.com/mathisadv-cpu/rustcalc/actions/workflows/build.yml/badge.svg)](https://github.com/mathisadv-cpu/rustcalc/actions/workflows/build.yml)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-b43e18)](LICENSE)

[Télécharger la dernière version](https://github.com/mathisadv-cpu/rustcalc/releases/latest)

<img src="docs/standard.png" width="24%" alt="Mode Standard"> <img src="docs/scientifique.png" width="24%" alt="Mode Scientifique"> <img src="docs/programmeur.png" width="24%" alt="Mode Programmeur"> <img src="docs/convertisseur.png" width="24%" alt="Convertisseur">

</div>

## Comparaison avec la calculatrice de Windows

**24,6 Mo de mémoire en moins, soit 5,5 fois moins que la calculatrice de Windows 11.**

| | Mémoire utilisée | |
| --- | ---: | :--- |
| Calculatrice de Windows 11 | **30,1 Mo** | `██████████████████████████████` |
| **RustCalc** | **5,5 Mo** | `██████` |
| **Gain** | **−24,6 Mo** | **−82 %** |

<sub>Mesuré sur un PC sous Windows 11, application ouverte à sa taille par défaut, colonne « Mémoire » du Gestionnaire des tâches. Les valeurs varient selon le PC et la taille de la fenêtre : RustCalc monte à environ 18 Mo en 2560 × 1440. Pour comparer chez vous, ouvrez les deux applications et regardez cette même colonne.</sub>

## Fonctionnalités

- **Standard** : opérations, pourcentages, « = » répété, comme la calculatrice de Windows.
- **Scientifique** : priorité des opérateurs, parenthèses, trigonométrie (degrés, radians, grades), fonctions hyperboliques, logarithmes, puissances et factorielles.
- **Programmeur** : hexadécimal, décimal, octal et binaire, de 8 à 64 bits, opérations logiques, décalages, rotations et bascule bit à bit.
- **Dates** : écart entre deux dates, ajout ou retrait d'une durée.
- **Convertisseur** : 12 catégories, de la longueur aux données.
- **Calculs précis** : 256 bits en interne et jusqu'à 32 chiffres affichés, donc `0,3 − 0,1 − 0,2` donne exactement `0`.
- **Historique et mémoire**, affichés à côté du clavier quand la fenêtre est large.
- **Thèmes clair et sombre**, qui suivent Windows, et mode « toujours au premier plan ».
- **Léger** : environ 5 Mo de mémoire ([comparaison](#comparaison-avec-la-calculatrice-de-windows)).
- **Mises à jour automatiques**, désactivables dans le menu.

<div align="center">
<img src="docs/historique.png" width="70%" alt="Fenêtre large en thème clair, avec l'historique">
</div>

## Installation

**Avec l'installateur (recommandé)** : téléchargez [`rustcalc-setup.exe`](https://github.com/mathisadv-cpu/rustcalc/releases/latest/download/rustcalc-setup.exe) et suivez les étapes. Il ne demande pas de droits administrateur, ajoute RustCalc au menu Démarrer et peut lui associer la touche Calculatrice du clavier. La désinstallation se fait depuis les Paramètres de Windows, et la calculatrice de Windows n'est jamais supprimée.

**Version portable** : téléchargez [`rustcalc.exe`](https://github.com/mathisadv-cpu/rustcalc/releases/latest/download/rustcalc.exe) et lancez-le. C'est un fichier unique, sans dépendance.

> Les fichiers ne sont pas signés : Windows SmartScreen peut afficher un avertissement au premier lancement.

## Raccourcis clavier

| Touche | Action |
| --- | --- |
| `0`–`9` `+` `-` `*` `/` `,` `(` `)` | Saisie |
| `Entrée` ou `=` | Résultat |
| `Échap` / `Suppr` | Tout effacer / effacer l'entrée |
| `F9` | Changer de signe |
| `Alt`+`1` à `4` | Standard, Scientifique, Programmeur, Dates |
| `Ctrl`+`C` / `Ctrl`+`V` | Copier le résultat / coller un nombre ou un calcul |
| `Ctrl`+`H` | Historique |
| `Ctrl`+`M` / `R` / `P` / `Q` / `L` | Mémoire : stocker, rappeler, ajouter, soustraire, effacer |
| `s` `o` `t` `l` `n` `p` `!` `^` | sin, cos, tan, log, ln, π, factorielle, puissance (mode Scientifique) |

## Mises à jour

Au démarrage, RustCalc demande à GitHub s'il existe une version plus récente. Si oui, il la télécharge, vérifie son empreinte SHA-256, puis propose de redémarrer. C'est la seule connexion réseau de l'application, et aucune donnée personnelle n'est envoyée.

RustCalc s'appelait Calcurust jusqu'à la version 1.2.0. Les anciennes versions se mettent à jour toutes seules et gardent leurs réglages ; relancez l'installateur pour renommer aussi le raccourci du menu Démarrer.

## Compiler

Il faut [Rust](https://rustup.rs) et les outils de compilation C++ de Visual Studio.

```powershell
cargo test
cargo build --release
```

L'exécutable est créé dans `target\release\rustcalc.exe`. Pour l'installateur, il faut aussi [Inno Setup 6](https://jrsoftware.org/isinfo.php) :

```powershell
ISCC /DAppVersion=1.3.0 installer\rustcalc.iss
```

Pour publier une version : modifiez `version` dans `Cargo.toml`, relancez `cargo build` pour mettre à jour `Cargo.lock`, validez, puis poussez le tag correspondant (`v1.2.3`). GitHub Actions compile et publie l'exécutable et l'installateur.

## Licence

[MIT](LICENSE)
