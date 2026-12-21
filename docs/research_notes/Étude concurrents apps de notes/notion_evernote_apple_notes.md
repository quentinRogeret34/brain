# Notion, Evernote, Apple Notes - fonctionnalites et design system (etat fin 2026)

Recherche effectuee le 2026-12-20. Legende : [CG] = connaissance generale non re-verifiee dans cette session (a confirmer avant publication). Les prix sont ceux vus en ligne en decembre 2026 sauf mention contraire.

## Q1 - Notion : fonctionnalites (capture, edition, organisation, liens, recherche, IA, sync, plateformes, prix)

### Takeaway
Notion est en 2026 un "workspace d'agents" : editeur par blocs + bases de donnees, avec une IA tres agressive (Notion Agent, Custom Agents, Notetaker, 150+ connexions MCP, choix de modeles GPT/Claude/Kimi, systeme de credits depuis octobre 2026). Point faible structurel pour Brain : cloud-first, offline partiel (50 lignes de base max), pas de graph view ni de liens automatiques entre notes.

### Cited Findings
**Prix et plans**
- 4 plans : Free 0, Plus 10 USD/membre/mois (annuel) ou 12 USD (mensuel), Business 20 USD (annuel) ou 24 USD (mensuel), Enterprise sur devis - [Breeze, sept. 2026](https://www.breeze.pm/articles/notion-ai-pricing) (source concurrente de Notion, qui le declare). En EUR sur la page officielle : Plus 9,50 EUR, Business 19,50 EUR par siege/mois, "save up to 20%" en annuel - [notion.com/pricing](https://www.notion.com/pricing)
- Limites (page officielle) : historique de page 7 j (Free) / 30 j (Plus) / 90 j (Business) ; upload 5 MB par fichier en Free vs 5 GB sur plans payants ; stockage 512 MB (Free), 256 GB (Plus), 512 GB (Business) ; Free = stockage de blocs limite (au-dela, plus de nouveaux blocs) ; 10 invites externes en Free - [notion.com/pricing](https://www.notion.com/pricing)
- Enterprise : SAML SSO, SCIM, audit log, DLP/SIEM, export PDF du workspace, zero data retention chez les fournisseurs LLM - [notion.com/pricing](https://www.notion.com/pricing)
- Conflit : l'extraction de la page pricing a range Notion Agent / Custom Agents / Notetaker / Enterprise Search en "Enterprise only", alors que plusieurs sources indiquent que Business inclut Notion Agent, AI Meeting Notes et Enterprise Search - [notion.com/pricing](https://www.notion.com/pricing) vs [Breeze](https://www.breeze.pm/articles/notion-ai-pricing), [eesel](https://www.eesel.ai/blog/notion-pricing). Probablement un artefact d'extraction ; a verifier visuellement.

**IA (Notion AI / Agents)**
- Credits IA : chaque siege Business recoit 1 500 credits "Standard" + 500 "Select" par mois, non cumulables ni reportables ; credits supplementaires "Notion credits" a 10 USD / 1 000 (mensuel) ou 13 USD / 1 000 ; Free et Plus = essai limite, ne peuvent pas acheter de credits - [Breeze](https://www.breeze.pm/articles/notion-ai-pricing), [notion.com/pricing](https://www.notion.com/pricing)
- Bascule vers les credits : nouveaux workspaces Business/Enterprise le 19 oct. 2026, existants le 2 nov. 2026 ; AI Meeting Notes consomme des credits Standard a partir du 1er dec. 2026 - [Breeze](https://www.breeze.pm/articles/notion-ai-pricing) (dates annoncees a l'avance, a confirmer)
- 19 oct. 2026 "Agents, rebuilt" : agents avec leur propre ordinateur et navigateur, taches jusqu'a 24 h, mode "Review for me", routeur de modeles "Auto" (annonce ~90 % de cout en moins), BYOK (alpha privee Enterprise), possibilite d'utiliser un abonnement ChatGPT Plus/Pro/Go, nouveau systeme de credits - [Notion Releases](https://www.notion.com/releases)
- Notion 3.8 (13 oct. 2026) : 150+ connexions MCP pour les agents, Skills API synchronisant les skills vers ChatGPT et Claude, historique de versions avec attribution, permissions par colonne dans les bases, bases synchronisees GitHub / Jira / Salesforce, nouveaux modeles GPT 6.1-Sol, GPT-6 Luna, Opus 5.5, Sonnet 5.5 - [Notion Releases](https://www.notion.com/releases)
- Notion 3.7 (15 sept. 2026) : bibliotheque de skills (exportables en `SKILL.md` pour Claude Code, Codex, Cursor...), connexions MCP custom (GitHub...) en beta, app iOS "Notion Agents", sous-agents, Agent SDK en beta publique, modeles Opus 5, GPT-5.6 Sol, Kimi K3, "AI Search 50% faster" - [Notion Releases](https://www.notion.com/releases)
- Aout 2026 : selecteur de modeles avec scorecards vitesse/intelligence/cout et effort reglable ; agents qui proposent des modifications validees une par une ; controles admin des modeles autorises - [Notion Releases](https://www.notion.com/releases)
- 1er dec. 2026 : Notion Notetaker (transcription de reunions toutes visioconferences, resumes, actions, labels de locuteurs Zoom/Meet, sync calendrier) - [Notion Releases](https://www.notion.com/releases)
- 16 dec. 2026 : "Custom Blocks" en beta (blocs, vues de base ou pages generees a partir des donnees Notion via l'agent ou un coding agent) - [Notion Releases](https://www.notion.com/releases)
- Historique : Notion 3.0 (sept. 2025) = refonte de l'IA en agents ; Custom Agents lances en fevrier 2026, "plus d'un million" crees ; Developer Platform (mai 2026) avec Workers (code en sandbox), sync de bases depuis Salesforce/Zendesk - [Wikipedia](https://en.wikipedia.org/wiki/Notion_(productivity_software)), [Notion 3.0 release](https://notion.com/releases/2025-09-18)
- Notion 3.1 (nov. 2025) : onglet Meetings ; 3.2 (janv. 2026) : AI Notes sur mobile - [Notion 3.1](https://www.notion.com/en-gb/releases/2025-11-17), [Notion 3.2](https://www.notion.com/releases/2026-01-20)
- Notion Mail (lance avril 2025) : fermeture annoncee en juin 2026, effective le 22 sept. 2026 - [Wikipedia](https://en.wikipedia.org/wiki/Notion_(productivity_software)) (source unique, non verifiee sur notion.com)

**Sync, offline, stockage**
- Offline uniquement dans les apps desktop/mobile (pas web) ; plans payants = telechargement auto des pages recentes et favorites ; offline stocke par appareil ; une base telechargee = seulement les 50 premieres lignes de la premiere vue ; pas de partage/permissions hors ligne - [Notion Help](https://www.notion.com/help/guides/working-offline-in-notion-everything-you-need-to-know), [Use pages offline](https://www.notion.com/en-gb/help/use-pages-offline)
- Architecture : "offline forest" (arbres de raisons pour garder une page offline) - [Notion engineering blog](https://notion.com/blog/how-we-made-notion-available-offline)
- Plateformes : Windows, macOS, Android, iOS, Web - [Wikipedia](https://en.wikipedia.org/wiki/Notion_(productivity_software))

**Edition / organisation / liens / capture [CG]**
- [CG] Editeur par blocs, commandes `/`, Markdown shortcuts, embeds, bases de donnees avec proprietes et vues (table, board/kanban, calendrier, timeline, galerie, liste, chart, formulaires), templates, @mentions et backlinks, synced blocks, Web Clipper navigateur, share sheet mobile. Pas de graph view natif. Import Evernote/Markdown/HTML/CSV/Word ; export Markdown+CSV, HTML, PDF. API REST publique + integrations.

### Inferences
- L'IA de Notion est devenue un produit d'agents multi-modeles payant a l'usage ; la valeur "lier automatiquement mes notes" n'est pas leur pitch : leur focus est l'execution de taches et la recherche entreprise (connecteurs).
- Le modele credits + siege rend l'IA couteuse pour un individu (Free/Plus sans IA reelle) : un angle prix pour Brain (embeddings locaux, gratuits).
- Les Skills/MCP montrent que l'interop agents (Claude Code, ChatGPT) est devenue un standard attendu ; Brain devrait exposer un serveur MCP.

### Gaps
- Liste officielle des fonctionnalites IA incluses dans Business vs Enterprise : conflit non resolu (voir ci-dessus).
- Data residency (EU/US) non verifiee dans cette session.
- Releases janvier-juillet 2026 non lues en detail (page releases paginee).
- Capacites exactes de la recherche (OCR dans PDF/images) non verifiees.

## Q2 - Notion : design system

### Takeaway
Notion a une identite tres reconnaissable (monochrome, beaucoup de blanc, typo Inter, icones/emoji et covers de page, illustrations noir et blanc) mais pas de design system public documente avec tokens ; seule la typographie de marque est publiee.

### Cited Findings
- Typo de marque : une coupe d'Inter renommee "NotionInter", graisses principales Regular et Semi Bold, telechargeable depuis la page Typography - [Notion Typography (notion.site)](https://notion.notion.site/Typography-55a8984fad2f472eb14287b98d84010c) (page non rendue lors du fetch ; info relayee par le resume de recherche, a reverifier)
- Serif editorial "Lyon" (Commercial Type) et mono "Nitti" selon un site tiers, non confirme officiellement - [designyourway](https://www.designyourway.net/blog/notion-font/)
- Plusieurs "design systems Notion" circulant (DESIGN.md, shadcn) sont non officiels et declarent que couleurs/polices/espacements peuvent etre inexacts - [shadcn.io](https://www.shadcn.io/design/notion), [webdesignhot](https://webdesignhot.com/design.md/notion/)
- Elements UI recents : selecteur de modeles redessine (sept. 2026), parametres Connections redessines (oct. 2026), section "Developer" dans la sidebar (aout 2026) - [Notion Releases](https://www.notion.com/releases)
- [CG] Composants cles : sidebar gauche (workspace, Home, Search, Inbox, Teamspaces, Private, Favorites), header de page avec icone (emoji/icone/upload) + cover image, breadcrumb, menu `/`, toolbar flottante de selection, Quick Find/command palette (Cmd+K / Cmd+P), peek panel lateral. Theme clair/sombre ; 3 styles de police par page (Default sans, Serif, Mono), option "Small text" et "Full width" ; palette de 10 couleurs de texte/fond (gray, brown, orange, yellow, green, blue, purple, pink, red). Jeu d'icones Notion monochrome.

### Inferences
- La densite "papier blanc + typographie seule" et le controle par page (police, largeur) sont la reference du genre ; Brain peut s'en inspirer pour l'editeur tout en se differenciant par la visualisation des liens (graph, board).

### Gaps
- Aucune documentation officielle de tokens (couleurs hex, espacements, rayons) trouvee ; valeurs hex des couleurs de texte Notion non verifiees.
- Page Typography non lisible via fetch (rendu JS).

## Q3 - Evernote : fonctionnalites

### Takeaway
Evernote (Bending Spoons) a lance v11 le 19 janvier 2026 : AI Assistant (developpe avec OpenAI), recherche semantique par embeddings, AI Meeting Notes, connexion MCP, nouveau menu slash ; refonte des plans (Free tres limite a 50 notes, Starter, Advanced, Enterprise). C'est le concurrent le plus proche du pitch "recherche semantique + notes liees" de Brain, mais 100 % cloud et cher.

### Cited Findings
**Version 11 (19 janv. 2026)**
- AI Assistant : chat qui cherche dans les notes, genere/edite du contenu, deplace des notes entre carnets/espaces, ajoute des tags existants, peut chercher sur le web ; "developed in close collaboration with OpenAI", modele non nomme ; Desktop et Web uniquement au lancement - [Evernote blog v11](https://evernote.com/blog/introducing-v11), [BusinessWire](https://www.businesswire.com/news/home/20260119103272/en)
- Semantic Search : recherche par le sens via embeddings, fait remonter des notes au sujet proche sans mots communs, peut afficher une courte reponse IA ; desactivable (Settings > Preferences > AI features) ; traitement sur les serveurs d'Evernote, notes non utilisees pour entrainer des modeles - [Evernote Help - Semantic search](https://help.evernote.com/hc/en-us/articles/45706285591955-Semantic-search) (via resume de recherche ; page help bloquee 403 au fetch direct)
- AI Meeting Notes : enregistrement presentiel/visio, transcription avec reconnaissance des locuteurs + resume, limite 1 h par enregistrement ; Desktop, Mobile, Web - [Evernote blog v11](https://evernote.com/blog/introducing-v11)
- Editeur v11 : menu d'insertion renforce, nouveau menu slash, apercus de liens inline personnalises, calculs mathematiques inline ; compte deplace en bas de la sidebar - [Evernote blog v11](https://evernote.com/blog/introducing-v11)
- Features en preview pour clients payants des v10 en 2025 avant la v11 - [Evernote 2025 recap](https://evernote.com/en-us/blog/2025-recap), [AlternativeTo oct. 2025](https://alternativeto.net/news/2025/10/evernote-v11-debuts-ai-assistant-semantic-search-and-smarter-meeting-notes)

**Plans**
- Page officielle (sans prix affiches) : Free = 50 notes, 1 carnet, 20 tags, 1 Go, 1 appareil ; Starter = 1 000 notes, 20 carnets, 100 tags, 5 Go, 3 appareils ; Advanced = illimite (avec "safeguard limits") ; Flexible (equipes, a partir de 4 appareils/siege) ; Unlimited (sur devis) - [evernote.com/compare-plans](https://evernote.com/compare-plans)
- Fonctions IA listees sur la page plans : AI Assistant, Semantic Search, AI Transcribe, AI Edit (ecrire, resumer, nettoyer, traduire), AI Cleanup (mobile), "MCP connection" (utiliser ses notes depuis Claude, ChatGPT et autres outils MCP) - [evernote.com/compare-plans](https://evernote.com/compare-plans)
- Prix (tiers) : Starter 99 USD/an (8,25/mois), Advanced 249,99 USD/an (20,83/mois) - [eesel, maj juin 2026](https://www.eesel.ai/blog/evernote-pricing)
- Conflit sur le gating IA : eesel dit Semantic Search / AI Edit / Transcribe reserves a Advanced ; l'aide Evernote indiquerait que les deux plans payants incluent AI Edit et Transcribe ; Chargebee dit IA sur tous les plans - [eesel](https://www.eesel.ai/blog/evernote-pricing), [Evernote Help](https://help.evernote.com/hc/en-us/articles/46317642175763), [Chargebee](https://www.chargebee.com/pricing-repository/evernote/). Non resolu.
- Starter et Advanced remplacent Personal et Professional ; Enterprise remplace Teams, avec "Enterprise Flexible" pour petites structures - [Evernote blog v11](https://evernote.com/blog/introducing-v11)
- Reaction utilisateurs negative sur la hausse de prix - [TidBITS forum](https://talk.tidbits.com/t/evernote-2026-price-tiers-floored-me/33792), [Android Central](https://www.androidcentral.com/apps-software/evernote-is-getting-even-more-expensive-so-im-ditching-it-and-moving-to-notesnook)
- Offline notes et envoi par email listes dans les "core features" sans detail de plan ; Starter inclut l'offline selon eesel - [evernote.com/compare-plans](https://evernote.com/compare-plans), [eesel](https://www.eesel.ai/blog/evernote-pricing)

**Capture / organisation / recherche [CG]**
- [CG] Web Clipper (article, page, capture d'ecran), email-in vers adresse dediee, scan de documents mobile, OCR historique du texte dans images et PDF (recherche "texte dans les images"), notes audio, carnets + piles de carnets + tags + Spaces, Home avec widgets, Tasks et integration Google Calendar, liens internes entre notes (pas de graph view), templates. Export ENEX/HTML ; import par de nombreux concurrents via ENEX. Chiffrement de texte selectionne (mot de passe). Pas de chiffrement de bout en bout global.

### Inferences
- Evernote valide le marche "embeddings + related notes" grand public, mais en cloud OpenAI ; Brain peut se differencier par embeddings locaux et privacy.
- Le plafond de 50 notes en Free et le prix Advanced creent une base d'utilisateurs historiques mecontents - cible naturelle (importeur ENEX prioritaire pour Brain).
- La connexion MCP officielle confirme que "notes accessibles depuis les assistants" est devenu un standard.

### Gaps
- Prix officiels non visibles sur evernote.com (pages de checkout) ; gating IA par plan non resolu.
- Pages help Evernote en 403 au fetch : quotas IA, regions de donnees non verifies.
- Etat 2026 de l'OCR PDF et du Web Clipper non re-verifie.

## Q4 - Evernote : design system

### Takeaway
Nouvelle identite avec v11 (janv. 2026) : logo et logotype revus (elephant conserve, wordmark passe d'un serif a un sans-serif arrondi), palette "plus pure" ; aucune doc publique de tokens trouvee.

### Cited Findings
- v11 introduit "a new Evernote logo and logotype, a refreshed website, and a more unified visual identity" - [Evernote blog v11](https://evernote.com/blog/introducing-v11)
- Wordmark passe d'un serif classique a un sans-serif arrondi ; elephant (nomme Mads) a trompe raccourcie, oreilles plus rondes, oeil reprenant la coupe du nouveau "e" ; nouvelle palette mais sans valeurs publiees - [logos-world](https://logos-world.net/evernote-unveils-new-logo-and-brand-identity/), [designcompass, oct. 2025](https://designcompass.org/en/2025/10/31/evernote-new-logo/)
- Logo devoile fin 2025, deploye avec v11 en janvier 2026 - [designcompass](https://designcompass.org/en/2025/10/31/evernote-new-logo/), [BusinessWire](https://www.businesswire.com/news/home/20260119103272/en)
- Elements UI : compte en bas de sidebar, nouveau menu slash, toolbar mobile redessinee annoncee "coming soon" - [Evernote blog v11](https://evernote.com/blog/introducing-v11)
- [CG] Vert Evernote comme couleur d'accent historique ; sidebar sombre ou claire, liste de notes + editeur (layout 3 colonnes), theme sombre disponible.

### Inferences
- Evernote converge vers les codes Notion (slash menu, sidebar) : la differenciation par le design pur devient difficile ; Brain doit se distinguer par les vues relationnelles (board, graph, related notes visibles).

### Gaps
- Pas de valeurs hex, police UI produit ni guidelines de marque publiques trouvees.

## Q5 - Apple Notes : fonctionnalites

### Takeaway
Apple Notes reste l'app gratuite, native et integree a iCloud : capture tres rapide, scan + OCR, recherche dans images/handwriting, tags, smart folders, liens entre notes (>>). iOS 26 a ajoute import/export Markdown et resumes d'appels ; iOS 27 (sept. 2026) ajoute liens vers sections, copier/coller Markdown, separateurs et l'integration du nouveau "Siri AI". Pas de Q&A IA sur les notes ni de suggestions de notes liees.

### Cited Findings
**iOS 27 / macOS 27 (WWDC juin 2026, sortie sept. 2026)**
- Liens vers une section d'une note (Add Link > Link to Section, liste des titres) pour construire une table des matieres - [9to5Mac sept. 2026](https://9to5mac.com/2026/09/28/heres-everything-new-for-apple-notes-in-ios-27/), [MacRumors juin 2026](https://macrumors.com/2026/06/17/ios-27-apple-notes-app-new-features)
- "Copy as Markdown" ; coller du Markdown le convertit en texte riche ; lignes de separation - [9to5Mac](https://9to5mac.com/2026/09/28/heres-everything-new-for-apple-notes-in-ios-27/)
- Siri AI peut creer/ajouter du contenu dans une note nommee, y compris des reponses de l'app Siri (iPhone 15 Pro et plus) - [9to5Mac](https://9to5mac.com/2026/09/28/heres-everything-new-for-apple-notes-in-ios-27/), [Tom's Guide](https://tomsguide.com/phones/apple-gave-the-notes-app-massive-upgrades-in-ios-27-and-now-its-a-legitimate-writing-tool)
- Image Playground integre : nouveau modele generatif sur Private Cloud Compute, images photorealistes, filigrane SynthID - [9to5Mac](https://9to5mac.com/2026/09/28/heres-everything-new-for-apple-notes-in-ios-27/)
- macOS 27 s'appelle "Golden Gate" selon MacRumors - [MacRumors](https://macrumors.com/2026/06/10/apple-lists-250-changes-ios-27-and-more/)

**iOS 26 (sept. 2025)**
- Import/export Markdown ; auparavant seul export PDF - [9to5Mac](https://9to5mac.com/2026/09/28/heres-everything-new-for-apple-notes-in-ios-27/), [MacRumors iOS 26 guide](https://www.macrumors.com/guide/ios-26-notes-app-reminders-app/)
- Enregistrements et transcriptions d'appels sauvegardes dans Notes, avec resume Apple Intelligence sur appareils compatibles ; toolbar adaptative ; stylo "reed pen" ; Notes arrive sur Apple Watch - [MacRumors iOS 26 guide](https://www.macrumors.com/guide/ios-26-notes-app-reminders-app/), [heise](https://heise.de/-10481776)
- Apple Intelligence requiert iPhone 15 Pro ou plus recent - [MacRumors Apple Intelligence iOS 26](https://macrumors.com/guide/ios-26-apple-intelligence-features)

**Recherche / organisation (Apple Support)**
- Recherche dans tags, texte tape et manuscrit, objets dans les images (ex. "bike"), texte dans documents scannes (recus, factures) - [iPhone User Guide](https://support.apple.com/en-ie/guide/iphone/search-notes-iphb8628c6b8/ios), [Apple Support 118442](https://support.apple.com/en-al/118442)
- Sur Mac, recherche dans le corps des notes et les noms de fichiers joints ; notes verrouillees : seul le titre apparait - [Notes for Mac guide](https://support.apple.com/guide/notes/not18ab658ed/mac)
- Tags (#cuisine) tapes ou manuscrits ; Smart Folders par filtres (date, checklists, pieces jointes...) ; liens entre notes via ">>" - [Apple Support 118442](https://support.apple.com/en-al/118442), [App Store - Notes](https://apps.apple.com/sa/app/notes/id1110145109)

**[CG] Autres**
- [CG] Capture : Quick Note (coin d'ecran / Cmd+Q-like sur Mac, Control Center iOS), share sheet systeme, scan de documents, dictee, enregistrement audio avec transcription (iOS 18), Math Notes, Writing Tools (reecriture, resume, ton) d'Apple Intelligence, Image Wand. Tableaux simples, checklists, titres, sections repliables. Collaboration iCloud (notes et dossiers partages, permissions lecture/ecriture, mentions @, activite). Stockage iCloud (plan gratuit 5 Go), chiffrement de bout en bout si Advanced Data Protection active ; notes verrouillees par mot de passe/Face ID. Plateformes Apple uniquement + iCloud.com web. Pas d'API publique, pas de plugins ; automatisation via Raccourcis. Prix : gratuit (stockage iCloud+ payant).

### Inferences
- Apple Notes fixe la barre de la capture sans friction et de l'OCR "invisible" ; c'est le minimum attendu pour Brain sur mobile (share sheet + scan + OCR indexe).
- L'arrivee tardive du Markdown montre une demande utilisateur forte pour la portabilite ; Brain local-first en Markdown est un argument.
- Apple n'offre aucune liaison semantique automatique ni Q&A sur les notes en 2026 : espace libre pour Brain sur Apple.

### Gaps
- Pas de source verifiant si Siri AI peut repondre a des questions sur l'ensemble des notes (RAG personnel) en iOS 27.
- Details chiffrement / ADP non re-verifies dans cette session.
- Nouveautes macOS 27 specifiques a Notes non trouvees.

## Q6 - Apple Notes : design system

### Takeaway
Apple Notes suit le Human Interface Guidelines public (seul des trois a avoir un design system public complet) : SF Pro, Liquid Glass depuis iOS 26 (controles flottants translucides), accent jaune historique, densite elevee type liste/dossiers ; iOS 27 a rafraichi l'icone et les icones de dossiers partages.

### Cited Findings
- Liquid Glass : materiau dynamique combinant proprietes optiques du verre et fluidite ; couche fonctionnelle flottant au-dessus du contenu, qui s'adapte a ce qui est derriere (contrairement aux anciens materiaux clair/sombre fixes) - [Apple Developer - Liquid Glass](https://developer.apple.com/documentation/technologyoverviews/liquid-glass.md), [WWDC25 session 356](https://developer.apple.com/videos/play/wwdc2025/356/)
- HIG mise a jour en 2025 (Materials, Motion, Layout, Color pour Liquid Glass ; Dynamic Type deplace sur la page Typography en mars 2025) - [Apple Design - What's new](https://developer.apple.com/design/whats-new)
- Typo affinee, plus grasse et alignee a gauche dans alertes et onboarding - [WWDC25 session 219](https://developer.apple.com/videos/play/wwdc2025/219/)
- iOS 27 Notes : nouvelle icone d'app, mises a jour Liquid Glass des boutons et menus, dossier "Shared" en haut de la liste avec nouvelle icone - [9to5Mac](https://9to5mac.com/2026/09/28/heres-everything-new-for-apple-notes-in-ios-27/)
- iOS 26 : toolbar adaptative au-dessus du clavier selon le contexte (saisie vs edition) - [MacRumors iOS 26 guide](https://www.macrumors.com/guide/ios-26-notes-app-reminders-app/)
- [CG] Police systeme SF Pro / SF Pro Rounded, SF Symbols pour l'iconographie, couleurs systeme semantiques (label, systemBackground) avec accent jaune pour Notes ; mode clair/sombre automatique ; navigation par split view 3 colonnes (dossiers / liste / note) sur Mac et iPad, pile de navigation sur iPhone ; vue galerie optionnelle ; papier ligne/quadrille en option.

### Inferences
- Pour une app Tauri multi-plateforme, reprendre strictement Liquid Glass n'est ni possible ni souhaitable ; mais respecter Dynamic Type, mode sombre automatique, SF Symbols-like et les gestes natifs sur iOS evitera l'effet "web app".

### Gaps
- Pas de revisions HIG 2026 trouvees ; specs exactes de l'accent jaune Notes non verifiees.

## Q7 - Ce que Brain doit prendre / eviter

### Takeaway
Prendre : l'editeur bloc + slash de Notion, la capture/OCR invisible d'Apple Notes, la recherche semantique + MCP d'Evernote. Eviter : IA cloud payee a l'usage, offline partiel, plafonds agressifs sur le gratuit.

### Cited Findings
- Notion offline limite a 50 lignes par base et par appareil - [Notion Help](https://www.notion.com/help/guides/working-offline-in-notion-everything-you-need-to-know)
- Notion IA payante via credits, absente en Free/Plus - [Breeze](https://www.breeze.pm/articles/notion-ai-pricing)
- Evernote Free limite a 50 notes / 1 appareil - [evernote.com/compare-plans](https://evernote.com/compare-plans)
- Evernote : semantic search par embeddings sur serveurs Evernote, IA developpee avec OpenAI - [Evernote blog v11](https://evernote.com/blog/introducing-v11)
- Apple Notes : OCR / recherche d'objets dans images, Markdown import/export (iOS 26) et copy as Markdown (iOS 27) - [Apple Support](https://support.apple.com/en-ie/guide/iphone/search-notes-iphb8628c6b8/ios), [9to5Mac](https://9to5mac.com/2026/09/28/heres-everything-new-for-apple-notes-in-ios-27/)

### Inferences
**Notion**
- Prendre : editeur par blocs + `/`, proprietes typees et vues multiples (board/kanban) d'une meme collection, icone + cover par page, controle police/largeur par page, export de "skills"/serveur MCP, mode "suggest edits" pour l'IA (validation ligne par ligne).
- Eviter : offline de seconde classe, IA par credits opaques, complexite (trop de concepts pour un usage perso), absence de graph/liens automatiques.

**Evernote**
- Prendre : "smart notes" semantiques dans la recherche, reponse courte IA au-dessus des resultats, transcription de reunions avec locuteurs, connexion MCP, Web Clipper + email-in, possibilite de desactiver l'IA.
- Eviter : tout cloud (traitement serveur + OpenAI), Free paralysant, hausses de prix qui ont aliene la base ; prevoir un importeur ENEX pour capter les deçus.

**Apple Notes**
- Prendre : friction quasi nulle (Quick Note, share sheet, scan), OCR et recherche d'objets indexes automatiquement, tags inline `#`, smart folders a filtres, liens `>>` et liens de section, Markdown natif en entree/sortie, respect des conventions natives (mode sombre, Dynamic Type).
- Eviter : enfermement plateforme (Apple only, pas d'API), absence de liens/graph explicites et d'IA de recuperation sur les notes.

### Gaps
- Aucune des trois apps ne propose un graph view ou des related-notes visibles en permanence dans l'editeur (Evernote les montre seulement dans la recherche semantique, selon les sources consultees) ; a confirmer par test direct.
