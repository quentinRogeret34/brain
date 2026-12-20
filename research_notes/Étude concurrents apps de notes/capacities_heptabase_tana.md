# Capacities, Heptabase, Tana - features et design systems (etat decembre 2026)

Notes de recherche, collectees le 2026-12-20. Sources primaires (sites officiels, pricing, changelogs, blogs) privilegiees. Les points marques "[non verifie 2026]" viennent de connaissances anterieures et n'ont pas ete reconfirmes pendant cette recherche.

Fait structurant a connaitre avant tout : **Tana s'est scinde en deux produits en 2026**. L'outliner historique (supertags, fields, live searches) s'appelle desormais **Tana Outliner** (outliner.tana.inc) ; **"Tana"** (tana.inc) est un nouveau produit, une "agentic meeting platform" collaborative. Toute comparaison doit preciser de quel Tana on parle.

## Q1 - Capture (quick capture, web clipper, partage mobile, voix, daily notes, PDF, medias)

### Takeaway
Les trois couvrent la capture multi-canal. Capacities est le plus large (messageries, email, Apple Watch, widgets). Heptabase est le plus fort sur PDF et sources longues. Tana Outliner est le plus fort sur la voix (memos transcrits qui remplissent directement des fields structures).

### Cited Findings
**Capacities**
- Le daily note sert d'inbox : on ecrit sans organiser, et "@" transforme une mention en objet - [capacities.io](https://capacities.io/)
- Capture depuis WhatsApp, Telegram, Twitter ou email, sur tous les plans (y compris gratuit) - [Capacities pricing](https://capacities.io/pricing)
- Mobile App 2.0 (aout 2026) : interface telephone repensee, vraies pages Home et Search, share sheet plus rapide ; widgets home screen experimentaux iOS/Android - [Releasebot, Release 68](https://releasebot.io/updates/capacities)
- Apple Watch : la complication lance la dictee au tap, completion de taches depuis la montre (Release 76, 16 dec. 2026) - [Releasebot](https://releasebot.io/updates/capacities)
- Audio : enregistrement + transcription + resumes, en early access pour Believer (Release 71, sept. 2026) - [Releasebot](https://releasebot.io/updates/capacities)
- PDF : annotations, snapshots, analyse IA, lecteur page par page pour Believer (Release 70) ; weblinks : analyse, reader view et highlights pour Pro (Release 68) - [Releasebot](https://releasebot.io/updates/capacities)
- Import Readwise et Kindle (Pro) ; import en masse Markdown, CSV, ZIP, medias pour tous (Release 65, mai 2026) - [Capacities pricing](https://capacities.io/pricing), [Releasebot](https://releasebot.io/updates/capacities)
- Plan gratuit : 5 GB de medias puis 100 MB/mois ; Pro : illimite (fair use) - [Capacities pricing](https://capacities.io/pricing)

**Heptabase**
- PDF, pages web, videos YouTube et podcasts peuvent etre decoupes en cartes, a la main ou par IA ; integrations Readwise et Zotero ; web clipper ; highlights et annotations PDF - [heptabase.com](https://heptabase.com/)
- Highlights/annotations PDF sur mobile (avril-mai 2026) ; "ask AI" sur texte PDF selectionne sur mobile (8 oct. 2026) ; export Markdown des PDF parses (24 aout 2026) - [Heptabase changelog](https://wiki.heptabase.com/changelog)
- Web cards sur desktop (mars 2026) ; capture de pages web via Share Sheet mobile (3 sept. 2026) - [Heptabase changelog](https://wiki.heptabase.com/changelog)
- Widget home screen mobile : recherche, quick write, notes vocales (18 mars 2026) ; nouvelle quick capture mobile (17 sept. 2026) ; Inbox mobile (11 sept. 2026) - [Heptabase changelog](https://wiki.heptabase.com/changelog)
- Plan Pro ($8.99) inclut highlights PDF et transcripts YouTube ; uploads PDF illimites et parsing OCR illimite reserves a Premium - [Heptabase pricing](https://heptabase.com/pricing)
- Journal quotidien (daily journals) - [heptabase.com](https://heptabase.com/) ; les journal cards affichent tags et proprietes (27 nov. 2026) - [changelog](https://wiki.heptabase.com/changelog)

**Tana Outliner**
- Memos vocaux mobiles "transcribed straight into notes" ; un supertag avec fields peut s'auto-remplir depuis le memo ; transcription live desktop via "/" sur n'importe quel node, 60 langues - [Tana AI](https://outliner.tana.inc/learn/features/tana-ai)
- Supertags et fields peuvent etre "audio-enabled" : bouton micro qui lance la transcription sur l'item tagge ou dans le field - [recherche, docs Tana Outliner](https://outliner.tana.inc/docs/supertags)
- Notetaker sans bot (capture l'audio systeme depuis le desktop) + "meeting agent" bot qui rejoint l'appel, transcrit, resume, propose des action items ; import Google Calendar - [Tana AI](https://outliner.tana.inc/learn/features/tana-ai)
- Quotas voix : Free ~106 min, Plus ~425 min, Pro ~1 065 min - [Tana Outliner pricing](https://outliner.tana.inc/pricing)
- Integration Readwise (Pro) ; Input API pour workflows custom (Pro) - [Tana Outliner pricing](https://outliner.tana.inc/pricing)
- Code documents (2 nov. 2026) : le code colle/importe s'ouvre dans un editeur avec coloration syntaxique, stocke en pieces jointes - [Tana Current Oct 2026](https://outliner.tana.inc/blog/tana-current-october-2026)

**Nouveau Tana (tana.inc)**
- Reunions hebergees dans Tana + notetaker IA pour Zoom, Teams, Google Meet (illimite, fair use) sur tous les plans ; historique 30 jours en Free - [Tana pricing](https://tana.inc/pricing)

### Inferences
- Le pattern "capture vocale -> objet type rempli automatiquement" (Tana) est le plus proche de la promesse de Brain (liaison automatique) ; Brain peut le generaliser : n'importe quelle capture (voix, image, lien, PDF) -> embedding -> liens suggeres.
- Capacities montre que les canaux "messagerie" (WhatsApp/Telegram/email) sont un argument fort meme en gratuit.

### Gaps
- Pas de confirmation d'une extension navigateur web clipper Capacities en 2026 (non verifie dans les sources lues).
- Existence d'un web clipper navigateur Tana Outliner non verifiee.

## Q2 - Edition (blocs, outliner, canvas, objets)

### Takeaway
Trois paradigmes distincts : Capacities = pages-objets typees en blocs ; Heptabase = cartes posees sur des whiteboards (canvas) ; Tana Outliner = outliner pur ou tout est un node.

### Cited Findings
**Capacities**
- Idees organisees en "connected objects, not files buried in folders" ; chaque type (Person, Book, Project, Meeting, Page, Task) "brings its own properties" ; "/" pour inserer des types de blocs - [capacities.io](https://capacities.io/)
- Whiteboards reserves au plan Pro ; panoramique clic-droit-glisser (Release 74) - [pricing](https://capacities.io/pricing), [Releasebot](https://releasebot.io/updates/capacities)
- Presentation mode : transforme une page en deck plein ecran ; find & replace sur toutes les plateformes (Release 67, juillet 2026) ; Focus Mode desktop avec timer optionnel (Release 69) - [Releasebot](https://releasebot.io/updates/capacities)
- Export PDF en 3 styles (Notes, Essay, Academic), experimental ; version history pour pages, taches, fichiers (plans payants) - [Releasebot](https://releasebot.io/updates/capacities)

**Heptabase**
- Editeur en blocs, liens bidirectionnels avec backlinks - [heptabase.com](https://heptabase.com/)
- Whiteboard 2026 : elements de forme et whiteboards taggables (20 nov.), smart guides (29 oct.), grille pointillee + snap-to-grid (27 oct.), preview de sous-whiteboards (3 nov.), minimap (23 sept.), export image (2 avril), table des matieres hierarchique (19 oct.), redimensionnement en lot et ameliorations mind map (11 sept.) - [Heptabase changelog](https://wiki.heptabase.com/changelog)
- Sections sur whiteboard : "back to content" et rangement de sections (18 aout 2026) - [changelog](https://wiki.heptabase.com/changelog)
- Mobile : minimap et recherche dans le whiteboard (23 sept.), toolbar d'edition flottante - [changelog](https://wiki.heptabase.com/changelog)

**Tana Outliner**
- Supertags transforment un node en objet type avec un template de fields (dates, options, liens vers d'autres supertags) - [docs supertags](https://outliner.tana.inc/docs/supertags)
- Lanes (9 oct. 2026) : enfants d'un node cote a cote avec vues imbriquees ("View as -> Lanes") ; grouped views repliables avec compteurs (12 oct.) ; option "Collapse hidden fields" ; time zones sur champs date ; options de collage modifiables apres coup - [Tana Current Oct 2026](https://outliner.tana.inc/blog/tana-current-october-2026)

### Inferences
- Heptabase a investi massivement le canvas en 2026 (guides, grille, formes, minimap) : c'est le benchmark pour les "boards" de Brain.
- Tana Outliner reste le seul vrai outliner ; Brain n'a pas besoin de copier ce paradigme, qui est la principale source de courbe d'apprentissage reprochee a Tana.

### Gaps
- Details du modele "carte unique reutilisable sur plusieurs whiteboards" de Heptabase non reverifies en 2026 [non verifie 2026 : une carte existe une fois dans la Card Library et peut apparaitre sur plusieurs whiteboards].

## Q3 - Organisation (types, proprietes, supertags, tags, journaux, sections)

### Takeaway
Capacities et Tana Outliner sont "schema-first" (types d'objets / supertags avec champs) ; Heptabase est "spatial-first" avec des tag databases (tags imbriques + proprietes) ajoutes comme couche de structure.

### Cited Findings
**Capacities**
- Types d'objets custom illimites sur tous les plans ; smart queries, gestion de taches, integration calendrier en Pro - [pricing](https://capacities.io/pricing)
- 2026 : edition de proprietes en lot, fusion de tags, case "Reviewed" sur daily notes, tri/filtre depuis les en-tetes de table, statut "On hold" (Release 71) ; card views personnalisables par vue/query, grouper par heure (Release 72) ; calendrier Apple/CalDAV (Release 70) ; rappels sur taches (Releases 74-76) - [Releasebot](https://releasebot.io/updates/capacities)
- Actions de taches Todoist/Things (Pro) - [pricing](https://capacities.io/pricing)

**Heptabase**
- "Forge your worldview with nested Databases" : tags imbriques et proprietes ajoutent de la structure, restructurable au fil de l'apprentissage - [heptabase.com](https://heptabase.com/)
- Tags imbriques (13 janv. 2026) ; proprietes created/updated time et filtres plus riches (14 sept.) ; export CSV/Excel (27 aout) ; tags inline dans les cartes (1 dec.) ; liaison de tag databases et @mentions (mai-juin) ; vues Kanban et table sur mobile (28 sept.) - [changelog](https://wiki.heptabase.com/changelog)

**Tana Outliner**
- Les nodes partageant un supertag peuvent etre cherches, filtres et vus en table - [docs supertags](https://outliner.tana.inc/docs/supertags)
- Instructions IA attachables aux supertags et fields pour guider les agents ; rappel "Remind me" sur champ date en staging (oct. 2026) - [Tana Current Oct 2026](https://outliner.tana.inc/blog/tana-current-october-2026)
- Events : commandes declenchees quand des nodes sont ajoutes/retires, par node ou par supertag - [Tana AI](https://outliner.tana.inc/learn/features/tana-ai)
- Nouveau Tana : "Types (Supertags) still matter", mais moins de setup manuel, structuration faite davantage par l'IA et revue par l'utilisateur - [The next chapter for Tana](https://outliner.tana.inc/blog/the-next-chapter-for-tana)

### Inferences
- Tendance commune 2026 : l'IA remplit la structure (auto-fill de tags/descriptions chez Capacities, autofill de fields chez Tana, IA qui organise l'inbox chez Heptabase). Le "schema manuel" recule au profit d'une structure suggeree - aligne avec la proposition de Brain.

### Gaps
- Aucune source n'indique un modele de proprietes/relations formel equivalent cote Heptabase hors tag databases.

## Q4 - Liens et graphe

### Takeaway
Tous ont des backlinks. Capacities ajoute des "Unlinked Mentions" et du "Related Content" (le plus proche de la liaison automatique de Brain). Heptabase rend les relations visibles spatialement (cartes connectees sur le canvas). Tana s'appuie sur des references de nodes et des live searches plutot qu'un graphe visuel.

### Cited Findings
- Capacities : liens bidirectionnels ; "Unlinked Mentions" et "Related Content" font remonter les endroits ou on a parle d'un sujet sans le lier ; vue Graph listee dans la navigation - [capacities.io](https://capacities.io/) ; Unlinked Mentions introduites avec le mode offline - [Release 45](https://capacities.io/whats-new/release-45)
- Heptabase : liens bidirectionnels avec backlinks - [heptabase.com](https://heptabase.com/) ; previews de backlinks sur mobile (11 sept. 2026), l'agent IA lit les backlinks de cartes, journaux, whiteboards (v1.107.0, 31 aout 2026) - [changelog](https://wiki.heptabase.com/changelog), [roadmap](https://wiki.heptabase.com/roadmap/)
- Tana Outliner : fields de type lien vers d'autres supertags - [docs supertags](https://outliner.tana.inc/docs/supertags)

### Inferences
- "Related Content" de Capacities valide le besoin de suggestions de liens semantiques ; Brain peut aller plus loin en rendant ces liens explicites, editables (accepter/rejeter) et visibles sur les boards.

### Gaps
- Fonctionnement technique de "Related Content" (embeddings ou non) non documente dans les sources lues.
- Pas de source 2026 sur une vue graphe dans Heptabase ou Tana Outliner.

## Q5 - Recherche

### Takeaway
Capacities fait du semantique en Pro ("smart search : type, tag, meaning"). Heptabase expose recherche semantique + mots-cles via son MCP. Tana Outliner repose sur les live searches (requetes structurees dynamiques), sans recherche semantique documentee.

### Cited Findings
- Capacities : full-text sur tous les plans ; "Smart search (type, tag, meaning)" en Pro - [pricing](https://capacities.io/pricing) ; meilleur ranking favorisant le contenu recemment edite (Release 67) - [Releasebot](https://releasebot.io/updates/capacities)
- Heptabase : le serveur MCP (api.heptabase.com/mcp, 65 outils) inclut `search_by_semantic` et `search_by_keyword` ; la recherche in-app n'est pas decrite sur la home - [heptabase.com](https://heptabase.com/) ; index de recherche mobile construit en arriere-plan (16 nov. 2026) ; recherche in-whiteboard mobile - [changelog](https://wiki.heptabase.com/changelog)
- Tana Outliner : un search node affiche des resultats live qui se mettent a jour quand des nodes correspondants sont crees/modifies, filtrables par proprietes et supertags - [search nodes](https://outliner.tana.inc/search-nodes) ; la page Tana AI ne mentionne pas de recherche semantique, seulement "@ mention search" pour ajouter du contexte au chat - [Tana AI](https://outliner.tana.inc/learn/features/tana-ai)
- Tana Free : credits IA "enough for basic search" - [Tana pricing](https://tana.inc/pricing) (suggere une recherche IA dans le nouveau Tana, non detaillee)

### Inferences
- La recherche hybride (keyword + semantique) locale de Brain serait un differenciateur clair face a Tana Outliner, et un argument face a Capacities qui reserve le semantique au payant et le fait cote cloud.

### Gaps
- Mode exact de la recherche semantique Capacities (cloud, embeddings, modele) non documente.

## Q6 - IA (assistants, modeles, prix)

### Takeaway
2026 = virage "agent + MCP" pour les trois. Capacities : assistant chat qui edite, budgets mensuels, BYOK retire au profit de connecteurs MCP. Heptabase : agent qui lit/edite cartes, journaux, whiteboards, tag databases + AI Tutor + CLI/MCP. Tana : Outliner avec chat multi-modeles et commandes IA ; nouveau Tana entierement centre sur des agents en reunion (BYO agents Claude/ChatGPT).

### Cited Findings
**Capacities**
- IA absente du plan gratuit ; Pro/Believer : assistant avec tous workflows et modeles + petit budget mensuel ; add-on Plus ($8.33/mois annuel) pour un budget beaucoup plus large + top-ups - [pricing](https://capacities.io/pricing)
- BYOK retire en aout 2026 au profit des "AI Chat Connectors" (MCP) pour ChatGPT, Claude, Cursor ; budget mensuel (plus quotidien) - [Releasebot, Release 69](https://releasebot.io/updates/capacities)
- Connectors 2.0 : les assistants connectes creent pages, taches, objets custom, mettent a jour proprietes (Release 66) ; edition complete via MCP avec version history pour annuler (Release 71) - [Releasebot](https://releasebot.io/updates/capacities)
- Assistant : planification multi-etapes, option de modele "Auto", compression de contexte (Release 68) ; "Explore AI" comme home des chats ; auto-approve, navigateur de messages, lecture/edition calendrier, pieces jointes (Release 71) ; generation d'images via `/image` (Release 70) ; modeles Gemini 4 Hydrogen et Carbon, 17 langues de sortie, option pour couper l'auto-fill des tags/descriptions (Release 74) - [Releasebot](https://releasebot.io/updates/capacities)
- Analyse d'images, PDF et weblinks en Pro - [pricing](https://capacities.io/pricing)

**Heptabase**
- Credits IA/mois : Pro 100, Premium 1 800, Premium+ 8 100 ; agent IA limite aux modeles Gemini en Pro, GPT/Claude/Gemini en Premium ; Q&A illimite avec modeles basiques et AI Tutor en Premium - [Heptabase pricing](https://heptabase.com/pricing)
- AI Tutor : "turns any goal into a personalized course" - [heptabase.com](https://heptabase.com/)
- Agent Mode et Heptabase CLI annonces le 29 mai 2026 ; la CLI permet a Claude Code, Codex, Cursor de lire/editer la base - [newsletter 2026-05-29](https://wiki.heptabase.com/newsletters/2026-05-29)
- 2026 : Auto mode, suggestions de chat, plan Premium+ (fev.-mars) ; edition IA de tag databases, cartes, journaux ; OpenRouter et modeles open source (24 juil.) ; AI Skills dont "Break down book" (14 aout) ; agent qui lit/organise l'Inbox, Space Instructions (6 nov.) ; voix dans le chat IA mobile (25 nov.) - [changelog](https://wiki.heptabase.com/changelog)
- Plugins ChatGPT (23 sept.), Claude (9 oct.), Claude/ChatGPT/Grok pour videos explicatives (11 nov.) - [changelog](https://wiki.heptabase.com/changelog)
- Les requetes envoyees au modele incluent prompt, historique, contenu reference et contenu recupere par les outils de l'agent - [Heptabase support, data safety](https://support.heptabase.com/en/articles/10448141-is-my-data-safe-in-heptabase)

**Tana Outliner**
- Chat sur chaque note (Space sous une note), avec ou sans notes en contexte ; multi-fournisseurs (OpenAI, Anthropic, Google) en payant, niveaux de raisonnement, web search ; BYO cle OpenAI pour Ask AI ; generation d'images "Nano Banana Pro" ; commandes IA (autofill, Ask AI, text processing agent) ; "AI Credit Monitor" - [Tana AI](https://outliner.tana.inc/learn/features/tana-ai)
- Credits/mois : Free 500, Plus 2 000, Pro 5 000 - [Tana Outliner pricing](https://outliner.tana.inc/pricing)
- MCP : serveur local gratuit, serveur heberge en beta (payant) ; 94 % des nodes nouvellement crees passaient par MCP (snapshot interne cite par l'equipe, oct. 2026) - [Tana Current Oct 2026](https://outliner.tana.inc/blog/tana-current-october-2026)

**Nouveau Tana**
- Agents avec contexte de ce qui est dit et partage a l'ecran pendant la reunion ; BYO agents (Claude, ChatGPT) avec leurs connecteurs, skills, memoire ; chat prive avec son agent pendant la reunion ; agents utilisables en solo - [Tana Current Oct 2026](https://outliner.tana.inc/blog/tana-current-october-2026)
- BYO agents : 1/personne (Free, Pro), plusieurs (Business+) ; MCP et "meeting prep and people research" a partir de Pro ; "decision traces" en Business ; donnees non utilisees pour entrainer l'IA ; residence US/EU et inference EU en Business - [Tana pricing](https://tana.inc/pricing)
- Annonce initiale de la refonte : 31 mars 2026 - [recherche blog Tana](https://outliner.tana.inc/blog)

### Inferences
- Les trois exposent leur base a des agents externes (MCP/CLI). Pour Brain, un serveur MCP local (lecture + ecriture avec historique de versions, comme Capacities) est quasi un standard de marche fin 2026.
- Le modele economique "credits" est generalise et source de confusion (Tana publie des equivalences contradictoires). Brain, avec embeddings locaux, peut offrir la liaison/recherche sans credits.

### Gaps
- Modeles exacts derriere Capacities "Auto" et Heptabase "basic models" non detailles.
- Une review tierce mentionne un support multi-modeles en dec. 2026 pour le nouveau Tana - non confirme officiellement - [aitrendtool](https://aitrendtool.com/tools/tana).

## Q7 - Sync, stockage, offline, chiffrement, export

### Takeaway
Aucun des trois n'est local-first au sens fort ni chiffre de bout en bout. Capacities et Heptabase sont "offline-capable" avec base locale + cloud ; Tana Outliner reste cloud-first avec offline limite. C'est l'ouverture principale pour Brain.

### Cited Findings
- Capacities : "offline-first" depuis la Release 45, changements stockes localement puis synchronises - [Release 45](https://capacities.io/whats-new/release-45) ; offline sur tous les plans - [pricing](https://capacities.io/pricing) ; chiffrement "industry-standard", donnees en "certified EU data centers" - [capacities.io](https://capacities.io/) ; notes stockees localement dans un format propre, pas en fichiers texte ; offline ne signifie pas local-only ni E2E (review tierce) - [therundown.ai](https://www.therundown.ai/tools/capacities) ; export Markdown et CSV - [pricing](https://capacities.io/pricing)
- Heptabase : base locale sur desktop pour l'offline ; avec sync active, donnees aussi sur AWS ; chiffrement en transit et au repos (AES-256 cote serveur AWS), explicitement pas E2E - [Heptabase support](https://support.heptabase.com/en/articles/10448141-is-my-data-safe-in-heptabase) ; la page wiki plus ancienne est moins detaillee - [wiki data safety](https://wiki.heptabase.com/data-safety) ; export CSV/Excel des tag databases, Markdown des PDF parses - [changelog](https://wiki.heptabase.com/changelog)
- Tana Outliner : "longer offline use" est un chantier annonce sans date (oct. 2026) ; export TIF 2.1 (lossy : vues, automations, reglages, membres non restaures) et Tana JSON complet mais non reimportable via TIF - [Tana Current Oct 2026](https://outliner.tana.inc/blog/tana-current-october-2026)
- Nouveau Tana : GDPR et SOC 2 Type 2 ; transcripts "burn-after-reading" en Enterprise - [Tana pricing](https://tana.inc/pricing)

### Inferences
- "Local-first + embeddings locaux + export ouvert (Markdown)" est un triple differenciateur reel pour Brain : aucun concurrent du trio ne le propose fin 2026.

### Gaps
- Statut offline exact de Tana Outliner (lecture seule ? edition ?) non documente dans les sources lues.

## Q8 - Plateformes, collaboration, integrations/API, prix

### Takeaway
Capacities : solo, toutes plateformes, API REST 2.0. Heptabase : collaboration temps reel, toutes plateformes, MCP 65 outils + CLI. Tana Outliner : solo/workspaces, $8-14 ; nouveau Tana : collaboratif d'equipe, $15-30+/membre.

### Cited Findings
**Capacities**
- Web, Mac, Windows, Linux, iOS, Android sur tous les plans ; partage en lecture seule ; pas de plan equipe ("designed for individuals") - [pricing](https://capacities.io/pricing)
- Prix : Basic gratuit ; Pro $119.88/an (affiche $9.99/mois annuel ; $11.99 mensuel selon donnees structurees) ; Believer $149.88/an ; add-on Plus $8.33/mois annuel - [pricing](https://capacities.io/pricing) (incoherences internes a la page)
- API 2.0 (juillet 2026) : REST CRUD complet, cle et OAuth 2.1 PKCE, SDK TypeScript ; roadmap SDK Python, CLI, integrations no-code ; upload de fichiers via API/MCP (Release 68) - [Releasebot](https://releasebot.io/updates/capacities)

**Heptabase**
- Mac (Intel/Apple Silicon), Windows, Linux, iOS, Android ; "Real-time collaboration" ; invites illimitees de collaborateurs des Pro - [heptabase.com](https://heptabase.com/), [pricing](https://heptabase.com/pricing)
- Prix : Pro $8.99/mois, Premium $17.99, Premium+ $53.99 ; annuel -25 % - [pricing](https://heptabase.com/pricing)
- Niveaux de permission revus (qui peut highlighter, parser des PDF) en mars 2026 - [changelog](https://wiki.heptabase.com/changelog)
- MCP 65 outils, plugin pour Claude Code, ChatGPT, Codex, Grok ; CLI 0.2 -> 0.13 en 2026 (whiteboards, tags, fichiers, PDF, transcripts, import d'images) - [heptabase.com](https://heptabase.com/), [changelog](https://wiki.heptabase.com/changelog)

**Tana Outliner**
- Free $0 (3 workspaces), Plus $8/mois, Pro $14/mois ; -22 % en annuel ; -50 % etudiants/NGO ; partage public, protege par mot de passe en payant - [Tana Outliner pricing](https://outliner.tana.inc/pricing)
- Mac, Windows, Linux - [Tana pricing](https://tana.inc/pricing) ; apps mobiles - [Tana Outliner pricing](https://outliner.tana.inc/pricing)
- Outliner maintenu : "Tana Outliner is staying. Nothing is being taken away." - [The next chapter](https://outliner.tana.inc/blog/the-next-chapter-for-tana) ; Grim revient a la tete d'Outliner avec plus d'ingenieurs - [Tana Current Oct 2026](https://outliner.tana.inc/blog/tana-current-october-2026)

**Nouveau Tana**
- Free (jusqu'a 15 membres), Pro $15/membre/mois annuel (5 team spaces), Business a partir de $30 (illimite, roles, SSO en option), Enterprise sur devis (SSO, audit logs) - [Tana pricing](https://tana.inc/pricing)
- Mobile "from day one" pour le nouveau Tana - [The next chapter](https://outliner.tana.inc/blog/the-next-chapter-for-tana)

### Inferences
- Le nouveau Tana prefigure le "company brain" envisage par Brain (memoire partagee d'equipe + agents) mais par l'angle reunions ; Brain arrive par l'angle documents/connecteurs (S3, Drive, GitHub, GitLab), qu'aucun des trois ne couvre.

### Gaps
- Pas de connecteurs Drive/GitHub/GitLab/S3 trouves chez les trois.

## Q9 - Design system

### Takeaway
Les trois convergent sur Inter comme police d'interface, des neutres gris, peu de couleur, et un usage de la couleur comme marqueur semantique (types, tags). Aucun ne publie de design system public. Tana se distingue par une typographie plus editoriale (InterDisplay, Soehne, "Tana Serif") et une echelle d'accents Radix ; Heptabase par un fond gris tres clair/sombre (#f7f7f7 / #212121) et Instrument Sans sur le marketing ; Capacities ajoute des icones colorees et un ton plus "studio".

### Cited Findings
Observations par inspection du CSS public le 2026-12-20 (methode : telechargement des feuilles de style des apps web et sites marketing) :
- Capacities app (app.capacities.io) : @font-face Inter / Inter var ; variables `--font-sans`, `--font-mono` ; police "Press Start 2P" (pixel) aussi chargee - [app.capacities.io](https://app.capacities.io) ; site marketing en Inter (Regular/SemiBold) + `--font-display` - [capacities.io](https://capacities.io/)
- Heptabase app (app.heptabase.com) : Inter + KaTeX (maths) ; `--background-primary` #f7f7f7 (clair) / #212121 (sombre) - [app.heptabase.com](https://app.heptabase.com) ; site marketing : Inter + Instrument Sans, `--background-primary` #f7f7f7 / #222, texte #2e2e2e - [heptabase.com](https://heptabase.com/)
- Tana app (app.tana.inc) : Inter, InterDisplay, InterVariable, Soehne ; mono Monaco/Menlo - [app.tana.inc](https://app.tana.inc) ; site tana.inc : Inter, "Tana Serif", JetBrains Mono, Caveat (manuscrit) ; tokens `--accent-1..` mappes sur des echelles Radix Colors (amber, blue, bronze, crimson, cyan, gold, grass, gray...) - [tana.inc](https://tana.inc/)
- Capacities 2026 : icones colorees, inspector epinglable, nouveau style d'onglets (Release 67) ; layout desktop retravaille et unifie (pages, vues, calendrier, medias, reglages) (Release 71) ; Mobile 2.0 avec Home/Search (Release 68) ; undo/redo en boutons flottants mobile (Release 74) ; side panel avec plusieurs chats concurrents et drag & drop vers side panel (Release 66) - [Releasebot](https://releasebot.io/updates/capacities)
- Capacities positionnement : "A studio for your mind" ; "No configuration, no markdown to memorize, no plugin rabbit holes" - [capacities.io](https://capacities.io/)
- Heptabase 2026 : theme systeme sur desktop (20 janv.) ; AI Tutor dans la sidebar droite (23 juin) ; chats IA ouvrables en onglets (23 juil.) ; dialogues mobiles "Liquid Glass" (2 nov.) ; grille pointillee + snap, smart guides, minimap sur le canvas - [changelog](https://wiki.heptabase.com/changelog)
- Tana Outliner : chats IA dans la sidebar, "Ask AI about this content" sur n'importe quel panel, command line (ex. "Generate image with AI") - [Tana AI](https://outliner.tana.inc/learn/features/tana-ai) ; option "Collapse hidden fields", lanes, grouped views (densite ajustable) - [Tana Current Oct 2026](https://outliner.tana.inc/blog/tana-current-october-2026)

### Inferences
- Patterns de navigation partages : sidebar gauche (espaces/types), onglets, panneau droit (inspector/IA), command palette. Brain peut reprendre ce squelette sans risque d'originalite mal placee.
- L'IA migre vers un panneau lateral persistant (Capacities side panel, Heptabase sidebar droite, Tana sidebar) : c'est l'emplacement attendu pour le futur chat RAG de Brain.
- Densite : Tana = la plus dense (outliner, fields inline) ; Heptabase = aeree (canvas) ; Capacities = intermediaire, orientee "pages".

### Gaps
- Aucun design system public, brand guidelines ou article de design officiel trouve pour les trois (recherche non exhaustive faute de budget d'appels).
- Les observations CSS refletent les sites web/apps web ; les apps desktop/mobile natives peuvent differer (Heptabase "Liquid Glass" sur iOS).
- Palettes d'accent applicatives (couleurs de types Capacities, couleurs de cartes Heptabase, couleurs de supertags Tana) non extraites [non verifie 2026 : les trois permettent de colorer types/cartes/tags].

## Q10 - Ce que Brain devrait prendre / eviter

### Takeaway
Prendre : capture multi-canal (Capacities), canvas soigne + PDF (Heptabase), voix -> structure (Tana), MCP/CLI (les trois). Eviter : schema manuel lourd (Tana), credits opaques, cloud-only, dispersion produit.

### Cited Findings
- Base factuelle : voir Q1-Q9 (toutes les affirmations ci-dessous en derivent).

### Inferences
**Capacities**
- Prendre : "Related Content" + "Unlinked Mentions" comme surface des liens implicites ([capacities.io](https://capacities.io/)) ; capture via messageries/email gratuite ; version history appliquee aussi aux editions faites par des agents MCP (Release 71) ; types d'objets simples avec proprietes par defaut.
- Eviter : semantique reserve au payant et cote cloud ; donnees locales dans un format opaque ; absence de collaboration (bloquant pour un futur "company brain").

**Heptabase**
- Prendre : qualite du canvas (snap, guides, minimap, sous-boards, sections) pour les boards de Brain ; flux "source longue -> cartes" (PDF, YouTube, web) ; agent qui organise l'inbox ; CLI pour agents de code.
- Eviter : IA limitee a 100 credits en Pro ; sync cloud non E2E (AWS) ; dependance a un seul paradigme spatial (pas d'outliner/objets riches).

**Tana (Outliner + nouveau Tana)**
- Prendre : memo vocal qui remplit automatiquement des champs ; live searches comme vues dynamiques sauvegardees ; instructions IA attachees aux types ; le constat que 94 % des nouveaux nodes arrivent via MCP (les agents deviennent le principal canal d'ecriture).
- Eviter : courbe d'apprentissage du modele node/supertag ; export lossy ; scission produit qui brouille le message (deux "Tana") ; tarification credits aux equivalences contradictoires.

### Gaps
- Pas d'avis utilisateurs 2026 quantitatifs (satisfaction, churn) lus dans le cadre de cette recherche.
