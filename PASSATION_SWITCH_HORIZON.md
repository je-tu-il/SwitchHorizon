# Passation — Horizon / Minecraft Rust sur Nintendo Switch

Mis à jour le **7 novembre 2026**. Ce fichier doit permettre de reprendre le travail sans relire la conversation. Les chemins relatifs ci-dessous partent de `horizon-main/`, sauf indication contraire.

## 1. Ce que veut l’utilisateur

Un port natif Rust de Horizon sur Switch, avec ce parcours :

1. Un écran Horizon pour gérer les instances Minecraft installées : choix de version, installation, paramètres et mods.
2. Lancement de l’instance sélectionnée, puis interface Minecraft habituelle.
3. Solo et **vrai multijoueur depuis les menus du jeu**. Un test TCP dans le lanceur ne remplace pas le multijoueur.
4. Conserver le bouton Minecraft **Quit Game** : une sortie normale doit revenir à la sélection d’instance.
5. Ajouter ensuite la connexion Microsoft pour les serveurs authentifiés.
6. Retirer les anciens exécutables/versions Horizon de la carte, en conservant les sauvegardes et données personnelles.

L’utilisateur autorise la copie directe des fichiers sur sa Switch. La carte était auparavant exposée en USB comme **SWITCH SD (G:)**, FAT32. Au dernier contrôle pendant cette passation, elle n’était pas accessible. **Aucune copie ni suppression sur SD n’a été faite pendant cette dernière intervention.** Ne pas présumer que G: désigne toujours la Switch : vérifier l’étiquette et son contenu.

## 2. État réel et dernier retour console

**Le jeu n’est pas encore validé comme fonctionnel.** Il existe un vrai moteur ARM64 et un vrai lanceur NRO compilés ; cela ne prouve pas qu’une partie fonctionne.

Dernier retour de l’utilisateur :

- L’écran Horizon apparaît, un petit log est affiché, puis crash après environ deux minutes.
- Au deuxième lancement, crash immédiat après la vérification des fichiers.
- Le test réseau affichait `Connexion refusée ou interrompue / Connection refused (os error 111)` pour `192.168.1.50:25565`.
- La vérification intégrale avant chaque lancement est trop longue.
- L’utilisateur lance déjà hbmenu depuis une application avec la mémoire maximale. Ne pas présenter à nouveau ce conseil comme une solution au crash.

**Les journaux de ces crashes n’ont pas été récupérés. La version exacte et les SHA-256 des binaires actuellement testés sur SD ne sont pas connus.** Le dernier état d’installation vérifié côté PC précède ces retours. L’utilisateur peut avoir effectué une copie manuelle depuis. Ne pas confondre cet état historique avec une lecture actuelle de la SD.

Pas encore démontré sur console : menu Minecraft utilisable, création/chargement de monde, sauvegarde/rechargement, son, vraie session multijoueur, mod de contenu chargé, retour Quit Game → instances.

## 3. Corrections réalisées juste avant cette passation

### Lanceur 0.3.1

- **A / Jouer** : contrôle SHA-256 du moteur `engine.nro` et de **trois fichiers de ressources tirés au hasard sans doublon**, puis lancement si le contrôle réussit. Le moteur est donc toujours vérifié en plus des trois ressources.
- **Y / Tout vérifier** : contrôle SHA-256 de tous les fichiers du manifeste, puis lancement.
- **Installation d’un paquet dans inbox** : contrôle complet obligatoire, même si l’utilisateur appuie sur A.
- Progression adaptée aux octets réellement sélectionnés ; annulation par B conservée.
- Le test réseau a été retiré du parcours du lanceur. Il ne lit plus `server.json` et ne tente plus la connexion vers l’adresse d’exemple. Le code de protocole historique et ses tests restent dans les sources.
- Le journal du lanceur indique le mode de vérification.
- Les limites et réparations de 0.3.0 sont conservées : manifeste jusqu’à 8 Mio, lecture par blocs de 64 Kio, fichier/tailles dans les erreurs, ancien dossier invalide ignoré sans masquer les versions valides, runtime libnx avec ABI 1.

