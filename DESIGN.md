# Brain - design system

Inspired by two references: a calm feed of notes on a warm canvas (sidebar + floating rounded panel), and a focused editor with a dark AI helper and a guided tour. Accent is a deep green-teal ("sapin") instead of orange; cyan is reserved for AI signals.

Usage rules (spacing, type, motion, layout) taken from the competitor study live in the Obsidian note "Brain - règles UI" (vault `01 - PROJETS/NOTES`). Tokens live in `crates/app/ui/css/tokens.css`, components in one file per part of the app next to it (`controls.css`, `feed.css`, `chat.css`...), linked in order from `index.html`. Light and dark themes follow `prefers-color-scheme`. Never hardcode a color, size or radius in a component: use a token.

## Tokens

- Surfaces: `--canvas` (window, sidebar), `--surface` (main panel, dialogs), `--surface-sunken` (chips, selects, crumbs), `--surface-hover`, `--surface-active` (selected nav item).
- Text: `--text` (titles), `--text-body` (long text), `--text-secondary` (meta), `--text-muted` (placeholders, counts). All pass 4.5:1 on their surfaces.
- Accent: `--accent` / `--accent-hover` for the single primary action of a view, `--on-accent` for its label, `--accent-soft` / `--accent-ink` for selection and tinted states.
- AI: `--ai` only for things the AI detected (dots indicator, signal badge, AI popover icon, tour highlight).
- Inverse: `--inverse-*` for dark floating helpers (AI popover, tour), in both themes.
- Type: `--font-serif` (Newsreader) for page titles, note titles, dialog titles and the brand; `--font-sans` (Inter) for everything else. Scale `--text-xs` 12 to `--text-3xl` 40.
- Code blocks (notes and chat): `--font-code`, Geist Mono Highlight, a font that colours code by itself, with `--code-palette` following the theme. `[data-code-font="system"]` on `<html>` (Réglages > Apparence) brings back `--font-mono`. Inline code, text fields and everything else keep `--font-mono`: the font guesses badly on lone words, and WebKit freezes on a long text that is not split by line.
- Space: 4 px grid, `--space-1` to `--space-16` (2 px only between list rows). Control heights: `--control-sm` 32 (nav, menus, icon buttons), `--control-md` 34 (buttons, selects), `--control-lg` 40 (palette search); 44 px minimum on coarse pointers.
- Radius: `--radius-xs` 4 (checkboxes, highlights), `--radius-sm` 6 (chips, kbd), `--radius-md` 8 (buttons, inputs, list items), `--radius-lg` 12 (entries, popovers), `--radius-xl` 16 (panel, dialogs), `--radius-pill` (nav items, floating bars).
- Icons: `--icon-sm` 14 (menus, small controls), `--icon-md` 16 (interface), `--icon-lg` 18 (palette). Lucide stroke 1.75.
- Layout: `--sidebar-width` 248, `--inspector-width` 320, `--reading-width` 700 (680-720 px measure). On desktop, `--page-stretch` (0 to 1, set by the "Largeur des pages" slider) widens notes and lists from there to the whole panel.
- Elevation: one per element, shadow only: `--shadow-xs` (segmented/cards), `--shadow-panel`, `--shadow-float` (floating bars), `--shadow-pop` (menus, popovers, dialogs, toasts). Backdrop: `--backdrop`.
- Motion: `--ease-out`, `--dur-fast` 100 ms for hovers, `--dur` 150 ms for menus and popovers, `--dur-slow` 300 ms for dialogs and panels. No bounce. Disabled under `prefers-reduced-motion`.
- Note body: `--text-note` 16 px, line height 1.7, tracking -0.011em.

## Components

