# SCVC, jalon C : résultats des tests sur le PC Windows

À remplir par la session de test du PC (`.claude/windows-test-brief.md`), puis à
commiter : le chef de projet le lit sur le Mac. Pour chaque point : résultat (✅ / ❌ /
⚠️), mesure, capture (décrite, fichier dans `build-pc/`), correction et commit.

## Machine
- Windows (édition, version, build) :
- Écrans (définition, mise à l'échelle) :
- Barre des tâches (position, masquage) :
- Cartes réseau (`ipconfig`) :
- Spotify (version, installation classique ou Microsoft Store) :
- Sonos (enceintes, groupes) :

## Build et tests
- `cargo build` :
- `cargo test` (nombre, échecs) :

## C1 : bulle et raccourcis
- Création, polices trouvées :
- Place et taille (100 / 125 / 150 %), écran du curseur :
- Rendu clair, sombre, accent, contraste élevé :
- Non activante, clic traversant, au-dessus du plein écran :
- Animations (entrée, sortie, barre, défilement mesuré) :
- « Effets d'animation » désactivés :
- Acrylique (`dwm-layered`, `dwm-plain`, `accent`) et conclusion :
- Raccourcis enregistrés :
- Répétition (délai, cadence, modificateur relâché, répétition de l'OS) :

## C2 : app Spotify locale
- Session SMTC (id), Spotify ouvert sans lecture :
- État, titre, position :
- Précédent (avant et après 3 s) :
- Volume du mélangeur (relecture, N − 1 ?, latences) :
- Spotify Connect (état, commandes, volume) :
- Spotify fermé :
- Pas de session audio :

## C3 : Sonos
- Découverte (durée) :
- Pare-feu (invite ou non) :
- Plusieurs cartes réseau :
- Wi-Fi coupé puis rallumé :
- Commandes sur le groupe :

## C4 : installeur et icônes
- `npx tauri build` :
- Installation (SmartScreen, emplacement, langue, WebView2) :
- Premier lancement (dossier, config, journal) :
- Icône de la zone de notification (netteté, clair/sombre, bascule) :
- Menu :
- Mémoire (repos, Réglages ouverts, après fermeture) :
- Mise à jour par-dessus :
- Désinstallation :

## Corrections (commits)

## Décisions de l'utilisateur

## Changements de spec proposés

## Gênes pour l'usage quotidien (pour C5)