**Précision importante sur les trois fichiers :** il s’agit des ressources immuables de `versions/<id>/resources`, dont les empreintes sont connues. Les sauvegardes, options et mods de `instances/` sont modifiables et n’ont pas de référence d’intégrité dans le manifeste du moteur. On ne les compare donc pas arbitrairement aux fichiers d’origine. Le contrôle partiel peut manquer une corruption non échantillonnée ; Y permet le contrôle exhaustif.

### Moteur 0.1.1

- Le bouton Quit Game existant est conservé. Après le retour normal de `horizon_client::entry::main()`, le programme appelle le mécanisme libnx `envSetNextLoad` vers `sdmc:/switch/horizon/horizon.nro` pour revenir au lanceur.
- Ce retour est implémenté et compilé ; **son fonctionnement physique reste à tester**. Il ne garantit pas le retour après une faute système ou un abort. Le chemin d’erreur amont peut appeler `std::process::exit` avant ce retour normal.
- Ajout de `sdmc:/switch/horizon/engine-startup.log`, en **ajout** pour conserver les jalons de deux lancements successifs. Jalons : entrée dans Rust, éventuel échec BSD, entrée dans le client, retour normal, résultat de programmation du lanceur.
- Aucun argument de lancement n’est écrit dans ce journal, pour ne pas exposer de futurs jetons de connexion.
- Le dossier des logs respecte maintenant `--home`, sinon `--game-dir`, au lieu d’être toujours fixé sur `26.3-switch`. Cela corrige une limite pour de futures instances distinctes.

**Ces changements ne corrigent pas une cause de crash identifiée : ils améliorent le parcours et la collecte des preuves.**

## 4. Fichiers livrables actuels

Dans `E:\Reste\PROJET_PERSO\SwitchHorizon\horizon-main` :

| Fichier | Rôle |
|---|---|
| `target/horizon.nro` | Lanceur 0.3.1 actuel |
| `target/horizon-engine.nro` | Moteur 0.1.1 actuel |
| `dist/horizon-switch-0.3.1-correctif.zip` | Mise à jour d’une carte ayant déjà les ressources dans `versions/26.3-switch` |
| `dist/horizon-switch-26.3-0.3.1-complet-prive.zip` | Installation complète locale : ressources personnelles incluses, ne pas publier |
| `dist/horizon-switch-0.3.1-validation.json` | Tailles, SHA-256, contrôles et limites de validation |
| `target/switch-complete-package/` | Arborescence complète locale mise à jour, paquet en `inbox/26.3-switch` |
| `target/switch-port-research/package_handoff_0_3_1.py` | Script local ayant assemblé ces archives ; refuse de réécrire une archive existante |

Empreintes des NRO actuels :

```text
horizon.nro — 690965 octets
6D033FF97EEC105570AD9BBEFCBB7493880C229FAFD23A8DD171D94948D6B83E

horizon-engine.nro — 60373781 octets
51149865FCC019E9736A7689377D0122B478F44B5D500A50D288D335F51101C2
```

Le correctif contient **trois fichiers à remplacer ensemble** :

```text
switch/horizon/horizon.nro
switch/horizon/versions/26.3-switch/engine.nro
switch/horizon/versions/26.3-switch/manifest.json
```

Le nouveau manifeste doit correspondre au nouveau moteur. **Copier seulement engine.nro avec l’ancien manifeste provoquera un refus de taille ou de SHA-256.** Le correctif seul ne suffit pas pour une carte vide. Il ne contient pas les ressources.

Contrôle final du paquet 0.3.1 : **28171 fichiers, 807129797 octets**, relus avec le code de stockage de production ; intégrité réussie. Les deux archives ont passé le contrôle CRC. Le correctif fait 29182940 octets et le paquet complet privé 481745987 octets. Le manifeste actuel fait 5770336 octets (moins que la limite de 8 Mio). Les SHA-256 des archives sont dans les fichiers `.zip.sha256` et le rapport JSON.

Les anciennes archives dans `dist/archives/`, et les éventuelles archives 0.3.0 encore présentes, sont historiques. `target/switch-sd-stage/` est une ancienne préparation : ne pas la recopier comme paquet actuel sans la régénérer.

Le code source du crate d’entrée conserve une version Cargo `0.1.0`, et la bibliothèque de contrat/UI conserve `0.2.0` : ce sont les métadonnées NACP des NRO et les jalons de démarrage qui identifient les livrables 0.3.1/0.1.1. Ne pas déduire la version du binaire du seul numéro Cargo.

