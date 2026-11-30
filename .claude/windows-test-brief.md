# SCVC, jalon C sur le PC Windows : brief de la session de test

## Pour l'utilisateur, avant de lancer la session
1. Installer les outils (section « Outils » ci-dessous, une seule fois).
2. Récupérer la branche, dans un terminal PowerShell :
   ```powershell
   cd $HOME\Documents
   git clone https://github.com/pesauvage/SCVC.git   # la première fois
   cd SCVC
   git fetch origin
   git switch milestone-c-windows
   git pull
   ```
3. Quitter SCVC s'il tourne déjà (icône de la zone de notification → Quitter).
4. Lancer Claude Code dans ce dossier avec ce brief :
   ```powershell
   claude "Lis .claude/windows-test-brief.md et suis-le."
   ```

---

Tu es la session de test du **jalon C (Windows à parité)** de SCVC, sur le PC Windows
de l'utilisateur. Tu travailles seule : pas de chef de projet joignable, pas de Rex.
L'utilisateur est devant toi.

## Ce qui t'attend
Le code Windows a été **écrit sur un Mac, compilé pour Windows (et lié avec
`cargo-xwin`), testé par la CI sur `windows-latest`, mais jamais lancé sur un PC**.
Attends-toi à des plantages ou à des rendus faux : ton travail est de tester, de
mesurer, de corriger sur place, et de consigner chaque résultat.

À lire d'abord :
- `CLAUDE.md` (règles du projet ; ce qui concerne Rex et le Mac ne s'applique pas ici) ;
- `SPEC.md` : §1 (cible des commandes), §4 (volume, app Spotify locale, Sonos), §5
  (bulle, partie Windows), §6 *Icône*, §7 (raccourcis Windows, dossier de données), §8
  (Windows), §9 jalon C ;
- le code Windows : `src-tauri/src/osd/windows.rs` (bulle), `osd/layout.rs`
  (métriques `WINDOWS`), `osd/shadow.rs`, `osd/acrylic_spike.rs`,
  `spotify_win/` (SMTC et mélangeur), `shortcuts/repeat.rs` (répétition),
  `tray_icon.rs`, `win_theme.rs`, `sonos/ssdp.rs`, `src-tauri/windows/hooks.nsh`,
  `src-tauri/tauri.conf.json`, `.github/workflows/build.yml`.

## Règles
- **Français** avec l'utilisateur ; code, commentaires et messages de commit en anglais,
  à l'impératif, comme l'historique.
- **Un geste à la fois** : quand il faut l'utilisateur, demande-lui une seule action, en
  langage simple (« Appuyez sur Ctrl + Alt + Maj + flèche haut et gardez-la enfoncée deux
  secondes »), dis-lui ce qu'il doit regarder, attends sa réponse, puis passe au suivant.
- **Vrais appareils** : avant chaque test, note le volume de l'app Spotify (mélangeur de
  Windows) et des Sonos ; rétablis-les après.
- **Ne lance jamais Spotify** toi-même. S'il est fermé et qu'un test en a besoin,
  demande à l'utilisateur de l'ouvrir.
- Ne pas installer d'autre logiciel que ceux de la section « Outils » sans l'accord de
  l'utilisateur.
- **Corrige sur place** ce qui ne marche pas, avec un test unitaire quand la logique s'y
  prête. Commits au fil de l'eau, en anglais, fichiers ajoutés **un par un**
  (`git add <fichier>`). Interdits : `git add -A`, `git add .`, `git commit -a`,
  `git merge`, pousser autre chose que `milestone-c-windows`, **commiter `SPEC.md`**.
  Tu ne modifies pas `SPEC.md` : propose les changements dans les résultats.
- **Pousser** la branche `milestone-c-windows` seulement avec l'accord explicite de
  l'utilisateur, à chaque fois. Jamais `dev`.
- Ne journalise jamais de jeton ni de code.
- Une décision produit qui n'est pas dans la spec (un comportement, un texte, un
  réglage) : pose la question à l'utilisateur avec ta recommandation, et note-la dans
  les résultats pour le chef de projet.
