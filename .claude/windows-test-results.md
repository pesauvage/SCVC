# Tinydial, jalon C : résultats des tests sur le PC Windows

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

## Passage de SCVC à Tinydial
- SCVC sur ce PC (installé, `%APPDATA%\SCVC`, `Run\SCVC`) :
- Reprise au premier lancement (ligne du journal, `config.toml`, journaux) :
- Désinstallation de SCVC ensuite (`%LOCALAPPDATA%\SCVC`, `Run\SCVC`,
  `%APPDATA%\Tinydial` intact) :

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

## Tray : menu et icône (parties Windows de D2)
- Icône (netteté, tailles, 0 / 10 / 50 / 100 %, sans volume, triangle, bascule de mode) :
- Menu (lignes, icônes, raccourcis, mode sombre, variantes, clics) :
- Gestes de D2 (1 à 5) :

## Réglages (parties Windows de D3)
- Mise en page (volet, clair et sombre, barre de titre), captures :
- Hauteur (lignes `settings window: …`, mise à l'échelle) :
- Couleur d'accent (et changement) :
- Lecteurs (Spotify lancée / fermée, Sonos coupé puis rallumé) :
- Saisie (Ctrl+Alt, Win+Alt, Win+lettre, Alt seul, conflit, ✕, valeurs par défaut) :
- AZERTY (nom affiché, touche qui déclenche, signes, deux dispositions) :
- Copier-coller :
- Lancement au démarrage (build `target`, version installée : clé, interrupteur,
  Gestionnaire des tâches, reconnexion) :

## Veille, verrouillage, réseau
- Type de veille (`powercfg /a`) :
- Veille et réveil :
- Verrouillage (et changement d'utilisateur) :
- Wi-Fi coupé puis rallumé :

## C4 : installeur et icônes
- `npx tauri build` :
- Installation (SmartScreen, emplacement, langue, WebView2) :
- Premier lancement (dossier, config, journal) :
- Mémoire (repos, Réglages ouverts, après fermeture) :
- Mise à jour par-dessus :
- Désinstallation :

## Langue
- Liste des langues de Windows, ligne `language: …` du journal :
- Textes en français (menu, bulle, erreurs, Réglages) :
- Essai en anglais (fait ou non, édition de Windows) : langue lue, menu, bulle, Réglages,
  installeur ; langue remise en français :

## Corrections (commits)

## Décisions de l'utilisateur

## Changements de spec proposés

## Gênes pour l'usage quotidien (pour C5)