## 5. Installation SD et protection des données

Dernière installation historiquement vérifiée :

```text
sdmc:/switch/horizon/horizon.nro
sdmc:/switch/horizon/versions/26.3-switch/manifest.json
sdmc:/switch/horizon/versions/26.3-switch/engine.nro
sdmc:/switch/horizon/versions/26.3-switch/resources/...
sdmc:/switch/horizon/instances/26.3-switch/mods/
```

Le moteur historique avait SHA-256 `31E0997FC182FA0FFB9989B0D23274CBD36FD3371B3CD781A6731D17117E0BA3`, taille 60365589. Les **28171 fichiers du manifeste, 807121605 octets**, avaient été relus et vérifiés directement sur G:. La copie des ressources était complète, pas simplement déclarée réussie. Ce moteur a depuis été remplacé **localement** par 0.1.1, pas encore copié automatiquement sur la console.

Options créées seulement si absentes lors de cette installation : rendu 4 chunks, simulation 4, 60 FPS, graphismes rapides, mipmaps 2, langue française. Aucune sauvegarde existante n’a été écrasée.

Procédure à la prochaine connexion USB :

1. Identifier la bonne SD ; lire d’abord les journaux et rapports de crash avant tout nettoyage.
2. Noter les SHA-256 des NRO réellement présents pour identifier ce que l’utilisateur a testé.
3. Sauvegarder les trois anciens fichiers concernés dans un dossier local daté, puis copier les trois fichiers cohérents du correctif.
4. Vérifier les SHA-256 en relisant les fichiers sur SD ; vérifier le manifeste avec l’outil de contrôle ci-dessous.
5. Inventorier les anciens exécutables Horizon et versions. Les déplacer de préférence dans une sauvegarde locale hors de `switch/`, après identification par nom, métadonnées et/ou empreinte. Ne pas faire de suppression globale par motif « horizon » : d’autres outils système peuvent porter ce terme.
6. Conserver `instances/`, les sauvegardes, options et mods. Conserver la version active `26.3-switch` et ses ressources.
7. Les anciens tests Horizon clairement identifiés, dont `switch/horizon-runtime-test`, peuvent être archivés après récupération de leur rapport. Le test n’est pas un jeu jouable.
8. Vider le cache d’écriture (`Write-VolumeCache -DriveLetter G` avait fonctionné), puis laisser l’utilisateur éjecter proprement et tester.

Le mode USB/MTP avait interrompu une première copie : le transfert robuste final avait utilisé la SD montée comme volume Windows et Robocopy avec reprise. Ne pas conclure à une copie terminée sur le seul lancement asynchrone d’un transfert MTP.

## 6. Priorité de reprise : diagnostiquer le crash réel

Récupérer au minimum, sans exposer de jetons de connexion :

```text
switch/horizon/launcher.log
switch/horizon/engine-startup.log                   # nouveau moteur 0.1.1 uniquement
switch/horizon/instances/26.3-switch/logs/latest.log
switch/horizon/instances/26.3-switch/logs/*.log.gz
switch/horizon/instances/26.3-switch/crash-reports/*
atmosphere/crash_reports/*                         # rapports récents s’ils existent
atmosphere/fatal_errors/*                          # s’ils existent
```

Les répertoires système exacts et les rapports disponibles sont à constater sur la SD ; ne pas supposer qu’un rapport existe. Récupérer aussi les réglages de l’instance et la liste des caches créés entre les deux essais.

Approche proposée :

1. Établir la dernière ligne de `latest.log` et le dernier jalon de `engine-startup.log`. Le simple écran Horizon ne prouve pas que le rendu Minecraft et le chargement des ressources ont réussi.
2. Distinguer erreur Rust avec rapport, panic/abort, faute système, manque de mémoire et blocage. Utiliser le code d’erreur/PC du rapport système et **l’ELF exact correspondant au NRO testé** pour symboliser.
3. Comparer premier et second lancement. Un cache partiellement écrit ou une donnée persistante est une piste, **pas une cause prouvée**. Isoler les essais dans une nouvelle instance de diagnostic, ou sauvegarder/déplacer uniquement un cache identifié. Ne pas effacer les mondes ou les options pour essayer au hasard.
4. Ajouter des jalons ciblés autour de la préparation des ressources, création EGL, choix d’adaptateur GLES, création du device wgpu, compilation des premiers shaders et démarrage des workers. Relever les capacités GPU réellement annoncées.
5. Mesurer mémoire disponible et nombre de threads. Le mode application est déjà utilisé ; chercher la consommation réelle et les allocations qui échouent.
6. Si un adaptateur est suspect, produire un petit test du même adaptateur (GPU, TLS, fichiers, réseau) avec le même SDK. Le test système déjà réussi ne couvre pas le GPU et toute la charge du jeu.
7. Après correction, valider successivement menu → monde simple → sauvegarde → relance → son/manette → multijoueur → mod → Quit Game vers instances.

