# Mem, Reflect, Napkin - apps de notes AI-first / auto-linking (état décembre 2026)

Research date: 2026-12-20. Big picture: all three "auto-connection" pioneers have shrunk or pivoted in 2026. **Mem is shutting down** (read-only on 2026-12-18, closes 2027-01-15). **Reflect pivoted** to "Reflect Open", an open-source, local-first, Markdown, **Tauri + Rust** app with BYO-key AI and on-device embeddings, which is architecturally almost identical to Brain. **Napkin switched off its desktop app** (2026-06-30) and is now an iPhone-only, text-only "idea reflection" app.

Source quality: official pages (get.mem.ai, reflect.app, napkin.one, GitHub team-reflect/reflect-open) were read directly. Many 2026 "review" sites are SEO-style aggregators and contradict each other on pricing. They are used only where flagged.

---

## 1. Company / product status (late 2026)

### Takeaway
Mem is dead as of January 2027. Reflect is alive but re-founded as a free, open-source local-first app. "Reflect Classic", the old encrypted hosted app, is kept on maintenance. Napkin is a tiny bootstrapped team that shipped an iPhone-only rebuild and killed desktop.

### Cited Findings
**Mem**
- Mem 2.0 was announced on 2025-10-01 as a rebuild. The launch post itself now carries the banner "Mem is shutting down on January 15, 2027." — [Mem blog, Introducing Mem 2.0](https://get.mem.ai/blog/mem-2-0)
- CEO Kevin Moody announced the closure on 2026-11-16 and gave no business reason: "we've made the difficult decision to bring Mem to a close." Notes become read-only on 2026-12-18 (read and export only). The service is inaccessible after 2027-01-15. Billing has stopped ("You won't be charged again"). A migration guide covers Apple Notes, Notion, Google Docs, Obsidian and OneNote, and warns users to check attachments, collections and meeting transcripts after export. — [Mem is shutting down](https://get.mem.ai/blog/mem-is-shutting-down); [get.mem.ai homepage](https://get.mem.ai/)
- No new paid subscriptions are offered. — [UsagePricing tracker](https://www.usagepricing.com/blueprint/activity/mem-2026-11-16-shutdown-paid-plans-end); [TechNewsReel](https://technewsreel.com/software-and-development/ai-note-taking-app-mem-to-shut-down-in-january-2027)
- Competitors are publishing "Mem refugee" migration posts (Fabric, Saner.ai, Cleve). These are self-interested. — [Fabric](https://fabric.so/blog/mem-shutting-down-what-to-do); [Saner.ai](https://blog.saner.ai/mem-ai-is-shutting-down-what-to-do-next/); [Cleve](https://www.cleve.ai/blog/mem-ai-shutting-down)
- Before the shutdown, the last positioning was two products. "Workspace" "Keeps your notes, meetings, and ideas organized, connected, and easy to use". "Agent" "Learns what matters from what you save and checks in when something needs you". — [get.mem.ai](https://get.mem.ai/)

**Reflect**
- 2026-07-14: founder and CEO Alex MacCaw launched Reflect Open: "Today we're making the biggest change to Reflect since we launched." It is "open-source, markdown first, and AI native". The stated reason is that the original E2E encryption, custom note format and custom sync engine made the product hard to evolve as Markdown became the lingua franca for humans and AI. — [Reflect blog, Introducing Reflect Open](https://reflect.app/blog/reflect-open)
- Reflect Classic, the hosted, end-to-end-encrypted app with a web app, stays available with maintenance and bug fixes and no migration deadline. Import into Open is one-way and non-destructive: notes, daily notes, attachments, links, tags and tasks are copied. Settings, integrations, AI conversations, history and published URLs are not. — [Reflect blog](https://reflect.app/blog/reflect-open)
- GitHub repo `team-reflect/reflect-open`: created 2026-06-09, MIT licence, ~1,658 stars, last push 2026-12-18, so development is actively continuing. Description: "Open-source Reflect rewrite: A local-first AI agent-friendly Markdown note-taking app". — [GitHub API / repo](https://github.com/team-reflect/reflect-open)
- Pricing now: the Mac app is free. The iPhone/iPad app will be a paid subscription (free during TestFlight, price not yet set). Paid Classic subscribers get one year of the iOS app free. AI is BYO-key, billed by the provider. — [reflect.app](https://reflect.app/); [Reflect blog](https://reflect.app/blog/reflect-open)

**Napkin**
- Founded by David Felsmann and Fabian Wittel (ex-BMW group innovation), who started building in 2022. No institutional funding, only about $150k in convertible loans. About 4,000 paid users in September 2024, with a goal of more than 10,000 to be sustainable. — [TechCrunch, 2024-09-27](https://techcrunch.com/2024/09/27/napkin-is-a-note-taking-app-that-is-not-about-making-you-more-productive/)
- Pivot (2024): the iOS app was repositioned from productivity to mindfulness ("Health & Fitness"). It is built on the "Sense of Coherence" model and sends no notifications: "We don't want to add more noise to users' lives." — [TechCrunch](https://techcrunch.com/2024/09/27/napkin-is-a-note-taking-app-that-is-not-about-making-you-more-productive/)
- "On June 30th 2026 we had to switch it off": the desktop prototype was shut down because its tech stack was too old. Napkin keeps a backup of "4.7 million ideas" available on request. The iPhone app runs on new infrastructure. iPad will come "when the iPhone app is robust". There is no Android version ("not currently working on an Android app") and no promise of a new desktop app. — [napkin.one](https://napkin.one/)

### Inferences
- The "AI auto-links your notes" category has not produced a durable standalone business among these three. Mem raised VC money and still died. Napkin survives tiny and bootstrapped. Reflect survives by dropping hosting costs, so users bring their own storage, sync and AI keys. This is a strong signal for Brain's local-first, low-server-cost design.
- Reflect Open is now Brain's closest technical twin. It is Tauri + Rust, plain files, a local SQLite index, on-device embeddings and BYO-key RAG chat. It is more a reference implementation to study (MIT) than a competitor to beat on architecture.
- The Mem shutdown creates a migration window (Dec 2026 to Jan 2027) and a trust argument ("your notes are files, we can't disappear on you").

### Gaps
- Mem's funding history: commonly reported as a $23.5M Series A led by the OpenAI Startup Fund (2022), but I did not fetch a source in this session. Verify before citing.
- Mem export file formats (Markdown? JSON?) were not specified on the pages read.
- No official reason for Mem's shutdown was found.

---

## 2. Capture

### Takeaway
At its peak, Mem had the richest capture: voice mode, bot-less meeting recording, an "agentic" web clipper, email-in and PDF. Reflect Open covers daily-note capture, audio memos (BYO transcription provider) and a Chrome clipper through a local native host. Napkin is deliberately minimal: share sheet, camera OCR of book text, dictation and typing, text only.

### Cited Findings
**Mem 2.0**
- Voice Mode "transforms your rambling thoughts into organized, searchable notes" and records and transcribes meetings "without needing a meeting bot". The agentic Chrome Web Clipper can "Turn any webpage into a beautifully formatted note with a single click". Email-in: forward to save@mem.ai. "Clean Up" turns brain dumps into formatted notes. — [Mem 2.0 launch](https://get.mem.ai/blog/mem-2-0)
- Homepage feature list: Push-to-Remember, Voice Mode, Calendar, Web Clipper, Chat, Heads Up. — [get.mem.ai](https://get.mem.ai/)
- PDF understanding: unlimited on Pro, 25 pages per month on Free. Connected email on Pro. (Aggregator review, unverified.) — [JustPrompt review](https://justprompt.io/review/mem-review)
- The shutdown retrospective lists the path from keyboard-shortcut capture to conversational search, embedding-based related notes, AI-suggested Collections, chat over notes and meeting detection. — [Mem is shutting down](https://get.mem.ai/blog/mem-is-shutting-down)

**Reflect Open**
- The app opens to today's daily note, and capture defaults there. Audio memos are transcribed into the daily note by a user-configured provider (OpenAI or Google speech-to-text). A small text model (OpenAI, Anthropic or Google) generates the memo title and optional auto-formatting. Existing note content is never sent. — [README](https://github.com/team-reflect/reflect-open); [docs/privacy.md](https://github.com/team-reflect/reflect-open/blob/master/docs/privacy.md)
- The Chrome extension "Reflect Capture" (⌘⇧K) saves URL, title, selection, a screenshot of the visible tab and optional page text. It makes no network calls of its own. It hands off to a local native-messaging host that writes to `<graph>/.reflect/inbox/`, and the app drains the inbox on launch. — [docs/privacy.md](https://github.com/team-reflect/reflect-open/blob/master/docs/privacy.md)
- Supports templates, images, PDFs and attachments. Markdown checkboxes are collected into a Tasks view. — [Reflect blog](https://reflect.app/blog/reflect-open)
- iPhone/iPad capture works "online or offline". — [reflect.app](https://reflect.app/)

**Napkin**
- "share text from other apps, scan from a book, dictate, or type it in with your keyboard". Text only: "Currently, Napkin is fully focused on text." Tuned for English. No import: "We don't offer note imports as they'd usually clutter your Napkin." — [napkin.one](https://napkin.one/)
- Share-sheet cards are empty if you didn't highlight text before sharing. Designed for short ideas such as book highlights and quotes. Long notes are awkward. — [Napkin iPhone FAQ](https://support.napkin.one/en/articles/16730479-faq-napkin-for-iphone)
- Historically (desktop era, 2023), capture came from the iPhone app, a Chrome extension and Readwise. — [AppSalon review, 2023](https://appsalon.com.au/napkin-review-a-new-way-to-explore-your-thoughts-and-ideas/)

### Inferences
- Reflect's extension, native host and inbox-folder pattern is a clean local-first capture design that suits a Tauri app like Brain: no cloud relay is needed.
- Napkin's "no import, no clutter" stance is a deliberate counterpoint to "connect everything". Brain's connectors (S3, Drive, GitHub, GitLab) risk polluting the semantic graph unless imported content is scoped or weighted separately.

### Gaps
- Mem's mobile share sheet and image OCR details were not confirmed from primary sources.

---

## 3. Editing (editor, templates, daily notes)

### Takeaway
Reflect is the daily-notes-first app with a ProseMirror editor (Classic) and a live-preview Markdown editor (Open). Mem had a custom editor, rebuilt for 2.0, with version history. Napkin has no real editor, only short cards.

### Cited Findings
- Reflect Open has a live-preview Markdown editor that keeps the file clean, plus daily notes, `[[wiki links]]`, backlinks, tags and templates. — [Reflect blog](https://reflect.app/blog/reflect-open)
- The real product uses a rich ProseMirror editor (`@team-reflect/reflect-editor`). — [design-system/ui_kits/app/README.md](https://github.com/team-reflect/reflect-open/tree/master/design-system/ui_kits/app)
- File layout: `daily/2026-06-12.md`, `notes/some-title.md`, `assets/`, `audio-memos/`. "Markdown files are the source of truth." A CLI (`reflect today|search|show|tasks`) exists "for scripts and agents". — [README](https://github.com/team-reflect/reflect-open)
- Mem 2.0 has a new editing experience (dev update series), version history so you can "roll back" AI edits, and dark mode ("Yes, finally. You're welcome."). — [Mem 2.0 launch](https://get.mem.ai/blog/mem-2-0); [Dev update #1 editor](https://get.mem.ai/blog/mem-2-dot-0-dev-update-editor)
- Users complained about missing highlighting and the lack of a scroll bar on long notes in Mem. (Aggregator review.) — [JustPrompt](https://justprompt.io/review/mem-review)
- Napkin is for "short, concise ideas". To read a long note you open the action menu and scroll. — [Napkin FAQ](https://support.napkin.one/en/articles/16730479-faq-napkin-for-iphone)

### Inferences
- AI-edits-your-notes plus version history (Mem) is a pattern Brain needs as soon as RAG chat can write to notes.
- Reflect's CLI "for agents" anticipates notes being consumed by coding agents and MCP. Brain's future connectors could expose a similar CLI or MCP surface.

### Gaps
- Mem's template system details were not confirmed (listed as a Pro feature by an aggregator only).

---

## 4. Organisation (collections, tags, backlinks, no-folder)

### Takeaway
Mem is "no folders", with AI-suggested Collections. Reflect has manual backlinks and tags (no folders in the UI, but Open is a real folder of files). Napkin has auto-generated tags and topics, with no folders or manual filing at all. Stacks existed on desktop.

### Cited Findings
- Mem notes connect automatically by content, topic and people, without manual folders or tags. Collections are a Pro feature. — [JustPrompt](https://justprompt.io/review/mem-review); the shutdown post mentions "AI-suggested Collections" — [Mem](https://get.mem.ai/blog/mem-is-shutting-down)
- Napkin: do I have to organise? "Not at all - that's the beauty of Napkin, just collect good ideas and Napkin will sort them around topics." — [napkin.one](https://napkin.one/)
- Napkin desktop "uses AI to categorize different ideas with auto-generated tags". Archiving an idea stops it appearing with its related tags. — [TechCrunch](https://techcrunch.com/2024/09/27/napkin-is-a-note-taking-app-that-is-not-about-making-you-more-productive/)
- Napkin desktop: "the AI machine will suggest tags related to your note". "you can arrange a collection of your notes into different stacks" (drafts, projects, non-linear work). — [AppSalon, 2023](https://appsalon.com.au/napkin-review-a-new-way-to-explore-your-thoughts-and-ideas/)
- Napkin iPhone: Explore shows only "the most inspiring topics" for now. All topics are coming. — [Napkin FAQ](https://support.napkin.one/en/articles/16730479-faq-napkin-for-iphone)
- Reflect: `[[` links people, projects and ideas. Each note shows its backlinks. Tags and pinned notes are available. Sidebar views: Daily notes, All notes, Tasks, Map. — [README](https://github.com/team-reflect/reflect-open); [UI kit README](https://github.com/team-reflect/reflect-open/tree/master/design-system/ui_kits/app)

### Inferences
- Napkin's model (atomic cards, AI tags as the only structure, connections derived from shared tags) is the closest UX analogue to Brain's "AI links everything". Its narrowness (text only, short notes) is why it works.

### Gaps
- Napkin's desktop "Swipe" (tinder-like review/tagging) and the "thought cloud" view are not described in the pages fetched. From prior knowledge: the desktop showed a central thought with related thoughts arranged around it, based on shared tags, and a swipe review mode. Unverified this session; do not cite without checking.

---

## 5. Links, graph and related-note surfacing (core question)

### Takeaway
- **Mem** surfaced related notes automatically in a side panel, first as "Related Notes" (1.0), then as "Mem Copilot" (2.0 beta, grouped by topic, cached for offline use), and finally as "Heads Up" (resurfacing in context, e.g. before meetings). Mem's own retrospective calls these embedding-based.
- **Reflect** is manual-first (`[[links]]` and backlinks). Open adds on-device semantic search with EmbeddingGemma 300M, plus "related notes" on top.
- **Napkin** connects through AI-generated tags/topics and presents "flows" you browse, rather than links you make.

### Cited Findings
**Mem**
- Heads Up: "Related notes appear as you write". It resurfaces e.g. your history with someone before a meeting. — [Mem 2.0 launch](https://get.mem.ai/blog/mem-2-0)
- Mem Copilot (2.0 dev update) "improve[s] both recall and precision of the notes it surfaces". It will "automatically categorize the relevant notes into unique themes or topics, based on how they relate to your current note". It works offline because "Before you go offline, Mem saves the connections between your notes". Offline-created notes are linked "once you're back online", so computation is server-side. Related notes "only update when you make meaningful changes", which means there is a debounce/threshold before recomputation. Results show next to the current note, are searchable inside Copilot, and can be opened side by side. — [Mem Copilot dev update](https://get.mem.ai/blog/mem-2-0-dev-update-mem-copilot)
- The retrospective lists "embedding-based related notes" as a milestone. — [Mem is shutting down](https://get.mem.ai/blog/mem-is-shutting-down) (summary of the page via fetch)
- Mem Agent (Proactive tier) tracks open loops and decisions, briefs you before meetings and resurfaces notes. (Aggregator.) — [JustPrompt](https://justprompt.io/review/mem-review)

**Reflect**
- "Reflect adds search, backlinks, tags, and related notes on top" of Markdown files. — [README](https://github.com/team-reflect/reflect-open)
- Semantic search is off by default. "Embeddings are computed **on-device** (bundled llama.cpp, EmbeddingGemma 300M) and stored in `.reflect/`." The model (~330 MB) is downloaded once from Hugging Face. It is "Not available on Intel Macs or iOS, which have no embedding runtime." — [docs/privacy.md](https://github.com/team-reflect/reflect-open/blob/master/docs/privacy.md)
- Repo structure: Rust crates `crates/embed` (llama.rs, download.rs), `crates/index` (embed_write.rs, read/embed.rs), and SQLite migrations `0002_embeddings.sql`, `0003_cosine_vectors.sql` and `0025_embedding_gemma.sql`, which point to a model switch over time. — [repo tree via GitHub API](https://github.com/team-reflect/reflect-open)
- The "Map" view is in the sidebar (graph). A homepage testimonial praises the "visualisation of the neural network". The design system ships a `brand-graph` guideline and a `reflect-graph-hero.png`. — [UI kit README](https://github.com/team-reflect/reflect-open/tree/master/design-system/ui_kits/app); [reflect.app](https://reflect.app/)

**Napkin**
- Napkin "will associate those ideas with each other and prepare small flows for you to explore. Follow your personal flow or freely branch from topic to topic." A "personal AI understands your ideas deeply, and suggests topics you're interested in." — [napkin.one](https://napkin.one/)
- iPhone: full-text search, then "Explore related ideas" starts a flow from an idea. — [Napkin FAQ](https://support.napkin.one/en/articles/16730479-faq-napkin-for-iphone)
- Desktop era: "As you revisit a note, other related notes also appear". "Not all associated notes resurface" (a precision/recall complaint). — [AppSalon, 2023](https://appsalon.com.au/napkin-review-a-new-way-to-explore-your-thoughts-and-ideas/)

**User feedback on auto-linking quality**
- Mem: Product Hunt reviews after 2.0 are mostly positive ("fast, simple, and increasingly reliable"). Aggregators report inconsistent tag and search reliability and remaining sync issues. — [Product Hunt Mem 2.0](https://www.producthunt.com/products/mem-2-0); [JustPrompt](https://justprompt.io/review/mem-review)
- Napkin: the design encourages exploration that "can lead to procrastination". The reviewer questions whether auto-tagging plus resurfacing is worth $10/month. — [AppSalon](https://appsalon.com.au/napkin-review-a-new-way-to-explore-your-thoughts-and-ideas/)

### Inferences
- Mem's arc (Related Notes, then topic-grouped Copilot, then context-triggered Heads Up and Agent) suggests that a raw "similar notes" list was not enough. Value moved to **grouping** (why it's related) and **timing** (surface at the right moment). Brain should show a reason or label per link and trigger surfacing by context (writing, opening, before an event), not as a permanent noisy panel.
- "Only update on meaningful changes" is a practical rule for Brain's re-embedding pipeline (debounce plus a diff threshold).
- Reflect's choice of a ~300M on-device embedding model via llama.cpp, stored in SQLite with cosine vectors, is a validated stack for Brain (Rust). Note their limit: no iOS embedding runtime. Brain's mobile target needs a plan here (smaller model, Core ML/ONNX, or computing on desktop and syncing vectors).

### Gaps
- No precision metrics or public evaluations exist for any of the three.
- I found no real Reddit or HN threads specifically rating Mem Heads Up or Copilot accuracy in 2025-2026. The quotes attributed to Reddit by Tooliverse look unreliable (duplicates, mismatched names).
- How Reflect Open's "related notes" ranks results (pure embeddings vs. links plus embeddings) is not documented in the files read.

---

## 6. Search and chat over notes

### Takeaway
All three have or had full-text search. Mem and Reflect add semantic search and chat with citations. Napkin has no chat.

### Cited Findings
- Mem Deep Search: "understands meaning and intent, not just matching words". Agentic Chat can create, edit and organise notes. — [Mem 2.0 launch](https://get.mem.ai/blog/mem-2-0)
- Reflect Open: ⌘K local search over notes, backlinks and tags. ⌘J "Ask your notes", where answers cite source notes. AI tools read search snippets, note content and listings, and private notes are dropped from every tool result. Saved prompts can rewrite, summarise or translate. — [README](https://github.com/team-reflect/reflect-open); [docs/privacy.md](https://github.com/team-reflect/reflect-open/blob/master/docs/privacy.md); [Reflect blog](https://reflect.app/blog/reflect-open)
- The search index is SQLite in `.reflect/`, rebuildable from files. — [docs/privacy.md](https://github.com/team-reflect/reflect-open/blob/master/docs/privacy.md)
- Napkin: full-text search under Explore, then related-ideas flow. — [Napkin FAQ](https://support.napkin.one/en/articles/16730479-faq-napkin-for-iphone)

### Inferences
- Reflect's agentic chat with tool calls (search, read note, list) rather than one-shot RAG is the pattern Brain's future chat should follow.

### Gaps
- Whether Reflect fuses keyword and semantic scores (hybrid, as Brain plans) or keeps them as separate result groups. The mobile file `semantic-search-group.tsx` suggests a separate "semantic" result group, but this is unconfirmed.

---

## 7. AI: models, privacy, pricing

### Takeaway
Mem used undisclosed server-side models. Reflect Classic used OpenAI (GPT-4, Whisper per reviews). Reflect Open is fully BYO-key (OpenAI, Anthropic, Google, OpenRouter) plus local embeddings. Napkin's AI is unnamed, and it states it shares no data with AI companies.

### Cited Findings
- Mem's pages do not name models or providers. — [Mem 2.0 launch](https://get.mem.ai/blog/mem-2-0)
- Mem pricing (pre-shutdown, conflicting sources): Free $0 (25 notes, 25 agent messages, 25 PDF pages per month), Pro $12/month, Proactive $99/month. — [JustPrompt](https://justprompt.io/review/mem-review). Another source mentions a seven-tier ladder from late August 2026 and Pro at $29 — [search summary of labfin/makerstack reviews](https://labfin.org/mem-review/). Unresolved; moot now that paid plans are withdrawn.
- Reflect Classic AI was reportedly GPT-4 and Whisper. Reviewers note AI requests leave the E2E envelope. — [Litmustools review](https://litmustools.com/review/reflect/); [U365 review](https://www.university-365.com/post/reflect-reflect-notes-end-to-end-encrypted-networked-note-taking-with-an-ai-layer-scored-5-3-on) (aggregators)
- Reflect Open: "Reflect proxies nothing". AI is off until a key is added, and keys are stored in the OS keychain. A `private: true` frontmatter is enforced in code: "the `CloudSafe` type brand ... cannot be built from a private note, and the flag is re-read from disk at call time." There are no product analytics and no account. Release builds send scrubbed diagnostics to Sentry. — [docs/privacy.md](https://github.com/team-reflect/reflect-open/blob/master/docs/privacy.md)
- Napkin: "We don't share any data with advertising or AI companies." — [napkin.one](https://napkin.one/)
- Napkin pricing: iOS $6/month or $50/year with a 7-day trial (2024) — [TechCrunch](https://techcrunch.com/2024/09/27/napkin-is-a-note-taking-app-that-is-not-about-making-you-more-productive/). Desktop era (2023): $10/month, $100/year, $300 lifetime ("Believer") — [AppSalon](https://appsalon.com.au/napkin-review-a-new-way-to-explore-your-thoughts-and-ideas/). The current site shows only "Start your free trial". — [napkin.one](https://napkin.one/)

### Inferences
- The type-level privacy guarantee (`CloudSafe`) is a concrete, copyable pattern for Brain in Rust: a newtype that can only be built from non-private content.

### Gaps
- Napkin's AI model or provider and whether processing is on-device (the "no AI companies" claim suggests self-hosted or on-device) are unknown.
- Current Napkin pricing in 2026 is not visible.

---

## 8. Sync, storage, offline, encryption, export

### Takeaway
- **Mem:** cloud, with offline cache added in 2.0. Export is now critical.
- **Reflect Classic:** cloud with E2E encryption. **Reflect Open:** plain files, sync via iCloud or Git, no own encryption layer.
- **Napkin:** cloud account (web app at app.napkin.one), with export reported only around the desktop shutdown.

### Cited Findings
- Mem 2.0: "full offline support across web, desktop, and mobile". — [Mem 2.0 launch](https://get.mem.ai/blog/mem-2-0)
- Reflect Open: "There is no Reflect account or Reflect-hosted notes database." Sync uses iCloud Drive or GitHub/any SSH git remote (the GitHub repo is created private by default, via OAuth device flow). Git backup **includes** private notes. No own E2E layer, though iCloud Advanced Data Protection can provide it. — [Reflect blog](https://reflect.app/blog/reflect-open); [docs/privacy.md](https://github.com/team-reflect/reflect-open/blob/master/docs/privacy.md)
- Reflect Classic: notes are encrypted on device before sync, and staff cannot read them. (Aggregators.) — [Litmustools](https://litmustools.com/review/reflect/); the blog confirms the original design "used end-to-end encryption, a custom note format, and a custom sync engine" — [Reflect blog](https://reflect.app/blog/reflect-open)
- Napkin: a password reset is available via the web app app.napkin.one. — [Napkin FAQ](https://support.napkin.one/en/articles/16730479-faq-napkin-for-iphone). Users could "download your ideas" before the desktop shutdown. — [napkin.one](https://napkin.one/)

### Inferences
- Reflect explicitly traded E2E encryption for evolvability and AI-friendliness. Brain's local-first design gets privacy "for free" but will face the same question again for the shared "company brain" (server-side embeddings vs. E2E).

### Gaps
- Napkin's ongoing export options for iPhone users are not documented.

---

## 9. Platforms, collaboration, integrations

### Cited Findings
- Mem: web, desktop and iOS. No Android (aggregator). "plans for individuals and teams". Calendar integration, and a Claude connector reported in mid-2026 (single aggregator source, unverified). API access on Pro (aggregator). — [Mem 2.0 launch](https://get.mem.ai/blog/mem-2-0); [JustPrompt](https://justprompt.io/review/mem-review); [Infobro review](https://infobro.ai/reviews/memai-review-2026-the-ai-note-taking-app-that-actually-thinks-with-you)
- Reflect Open: Mac (Apple silicon and Intel, signed and notarised, auto-updated from GitHub Releases), iOS via TestFlight, and unsigned Windows/Linux builds per release. The monorepo has `apps/tauri`, `apps/ios` (Swift), `apps/android` (Kotlin, present in tree), `apps/cli`, `apps/extension` and `apps/native-host`. Languages: TypeScript ~8.1 MB, Rust ~1.9 MB, Swift ~0.58 MB. It is single-user, with no collaboration. Reflect Classic had calendar and other integrations, which are not imported. — [README](https://github.com/team-reflect/reflect-open); [GitHub languages API](https://github.com/team-reflect/reflect-open); [Reflect blog](https://reflect.app/blog/reflect-open)
- Napkin: iPhone only, iPad later, no Android, desktop off. Readwise was historically supported. — [napkin.one](https://napkin.one/); [AppSalon](https://appsalon.com.au/napkin-review-a-new-way-to-explore-your-thoughts-and-ideas/)

### Gaps
- Mem's Readwise and Kindle integrations and the Classic Reflect Kindle and Readwise imports were not verified from primary sources this session.

---

## 10. Design systems

### Takeaway
Only Reflect has a public, inspectable design system. It is in the MIT repo under `design-system/`: tokens, components, guidelines and UI kits. Mem and Napkin have no public design system. Their visual language is known only from marketing copy.

### Cited Findings
**Reflect (public DS: `team-reflect/reflect-open/design-system`)**
- Two faces. The app is "a calm, near-white (or deep-navy dark) canvas built on a shadcn-style HSL token set. Indigo is the only saturated accent; everything else is cool grey." The marketing site is "near-black 'deep space' ... lit by purple radial glows and glassmorphic borders." — [tokens/colors.css](https://github.com/team-reflect/reflect-open/blob/master/design-system/tokens/colors.css)
- Colours: brand indigo-600 `#4f46e5` ("every solid button"), dark-mode brand indigo-500 `#6366f1`. Tailwind cool-grey ramp. Site purple `#712fff`, background `#030014`. Semantic aliases: `--surface`, `--surface-sunken` (sidebar = gray-50), `--text-secondary` (gray-500), with a grey hover wash at gray-200/50. — [colors.css](https://github.com/team-reflect/reflect-open/blob/master/design-system/tokens/colors.css)
- Typography: one typeface, Inter Variable. "chrome text is small (12–14px) and the user's prose is the hero". Scale: 12 / 13 (sidebar rows) / 14 (buttons, menus) / 16 (editor body) / 20 (note title, daily date) / 24 (H1). Medium 500 is "the workhorse". Editor line-height is 1.7, tracking -0.011em. An optional serif reading font is available. — [tokens/typography.css](https://github.com/team-reflect/reflect-open/blob/master/design-system/tokens/typography.css)
- Spacing and shape: 4px grid. "Chrome is dense". Radii are 8px for buttons and cards ("the house"), 7px for the search field, 12px for modals. "App is mostly flat: hairline borders do the work, shadows appear only on floating things." Sidebar 260px, context sidebar (backlinks/related) 320px, editor measure 46rem. — [tokens/spacing.css](https://github.com/team-reflect/reflect-open/blob/master/design-system/tokens/spacing.css)
- Motion: "short, calm transitions. No bounces." Durations 100/150/300 ms, easing `cubic-bezier(0.6, 0.6, 0, 1)`. — [spacing.css](https://github.com/team-reflect/reflect-open/blob/master/design-system/tokens/spacing.css)
- Components: Button (primary / secondary / white / text), IconButton, ShortcutKey (⌘ glyph chips, visible everywhere), Avatar, Badge, Card, MenuItem ("Sidebar nav row with icon, label, shortcut"), Checkbox, Input ("Quiet white field, indigo focus ring"), SearchField ("⌘K search trigger from the sidebar"), Toggle. Guidelines include brand-graph, logo, colour (brand / marketing / neutrals / semantic), spacing, elevation, radii and type. There is an oxlint "adherence" config to enforce DS usage. — [_ds_manifest.json and tree](https://github.com/team-reflect/reflect-open/tree/master/design-system)
- Navigation: left sidebar (Daily notes / All notes / Tasks / Map plus pinned notes), centre editor, right context sidebar (backlinks), ⌘K command-search modal, ⌘J AI chat. "daily-notes-first, backlinks, ⌘K, the grey hover wash, indigo selected state". The calendar's selected-day square uses an inverse navy. — [ui_kits/app/README.md](https://github.com/team-reflect/reflect-open/tree/master/design-system/ui_kits/app); [colors.css](https://github.com/team-reflect/reflect-open/blob/master/design-system/tokens/colors.css)
- The app icon is built from layered assets named background, body, edges, glow, nodes and ring, a graph/neuron motif. — [repo tree](https://github.com/team-reflect/reflect-open/tree/master/design-system/assets/app-icons)

**Mem**
- New 2.0 logo: "The two arrows represent you and Mem, thinking together". The design "blends the organic feel of natural, everyday life with the intelligence of AI". Dark mode arrived only in 2.0. — [Mem 2.0 launch](https://get.mem.ai/blog/mem-2-0)
- UI patterns from feature docs: a Copilot or related-notes panel next to the current note, side-by-side note opening, and search inside the panel. — [Mem Copilot dev update](https://get.mem.ai/blog/mem-2-0-dev-update-mem-copilot)

**Napkin**
- Self-described as "beautifully simple" and "calm". Card-based ("each thought is written on a napkin"). No notifications by design. — [napkin.one](https://napkin.one/); [AppSalon](https://appsalon.com.au/napkin-review-a-new-way-to-explore-your-thoughts-and-ideas/); [TechCrunch](https://techcrunch.com/2024/09/27/napkin-is-a-note-taking-app-that-is-not-about-making-you-more-productive/)

### Inferences
- Reflect's DS is a turnkey reference for a calm, dense, keyboard-first Tauri notes app (Inter, one accent, hairlines, 150ms motion). Brain should differentiate visually, since copying indigo-on-grey Inter would read as generic shadcn. Structure can still be borrowed: three panes, a 320px context rail, ⌘K/⌘J.
- Brain's "boards" and image/document cards have no equivalent in Reflect. Napkin's card and flow metaphor is the closer inspiration for a visual, spatial connection UI.

### Gaps
- Mem's typography, colours and component library: no public DS found and no screenshots analysed.
- Napkin's typography and colours are not described in any text source. Screenshots would be needed.

---

## 11. What Brain should take / avoid

### Takeaway
Take Mem's contextual surfacing ideas, Reflect's local-first architecture and privacy engineering, and Napkin's calm card-based exploration. Avoid Mem's VC-burn cloud model and its dependence on proactive agents, Reflect's lack of iOS embeddings and of visual or spatial features, and Napkin's narrowness and platform churn.

### Cited Findings
(Synthesis of the sources above; see the Inferences below.)

### Inferences
**Mem**
- *Take:*
  - Related notes **grouped by theme** with an explanation, not a flat list.
  - Recompute only on "meaningful changes".
  - Surfacing triggered by context ("Heads Up" before meetings, while writing).
  - Version history for AI edits.
  - Email-in and bot-less meeting capture as future capture channels.
- *Avoid:*
  - Server-dependent linking (offline notes link only "once you're back online").
  - Opaque models.
  - Expensive tier jumps ($12 to $99).
  - Building a business on cloud AI costs. The shutdown leaves users scrambling to export, and Brain's local-first files are the answer.

**Reflect**
- *Take (direct technical reference, MIT):*
  - Tauri + Rust + SQLite index rebuildable from files.
  - On-device EmbeddingGemma-300M via llama.cpp, off by default, downloaded once.
  - BYO-key chat with tool calls and citations.
  - The `private: true` plus `CloudSafe` type-brand privacy guarantee.
  - Browser capture through native host and inbox folder.
  - CLI for agents.
  - Git or iCloud sync without hosting.
  - The design token discipline, including a lint for DS adherence.
- *Avoid:*
  - Leaving mobile without embeddings (Brain targets mobile, so plan a mobile embedding path or sync vectors).
  - Being manual-link-first: Brain's promise is automatic links.
  - Losing E2E when going plain-files, which matters for the company brain.
  - A generic indigo shadcn look.

**Napkin**
- *Take:*
  - Atomic idea cards.
  - Zero-organisation promise ("Napkin will sort them around topics").
  - Exploratory "flows" and "Explore related ideas" from any card.
  - Calm, no-notification tone.
  - Resurfacing for reflection.
- *Avoid:*
  - Text-only scope (Brain links images and documents).
  - No import.
  - Desktop abandoned (a tech-stack rewrite forced shutting off desktop, with a 4.7M-idea backup handed out on request).
  - The "procrastination" trap of endless browsing without output. Pair exploration with boards and actions.

### Gaps
- None beyond those listed per section.