- `.btn` + `.btn-primary` | `.btn-secondary` | `.btn-danger` | `.btn-inverse`.
- `.icon-btn` (32 px), `.icon-btn-sm` (24), `.icon-btn-lg` (40, round). `.is-active` for toggled tools.
- Two-step destructive buttons: `armable()` in `js/core/dom.js` swaps the content for "Confirmer" with `.is-armed` for 3 s. No native `confirm()`.
- `.chip` (board label), `.chip-quiet` (Beta badge), `.kbd`, `.input`, `.select`.
- Sidebar: `.brand`, `.nav-item` (pill, `.is-active`), `.section-head`, `.nav-list`, `.board-row` and `.tree-note` form the board tree, indented by `--depth`, unfolded with `.tree-toggle`, with a folder icon on boards, a page icon on notes and one vertical line per level. Only one row is highlighted: the open page, or the folded board that hides it; the boards above it are `.is-on-path`, with an accent icon. The note bar repeats the path when boards are nested: `.crumb-path` lists the parent boards as links before the `.crumb-board` button, and hides when the bar is narrow. `.board-add` (new board) sits on the "Sans board" row, not on a line of its own. On boards, the count swaps for a "..." button on hover, and a right click opens the same menu: new note, add a sub-board, rename, move, delete. `.sidebar-toggle` folds the sidebar to an 84 px column of icons.
- Feed: `.page-head` + serif `.page-title`, `.entry` (title, `.entry-meta` with dots and chip, 1-line `.entry-body` without the repeated title and with web links as `.mention-chip`, `.feed-display` button for the sort menu, which also holds the views on phones, `.feed-filters` of `.filter-pill` with counts on phones, hover `.entry-actions`), `.empty-state`.
- Home (`home.js`): the title is today's date. `.home-columns` puts the day on the left (`.week`, then `.day-row` around the `.day-now` line, then the open tasks in `.day-tasks`) and the memory on the right (`.passage` cards under "Utile aujourd'hui", then compact `.memory-row`). Each passage says why it is there in `.passage-reason`; only `.is-near` uses `--ai`. Everything stacks when the pane is under 860 px, and phones fold the end of the day under `.day-unfold`. The whole list of notes is its own view, "Toutes les notes".
- Editor: `.note-bar` (back, board crumb picker, title, word count, tools; rare actions live in the "..." menu, and the bar is a container that drops its least useful parts when narrow), `.note-doc` (700 px reading column, serif autosized title, body with contextual Bear-style Markdown hiding and Focus mode dimming/typewriter scrolling), `.ai-dots` indicator.
- Floating layers: `.menu` (light), `.popover-inverse` (dark, with arrow via `--arrow-x` / `--arrow-y`), `.tour` (progress segments, Passer / Suivant), `.palette` (⌘K), `.dialog`, `.toast` (light: round `.toast-icon`, title, optional `.toast-detail` and action, e.g. Annuler; a new one replaces the last unless that one has an action, and phones show one at a time).

- Status: `.status-dot` / `.status-chip` / `.status-pill` (tools of the note bar, only once a status is set; the "..." menu and the inspector set it), colour from `[data-status]` (`active` accent, `on_hold` `--warning`, `done` muted, `dropped` dashed).
- `.segmented` (Liste / Kanban / Canvas), `.check-label`, `.kanban` + `.kanban-col` + `.kanban-card`, `.tasks` + `.task-row`.
- `.bulkbar` and `.focus-chip`: dark pills at the bottom of the panel.
- `.tabs` + `.tab`, `.inspector` (320 px right panel: properties, AI suggestions, links), `.suggestion` rows with shared terms.
- Templates: `.board-dialog` (name, then a `.template-grid` of `.template-card` radios) creates a board with its first notes; `.note-templates` lists note templates by group (engineering, AI agents, daily life) under the editor for as long as the note is empty.
- `.explore` dialog with a breadcrumb trail, `.theme-picker` with swatches, `.theme-colors` below it for the custom theme.
- Canvas (`canvas.js`): `.canvas-viewport` (adaptive dotted grid from `--grid` and `--grid-alpha`, semantic zoom `.is-zoom-far` / `.is-zoom-micro`), `.canvas-node.is-note|is-board|is-section` (hover connection anchors), `.canvas-links` (cubic Bezier paths from card borders: wiki links in accent, manual links in `--border-strong`, AI suggestions dashed `--ai`), `.canvas-guide`, `.canvas-zoom`, `.canvas-minimap`.