Fichiers de départ : `crates/horizon-switch-engine/src/main.rs`, `crates/horizon-client/src/entry.rs`, `crates/horizon-client/src/game/startup_menu.rs`, `crates/horizon-client-render/src/logging.rs`, `crates/horizon-client-render/src/crash.rs`, forks winit/wgpu et couche `horizon-switch-platform`.

## 7. Multijoueur : ce que signifie l’erreur

`192.168.1.50` est **l’adresse d’exemple codée dans le ServerConfig historique**, pas l’adresse détectée du PC de l’utilisateur. `server.json` n’était que la configuration d’un test de statut Java. Il ne configurait pas les serveurs Minecraft du moteur.

`Connection refused / errno 111` indique un refus de connexion TCP à l’adresse/au port visés, avant le handshake Minecraft et avant l’authentification. Causes possibles : aucun serveur n’écoute à cet endroit, mauvaise machine/port, serveur lié seulement à localhost, filtrage qui rejette explicitement la connexion. L’erreur ne prouve pas un problème Microsoft ou une incompatibilité de protocole.

Après stabilisation du jeu :

- Utiliser **Multijoueur / Ajouter un serveur** dans le menu Minecraft du moteur.
- Fournir l’IP réelle de la machine qui héberge un serveur en fonctionnement, le bon port et une configuration réseau joignable depuis la Switch.
- Le jeu source est épinglé à **Minecraft Java 26.3, protocole 777**. Commencer par un serveur de cette version ; ne pas promettre qu’une version arbitraire fonctionne parce qu’un adaptateur de protocole existe dans les sources.
- Tester d’abord transport et vraie entrée en jeu sur un serveur de test contrôlé, puis authentification en ligne. Ne pas conseiller de désactiver l’authentification d’un serveur public pour masquer un problème.
- Tester le transport LAN et, séparément si nécessaire, les fonctions Horizon Friends/Relay. Elles n’ont pas été validées sur Switch.

Sources : `crates/horizon-client/src/net.rs`, `crates/horizon-client/src/game/remote*.rs`, `crates/horizon-client/src/lan/`, `crates/horizon-protocol/`, `crates/horizon-friends/`, `crates/horizon-relay/`.

## 8. Connexion Microsoft : approche, non implémentée sur Switch

Il existe déjà une implémentation **desktop** dans `launcher/src/account.rs`, `launcher/src/account/`, avec documentation `docs/microsoft-account.md`. Le moteur a déjà un consommateur de session dans `crates/horizon-client-render/src/auth.rs` et l’option `--session-file` dans `crates/horizon-client/src/game.rs`.

Approche proposée : extraire/réutiliser la logique réseau Rust sans importer la GUI desktop, puis afficher sur Switch un code de connexion à saisir depuis téléphone/PC, avec annulation, expiration et progression. Microsoft documente ce parcours pour les appareils à saisie limitée : [OAuth device authorization grant](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code).

Points à traiter réellement :

