# Architecture Professionnelle — SwitchHorizon

## Vue d'Ensemble
SwitchHorizon est un portage bas niveau d'un moteur Minecraft réécrit en Rust, optimisé pour l'environnement embarqué de la Nintendo Switch (Horizon OS / Tegra X1 / AArch64).

```
[Switch Horizon Launcher (NRO)]
       │
       ├─ Contrôle intégrité SHA-256 (3 ressources + engine.nro)
       ├─ Gestion des instances & mods (sdmc:/switch/horizon/instances/)
       │
       ▼ (envSetNextLoad)
[Horizon Engine (Rust Client ARM64)]
       │
       ├─ Rendu GLES/Vulkan (deko3d / nvkn)
       ├─ Protocol Minecraft TCP / UDP
       └─ Sortie -> envSetNextLoad(sdmc:/switch/horizon/horizon.nro)
```

## Composants Clés
1. **`horizon-main/`** : Sources Rust du moteur de jeu et du runtime Switch.
2. **`horizon-switch-main/`** : Code source du lanceur NRO écrit avec l'écosystème Zig/C libnx.
3. **`PASSATION_SWITCH_HORIZON.md`** : Journal complet des tests matériels, logs de crash et spécifications d'intégrité.

## Matrice de Débogage & Axes d'Amélioration
- **Capture des coredumps Atmosphere** : Analyser les fichiers `atmosphere/crash_reports/` pour isoler le crash après 2 min.
- **Gestion VRAM Tegra X1** : Vérifier que les textures ne dépassent pas le pool alloué par le pilote Switch.
