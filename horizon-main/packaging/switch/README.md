# Horizon sur Nintendo Switch : état réel du portage

**Port expérimental en cours : le jeu n’est pas encore validé comme jouable sur Switch.**
Le lanceur natif et un test du nouveau moteur ont été générés. Le test a atteint
« Checks finished » sur la console de développement. Le rapport récupéré confirme les succès des threads/TLS, horloges, fichiers SD, sockets TCP et du handshake Minecraft.
Le moteur complet `horizon-client` passe la vérification de compilation ARM64.
La construction optimisée a réussi et produit `target/horizon-engine.nro` (environ 60 Mo).
Les essais graphiques et multijoueurs sur console restent à terminer.

Dernier retour utilisateur : écran Horizon affiché, puis crash après environ deux minutes ;
un second lancement plante aussitôt après la vérification. La cause n’a pas été identifiée
sans récupération des journaux de la console. Voir [le fichier de passation](../../../PASSATION_SWITCH_HORIZON.md).

Le lanceur 0.3.1 propose A pour jouer après contrôle du moteur et de trois ressources tirées
au hasard, et Y pour une vérification intégrale avant lancement. L’installation reste toujours
intégralement vérifiée. Le contrôle partiel ne garantit pas l’intégrité des fichiers non lus.
Le diagnostic réseau d’exemple est retiré du parcours du lanceur : le multijoueur appartient
au menu Minecraft du moteur. Le moteur 0.1.1 programme le retour au lanceur après une sortie
normale et écrit `switch/horizon/engine-startup.log` en ajout, sans effacer les essais précédents.
Ces changements nécessitent un essai sur console.

## Moteur ARM64

`crates/horizon-switch-engine` utilise la bibliothèque standard Rust avec newlib/libnx.
Les adaptateurs couvrent TLS et threads, SD, sockets BSD, réveil réseau mio,
fenêtre winit, surface wgpu EGL/GLES, commandes Joy-Con et sortie audout.
Ces adaptateurs ne sont pas encore tous validés sur console.

Depuis la racine :

```powershell
.\packaging\switch\build-engine.ps1 -Check
.\packaging\switch\build-engine.ps1 -Release
```

Les bibliothèques ARM64 du SDK officiel et Zig sont actuellement dans
`target/switch-port-research/` ; ce répertoire doit être conservé pour reconstruire.
Le script produit `target/horizon-engine.nro` uniquement si compilation et conversion réussissent.
Les ressources personnelles ne sont pas distribuées avec le code : cette machine possède
une préparation Minecraft 26.3 dans son installation Horizon, utilisable pour un paquet SD local.

Les mods de contenu Horizon (`.hmod`) utilisent le système existant du jeu, dans son dossier
`mods/`. Les mods natifs Rust doivent être intégrés lors d’une compilation sur PC.
Les mods Java Fabric/Forge ne peuvent pas être chargés directement comme du code Rust.
Les serveurs exigeant un compte Microsoft nécessitent encore une session authentifiée valide.

## Déjà implémenté

- Lanceur Rust avec bibliothèque standard et libnx actuel, sur la même cible que le moteur.
  Le démarrage officiel libnx déclare l’ABI 1 attendue par hbmenu ; l’ancien exécutable `nx`
  n’est plus produit par les scripts de compilation.
- Interface Horizon sombre, police Geist du projet, sélection aux Joy-Con, manette Pro et tactile.
- Liste des paquets réellement présents sur SD, sans instances ou versions fictives.
- Installation locale : vérification des tailles et SHA-256 de tous les fichiers, contrôle du NRO,
  puis déplacement du dossier `inbox/<id>` vers `versions/<id>`. Les versions déjà installées ne
  sont pas écrasées. La progression représente les octets lus ; B annule sans supprimer le paquet.
- Nouvelle vérification avant lancement. Le passage au moteur utilise le mécanisme `NextLoadPath`
  du Homebrew Menu avec `--resources` et `--game-dir`, sans forcer un monde ou un serveur.
  **Ce passage n'a pas été testé sur console avec un moteur de jeu.**
- Le module de diagnostic Java historique reste disponible dans les sources/tests, mais n’est
  plus proposé par le lanceur 0.3.1. Il n’ouvrait aucune session multijoueur.
- Sortie par − ou demande de fermeture système. Pas de rotation artificielle de l'écran.

## Validation restant à faire

1. Tests de base sur console réussis ; vérifier les adaptateurs supplémentaires dans le jeu.
2. Compilation ARM64, édition de liens et génération du NRO terminées ; contrôles ELF/NRO et intégrité des 28 171 fichiers réussis.
3. Tester le menu Minecraft, le chargement des ressources, un monde jouable et ses sauvegardes.
4. Tester le son, les commandes, un mod de contenu et une vraie session multijoueur.
5. Mesurer la mémoire et les performances. Utiliser hbmenu en mode application pour les essais du jeu.