- Identifiant public d’application autorisé (`HORIZON_MSA_CLIENT_ID`) : vérifier la configuration du projet et ses autorisations. Ne pas emprunter l’identifiant d’une autre application. Le document du projet décrit également une validation côté Minecraft à vérifier avec le mainteneur.
- Chaîne Microsoft → Xbox Live → XSTS → Minecraft → propriété du jeu → profil, renouvellement et déconnexion. Réutiliser les tests amont et ajouter des tests du stockage Switch.
- HTTPS, DNS, certificats et horloge à valider sur le runtime Switch. Un test TCP local réussi ne suffit pas.
- Gestion des secrets adaptée à la Switch : aucun mot de passe demandé par le lanceur, aucun jeton dans les logs ou arguments NRO, stockage et suppression définis explicitement.
- **Piège déjà identifié** : le consommateur de session est sous `cfg(unix)` et refuse un fichier lisible par d’autres utilisateurs (`mode & 0o077 != 0`). Une SD FAT32 ne fournit pas les mêmes permissions privées qu’un Unix desktop. Le transfert de session doit donc avoir une conception Switch explicite ; ne pas supprimer globalement cette protection pour faire passer un test.
- Le fichier de session est consommé puis effacé, et une ancienneté maximale de 120 s est vérifiée dans le code actuel. En tenir compte lors d’un lancement qui effectue un contrôle intégral long : créer la session au dernier moment.
- Ne pas copier les secrets de la session Windows de l’utilisateur pour simuler une connexion console.

À réaliser après diagnostic du crash et accès au menu du jeu. La connexion Microsoft n’est pas une solution au refus TCP de l’ancienne adresse d’exemple.

## 9. Gestion des instances et mods : manque fonctionnel important

Le lanceur actuel **liste des paquets de versions**. Il n’offre pas encore une vraie gestion complète d’instances nommées, de copies d’une même version, ni une interface d’installation/activation des mods. À ce jour, le contrat associe essentiellement `versions/<id>` à `instances/<id>`.

Reprise proposée :

1. Séparer le catalogue de moteurs (`versions/<versionId>`) des instances utilisateur (`instances/<instanceId>` avec nom, version référencée et options).
2. Créer, renommer, configurer et sélectionner une instance ; le lancement transmet les bons `--resources`, `--game-dir` et `--home`. Ne pas mélanger les logs/sauvegardes de deux instances.
3. Ajouter gestion des mods de contenu Horizon (`.hmod`) : import, métadonnées, dépendances/compatibilité, activation et désactivation par instance. Le chargement de contenu existe déjà dans le moteur mais n’a pas été démontré sur Switch.
4. Conserver le menu Minecraft vanilla une fois dans le jeu ; le lanceur ne doit pas devenir une fausse interface de partie.
5. Ajouter comptes, versions supplémentaires et confort de téléchargement après stabilisation. Chaque moteur proposé doit être un vrai binaire Switch compatible avec les ressources correspondantes.

Les mods Java Fabric/Forge ne sont pas exécutables directement dans un moteur Rust. Les mods natifs Rust nécessitent une compilation ARM64 et un mode de liaison adapté au port ; ne pas promettre le chargement de DLL desktop. Sources : `crates/horizon-mods`, `crates/cargo-horizon-mod`, `crates/horizon-client/src/game/mods.rs`, `docs/mods.md`, `docs/native-mods.md`.

Les anciennes entrées « 1.20.4 », « Fabric », « Sodium + Lithium » du dossier parent `test_nro` étaient des démonstrations d’interface, pas des versions et mods réellement portés. Ne pas les réintroduire comme fonctionnalités opérationnelles.

## 10. Architecture du port déjà réalisé

Tout ce que le joueur exécute est en Rust. Les scripts Python/PowerShell ne servent qu’à construire et conditionner.