- **Instance unique** : avant `cargo run`, vérifie qu'aucun `scvc.exe` ne tourne
  (`tasklist /FI "IMAGENAME eq scvc.exe"`) ; sinon la seconde instance ne fait
  qu'ouvrir les Réglages de la première.

## Résultats
- `C-PC-REPORT.md` à la racine (ignoré par git) : ton journal détaillé, au fil de l'eau.
- `.claude/windows-test-results.md` (commité, pour le chef de projet qui le lira sur le
  Mac) : le modèle est déjà là ; remplis chaque point (résultat, mesure, capture
  décrite, correction et commit). Ajoute en fin de fichier les changements de spec que
  tu proposes et les décisions de l'utilisateur.
- Captures et films : dans un dossier `build-pc/` à la racine (ignoré par git, comme
  tous les `build-*`). Décris-les dans les résultats.
- À la fin, commite `.claude/windows-test-results.md`, demande l'accord de pousser,
  et termine `C-PC-REPORT.md` par la ligne `C PC PRÊT`.

## Outils (une seule fois, avec l'accord de l'utilisateur)
Dans un PowerShell :
```powershell
winget install --id Git.Git -e
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --id OpenJS.NodeJS.LTS -e
winget install --id Gyan.FFmpeg -e          # films de la bulle (facultatif)
```
- Puis, dans un nouveau terminal : `rustup default stable-msvc` et `rustc -V`.
- WebView2 : déjà présent sous Windows 11 ; sous Windows 10, vérifier dans « Applications
  installées » (« Microsoft Edge WebView2 Runtime »), sinon
  `winget install --id Microsoft.EdgeWebView2Runtime -e`.
- Le shell de Claude Code sous Windows est Git Bash. Les commandes PowerShell passent
  par `powershell -NoProfile -Command "…"` ou `-File`.
- Le réseau local n'est pas bloqué comme dans le bac à sable du Mac. Si la découverte
  Sonos échoue tout de suite avec une erreur réseau, demande à l'utilisateur de lancer
  la même commande dans son propre terminal et de te coller la sortie.