- Agents in the chat: no agent bar. `@` lists the agents, then the notes, in `.chat-mention-pop`; the name (`.chat-agent`, `--ai`) stays in the message and calls the agent for that message only. Without a name, the chat answers.
- Notes named in the chat: `.chat-note` in messages (page icon, or lock when private; `.is-missing`, dashed with a plus, when no note has that title). While writing, `.chat-input-overlay` draws the same chips over the text field with a check mark, and leaves the brackets on what was not found.
- Tables: `.cm-block-table`, rendered in the editor and filled in place: a click edits a cell, Tab and Enter move to the next one and add a row at the end, Escape leaves. "Modifier en Markdown", above the table on hover or while editing, shows the source, as does moving the cursor in with the arrows.
- Images and files: `.cm-image` shows `![name](attachment:id)` and web images in the note, at most 560 px high; a click opens it in `.diagram-viewer`, whose "Modifier" selects the Markdown, as does an ⌥ click. The image stays under its Markdown while it is edited. Two images or more with only blank lines between them make a `.cm-gallery`: narrow ones sit side by side, a wide one takes its own row, and a text between two images keeps them apart. Other files (PDF, sound, video) are a `.mention-chip` that saves a copy. `.cm-image-missing` replaces an image that did not load. In a private note, a web image stays a link chip.
- Diagrams and drawings: `.cm-block` (rendered ```mermaid / ```drawing block in the editor, tools on hover), `.diagram-dialog` (code + live preview), `.diagram-viewer` (a tap on a diagram on phones, a click on an image everywhere: full screen on phones, a window over the app elsewhere, with pinch, drag, double tap and zoom buttons; the tools of a diagram move there), `.drawing-dialog` (full-screen Excalidraw), `.canvas-node.is-drawing` and `.canvas-node-visual`. Mermaid colours come from the tokens (`initMermaid` in `diagrams.js`); drawings are inverted in dark themes like Excalidraw does.
- Touch gestures (`entry-gestures.js`): left removes (`.swipe-action.is-trash`), right keeps (`.is-pin`), a long press opens the "..." menu. Every gesture also has a button; the first 24 px of the screen belong to the drawer and to "back".
- Dictation: `.voice-meter` (`createMeter()` in `voice.js`) shows the level as a moving `.voice-wave`, with `.voice-time` while a note is dictated.
- Voice button: `.voice-fab`, round, at the bottom right of every list. It opens the dictation on iPhone and the voice mode on Mac and Linux, and hides in notes, on the canvas and while the chat is open.
- Voice mode: `.voice-mode` dialog (Mac and Linux), `.voice-orb` in accent while listening and in `--ai` while Brain thinks or talks, `.vm-log` of `.vm-turn` lines.
- MCP: `.mcp-snippet` (copyable command), `.connectors` dialog with `.mcp-tool` rows and `.mcp-runner`.

## Themes

`:root[data-theme="papier|graphite|nuit"]` in `tokens.css` overrides the system palette; "Système" removes the attribute. Each theme only redefines tokens, never component rules.

"Personnalisé" takes two colours, background and accent. `customTokens` in `js/shell/custom-theme.js` derives the colour tokens from them, moves any that would fall under 4.5:1, and `paintTheme` sets them on `<html>`, over the built-in theme of the same brightness (`graphite` or `nuit`). They are plain hex values because Mermaid reads them.

## Rules

- One primary (accent) action per view: "Nouvelle note" in the header.
- Icons are Lucide-style strokes (1.75) from the SVG sprite in `index.html`; no emoji or glyph icons.
- Copy is French, short, and names the action ("Mettre à la corbeille", "Lier", "Retirer").
- Focus is always visible (`:focus-visible` uses `--accent`); selection, caret and scrollbars are themed.
- Automated lint: `cd crates/app/web && npm run check:ui` checks for hardcoded colors, shadows, font sizes, and forbidden weight 700.