Le jeu source est épinglé sur Minecraft **26.3**, protocole **777**. Les adaptateurs de protocole
du projet pour d'autres serveurs ne sont pas des moteurs de jeu pour toutes les versions.
Chaque version proposée dans ce lanceur doit fournir son propre `engine.nro` compatible et ses
ressources. Les anciennes entrées « 1.20.4 », « Fabric » et « Sodium + Lithium » du programme
`test_nro` ne prouvaient aucune prise en charge de ces versions ou mods.

Le rendu `wgpu` documente ses [plateformes prises en charge](https://docs.rs/crate/wgpu/30.0.1).
La cible Rust est décrite dans le [guide officiel Rust](https://doc.rust-lang.org/rustc/platform-support/aarch64-nintendo-switch-freestanding.html).

## Compiler le lanceur

Les outils déjà présents sont suffisants : Rust nightly avec `rust-src`, le SDK libnx/newlib
et le convertisseur Rust `packaging/switch/nro-tool` (bibliothèque `linkle`, également utilisée par cargo-nx).

Depuis la racine `horizon-main`, sous Windows :

```powershell
.\packaging\switch\build-nro.ps1 -Release -Offline
```

Le script Windows n'a pas besoin de Python. Autre système avec le même SDK libnx/newlib :

```sh
./packaging/switch/build-nro.sh --release
```

Ou : `cargo run -p xtask -- package-nro target/horizon.nro`.

Sortie : `target/horizon.nro`, avec icône et NACP « Horizon Switch - Launcher ».
Copier ce fichier vers `sdmc:/switch/horizon/horizon.nro`, puis le lancer via hbmenu.
La copie du script Python accepte `--toolchain` et `--output`, et PowerShell `-Toolchain` et `-OutFile`.

Le script vérifie la compilation ARM64, puis convertit ce binaire précis en NRO avec module MOD0,
icône, métadonnées et déclaration ABI 1 du démarrage libnx. Aucun emballage synthétique de programme
Windows n'est accepté. Le lanceur 0.3.0 lit les manifestes jusqu’à 8 Mio par blocs de 64 Kio,
continue la recherche après un ancien dossier invalide et vérifie les ressources en arrière-plan.
Les erreurs indiquent le fichier concerné et sont consignées dans `switch/horizon/launcher.log`.

## Fichiers sur la carte SD

```text
switch/horizon/
  horizon.nro
  server.json
  inbox/<id>/manifest.json
  inbox/<id>/engine.nro
  inbox/<id>/resources/...
  versions/<id>/...            # installé après contrôle
  instances/<id>/              # sauvegardes/options séparées par version
```

Les dossiers sont créés au démarrage. `server.json` est créé au premier test réseau :

```json
{
  "host": "192.168.1.50",
  "port": 25565,
  "username": "SwitchPlayer",
  "timeout_secs": 5
}
```

L'adresse doit être celle de votre serveur, pas `127.0.0.1` (qui désigne la Switch elle-même).
Ce fichier réglait seulement le diagnostic des anciens lanceurs. Le lanceur 0.3.1 ne le consulte
plus ; il n’est pas une configuration des serveurs du jeu. Utiliser l’écran multijoueur Minecraft.

## Préparer une version avec le moteur Switch

Sur PC, avec Python 3.11+ :

```sh
python packaging/switch/make-bundle.py --engine /chemin/engine.nro \
  --resources /chemin/ressources-preparees/26.3 \
  --id 26.3-switch --minecraft 26.3 --protocol 777 \
  --output /chemin/inbox/26.3-switch
```

Cet outil copie le moteur et les ressources déjà préparées avec `horizon-prepare` depuis votre
installation Minecraft, et calcule le manifeste. Il ne transforme pas le moteur PC en moteur
Switch. Ne pas utiliser le NRO du lanceur comme `engine.nro`.
Copier le dossier produit dans `inbox` sur SD, sélectionner la version et « Installer », puis
« Jouer ». Le moteur reçoit son dossier de ressources et son dossier de jeu ; il doit ouvrir
son interface Minecraft habituelle. Aucun JAR, ressource Mojang ou monde n'est distribué ici.

## Vérifications effectuées / limites

- Compilation ARM64 optimisée et génération d'un vrai NRO avec `cargo-nx`.
- Contrats Rust : chemins SD, isolation des versions, intégrité, corruption/troncature, refus
  des faux exécutables, octets du protocole Java, réponses TCP fragmentées et serveur TCP local.
- Tests Python du conditionnement, refus des programmes Windows et des faux en-têtes NRO.
- Aperçu produit par le même rendu que le lanceur : `target/launcher-preview.png`.
- Test système réussi sur console ; le nouveau lanceur 0.3.0 et les parties solo/multijoueur
  nécessitent encore un essai physique. Le test système ne valide pas le jeu complet.

Les anciens fichiers source Switch sont sauvegardés dans `target/switch-port-backup/`.
`test_nro` est conservé comme ancien prototype, mais n'est plus utilisé pour générer ce lanceur.
Un éventuel ancien `target/horizon.nsp` n'est pas une preuve d'installation ou de jeu fonctionnel.