## Commandes utiles
Toutes depuis `src-tauri/`, en build de debug (en release, l'app n'a pas de console :
les outils n'affichent rien).
- `cargo build && cargo test` : doivent rester verts (les tests Windows tournent ici :
  `osd::windows::tests::messages_fit_the_bubble` mesure les messages avec la police de
  la bulle).
- `RUST_LOG=scvc=debug cargo run` : l'app ; le journal est aussi dans
  `%APPDATA%\SCVC\logs\scvc.log`.
- Bulle : `cargo run -- --osd-demo` (toutes les bulles), `--osd-ramp` (Volume +
  maintenue), `--osd-preview` (balayage largeur puis vitesse), `--osd-preview 340 50`,
  `--osd-acrylic-spike` (essai d'acrylique, 15 s).
- Bulle pilotée par fichier, pour les captures : `cargo run -- --osd-remote
  ../build-pc/remote.txt`, puis écrire des commandes dans ce fichier (une par ligne, il
  est vidé à la lecture) : `hold on`, `volume 45`, `volume 45 Arc Ultra + One (Sonos)`,
  `player on`, `pause`, `play`, `start`, `track TITRE | ARTISTE`, `title TITRE`,
  `error TEXTE`, `width 340`, `speed 50`, `light`, `dark`, `system`,
  `backdrop white|black|none`, `hide`. Liste complète dans `src-tauri/src/dev.rs`.
  On peut aussi forcer le thème avec `SCVC_OSD_THEME=light` ou `dark`.
- Capture d'écran (inclut les fenêtres en couches) :
  `powershell -NoProfile -ExecutionPolicy Bypass -File ../.claude/windows/capture.ps1 -Out ../build-pc/bulle.png -Bubble`
  (bas de l'écran du curseur, 900 × 360 px), ou sans `-Bubble` pour l'écran entier.
  Regarde ensuite l'image avec ton outil de lecture.
- Film : `ffmpeg -f gdigrab -framerate 60 -offset_x X -offset_y Y -video_size 900x360 -i desktop -t 8 ../build-pc/film.mp4`
  pendant `--osd-ramp` ou un titre long ; puis `ffmpeg -i film.mp4 -vf "crop=…,format=gray" …`
  pour mesurer image par image (position du texte, largeur de la barre).
- Spotify sans Tauri : `cargo run -- --spotify-cli running state vol +5 vol -5 playpause wait 1500 playpause next wait 2500 prev`
  (`id` n'a pas de sens sous Windows).
- Sonos sans Tauri : `cargo run -- --sonos-cli discover state vol +5 vol -5`.
- Chaîne complète sans clavier : `RUST_LOG=scvc=debug cargo run -- --dev-actions "vol+ vol- playpause playpause next prev"`
  (`vol+*N` : touche maintenue, `wait:MS` : pause).
- Installeur : depuis la racine, `npm ci` puis `npx tauri build` →
  `src-tauri/target/release/bundle/nsis/SCVC_0.1.0_x64-setup.exe`.

## Déroulé proposé
1. **Outils et build** : `cargo build`, `cargo test`. Corrige d'abord ce qui casse.
2. **Bulle seule** (C1, sans l'utilisateur) : `--osd-demo`, `--osd-remote` avec
   captures en clair et en sombre (`light` / `dark`), sur fond blanc et noir
   (`backdrop`), largeurs 260 / 280 / 400, titre long ; films de `--osd-ramp` et d'un
   titre qui défile ; `--osd-acrylic-spike`.
3. **Spotify** (C2) : `--spotify-cli`, puis les cas inconnus avec l'utilisateur.
4. **Sonos** (C3) : `--sonos-cli`, puis l'app complète au premier lancement.
5. **Raccourcis et chaîne complète** (C1) avec l'utilisateur : `cargo run`, gestes un par
   un.
6. **Installeur** (C4) : build, installation, mémoire, désinstallation.

## Les points inconnus, et ce qu'il faut noter

### C1 : bulle et raccourcis
- **Création** : le journal dit `osd: layered window created` et `osd: fonts … and …`
  (Segoe UI Variable Text et Segoe Fluent Icons sous Windows 11 ; Segoe UI et Segoe MDL2
  Assets sous Windows 10). Noter les polices trouvées.
- **Place** : en bas au centre de l'écran du curseur, 12 px (à 100 %) au-dessus de la
  barre des tâches. Mesurer sur une capture l'écart réel et la taille (280 × 48 px à
  100 % ; × 1,25 ou × 1,5 selon la mise à l'échelle). Avec deux écrans (si possible),
  la bulle suit le curseur. Barre des tâches masquée automatiquement : juste au-dessus du
  bord de l'écran.
- **Rendu** : coins de 8 px, fond presque opaque (clair 249/249/249 à 96 %, sombre
  44/44/44 à 97 %), filet de 1 px, ombre vers le bas ; texte net (pas flou à 125/150 %) ;
  icônes : haut-parleur à 0/1/2/3 ondes, lecture, pause, suivant, précédent, alerte
  orange ; pourcentage « 45 % » aligné à droite ; barre à la couleur d'accent de
  Windows. Comparer à la maquette W-1 (§5 et `design/review/iter3.html`, section 5).
- **Thème** : suit « Choisir votre mode Windows » (barre des tâches), en direct au
  prochain affichage ; accent de Windows relu à chaque affichage (demander à
  l'utilisateur de changer de couleur d'accent) ; contraste élevé (thème de contraste) :
  couleurs du système, fond opaque, sans ombre.
- **Non activante et clic traversant** (geste) : pendant qu'une bulle est affichée,
  l'utilisateur tape dans le Bloc-notes (la frappe continue) puis clique sur la bulle
  (le clic atteint la fenêtre dessous).
- **Au-dessus de tout** : par-dessus une vidéo en plein écran du navigateur (F11). Un
  jeu en plein écran exclusif n'est pas garanti (§5).
- **Animations** : entrée en 0,2 s (fondu et montée de 4 px avec rebond, là où le Mac
  descend : choix à faire valider), sortie en fondu de 0,25 s, barre qui suit une touche
  maintenue sans à-coups, défilement à 35 px/s (pause 1 s, fin calée, pause 1 s, fondus
  de 12 px), titre long relevé pour tenir en 5 s, bulle 7 s au plus. Le minuteur vise
  ~64 images/s (tick de Windows de 15,6 ms) : mesurer sur film la régularité et la
  vitesse ; si c'est saccadé, envisager un fil d'animation calé sur `DwmFlush`.
- **« Effets d'animation » désactivés** (Paramètres → Accessibilité → Effets visuels) :
  fondu de 0,15 s sans mouvement, pas de défilement (début, puis fin en fondu), barre
  sans animation.
- **Acrylique** (`--osd-acrylic-spike`, choix de l'utilisateur : essayer le vrai) : pour
  chacune des trois fenêtres (`dwm-layered`, `dwm-plain`, `accent`), noter : flou visible
  ou non, coins, clair et sombre, « Effets de transparence » désactivés, et si un clic
  dessus atteint la fenêtre dessous. Conclure : une voie garde-t-elle le flou **et** le
  clic traversant ? Si oui, proposer (sans l'écrire en entier) comment la bulle
  l'adopterait ; sinon, la bulle garde son fond presque opaque.
- **Raccourcis** (§7) : par défaut `Ctrl+Alt+Shift+Up/Down/Space/Right/Left`. Le journal
  doit dire `5 of 5 shortcuts registered` ; noter tout refus et l'app qui tient déjà la
  combinaison.
- **Répétition** (geste) : Ctrl + Alt + Maj + flèche haut maintenue : un premier pas,
  puis après le délai du clavier (0,5 s par défaut) une répétition à la cadence du
  clavier (~30/s par défaut sous Windows, contre ~12/s sur le Mac : le volume monte vite).
  Noter si la cadence convient à l'utilisateur (sinon, question produit pour le chef de
  projet : plafonner la cadence ?). Relâcher Maj seul arrête la répétition (journal :
  `repeat stopped, a modifier was released`). Windows ne doit pas répéter lui-même
  (`MOD_NOREPEAT`) : chercher `repeated press ignored` dans le journal.

### C2 : app Spotify locale (SMTC et mélangeur)
- **Session** : `--spotify-cli running` ; le journal debug donne
  `spotify app: media session "…"` (id de l'app : `Spotify.exe`, ou celui du Microsoft
  Store). Noter l'id et la version de Spotify.
- **Spotify ouvert sans avoir rien joué depuis son lancement** : y a-t-il une session ?
  (sinon SCVC le voit comme fermé).
- **État** : `state` donne-t-il lecture/pause, titre, artiste et **position** (la
  timeline de SMTC) ? La position avance-t-elle bien pendant la lecture ?
- **Précédent** : après plus de 3 s de lecture, revient-il au début du morceau ? Avant
  3 s, passe-t-il au morceau précédent ? (SCVC prédit « Début du morceau » d'après la
  position : vérifier que la bulle dit juste.)
- **Volume** : c'est le volume de Spotify dans le mélangeur de Windows, distinct du
  curseur de Spotify. `vol +5` puis `vol -5` : relu juste (pas de défaut N − 1 comme sur
  le Mac) ? Le curseur du mélangeur bouge-t-il ? Le curseur interne de Spotify ne doit
  pas bouger. Mesurer les latences.
- **Spotify Connect** (l'app du PC joue sur une Sonos ou une enceinte Cast) : la session
  SMTC décrit-elle l'appareil distant (titre, état) ? Lecture/pause, suivant, précédent
  passent-ils ? Le volume du mélangeur a-t-il un effet sur l'appareil distant
  (probablement aucun) ? Noter précisément : c'est une décision à prendre pour le chef de
  projet (message, ou autre cible). Avec une Sonos, la règle 1 du §1 choisit de toute
  façon la Sonos quand elle joue.
- **Spotify fermé** (fermé par l'utilisateur) : `running` dit `false`, l'app affiche
  « Spotify n'est pas lancé » si elle le visait, et ne relance jamais Spotify.
- **Pas de session audio** dans le mélangeur (rien joué sur ce PC) : l'erreur actuelle
  est « Spotify ne répond pas » (détail dans le journal). Noter si le cas se produit ; un
  message dédié serait une décision produit.

### C3 : Sonos sous Windows
- **Découverte** : `--sonos-cli discover` : enceintes trouvées, en combien de ms.
- **Pare-feu** (décision : aucune règle) : au premier lancement de l'app (debug, puis
  installée), une invite du pare-feu Windows apparaît-elle ? Si oui : texte exact, choix
  fait, effet sur la découverte. Sans invite, les Sonos doivent être trouvées quand même
  (Windows laisse entrer 3 s les réponses à une recherche multicast).
- **Plusieurs cartes réseau** (`ipconfig` : Hyper-V, WSL, VPN…) : la recherche part-elle
  sur la bonne ? Sinon, noter les cartes ; repli possible : `sonos_hosts` dans
  `%APPDATA%\SCVC\config.toml`.
- **Wi-Fi coupé puis rallumé** (geste, comme au B4e) : « Sonos injoignable », puis les
  Sonos reviennent seules.
- Volume, lecture/pause, suivant, précédent sur le groupe, depuis l'app Sonos et en
  Spotify Connect, comme au B3/B4.

### C4 : installeur et icônes
- **Build** : `npx tauri build` passe ; taille de l'installeur.
- **Installation** (gestes) : avertissement SmartScreen (texte exact, « Informations
  complémentaires » → « Exécuter quand même ») ; pas d'invite administrateur ; installé
  dans `%LOCALAPPDATA%\SCVC` ; installeur en français (Windows en français) ; WebView2
  déjà là ou installé par le bootstrapper (silencieux) ; icône de l'app (molette) dans le
  menu Démarrer.
- **Premier lancement** : `%APPDATA%\SCVC\config.toml` avec les raccourcis Windows,
  `logs\scvc.log` ; icône de la zone de notification nette à la mise à l'échelle du PC
  (journal : `tray: follows the Windows mode, N px icon`), glyphe foncé sur barre claire,
  clair sur barre sombre, et bascule en direct quand l'utilisateur change de mode.
- **Menu** : « Réglages… », « Ouvrir le journal » (ouvre le fichier), « Quitter ». Le
  menu Windows avec icônes du §6 viendra après D2 : ne pas le tester.
- **Mémoire** (§2, à comparer aux 14 / 56 / 31 Mo du Mac) : colonne « Mémoire » du
  Gestionnaire des tâches (jeu de travail privé) pour `scvc.exe` et ses processus
  `msedgewebview2.exe`, au repos sans Réglages ouverts, Réglages ouverts, puis 2 min
  après leur fermeture. En PowerShell :
  `Get-Process scvc, msedgewebview2 | Select Name, Id, @{n='MB';e={[int]($_.PrivateMemorySize64/1MB)}}`.
- **Mise à jour** : installer une seconde fois par-dessus : la config est gardée.
- **Désinstallation** (Paramètres → Applications) : l'app, l'entrée de démarrage
  (`HKCU\…\Run\SCVC`, si elle existe) et le dossier `%APPDATA%\SCVC` disparaissent
  (décision de l'utilisateur : toujours supprimer, sauf lors d'une mise à jour).

### Après les points : la journée d'usage réel
C5 (une journée de pilotage au quotidien) viendra ensuite : ne la commence pas, mais
note ce qui gênerait au quotidien.
