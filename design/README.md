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
- `review/` : la page de revue. `python3 -I design/review/build.py DOSSIER` écrit
  `DOSSIER/index.html` avec les SVG intégrés. Elle attend aussi `DOSSIER/img/today_*.jpg`
  (captures de l’OSD actuel, hors dépôt).

## Concepts de logo
1. `touche-molette` : une touche de clavier dont la légende est une molette de volume.
2. `molette` : un potentiomètre vu de dessus, avec sa graduation.
3. `cmd-molette` : le signe ⌘ avec une molette au centre.
4. `molette-fleches` : une molette au-dessus des touches ← ↓ →.

Ni vert Spotify, ni ondes en cercle, ni marque Sonos : l’icône est en gris et aluminium,
sans couleur signature. La couleur vient de l’accent du système (variante « Teinté » de
macOS 26).
