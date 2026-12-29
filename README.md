<div align="center">

# Brain

**Une app de notes et de brainstorming locale, où l'IA relie tes idées entre elles.**

Éditeur Markdown, liens `[[ ]]`, boards en liste, Kanban ou canvas, diagrammes Mermaid, dessins Excalidraw, agents IA et serveur MCP. Tes notes restent dans une base SQLite sur ta machine.

[![CI](https://github.com/quentinRogeret34/brain/actions/workflows/ci.yml/badge.svg)](https://github.com/quentinRogeret34/brain/actions/workflows/ci.yml)
![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB)
![Rust](https://img.shields.io/badge/Rust-2024-B7410E)
![macOS](https://img.shields.io/badge/macOS-11%2B-111111)
![Linux](https://img.shields.io/badge/Linux-x86__64-111111)

<img src="docs/screenshots/note-diagrammes.png" alt="Une note avec un diagramme Mermaid et un dessin Excalidraw" width="860">

</div>

## Sommaire

- [Fonctionnalités](#fonctionnalités)
- [Captures](#captures)
- [Installation](#installation)
- [Brain et les agents (MCP)](#brain-et-les-agents-mcp)
- [Extension Chrome](#extension-chrome)
- [Développement](#développement)
- [Architecture](#architecture)
- [Données et confidentialité](#données-et-confidentialité)
- [Raccourcis](#raccourcis)

## Fonctionnalités

**Écrire**
- Éditeur Markdown (CodeMirror 6) : titres stylés, commandes `/`, barre de format à la sélection, cases à cocher cliquables.
- Liens `[[Titre]]` avec autocomplétion, création de la note au ⌘ clic, aperçu au survol, rétroliens et mentions non liées.
- Liens web affichés en pastille cliquable, avec le titre et l'icône de la page, et un aperçu (image, description) au survol.
- Note du jour (⌘D) et capture rapide depuis n'importe où (⌘⇧Espace), qui comprend « rappelle-moi demain 9h de... ».
- Historique des versions, notes privées, mode focus avec minuteur.

**Parler**
- Mode vocal mains libres (⌘⇧J) : « prends une note... », « rappelle-moi demain à 9h de... », « qu'est-ce que j'ai noté sur... ? ». Brain range, cherche dans tes notes et ton agenda, et répond à voix haute. Un changement dans une note attend ton « oui ».
- Deux voix au choix : Voxtral, de Mistral, avec ta clé OpenRouter (Mac, Linux et iPhone), ou Whisper et la voix du système, sans rien envoyer (Mac et Linux). Le modèle Whisper se télécharge au premier usage (574 Mo sur Mac, 190 Mo sur Linux).

**Illustrer**
- Images affichées dans la note : colle-les ou glisse-les depuis le Finder. Celles qui se suivent se rangent côte à côte quand leur largeur le permet. Les PDF, sons et vidéos deviennent une pastille (10 Mo maximum par fichier). Tout est copié dans la base et suit la synchronisation, sauf avec un Gist GitHub, qui n'accepte que du texte.
- Diagrammes Mermaid rendus dans la note, aux couleurs du thème : organigramme, séquence, carte mentale, Gantt, classes, états, entités-relations, chronologie, camembert, quadrant, parcours utilisateur.
- Éditeur de diagramme avec aperçu en direct et export SVG / PNG.
- Dessins à main levée Excalidraw, hors ligne, intégrés dans les notes et le canvas.

**Se retrouver**
- Accueil en deux colonnes : ta journée (semaine, réunions et rappels à l'heure, tâches ouvertes, « Préparer demain ») et ta mémoire (notes citées aujourd'hui, notes proches de ce que tu fais, notes à revoir, dernières notes).

**Organiser**
- Modèles de boards et de notes : ingénierie, agents IA, quotidien.
- Boards affichés en liste, Kanban par statut ou canvas libre (sections, sous-boards, guides d'alignement, minimap, export PNG et JSON Canvas).
- Épingles, statuts, vue Tâches qui rassemble les `- [ ]` de toutes les notes, sélection multiple, corbeille avec annulation.
- Recherche ⌘K qui mélange mots-clés et sens, avec actions et filtre par board.

**Relier avec l'IA**
- Embeddings via OpenRouter : notes proches avec les mots en commun, suggestions à lier ou ignorer, exploration de proche en proche, liens proposés en pointillés sur le canvas.
- Chat & Agents (⌘J) : chat sur tes notes avec citations. Tape `@` pour joindre une note ou appeler un agent, le temps d'un message : `@Rédacteur`, `@Recherche` (web), `@Mermaid`, `@Classifieur`, `@Coach`. Les modifications proposées s'appliquent après validation.
- Révision espacée, depuis l'accueil, des notes que tu choisis.

**Connecter**
- Serveur MCP `brain-mcp` : Claude Code, Claude Desktop ou tout agent MCP peut chercher, lire, créer et relier tes notes.
- Client MCP : branche des serveurs externes (GitHub, fichiers, outils maison) et range leurs résultats dans tes notes.
- Agendas en lecture seule : l'app Calendrier de ton Mac ou de ton iPhone (iCloud, Google, Outlook, Exchange), Google Agenda, iCloud, Outlook et tout lien iCal. Tes réunions s'affichent dans l'accueil, avec le lien de la visio et une note par réunion.
- Synchronisation entre machines : dossier local, S3, WebDAV ou Google Drive.

**Personnaliser**
- Thèmes Système, Papier, Graphite et Nuit, ou tes propres couleurs (fond et accent), panneau latéral, onglets, visite guidée.

## Captures

<table>
  <tr>
    <td><img src="docs/screenshots/accueil.png" alt="Accueil avec la journée à gauche et les notes utiles à droite"></td>
    <td><img src="docs/screenshots/canvas.png" alt="Canvas d'un board avec sections, diagramme et dessin"></td>
  </tr>
  <tr>
    <td align="center">Accueil : ta journée et ta mémoire</td>
    <td align="center">Canvas : sections, sous-board, diagramme, dessin</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/panneau-lateral.png" alt="Note avec le panneau latéral des notes proches"></td>
    <td><img src="docs/screenshots/kanban.png" alt="Vue Kanban d'un board"></td>
  </tr>
  <tr>
    <td align="center">Panneau latéral : propriétés et notes proches</td>
    <td align="center">Kanban par statut</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/dessin.png" alt="Éditeur Excalidraw plein écran"></td>
    <td><img src="docs/screenshots/theme-nuit.png" alt="Thème Nuit"></td>
  </tr>
  <tr>
    <td align="center">Dessin Excalidraw</td>
    <td align="center">Thème Nuit</td>
  </tr>
</table>

## Installation

### Mac

Télécharge le `.dmg` de la dernière [release](https://github.com/quentinRogeret34/brain/releases) (Mac Apple Silicon), puis glisse Brain dans Applications.

L'app est signée ad-hoc mais pas notarisée par Apple. Au premier lancement, macOS la bloque : Réglages Système > Confidentialité et sécurité > Ouvrir quand même, ou lance une fois :

```sh
xattr -cr /Applications/Brain.app
```

### Linux (x86_64)

Télécharge [l'AppImage](https://github.com/quentinRogeret34/brain/releases/latest/download/Brain-linux-x86_64.AppImage), puis :

```sh
chmod +x Brain-linux-x86_64.AppImage && ./Brain-linux-x86_64.AppImage
```

Sur Debian ou Ubuntu, il y a aussi un [paquet `.deb`](https://github.com/quentinRogeret34/brain/releases/latest/download/Brain-linux-amd64.deb). Les secrets passent par Secret Service (GNOME Keyring, KWallet).

### Ensuite

Sur Mac et avec l'AppImage, les versions suivantes s'installent depuis l'app : Brain propose la mise à jour au lancement (ou Réglages > Mises à jour).

Pour les liens IA et les agents, ajoute ta clé [OpenRouter](https://openrouter.ai/keys) dans Réglages (⌘,). Elle est stockée dans le trousseau du système.

## Brain et les agents (MCP)

### Brain comme serveur MCP

Le binaire `brain-mcp` est livré dans l'app (`Brain.app/Contents/MacOS/brain-mcp`). Réglages > Intégrations affiche la commande exacte à copier pour chaque agent. Pour Claude Code :

```sh
claude mcp add -s user brain -- /Applications/Brain.app/Contents/MacOS/brain-mcp
```

Pour Claude Desktop, dans `claude_desktop_config.json` :

```json
{
  "mcpServers": {
    "brain": { "command": "/Applications/Brain.app/Contents/MacOS/brain-mcp" }
  }
}
```

Outils exposés : `search_notes`, `list_notes`, `read_note`, `create_note`, `update_note`, `add_attachment`, `read_attachment`, `append_to_daily`, `list_boards`, `create_board`, `link_notes`, `get_backlinks`, `related_notes`, `list_tasks`, `list_reminders`, `add_reminder`, `complete_reminder`, `snooze_reminder`, `prepare_tomorrow`.

Le serveur lit la même base que l'app (variable `BRAIN_DB` pour en utiliser une autre). L'app se met à jour toute seule quand un agent écrit, sans écraser la note en cours d'édition. Les notes privées ne sont jamais exposées.

`add_attachment` copie une image, un PDF, un son ou une vidéo dans une note, depuis une adresse web, un fichier de la machine ou du base64. `read_attachment` le rend à l'agent dans son format d'origine (3 Mo maximum).

### Brain comme client MCP

« Connecteurs », en bas de la barre latérale : ajoute un serveur en commande locale (`npx`, `uvx`, `docker`...) ou en HTTP (Streamable HTTP). Les jetons et variables d'environnement vont dans le trousseau. Choisis un outil, remplis le formulaire généré depuis son schéma, puis crée une note avec le résultat ou insère-le dans la note ouverte.

## Extension Chrome

Sur Mac, l'extension enregistre la page ouverte dans Brain, même quand l'app est fermée.

1. Dans Chrome, ouvre `chrome://extensions`, active le mode développeur, clique sur « Charger l'extension non empaquetée » et choisis le dossier `extension/` de ce dépôt.
2. Dans Brain, ouvre Réglages > Intégrations et clique sur « Connecter Chrome ».

L'icône de Brain, ou ⌥⇧B, ouvre une fenêtre avec le titre, le board, un commentaire et la case « Privée ». La page devient une note : adresse, commentaire, texte sélectionné, puis texte de l'article en Markdown (titres, listes, code et tableaux, sans les menus, les images ni les adresses des liens), coupé vers 20 000 caractères. Une adresse déjà enregistrée n'est pas ajoutée deux fois. Dans la note, « Résumer » ajoute un résumé IA avec le moteur de chat des réglages. D'un PDF ou d'une page interne de Chrome, seuls le titre, l'adresse et le commentaire sont gardés.

## Développement

Prérequis : Rust stable (édition 2024), CMake et Clang (pour whisper.cpp), sous Linux `libasound2-dev`, et, seulement pour reconstruire les bundles JavaScript, Node 20+.

```sh
cargo run -p brain-app          # lance l'app
cargo build -p brain-mcp        # compile le serveur MCP (à côté de l'app en dev)
cargo test --workspace          # tests du core, du serveur et du client MCP
cargo clippy --workspace --all-targets
```

Le front est en JavaScript sans framework, servi tel quel par Tauri. L'éditeur, Mermaid et Excalidraw sont empaquetés dans `crates/app/ui/vendor/` et versionnés, donc `cargo run` n'a pas besoin de Node. Après une modification de `crates/app/web/` :

```sh
cd crates/app/web
npm install
npm run build                   # editor.js, mermaid.js, excalidraw/
```

Compiler et publier depuis un Mac Apple Silicon :

```sh
make build                      # .dmg et archive de mise à jour signés, dans target/dist/
make deploy                     # make build, puis tag et release GitHub
```

- Prérequis : `gh` connecté, `jq`, Node, la clé de signature `~/.tauri/brain-updater.key` et `~/.tauri/brain-google.env`, qui contient `BRAIN_GOOGLE_CLIENT_ID=...` et `BRAIN_GOOGLE_CLIENT_SECRET=...`.
- Avant `make deploy` : change la version dans `Cargo.toml` et `crates/app/tauri.conf.json`, ajoute sa section dans `CHANGELOG.md`, puis commite et pousse sur `main`. La CI doit réussir.
- Les fichiers Linux viennent du workflow `release.yml`, lancé par le tag. Le script l'arrête ensuite et publie lui-même.

Pousser le tag à la main (`git tag v0.1.0 && git push origin v0.1.0`) laisse GitHub tout construire et publier.

## Architecture

```
crates/
  core/   bibliothèque partagée
    store/       base SQLite : schéma et migrations, puis un fichier par sujet
                 (notes, boards, recherche, embeddings, révisions, fusion...)
    agent/       chat : outils proposés au modèle, boucle de tours, streaming, citations
    sync/        un fichier par stockage (Gist, S3, WebDAV, Google Drive, dossier)
    connectors/  un fichier par service (GitHub, GitLab, Notion, Linear...)
    calendar/    agendas : liens iCal, Google, iCloud
  app/    app Tauri 2
    src/  commands/ (commandes appelées par le front), chat/ (moteurs du chat), rappels,
          client MCP, mode vocal (micro, Whisper ou Voxtral, réponses parlées), EventKit
    ui/   front sans étape de build
      js/   modules ES, un dossier par partie : core, shell, boards, feed, note, home,
            reminders, calendar, chat, connectors, sync, diagrams, canvas, voice ; main.js lance tout
      css/  tokens.css et un fichier par partie, dans l'ordre d'index.html
    web/  sources des bundles (CodeMirror, Mermaid, Excalidraw), build esbuild, lint et tests
  mcp/    binaire brain-mcp : serveur MCP stdio (JSON-RPC, sans SDK) et pont de l'extension Chrome
extension/ extension Chrome (Manifest V3, sans build ; vendor/ contient Readability et Turndown)
docs/     captures du README
DESIGN.md design system : tokens, composants, thèmes
```

Dans le front, une partie n'importe pas l'autre pour l'ouvrir ou la redessiner :

- `core/notes.js` charge les notes et prévient avec `onNotesChanged`. La barre latérale, les listes et l'éditeur se redessinent d'eux-mêmes. `reminders/state.js` fait pareil pour les rappels.
- `core/routes.js` ouvre les pages et les panneaux (`openNote`, `go`, `openSettings`...).
- Un test refuse une boucle d'imports entre deux dossiers.

Le design system est décrit dans [DESIGN.md](DESIGN.md). L'étude concurrentielle qui a guidé les choix d'interface est dans [docs/reports/](docs/reports/).

## Données et confidentialité

- Base : `~/Library/Application Support/app.brain.notes/brain.db` (SQLite en mode WAL). Les migrations s'appliquent au lancement.
- Clé OpenRouter, jetons MCP et identifiants de synchronisation : trousseau macOS, jamais dans la base ni dans le dépôt.
- Une note marquée privée n'est envoyée ni aux modèles (embeddings, chat, agents) ni aux agents MCP.
- En mode vocal avec Whisper, le son ne quitte pas la machine. Avec Voxtral, tes phrases et les réponses passent par OpenRouter et Mistral, chez des fournisseurs qui ne les conservent pas. Dans les deux cas, le texte d'une question part vers le modèle de chat choisi, comme dans Chat & Agents.
- Agendas : Brain les lit sans jamais les modifier et garde une copie locale, qui n'est pas synchronisée. Les réunions sont données au modèle de chat quand tu lui parles à voix haute, quand tu passes par un CLI local ou quand il les demande.
- Extension Chrome : elle ne lit une page que lorsque tu cliques dessus, et la donne à Brain sur ta machine. Le texte suit ensuite les règles de toute note : il est synchronisé, et part vers OpenRouter pour l'indexation si une clé est réglée, sauf si la note est privée.
- Liens web : Brain charge la page d'un lien écrit dans une note pour afficher son titre et son image. Le site voit donc une visite venant de ta machine. Rien n'est chargé pour une note privée ni pour une adresse du réseau local. Une image en `![nom](https://...)` est chargée de la même façon, à chaque ouverture de la note.
- Sans clé OpenRouter, tout fonctionne sauf les suggestions IA, la recherche par le sens et les agents.

## Raccourcis

| Raccourci | Action |
| --- | --- |
| ⌘K | Rechercher, lancer une action |
| ⌘J | Chat & Agents |
| ⌘⇧J | Mode vocal |
| ⌘N | Nouvelle note |
| ⌘D | Note du jour |
| ⌘⇧Espace | Capture rapide (partout dans macOS) |
| ⌘⇧I | Panneau de la note |
| ⌃⌘S | Barre latérale |
| ⌘⇧F | Mode focus |
| ⌘W | Fermer l'onglet |
| ⌘, | Réglages |
| ⌘ clic | Ouvrir une note dans un nouvel onglet |
| ⌥ clic, ⇧ clic | Sélectionner des notes |
| `/` | Insérer un bloc, un diagramme ou un dessin |
| `[[` | Lier une note |

Projet personnel, tous droits réservés.
