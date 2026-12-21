# Inkdrop, Bear, Craft - features and design systems (state as of Dec 2026)

Research date: 2026-12-20. ~17 tool calls; primary sources preferred (official blogs, docs, forum). Items not verified in this session are moved to "Gaps" and marked "background knowledge, unverified".

## Inkdrop - features (capture, editing, organisation, links, search, AI, sync, platforms, API, pricing)

### Takeaway
Inkdrop v6 (announced 2026-08-05) is a full rewrite: CodeMirror 6 editor, SQLite local storage, BYOK opt-in AI with "Next Edit Suggestions", built-in MCP server for agents, 3-way merge sync, E2E encrypted sync with optional self-hosted CouchDB. Single paid plan ~$99.80/yr. It is the closest "developer, local-first, markdown" analogue to Brain, without semantic linking.

### Cited Findings
- **Release**: "What's new in v6" forum post dated 2026-08-05; later v6.1.x focused on editor performance, new themes (Gruvbox, Catppuccin), Linux keyring fix; MCP server reached v1.5.0 with notebook create/update tools (v6.1.4) - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570); [v6.1.4](https://forum.inkdrop.app/t/inkdrop-desktop-v6-1-4/5594); [v6.1.0](https://forum.inkdrop.app/t/inkdrop-desktop-v6-1-0-better-editing-experience/5579)
- **Editor**: rebuilt on CodeMirror 6 (replacing the Atom-era base from v1); floating toolbar shown only on text selection; slash commands on empty line (`/` -> blockquotes, headings, alerts...); autocompletion for code-fence languages and `:emoji:`; GitHub Alerts styling; `[[` note-link search with "create missing note" from the menu; `<mark>` highlight; paste-link formats with background title fetch; Marp-style image size specifiers (`width:200px`, Auto/Small/Half/Full); multi-cursor, rectangular selection, code-block copy button, native spellcheck; Vim plugin - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570)
- **Preview**: separate Markdown preview with find-in-preview, code blocks with language icons/line numbers, GitHub line-range URL -> highlighted snippet embed (OAuth for private repos), Mermaid with zoom/pan/fullscreen themed via CSS variables, double-click image viewer - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570)
- **AI (opt-in, BYOK)**: keys stored in OS credential storage; "nothing leaves the machine unless you configure a provider"; inline assistant presets (proofread, summarize, create Mermaid diagram, convert to Markdown table, custom prompts) applied in place; "Next Edit Suggestions" predicting next edit, using linked notes and backlinks as read-only context; modes Automatic / Manual (default, Alt+\) / Disabled - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570); [v6 canary.16 AI integrations](https://forum.inkdrop.app/t/inkdrop-desktop-v6-0-0-canary-16-ai-integrations/5542)
- **MCP**: built-in MCP server lets agents (Claude Code, Codex) read/write notes; Preferences -> Integrations -> MCP Server generates config; "Copy Note/Notebook/Tag ID" in context menu; agent templates via blockquotes with `!`-prefixed headings (`> # !Instructions`) stripped from created notes; companion "Inkdrop Skills" incl. `/fill-out-template` - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570); FAQ also mentions MCP server - [FAQ](https://docs.inkdrop.app/faq)
- **Storage**: new SQLite adapter replaces PouchDB's LevelDB (passes PouchDB integration tests); enables ARM64 Windows/Linux, Flatpak, AppImage; DB access reported 13x faster (IPC bridge 1,326 ms vs 18,761 ms with `@electron/remote`) - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570); [AlternativeTo](https://alternativeto.net/news/2026/8/inkdrop-v6-rebuilds-its-editor-preview-and-storage-engine/)
- **Sync**: conflicting edits are 3-way merged (body) and title/notebook/status/tags merged without loss, instead of creating `[conflicted]` notes; backup only for overlapping same-line edits; parallel attachment upload via signed URLs - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570)
- **Encryption / self-host / offline**: "End-to-end encrypted sync works out of the box" - [Pricing](https://inkdrop.app/pricing); can sync with any CouchDB-compatible server, docs explain self-hosted sync server; offline usage via a Preferences setting - [FAQ](https://docs.inkdrop.app/faq)
- **Platforms**: macOS, Windows, Linux, iOS, Android - [Pricing](https://inkdrop.app/pricing); mobile requires iOS 17.5+ / Android 14+ - [FAQ](https://docs.inkdrop.app/faq)
- **Pricing**: single Basic plan, $9.98/month or $99.80/year ($8.31/mo); 7-day trial; cloud sync, unlimited notes, 30 GB storage; no free plan listed - [Pricing](https://inkdrop.app/pricing)
- **Capture**: Web Clipper browser extension (Chrome/Firefox) clips pages as Markdown, v0.2.4 updated 2025-03-03; requires the local Inkdrop HTTP server - [Firefox add-on](https://addons.mozilla.org/en-US/firefox/addon/inkdrop-web-clipper); [Web Clipper plugin page](https://my.inkdrop.app/plugins/web-clipper); preferences UI for local HTTP server added in 5.11.8 (Feb 2026) - search summary of [version history](https://github.com/inkdropapp/version-history)
- **Login**: Turnstile requirement at login in 5.11.9 (June 2026) - search summary of [version history](https://github.com/inkdropapp/version-history) (not fetched directly)

### Inferences
- Inkdrop validates three Brain bets: local DB (SQLite) + sync, BYOK AI with keys in OS keychain, MCP server as a first-class integration.
- Its AI uses explicit links/backlinks as context; it does not auto-link by embeddings - Brain's differentiator holds.
- 3-way merge sync is a strong reference for Brain's local-first conflict handling.

### Gaps
- E2E encryption algorithm / key-derivation not documented on pricing/FAQ pages.
- Notebooks (nested), tags, statuses (None/Active/On hold/Completed/Dropped) and full-text search operators: background knowledge, unverified in this session (status merge in sync is confirmed by the v6 post).
- Import/export formats (Markdown, HTML, PDF, Evernote ENEX import) not confirmed in this session.
- No OCR found; no semantic search found.
- Exact v6 release date: only the announcement post date (2026-08-05) found.

## Inkdrop - design system (theming, CSS variables, components, layout)

### Takeaway
Inkdrop has the best-documented theming of the three: one theme package = `ui.css` + `syntax.css` + `preview.css`, each in a CSS `@layer`, overriding semantic CSS variables, with a generated `palette.json` and a local dev-server to browse tokens. UI originally derived from Semantic UI, now driven by CSS variables.

### Cited Findings
- Theme package: `package.json` with `"theme": true`, `themeAppearance` (light/dark), `styleSheets`; `ui.css` (sidebar, note list, drop-downs, toolbar), `syntax.css` (editor + highlighting), `preview.css` (rendered Markdown) - [Create a theme](https://developers.inkdrop.app/guides/create-a-theme)
- Variable examples: `--primary-color`, `--page-background`, `--text-color`, `--sidebar-background`, `--note-list-bar-background`, `--editor-background`, `--editor-caret-color`, `--editor-selection-background`, `--syntax-keyword-color`, `--syntax-comment-font-style`, `--md-*`, `--mde-preview-link-color`, `--mde-preview-heading-color`, `--mermaid-node-background-color`, `--mermaid-line-color`; built-in `--hsl-*` colour ramps - [Create a theme](https://developers.inkdrop.app/guides/create-a-theme)
- Cascade layers: `theme.ui`, `theme.syntax`, `theme.preview`; defaults in sub-layers (`theme.ui.base`, `theme.ui.components`...) so themes win without specificity hacks - [Create a theme](https://developers.inkdrop.app/guides/create-a-theme)
- `palette.json` = snapshot of resolved variables used for theme preview cards before install (and "in the future" by the mobile app); generated at `ipm publish`; tooling `@inkdropapp/ipm-cli`, `@inkdropapp/theme-dev-helpers`, `npx dev-server` (localhost:5173) to browse variables, colour tokens and component previews - [Create a theme](https://developers.inkdrop.app/guides/create-a-theme); [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570)
- Breaking change in v6: old split `"ui" | "syntax" | "preview"` packages no longer recognised - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570)
- Official themes: Kanagawa (Wave/Dragon/Lotus), Solarized (Light/Dark), Nord (Dark/Light); later Gruvbox, Catppuccin; default syntax theme uses Tailwind colours and `light-dark()` - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570); [AlternativeTo](https://alternativeto.net/news/2026/8/inkdrop-v6-rebuilds-its-editor-preview-and-storage-engine/)
- Component library: developer docs list components Button, CommandButton, Dialog, Modal, NotebookListBar - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570); UI components originally from Semantic UI, whose theming "wasn't designed to be dynamically loaded or switched", hence the move to CSS variables - search summary of [version history](https://github.com/inkdropapp/version-history); customised Semantic UI repo exists for Inkdrop websites - [inkdrop-semantic-ui](https://awesome.ecosyste.ms/projects/github.com%2Finkdropapp%2Finkdrop-semantic-ui)
- Floating selection toolbar (no permanent toolbar) - [What's new in v6](https://forum.inkdrop.app/t/whats-new-in-v6/5570)

### Inferences
- Layout is the classic three-pane (sidebar / note list bar / editor), as implied by variable names `--sidebar-background`, `--note-list-bar-background`, `--editor-background`.
- `@layer` + semantic tokens + `palette.json` export is a directly reusable pattern for Brain's Tauri webview (and for sharing tokens with mobile).

### Gaps
- Default UI font, spacing scale, icon set: not documented in sources read.
- Whether v6 still ships Semantic UI code internally: unclear.

### What Brain should take / avoid (Inkdrop)
- Take: semantic CSS variable tokens in cascade layers; theme package format with generated palette preview; BYOK AI with keychain storage and opt-in default; MCP server with one-click config; 3-way merge sync; `[[` link autocomplete with "create note".
- Take: GitHub snippet embeds by URL (fits Brain's GitHub/GitLab connectors).
- Avoid: separate editor/preview split as the primary mental model (dev-centric); single paid plan with no free tier; web clipper depending on a local HTTP server setup.

## Bear - features

### Takeaway
Bear 2 (custom markup editor, nested tags, Apple-only + Bear Web since Nov 2026) is the design-led minimalist reference. 2026 additions: Bear 2.9 tag-as-workspace, MCP server with tag scoping for Claude, Mermaid, Bear Web. Bear Pro price rose to $3.99/mo or $39.99/yr on 2026-11-24.

### Cited Findings
- **Bear Web**: launched 2026-11-24 ("Hello, Bear Web!"); browse, edit, search notes from any modern browser incl. Windows; requires Bear Pro; beta at web.bear.app - [Bear blog](https://blog.bear.app/); [Bear Web announcement](https://blog.bear.app/2026/11/bear-web-is-almost-here-and-bear-pro-is-getting-a-new-price/)
- **Pricing**: from 2026-11-24 Bear Pro = $3.99/month or $39.99/year, 7-day trial, includes Bear Web; previous $2.99/$29.99 kept by existing subscribers who don't need Bear Web - [Bear blog](https://blog.bear.app/2026/11/bear-web-is-almost-here-and-bear-pro-is-getting-a-new-price/). Legacy pre-Bear-2 price $1.49/mo / $14.99/yr - [Bear blog 2023](https://blog.bear.app/2023/04/bear-2-will-have-a-new-price-only-for-new-customers/). Free tier limited to one device, sync requires Pro - [rywalker.com](https://rywalker.com/research/bear-app) (third party)
- **Platforms**: Mac, iPhone, iPad, Apple Watch, + Bear Web - [Bear blog](https://blog.bear.app/2026/11/bear-web-is-almost-here-and-bear-pro-is-getting-a-new-price/)
- **Encryption**: Pro note encryption - individual notes protected with password + Face/Touch ID - [Bear blog](https://blog.bear.app/2026/11/bear-web-is-almost-here-and-bear-pro-is-getting-a-new-price/)
- **Organisation**: Bear 2.9 (2026-07-16) "Use Tag as Workspace" - any tag becomes a workspace showing only its notes and related tags; Archive/Trash scoped too; nested date tags like `#2026/06` work inside; marketed for screen-sharing privacy - [Bear 2.9](https://blog.bear.app/2026/07/bear-2-9-use-tag-as-workspace/)
- **AI / MCP**: Bear 2.9 adds MCP scoping controls: in Claude Settings -> Extensions, "Only tags" / "Exclude tags" (e.g. exclude `private`) - [Bear 2.9](https://blog.bear.app/2026/07/bear-2-9-use-tag-as-workspace/). No built-in generative AI found; "Bear's 2026, wrapped" (2026-12-17) framed around Bear having "never seen users' notes" - [Bear blog](https://blog.bear.app/)
- **Diagrams**: Mermaid support (2026-07-28) for editable diagrams/charts in notes - [Bear blog](https://blog.bear.app/)
- **Automation**: Apple Shortcuts actions (create notes, add tags, search) - search summary citing [Bear blog](https://blog.bear.app/)
- **10-year anniversary** post (2026-11-03) covering design principles - [Bear blog](https://blog.bear.app/)

### Inferences
- Bear's AI stance in practice: no in-app LLM, but expose notes to external agents via MCP with user-controlled tag scopes - a privacy-first pattern Brain can mirror for its future RAG/agent access.
- "Tag as workspace" is a lightweight version of Brain's future "spaces / company brain" scoping.

### Gaps (background knowledge, unverified in this session)
- iCloud/CloudKit sync, not E2E for all notes (only encrypted notes are E2E) - not re-verified.
- OCR search in images/PDFs (Pro), search operators (`@todo`, `@images`, `@date(...)`...), wiki links `[[ ]]` with backlinks, tables (Bear 2), x-callback-url API, export formats (MD, PDF, HTML, DOCX, JPG...), share extension / Safari clipper - all known from Bear docs historically but not fetched here.
- Whether the MCP server is local (bundled in the Mac app) or remote: not stated in the 2.9 post.

## Bear - design system

### Takeaway
Bear's identity rests on a custom typeface (Bear Sans, derived from Clarika), curated colour themes (Red Graphite default), hidden-markup editing and a three-pane Apple-native layout. No public design system docs; design is communicated via blog posts.

### Cited Findings
- Bear Sans: custom typeface introduced with Bear 2, a customised version of Clarika by Brandon Knap, with an italic optimised for legibility - [Meet Bear Sans](https://blog.bear.app/2023/08/learn-about-our-new-custom-font-bear-sans/)
- Bear 2 added custom font support ("Custom Fonts - Yes, even Comic Sans") - [Bear 2 is here](https://blog.bear.app/2023/07/bear-2-is-here/)
- Themes: free tier = Red Graphite (default), High Contrast, Dark Graphite; other themes require Pro - [Free and Pro themes FAQ](https://bear.app/faq/about-free-and-pro-themes-in-bear/); [2018 themes post](https://blog.bear.app/2018/10/write-your-way-with-beautiful-themes-and-bear-pro/); ~20 Pro themes as of 2020 - [Bear 101](https://blog.bear.app/2020/02/bear-101-pro-is-closing-in-on-20-themes/)
- A third-party reverse-engineered "Bear Design System" page mentions "Bear Sans Headline" for display headings - [shadcn.io](https://www.shadcn.io/design/bear) (unofficial, treat cautiously)

### Inferences
- Themes as a Pro upsell plus a branded typeface give strong recognisability at low engineering cost.

### Gaps
- Bear 2 redesign writing (editor markup choices, iconography, spacing) not fetched; the 10-year post on design principles not read in full.
- No official tokens / theming API for third parties.

### What Brain should take / avoid (Bear)
- Take: a distinctive reading/writing typeface and a small set of polished themes; nested tags + "scope as workspace"; MCP exposure with include/exclude scopes; per-note encryption.
- Take: restraint - few chrome elements, content first.
- Avoid: Apple-only lock-in (Brain is cross-platform via Tauri); CloudKit-style sync without full E2E; paywalling basic multi-device sync.

## Craft - features

### Takeaway
Craft is a block-based document tool (pages, cards, collections, Kanban, whiteboards) with cloud-first sync, offline mode, AI Assistant on credits (on-device models free, BYOK since June 2026), MCP v2 + API, and the open-source "Craft Agents" interface (Feb 2026). No E2E encryption.

### Cited Findings
- **2026 releases**: Craft Agents, open-source agent interface around document-centric workflows (2026-02-03); Kanban boards (Apr); Collections improvements web/Windows (May); "More Flexible Assistant, Bring Your Own Key, MCP v2" (2026-06-05); major Tasks update + better Windows app (Jul 7); Rich Tasks, Space Guests, new Share Sheet (Dec 14) - [Craft blog](https://www.craft.do/blog) (blog index; year attribution for some posts inferred by the fetch tool, see Gaps)
- Other updates listed (years uncertain): Quick Entry, Daily Notes templates, Tags, Colors, Sidebar customisation, Reminders, Shortcuts, Widgets, Plus tier raised to 10 Spaces, Starred Pages, text selection across blocks, dark mode improvements / "OS 27" updates - [Craft blog](https://www.craft.do/blog)
- **AI**: Assistant uses credits for cloud models; on-device models use no credits; Fast and Max models support editing - [AI Assistant docs](https://support.craft.do/en/ai-assistant); [credits](https://support.craft.do/en/ai-assistant/credits); on-device AI introduced 2025-01-31 - [Craft blog](https://www.craft.do/blog)
- **BYOK**: OpenAI (Sign in with ChatGPT OAuth or API key) or Anthropic API key; requests go through user's account, no credits spent - [BYOK docs](https://support.craft.do/en/ai-assistant/bring-your-own-key); Japanese docs say macOS/iOS only (possibly outdated) - [BYOK ja](https://support.craft.do/ja/ai-assistant/bring-your-own-key)
- **MCP / API**: MCP v2 for new connectors, existing ones need reconnect; MCP v2, BYOK and Assistant preferences free for all - [Craft update](https://www-staff.craft.do/blog/craft-update-3-4-4); MCP docs - [MCP](https://support.craft.do/en/integrate/mcp)
- **Philosophy (2025-11-27)**: "your content is yours"; "Everything you have in Craft is now one question away"; API + MCP to chat with docs from external AI tools; "we are not changing prices, and not locking AI behind another pricing tier"; users can use Claude/ChatGPT subscriptions via MCP without Craft credits; planned plain-language background automations ("Every Monday morning, collect all my incomplete tasks..."); "Human first versus systems first is one of our strongest guiding principles"; home "welcoming, but never limiting" - [Your content is yours](https://www.craft.do/blog/your-content-is-yours)
- **Pricing**: Free (1,500 blocks, 1 GB, 25 MB/file, 7-day history, 15 AI credits); Plus $10/mo or $96/yr (unlimited docs, 10 spaces, 1 TB/space, 5 GB/file, 30-day history, 50 AI credits/mo, custom domains, share analytics, 3 guests); Education free; Family $18/mo or $180/yr (6 members); Team $6/member/mo or $60/yr (3-99 members, 25 shared spaces, 5 guests); USD base, regional pricing - [Plans and pricing](https://support.craft.do/en/account-and-subscription/subscription-plans/plans-and-pricing)
- **Offline**: Mac and iOS sync docs automatically for offline; Web/Windows/Android save a doc offline once opened with Offline Mode on (Settings -> Advanced) - [Offline](https://support.craft.do/en/introduction/offline)
- **Encryption / storage**: no end-to-end encryption; TLS in transit, encrypted at rest on AWS, uploads SSE-S3 - [Encryption](https://support.craft.do/en/account-and-subscription/data-and-security/encryption); [Data storage](https://support.craft.do/en/account-and-subscription/data-and-security/data-storage); "External Locations" / on-device folders let supported docs live on device or with a cloud provider - [On-device folders](https://support.craft.do/en/account-and-subscription/storage-and-recovery/on-device-folders)

### Inferences
- Craft converges on the same AI architecture Brain targets: on-device models free, cloud via credits or BYOK, MCP for external agents, scheduled automations - but no automatic semantic linking surfaced.
- "Space guests" + Team plan = Craft's path to a shared workspace, comparable to Brain's future "company brain".

### Gaps (background knowledge, unverified in this session)
- Block model details (pages vs cards, nested pages, slash `/` command menu, tables, code blocks), backlinks / `[[` links, web clipper, share extension, publishing to web (craft.me links), real-time collaboration, import/export (MD, PDF, DOCX, Textbundle), Craft Docs API details - not fetched.
- Search capabilities (full-text, OCR, filters) not verified.
- Year attribution of several Craft blog posts is inferred; verify dates on individual posts.

## Craft - design system

### Takeaway
Craft is widely regarded as the most "designed" of the three (Apple Design Award background, native Apple apps), but no public design system or brand guidelines were found in this session. Design intent is expressed through the CEO's "human first" philosophy and native-performance engineering (e.g. Metal-accelerated BlurHash).

### Cited Findings
- "Human first versus systems first" guiding principle; flexible structure (folders, documents, pages, collections) - [Your content is yours](https://www.craft.do/blog/your-content-is-yours)
- "BlurHash Meets Metal" (2025-06-04): GPU-accelerated image placeholder loading - [Craft blog](https://www.craft.do/blog)
- Dark mode improvements and OS 27 visual updates; Colors and sidebar customisation updates - [Craft blog](https://www.craft.do/blog)

### Inferences
- Craft's polish comes from native rendering and performance work rather than from a documented token system.

### Gaps
- Typography (fonts used, style options per doc), card/page visual components, iconography, any public brand guidelines or press kit - not found / not fetched. Apple Design Award 2021 (background knowledge, unverified).

### What Brain should take / avoid (Craft)
- Take: cards/pages as visual containers for boards; Kanban + collections as views over the same blocks; AI pricing model (on-device free, credits, BYOK) and public "your content is yours" positioning; MCP v2 + API; scheduled natural-language automations.
- Take: offline-first behaviour on all platforms (Craft only guarantees it on Apple; Brain can beat it everywhere).
- Avoid: cloud-first storage without E2E; block-count limits on free tier; proprietary block format that weakens portability vs plain Markdown.