| Zone | État / rôle |
|---|---|
| `crates/horizon-switch-engine` | Workspace autonome ; binaires jeu, lanceur moderne et test système ; bibliothèque standard Rust compilée pour le runtime libnx/newlib |
| `src/main.rs` dans ce crate | Entrée du vrai moteur, args, réseau, jalons de démarrage et retour au lanceur |
| `src/launcher_main.rs` | Lanceur actif 0.3.1, contrôle rapide/intégral, installation et NextLoad |
| `src/launcher_storage.rs` | Lecture SD std/newlib, manifeste, scan résilient, worker de vérification/cancellation, échantillonnage |
| `src/launcher_display.rs` | Framebuffer libnx officiel, affichage du Painter Horizon, tactile ; structures FFI vérifiées en taille |
| `src/probe.rs` | Test système réel, ne simule pas le jeu |
| `crates/horizon-switch-platform/src/native.rs` | TLS, services libnx, fenêtre native, Joy-Con/Pro, fichiers, helpers de port |
| `crates/horizon-switch-platform/src/sockets.rs` | Sockets et services réseau |
| `crates/horizon-switch-platform/src/audio.rs` | Sortie PCM16 via audout, pas encore validée en jeu |
| `crates/horizon-switch/src/{bundle,ui,i18n,status}.rs` | Contrat de paquet, intégrité SHA-256, Painter/police Geist, traductions, diagnostic réseau historique |
| `crates/horizon-switch/src/main.rs`, `storage.rs`, `network.rs` | **Ancien lanceur bare nx 0.2, plus utilisé par les scripts actuels. Ne pas le reconstruire pour livrer le correctif.** |
| `packaging/switch/aarch64-horizon-std.json` | Cible personnalisée ARM64, std/newlib, TLS local-exec |
| `packaging/switch/engine.ld` | Script de liaison issu du SDK permissif, avec sections TLS / PT_TLS |
| `packaging/switch/nro-tool` | Convertit un vrai ELF ARM64 en NRO avec `linkle` (également utilisé par cargo-nx) et NACP |
| `packaging/switch/nro_pack.py` | Contrôles ELF/NRO/MOD0/ASET, segments et extension ABI actuelle |
| `packaging/switch/make-bundle.py` | Préparation locale de ressources possédées, manifeste et hashes ; ne télécharge pas Minecraft |

Adaptations importantes existantes :

- Initialisation TLS Rust via TPIDR_EL0 avant std, y compris dans les threads libnx (`--wrap=threadCreate`). Hook très tôt au démarrage ; fonction de réglage du TP non inlinée.
- Allocateur système C/newlib pour Switch ; mimalloc desktop conservé ailleurs.
- `getrandom` adossé au CSRNG libnx, et `pread` implémenté avec seek/read/restauration protégés.
- `--wrap=rename` pour remplacer un fichier de manière compatible SD en préservant l’ancien dans une sauvegarde temporaire et en restaurant si le remplacement échoue.
- Sauvegardes : commit du système de fichiers Switch au lieu d’ouvrir/synchroniser un répertoire comme sur desktop (`crates/horizon-client/src/save.rs`).
- Helper `horizon_threads::current_exe()` basé sur argv[0], avec traitement du préfixe `sdmc:` et cache avant changement de répertoire.
- Presse-papiers OS desktop exclu pour Switch ; copie interne conservée (`horizon-client-input/src/clipboard.rs`).
- Pont Joy-Con/Pro vers les systèmes de manette existants ; glyphes Nintendo et disposition des boutons.
- Backend winit Horizon natif ; handles bruts Horizon ; rendu wgpu via EGL/GLES et Mesa du SDK, pas de Vulkan Switch.
- Désactivation sur Switch des intégrations Vulkan/HDR/RenderDoc qui réactivaient des dépendances desktop ou du chargement dynamique incompatible.

Forks locaux à **conserver**, explicitement sélectionnés par la configuration du workspace Switch :

```text
third_party/libc-horizon
third_party/getrandom-switch-0.2
third_party/getrandom-switch-0.3
third_party/getrandom-switch-0.4
third_party/ring-horizon
third_party/mio-horizon
third_party/winit-horizon
third_party/raw-window-handle-horizon
third_party/wgpu-horizon
third_party/wgpu-core-horizon
third_party/wgpu-core-deps-horizon
third_party/wgpu-hal
third_party/naga
third_party/libmimalloc-sys
```

`ring` conserve sa cryptographie ; son adaptation reconnaît Horizon comme cible ARM64 ELF pour l’assembleur. Des patchs facultatifs « not used in crate graph » sont normaux quand on ne compile que le petit lanceur.

Fichiers partagés à consulter aussi : `crates/horizon-client/src/entry.rs`, `game/{pad,pad_actions,extras}.rs`, `crates/horizon-client-input/src/gamepad.rs`, `crates/horizon-client-render/src/{audio,pad_glyph,spans}.rs`, `crates/horizon-hdr/src/lib.rs`, `crates/horizon-threads/src/lib.rs`.

Il n’y a pas de dépôt `.git` exploitable dans cette copie de travail : pas de diff fiable contre un commit amont à fournir. Sauvegarder l’arbre avant de reprendre ; ne pas supposer que les fichiers de `third_party` sont jetables parce qu’ils ressemblent à un cache.

## 11. Outils locaux et compilation reproductible sur cette machine

Racine de travail :

