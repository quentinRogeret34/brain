# Changelog

## 0.2.1 - 2026-12-21

- **Mises à jour in-app** : Brain vérifie les nouvelles versions au lancement et propose de les installer puis redémarre, sans repasser par le `.dmg` (Réglages > Mises à jour pour vérifier à la main). Paquets signés par l'updater Tauri.
- **Correctif « Brain est endommagé »** : l'app est désormais signée ad-hoc ; macOS propose « Ouvrir quand même » au premier lancement au lieu de refuser l'app.

## 0.2.0 - 2026-12-20

Connecteurs 1-clic, mentions `@` en pastilles et CLIs IA locaux.

- **CLIs IA locaux dans le Chat (sans clé API)** : détection et streaming natif pour Claude Code (`claude`), Antigravity (`agy`), Gemini CLI (`gemini`) et Codex CLI (`codex`), avec mode Auto priorisant les CLIs installés et sélecteur rapide avec logos de marque.
- **Catalogue de connecteurs « 1-clic »** : 8 connecteurs natifs avec logos de marque (GitHub avec détection auto `gh`, GitLab, Git Local hors ligne, Google Drive, Notion, Linear, Jira, Fichiers & Médias locaux) + 6 presets MCP 1-clic (Figma, Slack, Sentry, PostgreSQL, Playwright, Brave Search), secrets stockés exclusivement dans le trousseau système.
- **Explorateur & Mentions `@` unifiées** : autocomplétion `@` dans l'éditeur Markdown (`@commit:`, `@branch:`, `@repo:`, `@pr:`, `@issue:`, `@doc:`, `@image:`) et le Chat IA.
- **Pastilles de mentions adaptées par connecteur** : rendu inline cliquable dans CodeMirror et le Chat avec logo de marque, badge monospace pour SHA / PR / clés ticket (`ENG-42`, `BRAIN-108`), aperçu miniature pour les images et édition du Markdown brut via `⌥Clic` ou au clavier.
- **Correctifs UI** : ouverture automatique vers le haut des menus déroulants proches du bas de fenêtre (sélecteur de moteur Chat) et nettoyage de l'état vide du Chat.

## 0.1.0 - 2026-12-20

Première version.

- Notes Markdown avec éditeur CodeMirror : commandes `/`, barre de format, cases à cocher, liens `[[ ]]`, rétroliens, mentions non liées, aperçu au survol.
- Note du jour, capture rapide globale (⌘⇧Espace), historique des versions, notes privées, révision espacée.
- Boards en liste, Kanban et canvas (sections, sous-boards, guides, minimap, export PNG et JSON Canvas), épingles, statuts, vue Tâches, sélection multiple, corbeille.
- Recherche hybride ⌘K (FTS5 + embeddings OpenRouter), notes proches avec raisons, suggestions à lier ou ignorer, exploration.
- Diagrammes Mermaid (11 modèles, éditeur à aperçu, export SVG / PNG) et dessins Excalidraw hors ligne.
- Chat & Agents (⌘J) : chat sur les notes, rédacteur, recherche web, Mermaid, classifieur, coach cognitif.
- Serveur MCP `brain-mcp` (12 outils) et client MCP (stdio et Streamable HTTP).
- Synchronisation : dossier local, S3, WebDAV, Google Drive.
- Thèmes Système, Papier, Graphite, Nuit ; panneau latéral, onglets, mode focus, visite guidée.
