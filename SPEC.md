# SCVC — Spécification v1

**SCVC** (*Spotify Connect Volume Control*) est une petite app de barre de menu (macOS) /
zone de notification (Windows). Elle pilote Spotify (volume, lecture) via des
**raccourcis clavier globaux**, quel que soit l'appareil qui joue : ordi, enceinte
Connect/Cast…

C'est un projet perso, open source, ultra-léger. Ce n'est pas un produit Spotify et il
n'est pas affilié à Spotify.

## 1. Périmètre

### Plateformes
- **macOS 13+** (build universel Apple Silicon + Intel) et **Windows 10/11**.
- Linux : hors périmètre (raccourcis globaux non fiables sous Wayland).

### Prérequis utilisateur
- Compte **Spotify Premium**. L'API de contrôle l'exige, et depuis 2026 le propriétaire
  d'une app en mode développement doit aussi être Premium.
- Une **app Spotify Developer personnelle** (Client ID), voir §3.

### Actions v1
| Action | Endpoint Spotify |
|---|---|
| Volume + / Volume − | `GET /me/player` (si nécessaire) puis `PUT /me/player/volume?volume_percent=X` |
| Play / Pause (bascule) | `GET /me/player` puis `PUT /me/player/play` ou `PUT /me/player/pause` |
| Suivant | `POST /me/player/next` |
| Précédent | `POST /me/player/previous` (voir §4) |

- Toutes les requêtes `GET /me/player` passent `additional_types=episode` pour avoir les
  titres des podcasts.
- Hors v1 : mute, liker un morceau, shuffle/repeat, changement d'appareil, touches média
  matérielles.

### Appareil ciblé
Toujours **l'appareil actif**, sans passer de `device_id`.
- Si `device.supports_volume == false` ou si `device.volume_percent` est nul, les
  actions volume affichent « Volume non contrôlable sur cet appareil ».

## 2. Stack et budget ressources

- **Rust + Tauri v2** :
  - icône tray native ;
  - `tauri-plugin-global-shortcut` pour les raccourcis ;
  - `tauri-plugin-autostart` pour le lancement au démarrage ;
  - `tauri-plugin-single-instance` pour empêcher deux instances.
- Les raccourcis sont **enregistrés auprès de l'OS** (`RegisterEventHotKey` sur macOS,
  `RegisterHotKey` sur Windows). Il n'y a **aucun hook clavier**, donc aucune permission
  Accessibilité ou Surveillance des saisies.
- `reqwest` (rustls, **timeout de 5 s** par requête), `serde` + `toml`, `tracing` pour les
  logs.
- **OSD natif**, sans webview :
  - macOS : `NSPanel` via `objc2` ;
  - Windows : fenêtre Win32 en couches via le crate `windows`.
- Une seule webview : la fenêtre **Réglages**, en HTML/CSS/TS vanilla. Elle est créée à
  l'ouverture et **détruite à la fermeture**.