```text
E:\Reste\PROJET_PERSO\SwitchHorizon
E:\Reste\PROJET_PERSO\SwitchHorizon\horizon-main   # racine des commandes ci-dessous
```

- Shell : PowerShell Windows.
- Rust stable/nightly GNU déjà installés, composant `rust-src`, cargo-nx présent.
- SDK officiel extrait d’une couche de l’image devkitPro devkita64 dans `target/switch-port-research/sysroot/opt/devkitpro` : libnx, Mesa EGL/GLES, devkitA64/newlib, libgcc 15.2.0. Extraction effectuée après contrôle du digest de la couche ; il ne s’agit pas de bibliothèques de bureau recopiées dans un NRO.
- Zig 0.15.2 : `target/switch-port-research/toolchains/zig-x86_64-windows-0.15.2/zig.exe`.
- L’environnement n’avait ni Docker ni WSL disponibles lors du port ; le chemin Windows fonctionne. Les variantes Linux/Docker ne sont pas validées et le Dockerfile historique n’apporte pas à lui seul le SDK actuel.
- Le `python` du PATH peut être l’alias WindowsApps inutilisable. Python réellement utilisé :

```text
C:/Program Files/WindowsApps/OpenAI.CodexPrimaryRuntime.v26-1105-1297-0_26.1105.1297.0_x64__3k8sg7r9htsxt/dependencies/python/python.exe
```

Depuis `horizon-main` :

```powershell
# Petit lanceur actif ; sortie target/horizon.nro
.\packaging\switch\build-nro.ps1 -Release -Offline

# Vérification de compilation du vrai moteur
.\packaging\switch\build-engine.ps1 -Check

# Vrai moteur optimisé ; sortie target/horizon-engine.nro
.\packaging\switch\build-engine.ps1 -Release

# Test système, seulement si nécessaire
.\packaging\switch\build-engine.ps1 -Release -RuntimeProbe
```

`HORIZON_DEVKITPRO` permet de changer la racine du SDK. Les scripts Windows configurent les outils C Zig et les caches. La cible std est dans `.cargo/config.toml` du crate moteur ; **ne pas lancer la construction de l’outil NRO hôte depuis ce workspace sans changer de dossier**, sinon on risque d’hériter de sa configuration build-std. Le script officiel le fait correctement.

Le profil optimisé conserve `lto=false` et 16 unités de codegen : LTO faisait perdre beaucoup de temps pour les essais. Le tout premier build est long ; le rebuild du seul point d’entrée est court si les caches sont conservés. Ne pas effacer `target/switch-engine` et le SDK pour résoudre un message sans preuve.

Pour symboliser un crash, conserver les ELF exacts :

```text
target/switch-engine/aarch64-horizon-std/release/horizon-engine
target/switch-engine/aarch64-horizon-std/release/horizon-switch-launcher
```

## 12. Vérifications déjà effectuées

### Réussites sur la console, limitées au test système

Rapport récupéré : `target/switch-runtime-results/runtime-results.txt` :

```text
Threads and TLS: PASS
Monotonic clock: PASS
Filesystem: PASS
Network service: Ok(())
std TCP loopback: Ok(())
Shared Minecraft handshake: PASS
Minecraft version: 26.3
Minecraft protocol: 777
Native window: [1280, 720]
```

Le test affichait « Checks finished ». Il ne valide pas le GPU, le chargement complet des ressources, la génération de monde, le son ou une connexion multijoueur en jeu.

### Vérifications PC

- Compilation optimisée ARM64 des deux NRO actuels ; contrôles NRO/MOD0/ASET et ABI 1 du vrai démarrage libnx.
- La déclaration `LNY2` révision 1 vient du CRT officiel, pas d’un badge ajouté à l’ancien runtime incompatible.
- Tests de stockage actuels : **3 réussis** (grand manifeste + ancienne version invalide, échantillonnage distinct, corruption détectée et limite explicite du contrôle partiel).
- Tests Python de conditionnement : **6 réussis** lors de la correction précédente ; relancés pour la passation.
- Contrats du paquet/protocole : **9 réussis** lors des travaux précédents ; les tests réseau hôtes nécessitaient l’autorisation d’ouvrir des sockets locales.
- Tests desktop ciblés manette/friends/threads : **162 réussis** auparavant (104 + 38 + 20), pas des preuves de fonctionnement sur console.
- Le lecteur de stockage de production a relu entièrement le paquet réel sur PC. Le paquet 0.3.1 est recontrôlé après mise à jour du moteur/manifeste ; voir les logs et le rapport de validation.
- Archives CRC et hashes contrôlés lors du conditionnement. La copie SD et le test physique de 0.3.1/0.1.1 restent à faire.

