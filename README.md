# SwitchHorizon — Minecraft Rust Engine & Launcher for Nintendo Switch

Port natif ARM64 sous Horizon OS (Nintendo Switch) en Rust et Zig/libnx.

## Architecture du Projet
- **Lanceur Homebrew (0.3.1)** : Gestionnaire d'instances, vérification SHA-256 intelligente (moteur + 3 ressources aléatoires par défaut, ou vérification totale avec la touche Y), interface libnx.
- **Moteur Client (0.1.1)** : Moteur natif Rust compilé pour l'architecture AArch64 Switch (`aarch64-unknown-none` / libnx).
- **Enchaînement d'exécutables** : `envSetNextLoad` permettant au bouton "Quit Game" de revenir proprement au lanceur NRO.

## Statut Réel & Notes Techniques
- **État** : Prototype expérimental avancé.
- **Plateforme** : Nintendo Switch (Atmosphère / Hekate CFW via hbmenu en mode applet ou title redirection).
- **Problèmes identifiés** : Instabilité runtime (crash après ~2 minutes d'exécution, possible fuite mémoire ou timeout réseau libnx).
- **Notes d'audit** : Score Pro : **68/100** | Score Vente : **48/100**.

## Prérequis de Compilation
- Toolchain Rust `nightly` pour `aarch64-unknown-none`.
- Zig 0.13+ pour le cross-compilateur C/Zig.
- DevkitPro (`libnx`, `hacbrewpack`).

## Licence
Projet personnel expérimental à but de recherche et rétro-ingénierie légale.