### Validation de la stack (étape 1) — ✅ Tauri retenu
Mesuré le 24/11/2026 sur macOS, build release. On mesure l'empreinte réelle
(`footprint`, équivalent à « Mémoire » dans le Moniteur d'activité), pas le RSS, qui
compte aussi les bibliothèques système partagées.

| Situation | RAM réelle | CPU | Réveils / s |
|---|---|---|---|
| Repos, Réglages jamais ouverts | **14 Mo** | 0,00 % | 0 |
| Réglages ouverts | ~56 Mo (app 27 + WebKit GPU 11, WebContent 12, Networking 6) | 0,00 % | 1 |
| Repos après fermeture des Réglages | **~31 Mo** (app 25 + WebKit Networking 6) | 0,00 % | 2 |

- Après fermeture, le processus WebContent s'arrête tout de suite et le processus GPU au
  bout d'environ 1 à 2 min. Le processus **Networking reste** jusqu'à ce qu'on quitte
  l'app, et l'app garde environ 11 Mo, car WebKit reste chargé.
- Décision : **Tauri retenu**. Le surcoût est d'environ 17 Mo, uniquement après une
  ouverture des Réglages, sans coût CPU. En échange, Tauri apporte la fenêtre Réglages en
  HTML, le packaging et les plugins.
- **Option** à décider à l'étape 9 : ouvrir les Réglages dans un **processus séparé**
  (`scvc --settings`), qui s'arrête à la fermeture de la fenêtre. L'app principale ne
  charge alors jamais WebKit et reste à 14 Mo. Coût : un peu de communication entre les
  deux processus (rechargement de la config et du token, pause des raccourcis pendant la
  capture).
- Windows (WebView2) : à mesurer à l'étape 2.

### Pièges Tauri à traiter
- L'app ne doit pas quitter quand la dernière fenêtre se ferme : `prevent_exit` sur
  `ExitRequested`.
- macOS : installer un menu Édition (masqué), sinon Cmd+C / Cmd+V ne marchent pas dans
  la webview des Réglages.
- macOS (`LSUIElement`) : activer explicitement l'app à l'ouverture des Réglages pour
  amener la fenêtre au premier plan.
- Windows : WebView2 installé via le bootstrapper NSIS si absent (Windows 10).

## 3. Authentification Spotify

### Pourquoi chaque utilisateur fournit son Client ID
En mode développement, une app Spotify est limitée à **5 utilisateurs**, et Spotify
n'accorde plus le mode étendu aux projets perso. Chaque utilisateur crée donc **sa propre
app** sur https://developer.spotify.com/dashboard :
- **Nom de l'app** : libre, mais **ne pas commencer par « Spot »** (Developer Policy).
  Exemple suggéré : « SCVC perso ».
- **Redirect URI** : `http://127.0.0.1:8765/callback`, à l'identique. Spotify compare
  la chaîne exacte. Le dashboard refuse l'adresse sans port, ainsi que `localhost`.
  Piège du guide : après « Add », il faut cliquer sur **Save** en bas de la page.
- **API** : Web API.

Le README contient un guide pas à pas avec captures. Avant d'ouvrir le navigateur,
l'app vérifie le format du Client ID (32 caractères hexadécimaux).

### Flux : Authorization Code + PKCE (pas de client secret)
1. Premier lancement sans Client ID : la fenêtre Réglages s'ouvre sur l'onglet
   « Connexion », avec le guide et le champ Client ID.
2. Clic sur « Se connecter avec Spotify » :
   - génération du `code_verifier`, du `code_challenge` (S256) et d'un `state` aléatoire ;
   - serveur de callback lié à **`127.0.0.1` uniquement**, sur le port
     **`redirect_port`** (8765 par défaut, configurable dans le TOML). Ce port doit
     correspondre à la Redirect URI déclarée. Si le port est occupé, l'app affiche
     « Port 8765 occupé : fermez l'app qui l'utilise ou changez `redirect_port` (et la
     Redirect URI) » ;
   - ouverture du navigateur sur `/authorize`, avec
     `redirect_uri=http://127.0.0.1:<redirect_port>/callback`.
3. Scopes : `user-read-playback-state user-modify-playback-state`.
4. Règles du serveur de callback :
   - il n'accepte qu'**une seule** requête `GET /callback` ;
   - `state` différent : réponse 400 ;
   - `?error=access_denied` : message « Connexion annulée » ;
   - il s'arrête après le callback, après 5 min, à la fermeture des Réglages ou à un
     nouveau clic sur « Se connecter » ;
   - en cas de succès : `POST /api/token`, et le navigateur affiche « Connecté, vous
     pouvez fermer cet onglet ».
5. **Stockage : fichier sécurisé** (`token.json`), dans le dossier de données de l'app
   (§7). Il contient `refresh_token` et `authorized_at`.
   - macOS : permissions **`0600`**, dossier en `0700`.
   - Windows : contenu chiffré avec **DPAPI** (`CryptProtectData`, portée utilisateur),
     dans `%APPDATA%`.
   - Écriture atomique : fichier temporaire, puis rename.
   - **Vérification au démarrage** (macOS) : si les permissions de `token.json` ou du
     dossier sont plus larges que `0600` / `0700`, elles sont corrigées et un
     avertissement est écrit dans le log.
   - **Exclusion des sauvegardes** (macOS) : `token.json` est marqué exclu de Time
     Machine (`NSURLIsExcludedFromBackupKey`, ou `tmutil addexclusion`). Sur Windows, le
     chiffrement DPAPI rend une copie inutilisable sur une autre machine.
   - L'access token reste **en mémoire uniquement**.
   - Pourquoi un fichier et pas le trousseau ou le Credential Manager : un seul code
     pour les deux OS, pas d'invite du trousseau à chaque mise à jour d'une app signée
     ad-hoc, et un token à faible enjeu (§3, *Modèle de sécurité*).
6. **Refresh** :
   - déclenché 60 s avant l'expiration, ou sur un 401 (un seul retry) ;
   - **sérialisé par un mutex** : un seul refresh à la fois, les autres attendent le
     résultat ;
   - si la réponse contient un nouveau `refresh_token`, il est persisté ; sinon l'ancien
     est conservé ;
   - **seul `400 invalid_grant` déconnecte** : purge du token, état « Reconnexion
     nécessaire », pas de nouvel essai ;
   - erreur réseau ou 5xx : état « Hors ligne », token conservé, nouvel essai à la
     prochaine action ou au prochain poll.
7. **Expiration à 6 mois** : depuis juin 2026, les refresh tokens expirent 6 mois après
   l'autorisation initiale, et le refresh ne prolonge pas cette durée.
   - L'app connaît l'échéance grâce à `authorized_at`.
   - À **J-7**, l'icône du tray prend une pastille et le menu affiche « Reconnexion
     requise avant le JJ/MM — Se reconnecter… ».
   - La reconnexion se fait en un clic : le Client ID est conservé.
8. Déconnexion depuis les Réglages : suppression de `token.json`.

### Modèle de sécurité
Ce modèle sera repris dans une section **Sécurité** du README.

**Ce que le stockage protège :**
- contre les autres comptes utilisateurs de la machine ;
- contre le vol du disque (avec FileVault ou BitLocker, et DPAPI sur Windows) ;
- contre les fuites par sauvegarde.

**Ce qu'il ne protège pas :** un programme malveillant qui tourne sous la session de
l'utilisateur. C'est le même modèle que `gh` ou `~/.aws/credentials`.

**Impact d'un token volé** :
- possible : voir et contrôler la lecture (pause, morceau, volume) ;
- impossible : accéder à l'email, aux playlists, à l'historique ou au compte ;
- durée : 6 mois au maximum.

**Révocation** : spotify.com → Compte → *Gérer les apps* → supprimer l'accès de l'app,
ou supprimer l'app dans le dashboard Spotify Developer.

## 4. Comportements

### File de commandes
Toutes les commandes envoyées à Spotify passent par **une seule file sérialisée**.
L'API ne garantit pas l'ordre d'exécution des requêtes concurrentes.

### Volume ± (incrément configurable, 5 % par défaut)
État local :
- `known_volume` : dernier volume connu et son horodatage ;
- `pending_delta` : somme des appuis non encore envoyés.

1. **Appui** :
   - `pending_delta += ±step` ;
   - l'OSD affiche **immédiatement** `clamp(known_volume + pending_delta)` ;
   - si `known_volume` date de plus de 2 s, ou n'existe pas, un `GET /me/player` est
     lancé **en parallèle**. Au retour, `known_volume` est remplacé et l'OSD corrigé.
   - Au tout premier usage, sans aucun volume connu, l'OSD attend la réponse du `GET`.
2. **Envoi** : `PUT volume = clamp(known_volume + pending_delta, 0, 100)`, puis
   `pending_delta = 0`. Si la cible est égale au volume connu (déjà à 0 ou à 100 %), rien
   n'est envoyé, mais l'OSD s'affiche quand même. L'envoi part :
   - **150 ms** après le dernier appui (debounce) ;
   - ou au plus tard **300 ms** après le premier appui non envoyé (plafond). Une touche
     maintenue, avec l'auto-répétition de l'OS, produit donc un envoi toutes les 300 ms.
3. **Après un `PUT` réussi**, la valeur envoyée fait foi pendant **3 s** : un poll ne
   l'écrase pas (les enceintes Connect/Cast propagent le volume avec du retard).
4. **En cas d'échec** : OSD d'erreur, puis `known_volume` est invalidé.

L'auto-répétition (touche maintenue) est **voulue** pour le volume. Son comportement
dans `global-hotkey` sur chaque OS est à vérifier à l'étape 3.

### Play / Pause
1. **`GET /me/player` frais** avant chaque bascule. On accepte la latence pour ne pas
   basculer sur un état périmé (pause faite depuis le téléphone, par exemple).
2. `is_playing` → `pause`, sinon `play`.
3. Sur un 403 `Restriction violated` : un nouveau `GET` puis un seul nouvel essai.
   Ensuite, OSD « Action impossible sur cet appareil ».
   - *Spike* : `pause` sur un lecteur déjà en pause renvoie
     `403 "Player command failed: Restriction violated"`, avec `reason: "UNKNOWN"` (motif
     non documenté).

### Suivant / Précédent
- Si `actions.disallows` interdit l'action : OSD « Action non disponible ».
- Après l'action, rafraîchissement de l'état à **~400 ms**, puis à **~1 s** si le morceau
  n'a pas changé (Cast est lent). L'OSD affiche ensuite « ⏭ Titre – Artiste ».
- **Précédent** : reproduire le client Spotify.
  - Si `progress_ms > 3000` : `PUT /me/player/seek?position_ms=0` (même scope), OSD
    « ⏮ Début du morceau ».
  - Sinon : `POST /me/player/previous`.
  - *Spike* : l'API passe **toujours** au morceau précédent, même à 129 s du début. Le
    retour au début du morceau est donc à notre charge.

### États du lecteur à gérer
| État | Comportement |
|---|---|
| 204 sur `GET /me/player` | « Aucun appareil actif » |
| `item` nul (pub, session privée, transition) | Pas de titre affiché, contrôles inchangés |
| `device.is_restricted == true` | « Appareil non contrôlable à distance » |
| `supports_volume == false` | Actions volume : « Volume non contrôlable sur cet appareil » |

### Gestion des réponses HTTP
| Code | Comportement |
|---|---|
| 2xx | Succès. On ne parse **pas** le corps des commandes : il est parfois non-JSON. |
| 401 | Refresh du token (§3) puis un seul nouvel essai |
| 403 `PREMIUM_REQUIRED` | « Spotify Premium requis » |
| 403 autre (`Restriction violated`, `reason` souvent `UNKNOWN`) | Voir Play/Pause ; sinon « Action impossible sur cet appareil ». Ne **jamais** afficher « Premium requis » sur ce cas |
| 404 `NO_ACTIVE_DEVICE` | « Aucun appareil actif » |
| 404 autre | « Erreur Spotify (404) », enregistré dans le log |
| 429 | Respect du `Retry-After`, plafonné à 60 s ; polling suspendu ; actions ignorées avec « Trop de requêtes » |
| 5xx | Un nouvel essai après 400 ms, puis « Spotify indisponible » |
| Réseau / timeout | « Hors ligne » |

Toutes les erreurs sont écrites dans le log (§8).

## 5. OSD (retour visuel)

### Fenêtre native
- **macOS** : `NSPanel` avec :
  - `nonactivatingPanel` (ne prend pas le focus) ;
  - `ignoresMouseEvents` (laisse passer les clics) ;
  - `canJoinAllSpaces` + `fullScreenAuxiliary` (visible sur tous les bureaux et au-dessus
    des apps en plein écran) ;
  - niveau `statusBar`.
- **Windows** : fenêtre `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE |
  WS_EX_TOPMOST | WS_EX_TOOLWINDOW`, affichée en `SW_SHOWNOACTIVATE`, DPI-aware par écran.

### Affichage
- Position : centre-bas de l'**écran qui contient le curseur**, avec une marge au-dessus
  du Dock / de la barre des tâches. Pas d'affichage garanti au-dessus d'un jeu en plein
  écran exclusif.
- Durée : 1,2 s, réinitialisée à chaque action. Fondu court, désactivé si l'utilisateur a
  activé « réduire les animations ».
- Thème clair ou sombre selon l'OS.
- Contenu :
  - icône dessinée (formes vectorielles, **pas d'emoji**) ;
  - barre de volume et pourcentage, ou texte ;
  - titres tronqués à environ 40 caractères avec « … ».
- **Désactivable** dans les Réglages.

### Quand l'OSD est désactivé
Les erreurs restent visibles ailleurs :
- l'icône du tray prend une **pastille d'erreur** ;
- la première ligne du menu affiche la dernière erreur, jusqu'à la prochaine action
  réussie.

Les états « Reconnexion nécessaire » et « Hors ligne » utilisent toujours ce mécanisme,
que l'OSD soit activé ou non.

## 6. Menu du tray

```
♪ Titre – Artiste            (informatif, tronqué ~40 car.)
🔈 Nom de l'appareil · 45 %  (informatif)
──────────────
⏮  Précédent                 (grisé si interdit)
⏯  Play / Pause
⏭  Suivant                   (grisé si interdit)
──────────────
Réglages…
Ouvrir le journal
SCVC x.y.z — Voir les mises à jour   (ouvre la page Releases GitHub)
Quitter
```

### Variantes de l'en-tête
- Non connecté : « Non connecté — Se connecter… », **cliquable** (ouvre les Réglages).
- Reconnexion nécessaire / à J-7 : voir §3.
- Aucun appareil actif : « Aucun appareil actif ».
- Erreur récente : voir §5.

### Icône
- macOS : image *template* (s'adapte au thème).
- Windows : variantes claire et sombre.

### Rafraîchissement de l'état
- Après chaque action.
- **À l'ouverture du menu**, si l'événement est disponible ; sinon le menu affiche le
  dernier état connu.
- Polling adaptatif :
  - **15 s** si `is_playing` ;
  - **60 s** en pause avec un appareil actif ;
  - **5 min** sans appareil ;
  - **suspendu** pendant la veille ou le verrouillage de session, avec un rafraîchissement
    immédiat au réveil.

## 7. Réglages et configuration

### Fenêtre Réglages
- **Connexion** :
  - Client ID ;
  - bouton Se connecter / Se déconnecter ;
  - compte connecté et date d'expiration de l'autorisation ;
  - lien vers le guide.
- **Raccourcis** : une ligne par action. On clique sur le champ puis on appuie sur la
  combinaison.
  - Pendant la capture, **tous les raccourcis actifs sont désenregistrés**, puis
    réenregistrés après.
  - La touche est enregistrée par **code physique** (`KeyboardEvent.code`), ce qui
    fonctionne aussi en AZERTY.
  - macOS : la combinaison doit contenir **Cmd ou Ctrl**. macOS 15+ refuse les
    raccourcis avec seulement Option comme modificateur, et l'interface le dit clairement.
  - Détection des conflits entre actions ; erreur affichée si l'OS refuse
    l'enregistrement (raccourci déjà pris).
  - Bouton ✕ pour effacer, et bouton « Valeurs par défaut ».
- **Général** :
  - incrément de volume (2–50, défaut 5) ;
  - OSD activé (défaut oui) ;
  - lancement au démarrage.

Chaque modification est appliquée et sauvegardée immédiatement.

### Lancement au démarrage
- Il est **activé automatiquement après la première connexion Spotify réussie**, pas au
  tout premier lancement.
- macOS : seulement si l'app est dans `/Applications` ou `~/Applications`. Sinon, les
  Réglages affichent « Déplacez SCVC dans Applications pour activer le lancement au
  démarrage » (problème de translocation).
- **L'état de l'OS fait foi** (LaunchAgent sur macOS, clé `HKCU\…\Run` sur Windows). Au
  démarrage, le TOML est réconcilié avec cet état.

### Dossier de données
- macOS : `~/Library/Application Support/SCVC/`
- Windows : `%APPDATA%\SCVC\`

Il contient :
- `config.toml` ;
- `token.json` (§3) ;
- `logs/` (§8).

### `config.toml`
```toml
version = 1
client_id = ""
redirect_port = 8765
volume_step = 5
osd_enabled = true
launch_at_login = true

[shortcuts]
# Valeurs par défaut écrites au premier lancement selon l'OS
# macOS
volume_up     = "Ctrl+Alt+Cmd+Up"
volume_down   = "Ctrl+Alt+Cmd+Down"
play_pause    = "Ctrl+Alt+Cmd+Space"
next_track    = "Ctrl+Alt+Cmd+Right"
prev_track    = "Ctrl+Alt+Cmd+Left"
# Windows : "Ctrl+Alt+Shift+Up" etc.
```
- Écriture **atomique** (fichier temporaire, puis rename).
- Les clés inconnues sont ignorées ; les clés manquantes prennent la valeur par défaut.
- **TOML invalide** :
  - le fichier est renommé en `config.toml.bak-AAAAMMJJ-HHMMSS` ;
  - l'app repart des valeurs par défaut ;
  - les Réglages affichent une alerte avec le chemin de la sauvegarde.
- Les éditions manuelles sont prises en compte au prochain lancement : pas de file
  watcher en v1.
- `client_id` est aussi éditable à la main, ce qui est utile pour développer l'auth avant
  les Réglages.

## 8. Journal, distribution, désinstallation

### Journal
- Emplacement : `logs/scvc.log`.
- Rotation : 512 Ko × 3 fichiers.
- Niveau `info` par défaut.
- Il contient les requêtes (méthode, endpoint, code, durée) et les erreurs.
- **Jamais de token** dans le log.
- Accessible via le menu « Ouvrir le journal ».

### macOS
- `.dmg` universel, **signé ad-hoc** (`signingIdentity = "-"`), non notarisé.
  `LSUIElement` (pas d'icône dans le Dock).
- Premier lancement, à documenter dans le README :
  - macOS 15+ : lancer l'app, refuser l'avertissement, puis Réglages Système →
    Confidentialité et sécurité → **« Ouvrir quand même »** ;
  - alternative : `xattr -dr com.apple.quarantine /Applications/SCVC.app`.
  - À valider sur la version actuelle de macOS.

### Windows
- Installeur **NSIS**, **par utilisateur** (sans droits admin), non signé. Un
  avertissement SmartScreen apparaît, documenté dans le README.

### Releases
- GitHub Actions sur un tag `v*`, avec les artefacts attachés à la Release GitHub.
- Pas d'auto-update en v1 : un item du menu mène à la page Releases.

### Désinstallation
- Item « Réinitialiser et quitter » dans les Réglages : il supprime le lancement au
  démarrage, `token.json` et la config.
- Le désinstalleur NSIS fait de même. Sur macOS, la procédure est documentée.

## 9. Plan de développement

Les risques sont traités en premier.

0. **Spike API** (`spike/spike.py`) — ✅ fait sur l'app desktop macOS le 24/11/2026,
   ⏳ **reste à faire sur l'enceinte Sonos**.

   | Point | Résultat (app desktop) |
   |---|---|
   | PKCE | OK avec un Client ID créé en 2026 ; `refresh_token` renvoyé ; access token valable 3600 s |
   | Redirect URI | Port fixe obligatoire (`127.0.0.1:8765`) ; le dashboard refuse l'adresse sans port |
   | Latence | `GET /me/player` ~140 ms ; commandes 55–95 ms |
   | Propagation du volume | 80–490 ms avant que le `GET` renvoie la nouvelle valeur |
   | Corps des 2xx | Volume : `204` vide. Play, pause, next, previous : `200` avec un identifiant opaque non-JSON |
   | 403 | Pause sur un lecteur déjà en pause : `Restriction violated`, `reason: UNKNOWN` |
   | `previous` | Passe toujours au morceau précédent, sans retour au début |
   | `next` | Nouveau morceau visible à 0,4 s |
   | iPhone | `supports_volume: false` (confirmé) |

   Sur la Sonos, à vérifier : `supports_volume`, délai de propagation du volume, délai de
   `next`, comportement de `previous`.
1. **Squelette Tauri + mesure** — ✅ fait (macOS), voir §2 *Validation de la stack* :
   - tray seul, sans Dock, single-instance, `prevent_exit` ;
   - mesure du RSS et des processus ;
   - ouverture et fermeture d'une fenêtre factice pour vérifier que la webview est
     libérée.

   **C'est le point de décision Tauri / Rust pur.**
2. **CI + packaging minimal** :
   - dmg signé ad-hoc et installeur NSIS, téléchargés puis lancés sur une machine propre ;
   - validation de Gatekeeper, SmartScreen et de la translocation.
3. **Spike OSD natif** (NSPanel / fenêtre en couches), déclenché par un raccourci en dur :
   - non-activation ;
   - plein écran ;
   - multi-écran ;
   - auto-répétition des touches.
4. **Config** : chargement et sauvegarde du TOML, valeurs par défaut par OS, journal.
5. **Auth** : PKCE, serveur de callback, `token.json` (0600 / DPAPI), refresh avec mutex,
   gestion de `invalid_grant` et de l'expiration à 6 mois. Le Client ID est lu depuis le
   TOML.
6. **Client API** : file de commandes, cache d'état, table des erreurs.
7. **Raccourcis + logique de volume + OSD branché.**
8. **Menu tray dynamique** : polling adaptatif, veille/réveil, pastille d'erreur.
9. **Fenêtre Réglages** : connexion, capture des raccourcis, options, autostart,
   réinitialisation. Décider ici si les Réglages tournent dans un processus séparé
   (§2).
10. **README** : guide Spotify, premier lancement macOS et Windows, section Sécurité
    (modèle et révocation) ; release v1.0.0.

### Tests unitaires
Sur la logique pure :
- machine à états de la logique de volume (debounce et plafond) ;
- clamp ;
- table des réponses HTTP ;
- parsing et migration de la config ;
- calcul de l'échéance du token.

## 10. Risques

- **Politique Spotify** : les règles du mode développement changent régulièrement (5
  utilisateurs, Premium du propriétaire, expiration à 6 mois). Le modèle « chacun son
  Client ID » isole au maximum l'app, mais un changement d'API peut exiger un correctif
  rapide.
- **Reconnexion tous les 6 mois** : imposée par Spotify, on ne peut que l'annoncer.
- **Latence** : un aller-retour API prend environ 150–400 ms. L'OSD optimiste la masque
  pour le volume, pas pour Play/Pause, qui fait un `GET` frais.
- **Enceintes tierces** : `supports_volume` parfois faux, ou un `PUT` accepté sans effet.
  Le log sert à diagnostiquer.
- **Conflits de raccourcis** avec l'OS ou d'autres apps : l'échec d'enregistrement est
  détecté et signalé.
- **Build non signé** : les étapes Gatekeeper changent selon les versions de macOS. À
  revalider à chaque version majeure.