Commandes de reprise :

```powershell
# Utiliser un dossier temporaire du projet, jamais les données réelles du joueur.
$env:TEMP = (Resolve-Path target/switch-test-tmp).Path
$env:TMP = $env:TEMP
cargo test --offline --manifest-path crates/horizon-switch/Cargo.toml --test std_storage

# Relit tous les fichiers avec le même code de stockage que le lanceur moderne.
cargo run --offline --release --manifest-path crates/horizon-switch/Cargo.toml `
  --example check_std_storage -- target/switch-complete-package/switch/horizon/inbox/26.3-switch

# Ou outil de contrat autonome déjà compilé, avec chemin de paquet local/SD.
.\crates\horizon-switch\target\release\examples\check_bundle.exe CHEMIN_DU_PAQUET
```

Journaux de cette intervention :

```text
target/switch-port-research/launcher-0.3.1-tests.log
target/switch-port-research/launcher-0.3.1-build.log
target/switch-port-research/engine-0.1.1-build.log
target/switch-port-research/handoff-0.3.1-packaging.log
target/switch-port-research/handoff-0.3.1-integrity.log
target/switch-port-research/handoff-0.3.1-python-tests.log
```

Anciens rapports utiles : `sd-installation.json`, `sd-verification.log`, `sd-transfer-resume.log`, `sd-transfer-status.txt` sous `target/switch-port-research/`. Ils décrivent des actions passées, pas l’état actuel de la carte.

## 13. Ressources personnelles et règles de travail

Les ressources ont été préparées depuis l’installation Horizon personnelle présente ici :

```text
C:/Users/JulesR/AppData/Roaming/horizon-launcher/versions/nightly-2026-11-05-66f3981/.local/horizon-client/26.3
```

Environ 28170 fichiers de ressources, plus le moteur dans le manifeste. Aucune nouvelle session Microsoft n’a été créée et aucun secret n’a été transféré. Le paquet complet contenant ces ressources est **privé** : ne pas le publier sur GitHub, dans une release ou un dépôt de code.

Lire `AGENTS.md`, `CONTRIBUTING.md` et `packaging/switch/README.md` avant modification. Principes applicables : code joueur en Rust, textes UI dans la table `tr`, notices conservées, pas de reprise de code GPL ou sans licence, pas de ressources Mojang dans le dépôt public. Les adaptations libnx utilisent ses sources/interfaces sous licence ISC ; notices dans `packaging/switch/LICENSE-libnx.txt` et `THIRD_PARTY_NOTICES.md`.

Tous les essais PC du jeu doivent utiliser des dossiers neufs et isolés (`HORIZON_HOME`, `HORIZON_LAUNCHER_HOME`, XDG, `--game-dir`) ; ne pas lancer le client depuis la racine sur les vraies sauvegardes. Ne pas publier d’issue/commentaire/PR au nom de l’utilisateur sans instruction explicite. Le consentement donné concerne le travail local et la copie sur sa console.

## 14. Ordre de travail recommandé au repreneur

1. Lire ce fichier et le rapport `dist/horizon-switch-0.3.1-validation.json`.
2. Récupérer les logs de la SD et identifier les binaires réellement testés.
3. Installer le correctif cohérent 0.3.1/0.1.1, archiver les anciens exécutables clairement identifiés, préserver `instances/`.
4. Diagnostiquer et corriger le crash avec les logs et ELF ; atteindre le menu Minecraft, puis une partie sauvegardée/rechargée.
5. Valider le retour Quit Game → sélection et la manette/son.
6. Réaliser la vraie gestion des instances et des mods de contenu.
7. Tester une vraie session multijoueur avec une adresse réelle et un serveur adapté ; intégrer la connexion Microsoft et son stockage Switch pour les serveurs authentifiés.
8. Documenter pour chaque résultat s’il est compilé, testé sur PC ou observé sur console. **Ne pas déclarer le port terminé sur la seule production d’un NRO.**
