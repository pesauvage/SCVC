# Design (jalon D, tâche D1)

Propositions à valider : logo, icône du tray, et la page de revue qui montre aussi
l’OSD, le menu et la fenêtre Réglages.

## Contenu
- `gen_icons.py` : génère tous les SVG ci-dessous (stdlib, `python3 -I design/gen_icons.py`
  depuis la racine du dépôt). La géométrie est dans le script : le modifier puis relancer.
- `logo/` : icône de l’app, 4 concepts, canevas de 1024 px.
  - `logo-N-…-macos-light.svg`, `-macos-dark.svg` : squircle macOS (apparences claire et
    sombre) ;
  - `logo-N-…-windows.svg` : Windows, sans plaque (l’objet sert de silhouette).
- `tray/` : glyphes monochromes sur une grille de 16, en noir (image « template » macOS ;
  recolorés en foncé et en clair pour Windows).
  - `tray-Na.svg` contour, `tray-Nb.svg` plein ;
  - `-p1` : pastille d’erreur monochrome, `-p2` : pastille orange.
- `review/` : les pages de revue, des fichiers HTML locaux qui marchent sans réseau.
  - `iter3.html` : itération en cours (3), les options retenues à leurs valeurs et ce
    qui reste à trancher. Les bulles macOS y sont dessinées par une simulation du verre
    Liquid Glass en canvas. L’itération 2 est dans l’historique git (commit `2b443d7`).
  - `iter1.html` : itération 1, toutes les options.
  - `python3 -I design/review/build.py [DOSSIER] [CAPTURES]` écrit `index.html`
    (itération en cours) et `iter1.html` dans `DOSSIER` (par défaut `design/review/out/`, ignoré
    par git), avec les SVG intégrés. `CAPTURES` contient `today_*.jpg` (captures de
    l’OSD actuel, hors dépôt), copiées dans `DOSSIER/img/`.

## Concepts de logo
Retenus à l’itération 1 : **Logo-2** (`molette`) et l’icône de tray **Tray-2b**
(`tray-2b.svg`, pastille `tray-2b-p1.svg`).

1. `touche-molette` : une touche de clavier dont la légende est une molette de volume.
2. `molette` : un potentiomètre vu de dessus, avec sa graduation.
3. `cmd-molette` : le signe ⌘ avec une molette au centre.
4. `molette-fleches` : une molette au-dessus des touches ← ↓ →.

Ni vert Spotify, ni ondes en cercle, ni marque Sonos : l’icône est en gris et aluminium,
sans couleur signature. La couleur vient de l’accent du système (variante « Teinté » de
macOS 26).
