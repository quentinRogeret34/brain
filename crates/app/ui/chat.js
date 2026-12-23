(() => {
  const DEFAULT_AGENTS = [
    {
      id: "chat",
      label: "Chat",
      description: "Interroge tes notes avec citations [[Titre]].",
      placeholder: "Pose une question sur tes notes...",
      supports_web: false,
    },
    {
      id: "redacteur",
      label: "Rédacteur",
      description: "Reformule, structure ou améliore la note active via proposition.",
      placeholder: "Comment améliorer ou structurer cette note ?",
      supports_web: false,
    },
    {
      id: "recherche",
      label: "Recherche",
      description: "Cherche sur le web et propose une note sourcée reliée à ton savoir.",
      placeholder: "Quel sujet explorer sur le web ?",
      supports_web: true,
    },
    {
      id: "mermaid",
      label: "Mermaid",
      description: "Crée ou corrige des diagrammes Mermaid prêts à insérer.",
      placeholder: "Décris le diagramme à générer...",
      supports_web: false,
    },
    {
      id: "classifieur",
      label: "Classifieur",
      description: "Propose un board, un statut et des liens [[ ]] sans rien modifier seul.",
      placeholder: "Analyse cette note et propose son classement...",
      supports_web: false,
    },
    {
      id: "coach",
      label: "Coach",
      description: "Rappel actif et interrogation élaborative pour ancrer tes idées.",
      placeholder: "Demande des questions pour tester ta compréhension...",
      supports_web: false,
    },
  ];

  const AGENT_STARTERS = {
    chat: [
      "Résume les points clés de ce contexte",
      "Quelles notes sont liées à cette idée ?",
      "Quelles contradictions ou angles morts vois-tu ?",
    ],
    redacteur: [
      "Clarifie et structure cette note avec des titres",
      "Rends le style plus concis sans perdre d'idées",
      "Extrais les actions concrètes en liste de tâches",
    ],
    recherche: [
      "Fais une synthèse sourcée sur ce sujet",
      "Compare les meilleures approches actuelles",
      "Trouve des références clés à relier à mes notes",
    ],
    mermaid: [
      "Transforme cette note en organigramme Mermaid",
      "Dessine un diagramme de séquence de ce flux",
      "Crée une carte mentale des concepts clés",
    ],
    classifieur: [
      "Propose le meilleur board, statut et liens [[ ]]",
      "Quelles notes existantes devrais-je lier ici ?",
      "Dois-je épingler ou découper cette note ?",
    ],
    coach: [
      "Pose-moi 3 questions de rappel actif",
      "Trouve les failles de mon raisonnement",
      "Fais-moi reformuler l'idée principale avec mes mots",
    ],
  };

  const TOOL_LABELS = {
    search_notes: "Recherche dans les notes",
    read_note: "Lecture d'une note",
    list_boards: "Liste des boards",
    get_backlinks: "Rétroliens",
    list_due_reviews: "Notes à réviser",
    web_search: "Recherche web",
    propose_edit: "Proposition d'édition",
    propose_insert: "Proposition d'insertion",
    propose_note: "Proposition de note",
    propose_board: "Proposition de board",
    propose_classify: "Proposition de classement",
  };

  const EXTRA_ICONS = {
    send: [
      ["path", { d: "M14.536 21.686a.5.5 0 0 0 .937-.024l6.5-19a.496.496 0 0 0-.635-.635l-19 6.5a.5.5 0 0 0-.024.937l7.93 3.18a2 2 0 0 1 1.112 1.11z" }],
      ["path", { d: "m21.854 2.147-10.94 10.939" }],
    ],
    square: [["rect", { width: "14", height: "14", x: "5", y: "5", rx: "2" }]],
    "at-sign": [
      ["circle", { cx: "12", cy: "12", r: "4" }],
      ["path", { d: "M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8" }],
    ],
    lock: [
      ["rect", { width: "18", height: "11", x: "3", y: "11", rx: "2", ry: "2" }],
      ["path", { d: "M7 11V7a5 5 0 0 1 10 0v4" }],
    ],
    "file-plus": [
      ["path", { d: "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z" }],
      ["path", { d: "M14 2v4a2 2 0 0 0 2 2h4" }],
      ["path", { d: "M9 15h6" }],
      ["path", { d: "M12 18v-6" }],
    ],
    "corner-down-left": [
      ["polyline", { points: "9 10 4 15 9 20" }],
      ["path", { d: "M20 4v7a4 4 0 0 1-4 4H4" }],
    ],
    "message-square": [
      ["path", { d: "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" }],
    ],
    "alert-circle": [
      ["circle", { cx: "12", cy: "12", r: "10" }],
      ["line", { x1: "12", x2: "12", y1: "8", y2: "12" }],
      ["line", { x1: "12", x2: "12.01", y1: "16", y2: "16" }],
    ],
  };

  function uiIcon(name) {
    if (document.getElementById(`i-${name}`) && typeof icon === "function") {
      return icon(name);
    }
    const defs = EXTRA_ICONS[name];
    if (!defs) return typeof icon === "function" ? icon("sparkles") : el("span");
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("class", "icon");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    for (const [tag, attrs] of defs) {
      const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
      for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
      svg.append(node);
    }
    return svg;
  }

  function safeJsonParse(raw, fallback) {
    if (Array.isArray(raw)) return raw;
    if (!raw || typeof raw !== "string") return fallback;
    try {
      const parsed = JSON.parse(raw);
      return parsed ?? fallback;
    } catch {
      return fallback;
    }
  }

  const chat = {
    container: null,
    initialized: false,
    loaded: false,
    open: false,
    agents: [...DEFAULT_AGENTS],
    agent: "chat",
    scope: "note", // "note" | "board" | "all"
    attachedIds: [],
    threads: [],
    threadId: null,
    messages: [],
    streaming: false,
    streamMsg: null,
    streamRunId: 0,
    cancelledRunId: 0,
    stepsCollapsed: new Map(),
    proposalStates: new Map(), // proposal.id -> "applied" | "ignored"
    threadMenuOpen: false,
    mention: { open: false, query: "", index: 0, triggerStart: -1 },
    effectiveBackend: null,
    rafId: null,
    listenersBound: false,
    refs: {},
  };

  /* Helpers */

  function currentAgentSpec() {
    return chat.agents.find((a) => a.id === chat.agent) ?? chat.agents[0] ?? DEFAULT_AGENTS[0];
  }

  function currentScopeId() {
    if (chat.scope === "note") return state.view === "note" ? state.note?.id ?? null : null;
    if (chat.scope === "board") {
      if (state.view === "board") return state.boardId ?? null;
      if (state.view === "note") return state.note?.board_id ?? null;
      return null;
    }
    return null;
  }

  function effectiveScope() {
    if (chat.scope === "note" && state.view === "note" && state.note) return "note";
    if (chat.scope === "board" && currentScopeId()) return "board";
    if (chat.scope === "note" && currentScopeId()) return "note";
    if (chat.scope === "note") {
      if (state.view === "board" && state.boardId) return "board";
      return "all";
    }
    if (chat.scope === "board") return "all";
    return "all";
  }

  function findItemById(id) {
    if (!id) return null;
    if (state.note?.id === id) return state.note;
    return state.allItems.find((i) => i.id === id) ?? null;
  }

  function isContextPrivate() {
    const scope = effectiveScope();
    if (scope === "note" && state.note?.private) return true;
    return chat.attachedIds.some((id) => Boolean(findItemById(id)?.private));
  }

  function scopeLabel() {
    const scope = effectiveScope();
    if (scope === "note") {
      const title = state.note?.title?.trim();
      return title ? `Note : ${title}` : "Note active";
    }
    if (scope === "board") {
      const name = boardName(currentScopeId());
      return name ? `Board : ${name}` : "Board courant";
    }
    return "Toutes les notes";
  }

  function cycleScope() {
    const order = [];
    if (state.view === "note" && state.note) order.push("note");
    if (state.view === "board" ? state.boardId : state.note?.board_id) order.push("board");
    order.push("all");
    const idx = order.indexOf(effectiveScope());
    chat.scope = order[(idx + 1) % order.length];
    renderContextBar();
    persistThreadMeta();
  }

  async function persistThreadMeta() {
    if (!chat.threadId) return;
    try {
      await call("update_chat_thread", {
        id: chat.threadId,
        title: null,
        agent: chat.agent,
        scopeKind: effectiveScope(),
        scopeId: currentScopeId(),
      });
    } catch {
      // Non-blocking
    }
  }

  function normalizeMessage(raw) {
    return {
      id: raw.id ?? `msg-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
      thread_id: raw.thread_id ?? chat.threadId,
      role: raw.role ?? "assistant",
      content: raw.content ?? "",
      steps: raw.steps ?? safeJsonParse(raw.steps_json, []),
      proposals: raw.proposals ?? safeJsonParse(raw.proposals_json, []),
      citations: raw.citations ?? safeJsonParse(raw.citations_json, []),
      created_at: raw.created_at ?? Date.now(),
      streaming: Boolean(raw.streaming),
      error: raw.error ?? null,
    };
  }

  /** The backend's version replaces the streamed text: it has the proposals taken out of the answer. */
  function adoptFinalMessage(target, raw) {
    const final = normalizeMessage(raw);
    if (final.content || final.proposals.length) target.content = final.content;
    for (const key of ["steps", "proposals", "citations"]) {
      if (final[key].length) target[key] = final[key];
    }
    if (raw.id) target.id = raw.id;
  }

  function withoutProposalBlocks(content) {
    return content.replace(/```brain-proposal[\s\S]*?(\n```|$)/g, "").trimEnd();
  }

  /* Safe Markdown DOM renderer (pure DOM nodes) */

  function parseMentionLabel(raw) {
    const m = /^@([a-z0-9_]+):([a-z]+)\s+(.+)$/.exec(raw || "");
    if (!m) return null;
    return { connector: m[1], kind: m[2], title: m[3].trim() };
  }

  function renderUserMentions(text) {
    const frag = document.createDocumentFragment();
    const re = /\[@([a-z0-9_]+):([a-z]+)\s+([^\]]+)\]\(([^)\s]+)\)|`@([a-z0-9_]+):([a-z]+)\s+([^`\n]+)`/g;
    let last = 0;
    let m;
    while ((m = re.exec(text || "")) !== null) {
      if (m.index > last) frag.append(document.createTextNode(text.slice(last, m.index)));
      const data = m[1]
        ? { connector: m[1], kind: m[2], title: m[3].trim(), url: m[4] }
        : { connector: m[5], kind: m[6], title: m[7].trim(), url: null };
      if (window.BrainConnectors?.createMentionChip) {
        frag.append(window.BrainConnectors.createMentionChip(data));
      } else {
        frag.append(document.createTextNode(m[0]));
      }
      last = re.lastIndex;
    }
    if (last < (text || "").length) frag.append(document.createTextNode(text.slice(last)));
    return frag;
  }

  function renderInline(text) {
    const frag = document.createDocumentFragment();
    const tokenRe =
      /\[\[([^\]|]+)(?:\|([^\]]+))?\]\]|`([^`\n]+)`|\*\*([^*\n]+)\*\*|\*([^*\n]+)\*|\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)/g;
    let last = 0;
    let match;
    while ((match = tokenRe.exec(text)) !== null) {
      if (match.index > last) {
        frag.append(document.createTextNode(text.slice(last, match.index)));
      }
      if (match[1] !== undefined) {
        const target = match[1].trim();
        const label = (match[2] ?? match[1]).trim();
        frag.append(
          el("button", {
            type: "button",
            class: "chat-wikilink",
            text: label,
            title: `Ouvrir « ${target} »`,
            onclick: () => {
              if (typeof openLink === "function") openLink(target);
            },
          }),
        );
      } else if (match[3] !== undefined) {
        const mention = parseMentionLabel(match[3]);
        if (mention && window.BrainConnectors?.createMentionChip) {
          frag.append(window.BrainConnectors.createMentionChip(mention));
        } else {
          frag.append(el("code", { class: "chat-inline-code", text: match[3] }));
        }
      } else if (match[4] !== undefined) {
        frag.append(el("strong", { class: "chat-strong", text: match[4] }));
      } else if (match[5] !== undefined) {
        frag.append(el("em", { text: match[5] }));
      } else if (match[6] !== undefined && match[7] !== undefined) {
        const mention = parseMentionLabel(match[6]);
        if (mention && window.BrainConnectors?.createMentionChip) {
          frag.append(window.BrainConnectors.createMentionChip({ ...mention, url: match[7] }));
        } else {
          frag.append(
            el("a", {
              class: "chat-ext-link",
              href: match[7],
              target: "_blank",
              rel: "noopener noreferrer",
              text: match[6],
            }),
          );
        }
      }
      last = tokenRe.lastIndex;
    }
    if (last < text.length) {
      frag.append(document.createTextNode(text.slice(last)));
    }
    return frag;
  }

  function insertTextIntoActiveNote(snippet) {
    if (state.view !== "note" || !state.note || typeof editor === "undefined") {
      toast("Ouvre une note pour y insérer ce contenu");
      return false;
    }
    const doc = editor.getDoc();
    const prefix = doc && !doc.endsWith("\n") ? "\n\n" : doc ? "\n" : "";
    editor.view.dispatch({
      changes: { from: doc.length, insert: prefix + snippet.trim() + "\n" },
    });
    toast("Inséré dans la note active");
    return true;
  }

  /** One element per line: WebKit takes over a second to lay out a long block in the code font as a single text. */
  function codeLines(code) {
    return el("code", {}, ...code.split("\n").map((line) => el("span", { class: "code-line", text: line || "\n" })));
  }

  function buildCodeBlock(lang, code) {
    const cleanLang = (lang || "").trim().toLowerCase();
    const isMermaid = cleanLang === "mermaid";
    const snippetForInsert = isMermaid ? `\`\`\`mermaid\n${code}\n\`\`\`` : cleanLang ? `\`\`\`${cleanLang}\n${code}\n\`\`\`` : code;

    return el(
      "div",
      { class: isMermaid ? "chat-code-block is-mermaid" : "chat-code-block" },
      el(
        "div",
        { class: "chat-code-head" },
        el("span", { class: "chat-code-lang", text: cleanLang || "code" }),
        el(
          "div",
          { class: "chat-code-actions" },
          el(
            "button",
            {
              type: "button",
              class: "chat-mini-btn",
              title: "Copier le bloc",
              onclick: async () => {
                await navigator.clipboard.writeText(code);
                toast("Code copié");
              },
            },
            uiIcon("copy"),
            el("span", { text: "Copier" }),
          ),
          el(
            "button",
            {
              type: "button",
              class: "chat-mini-btn",
              title: isMermaid ? "Insérer le diagramme dans la note" : "Insérer dans la note active",
              onclick: () => insertTextIntoActiveNote(snippetForInsert),
            },
            uiIcon("corner-down-left"),
            el("span", { text: "Insérer" }),
          ),
        ),
      ),
      el("pre", { class: "chat-code" }, codeLines(code)),
    );
  }

  function renderMarkdownDom(markdown) {
    const root = el("div", { class: "chat-md" });
    if (!markdown) return root;

    const lines = markdown.replace(/\r\n/g, "\n").split("\n");
    let i = 0;

    while (i < lines.length) {
      const line = lines[i];

      // Fenced code block
      const fenceMatch = line.match(/^```([\w-]*)\s*$/);
      if (fenceMatch) {
        const lang = fenceMatch[1];
        const buf = [];
        i += 1;
        while (i < lines.length && !lines[i].match(/^```\s*$/)) {
          buf.push(lines[i]);
          i += 1;
        }
        if (i < lines.length) i += 1; // consume closing fence
        root.append(buildCodeBlock(lang, buf.join("\n")));
        continue;
      }

      // Blank line
      if (!line.trim()) {
        i += 1;
        continue;
      }

      // Horizontal rule
      if (/^([-*_])\1{2,}\s*$/.test(line.trim())) {
        root.append(el("hr", { class: "chat-hr" }));
        i += 1;
        continue;
      }

      // Headings
      const headMatch = line.match(/^(#{1,3})\s+(.+)$/);
      if (headMatch) {
        const level = headMatch[1].length;
        const h = el(`h${level + 2}`, { class: `chat-h chat-h${level}` });
        h.append(renderInline(headMatch[2].trim()));
        root.append(h);
        i += 1;
        continue;
      }

      // Blockquote
      if (/^>\s?/.test(line)) {
        const quoteLines = [];
        while (i < lines.length && /^>\s?/.test(lines[i])) {
          quoteLines.push(lines[i].replace(/^>\s?/, ""));
          i += 1;
        }
        const bq = el("blockquote", { class: "chat-quote" });
        quoteLines.forEach((ql, idx) => {
          if (idx > 0) bq.append(el("br"));
          bq.append(renderInline(ql));
        });
        root.append(bq);
        continue;
      }

      // Unordered list
      if (/^\s*[-*+]\s+/.test(line)) {
        const ul = el("ul", { class: "chat-list" });
        while (i < lines.length && /^\s*[-*+]\s+/.test(lines[i])) {
          const itemText = lines[i].replace(/^\s*[-*+]\s+/, "");
          const li = el("li");
          li.append(renderInline(itemText));
          ul.append(li);
          i += 1;
        }
        root.append(ul);
        continue;
      }

      // Ordered list
      if (/^\s*\d+\.\s+/.test(line)) {
        const ol = el("ol", { class: "chat-list is-ordered" });
        while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
          const itemText = lines[i].replace(/^\s*\d+\.\s+/, "");
          const li = el("li");
          li.append(renderInline(itemText));
          ol.append(li);
          i += 1;
        }
        root.append(ol);
        continue;
      }

      // Paragraph (accumulate until blank or block starter)
      const para = [];
      while (
        i < lines.length &&
        lines[i].trim() &&
        !lines[i].match(/^```/) &&
        !lines[i].match(/^#{1,3}\s+/) &&
        !lines[i].match(/^>\s?/) &&
        !lines[i].match(/^\s*[-*+]\s+/) &&
        !lines[i].match(/^\s*\d+\.\s+/)
      ) {
        para.push(lines[i]);
        i += 1;
      }
      const p = el("p", { class: "chat-p" });
      para.forEach((pl, idx) => {
        if (idx > 0) p.append(el("br"));
        p.append(renderInline(pl));
      });
      root.append(p);
    }

    return root;
  }

  /* Compact line-by-line LCS diff for edit_note proposals */

  function computeLineDiff(oldText, newText) {
    const a = (oldText || "").replace(/\r\n/g, "\n").split("\n");
    const b = (newText || "").replace(/\r\n/g, "\n").split("\n");
    // Cap matrix size for responsiveness on very long notes
    if (a.length * b.length > 60000) {
      const out = [];
      const maxLen = Math.max(a.length, b.length);
      for (let i = 0; i < maxLen; i += 1) {
        if (a[i] === b[i]) out.push({ kind: "same", text: a[i] });
        else {
          if (i < a.length) out.push({ kind: "del", text: a[i] });
          if (i < b.length) out.push({ kind: "add", text: b[i] });
        }
      }
      return out;
    }

    const m = a.length;
    const n = b.length;
    const dp = Array.from({ length: m + 1 }, () => new Uint16Array(n + 1));
    for (let i = m - 1; i >= 0; i -= 1) {
      for (let j = n - 1; j >= 0; j -= 1) {
        dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
      }
    }

    const ops = [];
    let i = 0;
    let j = 0;
    while (i < m && j < n) {
      if (a[i] === b[j]) {
        ops.push({ kind: "same", text: a[i] });
        i += 1;
        j += 1;
      } else if (dp[i + 1][j] >= dp[i][j + 1]) {
        ops.push({ kind: "del", text: a[i] });
        i += 1;
      } else {
        ops.push({ kind: "add", text: b[j] });
        j += 1;
      }
    }
    while (i < m) ops.push({ kind: "del", text: a[i++] });
    while (j < n) ops.push({ kind: "add", text: b[j++] });

    // Keep changed lines + 1 line of context around each change
    const keep = new Set();
    ops.forEach((op, idx) => {
      if (op.kind !== "same") {
        if (idx > 0) keep.add(idx - 1);
        keep.add(idx);
        if (idx + 1 < ops.length) keep.add(idx + 1);
      }
    });

    const compact = [];
    let skipped = false;
    ops.forEach((op, idx) => {
      if (keep.has(idx)) {
        compact.push(op);
        skipped = false;
      } else if (!skipped) {
        compact.push({ kind: "sep", text: "…" });
        skipped = true;
      }
    });
    return compact;
  }

  /* Proposal Cards */

  async function applyProposal(proposal, cardNode) {
    const propId = proposal.id ?? `${proposal.kind}-${Date.now()}`;
    const btn = cardNode.querySelector(".chat-proposal-apply");
    if (btn) btn.disabled = true;

    try {
      await flushSave();
      const result = await call("apply_agent_proposal", { proposal });
      chat.proposalStates.set(propId, "applied");
      renderMessages();

      const itemId = result?.item_id ?? proposal.payload?.item_id ?? null;
      const revisionId = result?.revision_id ?? null;

      await refreshBoards();

      if (proposal.kind === "create_note") {
        toast(result?.message || `Note « ${proposal.payload?.title || UNTITLED} » créée`, {
          action: itemId ? "Ouvrir" : undefined,
          onAction: itemId ? () => openNote(itemId) : undefined,
        });
        if (state.view !== "note") await loadFeed();
      } else if (proposal.kind === "create_board") {
        toast(result?.message || "Board créé", {
          action: itemId ? "Ouvrir" : undefined,
          onAction: itemId ? () => go("board", itemId) : undefined,
        });
      } else if (proposal.kind === "edit_note" || proposal.kind === "insert_snippet") {
        if (itemId && state.view === "note" && state.note?.id === itemId) {
          await openNote(itemId);
        } else if (state.view !== "note") {
          await loadFeed();
        }
        toast(proposal.kind === "insert_snippet" ? "Extrait inséré dans la note" : "Modifications appliquées", {
          action: revisionId ? "Annuler" : undefined,
          onAction: revisionId
            ? async () => {
                await call("restore_revision", { revisionId });
                await refreshBoards();
                if (itemId && state.view === "note" && state.note?.id === itemId) await openNote(itemId);
                else if (state.view !== "note") await loadFeed();
                toast("Version précédente restaurée");
              }
            : undefined,
        });
      } else if (proposal.kind === "classify_note") {
        if (itemId && state.view === "note" && state.note?.id === itemId) {
          await openNote(itemId);
        } else if (state.view !== "note") {
          await loadFeed();
        }
        toast("Classement appliqué");
      } else {
        toast("Proposition appliquée");
      }
    } catch {
      if (btn) btn.disabled = false;
    }
  }

  function boardPathChip(path) {
    const name = path.map((part) => String(part).trim()).join(" / ");
    const known = state.boards.some((board) => boardPathName(board.id).toLowerCase() === name.toLowerCase());
    return el(
      "div",
      { class: "chat-classify-chips" },
      el("span", { class: "chip chat-classify-chip" }, uiIcon("folder"), el("span", { text: known ? name : `${name} (nouveau)` })),
    );
  }

  function renderProposalCard(proposal) {
    const propId = proposal.id ?? `${proposal.kind}-${proposal.title}`;
    const status = chat.proposalStates.get(propId) ?? proposal.status ?? "pending";
    const payload = proposal.payload ?? {};

    const kindLabels = {
      edit_note: "Modification proposée",
      insert_snippet: "Insertion proposée",
      create_note: "Nouvelle note proposée",
      create_board: "Nouveau board proposé",
      classify_note: "Classement proposé",
    };

    const card = el("div", {
      class: `chat-proposal${status === "applied" ? " is-applied" : status === "ignored" ? " is-ignored" : ""}`,
    });

    const head = el(
      "div",
      { class: "chat-proposal-head" },
      el("span", { class: "chat-proposal-badge" }, uiIcon("sparkles"), el("span", { text: kindLabels[proposal.kind] ?? "Proposition IA" })),
      status === "applied"
        ? el("span", { class: "chat-proposal-state is-done" }, uiIcon("check"), el("span", { text: "Appliqué" }))
        : status === "ignored"
          ? el("span", { class: "chat-proposal-state", text: "Ignoré" })
          : null,
    );
    card.append(head);

    if (proposal.title) {
      card.append(el("div", { class: "chat-proposal-title", text: proposal.title }));
    }
    if (proposal.summary && status === "pending") {
      card.append(el("p", { class: "chat-proposal-summary", text: proposal.summary }));
    }

    if (status === "pending") {
      if (Array.isArray(payload.board_path) && payload.board_path.length) card.append(boardPathChip(payload.board_path));
      if (proposal.kind === "edit_note") {
        const target = findItemById(payload.item_id) ?? state.note;
        const oldTitle = target?.title ?? "";
        const newTitle = payload.new_title ?? oldTitle;
        if (newTitle && newTitle !== oldTitle) {
          card.append(
            el(
              "div",
              { class: "chat-diff-title" },
              el("span", { class: "chat-diff-del", text: oldTitle || UNTITLED }),
              uiIcon("arrow-right"),
              el("span", { class: "chat-diff-add", text: newTitle }),
            ),
          );
        }
        const diffLines = computeLineDiff(target?.body ?? "", payload.new_body ?? "");
        const maxShow = 36;
        const shown = diffLines.slice(0, maxShow);
        if (shown.length) {
          const diffBox = el("div", { class: "chat-diff" });
          for (const row of shown) {
            const prefix = row.kind === "add" ? "+ " : row.kind === "del" ? "- " : row.kind === "sep" ? "" : "  ";
            diffBox.append(
              el("div", {
                class: `chat-diff-line is-${row.kind}`,
                text: `${prefix}${row.text}`,
              }),
            );
          }
          if (diffLines.length > maxShow) {
            diffBox.append(el("div", { class: "chat-diff-line is-sep", text: `+ ${diffLines.length - maxShow} lignes supplémentaires` }));
          }
          card.append(diffBox);
        }
      } else if (proposal.kind === "insert_snippet") {
        const snippet = payload.snippet ?? "";
        if (snippet) {
          card.append(el("pre", { class: "chat-proposal-snippet" }, codeLines(snippet)));
        }
      } else if (proposal.kind === "create_note") {
        const excerpt = (payload.body ?? "").trim().slice(0, 320);
        if (payload.title) {
          card.append(el("div", { class: "chat-proposal-note-title" }, uiIcon("lines"), el("span", { text: payload.title })));
        }
        if (excerpt) {
          card.append(el("p", { class: "chat-proposal-excerpt", text: excerpt + ((payload.body ?? "").length > 320 ? "…" : "") }));
        }
      } else if (proposal.kind === "classify_note") {
        const meta = el("div", { class: "chat-classify-chips" });
        const bName = payload.board_name ?? (payload.board_id ? boardName(payload.board_id) : null);
        if (bName) {
          meta.append(el("span", { class: "chip chat-classify-chip" }, uiIcon("folder"), el("span", { text: bName })));
        }
        if (payload.status) {
          const statusLabels = { active: "Actif", on_hold: "En pause", done: "Terminé", dropped: "Abandonné" };
          meta.append(
            el(
              "span",
              { class: "status-chip", "data-status": payload.status },
              el("span", { class: "status-dot" }),
              el("span", { text: statusLabels[payload.status] ?? payload.status }),
            ),
          );
        }
        if (payload.pin) {
          meta.append(el("span", { class: "chip chat-classify-chip" }, uiIcon("pin"), el("span", { text: "Épingler" })));
        }
        if (Array.isArray(payload.links)) {
          for (const link of payload.links) {
            meta.append(el("span", { class: "chip chat-classify-chip" }, uiIcon("link"), el("span", { text: `[[${link}]]` })));
          }
        }
        if (meta.childNodes.length) card.append(meta);
      }

      const primaryLabels = {
        edit_note: "Appliquer",
        insert_snippet: "Insérer",
        create_note: "Créer la note",
        create_board: "Créer le board",
        classify_note: "Appliquer",
      };

      const actions = el(
        "div",
        { class: "chat-proposal-actions" },
        el(
          "button",
          {
            type: "button",
            class: "btn btn-primary btn-sm chat-proposal-apply",
            text: primaryLabels[proposal.kind] ?? "Appliquer",
            onclick: () => applyProposal(proposal, card),
          },
        ),
        el(
          "button",
          {
            type: "button",
            class: "btn btn-secondary btn-sm",
            text: "Ignorer",
            onclick: () => {
              chat.proposalStates.set(propId, "ignored");
              renderMessages();
            },
          },
        ),
      );
      card.append(actions);
    }

    return card;
  }

  /* Tool steps timeline */

  function renderSteps(msg) {
    if (!msg.steps?.length) return null;
    const hasRunning = msg.steps.some((s) => s.status === "running");
    const collapsed = chat.stepsCollapsed.has(msg.id) ? chat.stepsCollapsed.get(msg.id) : !hasRunning && !msg.streaming;

    const wrap = el("div", { class: collapsed ? "chat-steps is-collapsed" : "chat-steps" });
    const count = msg.steps.length;
    const summaryText = hasRunning
      ? TOOL_LABELS[msg.steps[msg.steps.length - 1]?.tool] ?? msg.steps[msg.steps.length - 1]?.label ?? "En cours…"
      : `${count} étape${count > 1 ? "s" : ""}`;

    const toggle = el(
      "button",
      {
        type: "button",
        class: "chat-steps-toggle",
        "aria-expanded": String(!collapsed),
        onclick: () => {
          chat.stepsCollapsed.set(msg.id, !collapsed);
          renderMessages();
        },
      },
      uiIcon(collapsed ? "chevron-right" : "chevron-down"),
      hasRunning ? el("span", { class: "chat-step-spinner", "aria-hidden": "true" }) : null,
      el("span", { class: "chat-steps-label", text: summaryText }),
    );
    wrap.append(toggle);

    if (!collapsed) {
      const list = el("ul", { class: "chat-steps-list" });
      for (const step of msg.steps) {
        const status = step.status || "done";
        const friendly = step.label || TOOL_LABELS[step.tool] || step.tool || "Outil";
        list.append(
          el(
            "li",
            { class: `chat-step is-${status}` },
            status === "running"
              ? el("span", { class: "chat-step-spinner", "aria-hidden": "true" })
              : el("span", { class: `chat-step-dot is-${status}`, "aria-hidden": "true" }),
            el("span", { class: "chat-step-tool", text: friendly }),
            step.summary ? el("span", { class: "chat-step-summary", text: step.summary }) : null,
          ),
        );
      }
      wrap.append(list);
    }

    return wrap;
  }

  /* Citations */

  function renderCitations(citations) {
    if (!citations?.length) return null;
    const seen = new Set();
    const unique = citations.filter((c) => {
      const key = (c.id || c.title || "").toLowerCase();
      if (!key || seen.has(key)) return false;
      seen.add(key);
      return true;
    });
    if (!unique.length) return null;

    return el(
      "div",
      { class: "chat-citations" },
      ...unique.map((c) =>
        el(
          "button",
          {
            type: "button",
            class: "chat-citation",
            title: `Ouvrir « ${c.title || UNTITLED} »`,
            onclick: () => {
              if (c.id && typeof openNote === "function") openNote(c.id);
              else if (c.title && typeof openLink === "function") openLink(c.title);
            },
          },
          uiIcon("link"),
          el("span", { text: c.title || UNTITLED }),
        ),
      ),
    );
  }

  /* Message actions */

  async function createNoteFromMessage(content) {
    const firstHeading = content.match(/^#\s+(.+)$/m)?.[1]?.trim();
    const firstLine = content.trim().split("\n")[0]?.replace(/^[#>*-\s]+/, "").slice(0, 64).trim();
    const title = firstHeading || firstLine || "Note depuis le chat";
    const boardId = state.view === "board" ? state.boardId : state.note?.board_id ?? null;
    const item = await call("create_note", { boardId: boardId ?? null });
    await call("save_item", { id: item.id, title, body: content.trim() });
    await refreshBoards();
    await openNote(item.id);
    toast("Nouvelle note créée");
  }

  function renderMessageNode(msg) {
    if (msg.role === "user") {
      return el(
        "article",
        { class: "chat-msg is-user" },
        el("div", { class: "chat-msg-bubble" }, renderUserMentions(msg.content)),
      );
    }

    const article = el("article", { class: msg.streaming ? "chat-msg is-assistant is-streaming" : "chat-msg is-assistant" });

    const stepsNode = renderSteps(msg);
    if (stepsNode) article.append(stepsNode);

    const content = msg.streaming ? withoutProposalBlocks(msg.content) : msg.content;
    const preparing = msg.streaming && msg.content.includes("```brain-proposal");
    if (content) {
      const body = el("div", { class: "chat-msg-body" }, renderMarkdownDom(content));
      article.append(body);
    }
    if (preparing || (msg.streaming && !msg.content && !msg.steps?.length)) {
      article.append(
        el(
          "div",
          { class: "chat-thinking" },
          el("span", { class: "chat-step-spinner", "aria-hidden": "true" }),
          el("span", { text: preparing ? "Préparation du changement…" : "Réflexion en cours…" }),
        ),
      );
    }

    if (msg.error) {
      article.append(
        el("div", { class: "chat-msg-error" }, uiIcon("alert-circle"), el("span", { text: msg.error })),
      );
    }

    const citationsNode = renderCitations(msg.citations);
    if (citationsNode) article.append(citationsNode);

    if (msg.proposals?.length) {
      const propWrap = el("div", { class: "chat-proposals" });
      for (const proposal of msg.proposals) {
        propWrap.append(renderProposalCard(proposal));
      }
      article.append(propWrap);
    }

    if (!msg.streaming && msg.content) {
      article.append(
        el(
          "div",
          { class: "chat-msg-actions" },
          el(
            "button",
            {
              type: "button",
              class: "chat-mini-btn",
              title: "Copier la réponse",
              onclick: async () => {
                await navigator.clipboard.writeText(msg.content);
                toast("Réponse copiée");
              },
            },
            uiIcon("copy"),
            el("span", { text: "Copier" }),
          ),
          el(
            "button",
            {
              type: "button",
              class: "chat-mini-btn",
              title: "Insérer dans la note active",
              onclick: () => insertTextIntoActiveNote(msg.content),
            },
            uiIcon("corner-down-left"),
            el("span", { text: "Insérer" }),
          ),
          el(
            "button",
            {
              type: "button",
              class: "chat-mini-btn",
              title: "Créer une nouvelle note",
              onclick: () => createNoteFromMessage(msg.content),
            },
            uiIcon("file-plus"),
            el("span", { text: "Nouvelle note" }),
          ),
        ),
      );
    }

    return article;
  }

  /* Rendering sections */

  function scrollToBottom(force = false) {
    const feed = chat.refs.messages;
    if (!feed) return;
    const nearBottom = feed.scrollHeight - feed.scrollTop - feed.clientHeight < 96;
    if (force || nearBottom) {
      feed.scrollTop = feed.scrollHeight;
    }
  }

  function renderHeader() {
    if (!chat.refs.threadTitle) return;
    const current = chat.threads.find((t) => t.id === chat.threadId);
    chat.refs.threadTitle.textContent = current?.title || "Nouvelle conversation";
    chat.refs.deleteBtn.hidden = !chat.threadId;
    renderThreadMenu();
  }

  function renderThreadMenu() {
    const menu = chat.refs.threadMenu;
    if (!menu) return;
    menu.hidden = !chat.threadMenuOpen;
    if (!chat.threadMenuOpen) return;

    const rows = [
      el(
        "button",
        {
          type: "button",
          class: !chat.threadId ? "menu-item is-active" : "menu-item",
          onclick: () => {
            chat.threadMenuOpen = false;
            startNewThread();
          },
        },
        uiIcon("plus"),
        el("span", { class: "chat-thread-menu-title", text: "Nouvelle conversation" }),
      ),
    ];

    if (chat.threads.length) {
      rows.push(el("div", { class: "menu-sep" }));
      for (const thread of chat.threads) {
        const active = thread.id === chat.threadId;
        const agentSpec = chat.agents.find((a) => a.id === thread.agent);
        const check = active ? uiIcon("check") : null;
        check?.classList.add("check");
        rows.push(
          el(
            "button",
            {
              type: "button",
              class: active ? "menu-item is-active" : "menu-item",
              onclick: () => {
                chat.threadMenuOpen = false;
                selectThread(thread.id);
              },
            },
            el(
              "span",
              { class: "chat-thread-menu-main" },
              el("span", { class: "chat-thread-menu-title", text: thread.title || "Conversation" }),
              el("span", {
                class: "chat-thread-menu-meta",
                text: `${agentSpec?.label ?? thread.agent} · ${typeof ago === "function" ? ago(thread.updated_at) : ""}`,
              }),
            ),
            check,
          ),
        );
      }
    }

    menu.replaceChildren(...rows);
  }

  function renderAgents() {
    if (!chat.refs.agents) return;
    chat.refs.agents.replaceChildren(
      ...chat.agents.map((spec) =>
        el("button", {
          type: "button",
          class: spec.id === chat.agent ? "chat-agent-pill is-active" : "chat-agent-pill",
          title: spec.description,
          text: spec.label,
          onclick: () => setAgent(spec.id),
        }),
      ),
    );
    const active = currentAgentSpec();
    if (chat.refs.input) {
      chat.refs.input.placeholder = active.placeholder || "Écris un message... (@ pour joindre une note)";
    }
    if (chat.refs.agentBadge) {
      chat.refs.agentBadge.textContent = active.label;
    }
  }

  function renderContextBar() {
    if (!chat.refs.context) return;
    const chips = [
      el(
        "button",
        {
          type: "button",
          class: "chat-ctx-chip is-scope",
          title: "Cliquer pour changer le périmètre (Note active / Board / Toutes les notes)",
          onclick: cycleScope,
        },
        uiIcon(effectiveScope() === "note" ? "lines" : effectiveScope() === "board" ? "folder" : "layers"),
        el("span", { class: "chat-ctx-label", text: scopeLabel() }),
      ),
    ];

    for (const id of chat.attachedIds) {
      const item = findItemById(id);
      if (!item) continue;
      chips.push(
        el(
          "span",
          { class: "chat-ctx-chip is-attached" },
          item.private ? uiIcon("lock") : uiIcon("lines"),
          el("span", { class: "chat-ctx-label", text: item.title || UNTITLED }),
          el(
            "button",
            {
              type: "button",
              class: "chat-ctx-remove",
              "aria-label": `Retirer ${item.title || UNTITLED}`,
              onclick: () => {
                chat.attachedIds = chat.attachedIds.filter((x) => x !== id);
                renderContextBar();
              },
            },
            uiIcon("x"),
          ),
        ),
      );
    }

    if (isContextPrivate()) {
      chips.push(
        el(
          "span",
          { class: "chat-ctx-chip is-private", title: "Les notes privées ne sont jamais envoyées vers un modèle cloud" },
          uiIcon("lock"),
          el("span", { text: "Note privée : exclue du cloud" }),
        ),
      );
    }

    chat.refs.context.replaceChildren(...chips);
  }

  function renderEmptyState() {
    const spec = currentAgentSpec();
    const starters = AGENT_STARTERS[spec.id] ?? AGENT_STARTERS.chat;
    const noKey = chat.effectiveBackend === "api" && state.settings && !state.settings.has_key;

    return el(
      "div",
      { class: "chat-empty" },
      el("h3", { class: "chat-empty-title", text: spec.label }),
      el("p", { class: "chat-empty-desc", text: spec.description }),
      noKey
        ? el(
            "button",
            {
              type: "button",
              class: "btn btn-secondary btn-sm",
              onclick: () => typeof openSettings === "function" && openSettings("ai"),
            },
            uiIcon("settings"),
            el("span", { text: "Configurer la clé IA" }),
          )
        : null,
      el(
        "div",
        { class: "chat-starters" },
        ...starters.map((prompt) =>
          el("button", {
            type: "button",
            class: "chat-starter",
            text: prompt,
            onclick: () => sendPrompt(prompt),
          }),
        ),
      ),
    );
  }

  function renderMessages() {
    const feed = chat.refs.messages;
    if (!feed) return;
    if (!chat.messages.length) {
      feed.replaceChildren(renderEmptyState());
      return;
    }
    feed.replaceChildren(...chat.messages.map((m) => renderMessageNode(m)));
    scrollToBottom();
  }

  function scheduleRenderMessages() {
    if (chat.rafId) return;
    chat.rafId = requestAnimationFrame(() => {
      chat.rafId = null;
      renderMessages();
    });
  }

  function updateComposerState() {
    if (!chat.refs.sendBtn || !chat.refs.input) return;
    const hasText = chat.refs.input.value.trim().length > 0;
    if (chat.streaming) {
      chat.refs.sendBtn.className = "btn btn-danger btn-sm chat-send-btn";
      chat.refs.sendBtn.disabled = false;
      chat.refs.sendBtn.title = "Arrêter la génération";
      chat.refs.sendBtn.setAttribute("aria-label", "Arrêter");
      chat.refs.sendBtn.replaceChildren(uiIcon("square"));
    } else {
      chat.refs.sendBtn.className = "btn btn-primary btn-sm chat-send-btn";
      chat.refs.sendBtn.disabled = !hasText;
      chat.refs.sendBtn.title = "Envoyer (Entrée)";
      chat.refs.sendBtn.setAttribute("aria-label", "Envoyer");
      chat.refs.sendBtn.replaceChildren(uiIcon("send"));
    }
  }

  function autosizeInput() {
    const ta = chat.refs.input;
    if (!ta) return;
    ta.style.height = "auto";
    ta.style.height = `${Math.min(ta.scrollHeight, 140)}px`;
  }

  /* @ Mention / Attach note picker */

  let mentionSearchSeq = 0;

  function mentionCandidates() {
    const q = chat.mention.query.trim().toLowerCase();
    const excluded = new Set(chat.attachedIds);
    const notes = state.allItems
      .filter((item) => !excluded.has(item.id))
      .filter((item) => !q || (item.title || UNTITLED).toLowerCase().includes(q))
      .slice(0, 6)
      .map((item) => ({ kind: "note", item }));
    const external = (chat.mention.resources || []).slice(0, 6).map((res) => ({ kind: "resource", res }));
    return [...notes, ...external];
  }

  function openMentionPicker(triggerStart = -1, query = "") {
    chat.mention = { open: true, query, index: 0, triggerStart, resources: chat.mention.resources || [] };
    renderMentionPicker();
    if (window.BrainConnectors?.searchResources) {
      const seq = ++mentionSearchSeq;
      window.BrainConnectors.searchResources(query, null).then((list) => {
        if (seq !== mentionSearchSeq || !chat.mention.open) return;
        chat.mention.resources = Array.isArray(list) ? list : [];
        renderMentionPicker();
      });
    }
  }

  function closeMentionPicker() {
    if (!chat.mention.open) return;
    chat.mention.open = false;
    chat.mention.triggerStart = -1;
    chat.mention.resources = [];
    if (chat.refs.mentionPop) chat.refs.mentionPop.hidden = true;
  }

  function insertMentionResource(res) {
    const ta = chat.refs.input;
    if (ta) {
      const pos = ta.selectionStart ?? ta.value.length;
      const start = chat.mention.triggerStart >= 0 ? chat.mention.triggerStart : pos;
      const before = ta.value.slice(0, start);
      const after = ta.value.slice(pos);
      const snippet = `${res.markdown} `;
      ta.value = `${before}${snippet}${after}`;
      ta.selectionStart = ta.selectionEnd = before.length + snippet.length;
      autosizeInput();
      updateComposerState();
    }
    closeMentionPicker();
    ta?.focus();
  }

  function pickMentionEntry(entry) {
    if (!entry) return;
    if (entry.kind === "resource") insertMentionResource(entry.res);
    else attachNote(entry.item);
  }

  function attachNote(item) {
    if (!chat.attachedIds.includes(item.id)) {
      chat.attachedIds.push(item.id);
    }
    const ta = chat.refs.input;
    if (ta && chat.mention.triggerStart >= 0) {
      const pos = ta.selectionStart ?? ta.value.length;
      const before = ta.value.slice(0, chat.mention.triggerStart);
      const after = ta.value.slice(pos);
      ta.value = `${before}${after}`;
      ta.selectionStart = ta.selectionEnd = before.length;
      autosizeInput();
      updateComposerState();
    }
    closeMentionPicker();
    renderContextBar();
    ta?.focus();
  }

  /** Joins the notes that a text links to with [[Titre]], so that the model gets their content. */
  function attachLinkedNotes(text) {
    for (const [, title] of text.matchAll(/\[\[([^\]|]+)(?:\|[^\]]+)?\]\]/g)) {
      const item = findByTitle(title);
      if (item && !chat.attachedIds.includes(item.id)) chat.attachedIds.push(item.id);
    }
    renderContextBar();
  }

  function renderMentionPicker() {
    const pop = chat.refs.mentionPop;
    if (!pop) return;
    if (!chat.mention.open) {
      pop.hidden = true;
      return;
    }
    const items = mentionCandidates();
    pop.hidden = false;
    if (!items.length) {
      pop.replaceChildren(el("div", { class: "chat-mention-empty", text: "Aucune note disponible." }));
      return;
    }
    chat.mention.index = Math.max(0, Math.min(chat.mention.index, items.length - 1));
    pop.replaceChildren(
      ...items.map((entry, idx) => {
        const isRes = entry.kind === "resource";
        const iconName = isRes
          ? entry.res.kind === "image"
            ? "image"
            : entry.res.kind === "commit"
              ? "git-commit"
              : entry.res.kind === "branch" || entry.res.kind === "repo"
                ? "git-branch"
                : "file-text"
          : entry.item.private
            ? "lock"
            : "lines";
        const titleText = isRes ? entry.res.title : entry.item.title || UNTITLED;
        const badgeText = isRes
          ? `${entry.res.connector} · ${entry.res.kind}`
          : boardName(entry.item.board_id);
        return el(
          "button",
          {
            type: "button",
            class: idx === chat.mention.index ? "chat-mention-item is-selected" : "chat-mention-item",
            onmousedown: (e) => {
              e.preventDefault();
              pickMentionEntry(entry);
            },
            onmousemove: () => {
              if (chat.mention.index !== idx) {
                chat.mention.index = idx;
                renderMentionPicker();
              }
            },
          },
          uiIcon(iconName),
          el("span", { class: "chat-mention-title", text: titleText }),
          badgeText ? el("span", { class: "chat-mention-board", text: badgeText }) : null,
        );
      }),
    );
  }

  function checkMentionTrigger() {
    const ta = chat.refs.input;
    if (!ta) return;
    const pos = ta.selectionStart ?? 0;
    const textBefore = ta.value.slice(0, pos);
    const match = textBefore.match(/(?:^|\s)@([^\s@]*)$/);
    if (match) {
      const atIdx = textBefore.lastIndexOf("@");
      openMentionPicker(atIdx, match[1] || "");
    } else if (chat.mention.triggerStart >= 0) {
      closeMentionPicker();
    }
  }

  /* Data & thread operations */

  async function ensureLoaded() {
    if (chat.loaded) return;
    chat.loaded = true;
    try {
      const agents = await invoke("list_agents");
      if (Array.isArray(agents) && agents.length) chat.agents = agents;
    } catch {
      chat.agents = [...DEFAULT_AGENTS];
    }
    renderAgents();

    try {
      const threads = await invoke("list_chat_threads");
      if (Array.isArray(threads)) {
        chat.threads = threads;
        if (!chat.threadId && threads.length) {
          await selectThread(threads[0].id);
        }
      }
    } catch {
      chat.threads = [];
    }
    renderHeader();
  }

  async function selectThread(id) {
    chat.threadId = id;
    const thread = chat.threads.find((t) => t.id === id);
    if (thread) {
      if (thread.agent && chat.agents.some((a) => a.id === thread.agent)) {
        chat.agent = thread.agent;
      }
      if (thread.scope_kind) chat.scope = thread.scope_kind;
    }
    renderHeader();
    renderAgents();
    renderContextBar();
    try {
      const msgs = await call("list_chat_messages", { threadId: id });
      chat.messages = (msgs || []).map(normalizeMessage);
    } catch {
      chat.messages = [];
    }
    renderMessages();
    scrollToBottom(true);
  }

  function startNewThread() {
    chat.threadId = null;
    chat.messages = [];
    chat.streamMsg = null;
    chat.streaming = false;
    chat.attachedIds = [];
    chat.scope = state.view === "note" && state.note ? "note" : state.view === "board" && state.boardId ? "board" : "all";
    renderHeader();
    renderContextBar();
    renderMessages();
    updateComposerState();
    chat.refs.input?.focus();
  }

  async function deleteActiveThread() {
    if (!chat.threadId) return;
    const id = chat.threadId;
    await call("delete_chat_thread", { id });
    chat.threads = chat.threads.filter((t) => t.id !== id);
    toast("Conversation supprimée");
    if (chat.threads.length) await selectThread(chat.threads[0].id);
    else startNewThread();
  }

  function setAgent(id) {
    if (!chat.agents.some((a) => a.id === id)) return;
    chat.agent = id;
    renderAgents();
    if (!chat.messages.length) renderMessages();
    persistThreadMeta();
  }

  async function stopStreaming() {
    if (!chat.streaming) return;
    chat.cancelledRunId = chat.streamRunId;
    const tid = chat.threadId;
    chat.streaming = false;
    if (chat.streamMsg) {
      chat.streamMsg.streaming = false;
      chat.streamMsg.content = withoutProposalBlocks(chat.streamMsg.content) || "_Génération interrompue._";
      chat.streamMsg = null;
    }
    updateComposerState();
    renderMessages();
    if (tid) {
      try {
        await invoke("stop_chat_stream", { threadId: tid });
      } catch {
        // Backend cancellation is optional
      }
    }
  }

  async function sendPrompt(explicitPrompt) {
    if (chat.streaming) return;
    const ta = chat.refs.input;
    const text = (explicitPrompt ?? ta?.value ?? "").trim();
    if (!text) return;
    attachLinkedNotes(text);

    if (!explicitPrompt && ta) {
      ta.value = "";
      autosizeInput();
    }
    closeMentionPicker();

    const scopeKind = effectiveScope();
    const scopeId = currentScopeId();

    if (!chat.threadId) {
      try {
        const title = text.length > 48 ? `${text.slice(0, 48).trim()}…` : text;
        const created = await call("create_chat_thread", {
          title,
          agent: chat.agent,
          scopeKind,
          scopeId,
        });
        chat.threadId = created.id;
        chat.threads = [created, ...chat.threads.filter((t) => t.id !== created.id)];
        renderHeader();
      } catch {
        return;
      }
    }

    const userMsg = normalizeMessage({ role: "user", content: text, created_at: Date.now() });
    const assistantMsg = normalizeMessage({
      id: `stream-${Date.now()}`,
      role: "assistant",
      content: "",
      steps: [],
      proposals: [],
      citations: [],
      streaming: true,
    });

    chat.messages.push(userMsg, assistantMsg);
    chat.streaming = true;
    chat.streamMsg = assistantMsg;
    chat.streamRunId += 1;
    const runId = chat.streamRunId;

    updateComposerState();
    renderMessages();
    scrollToBottom(true);

    try {
      await flushSave();
      const result = await invoke("send_chat_message", {
        threadId: chat.threadId,
        agent: chat.agent,
        prompt: text,
        scopeKind,
        scopeId,
        attachedIds: [...chat.attachedIds],
      });

      if (chat.cancelledRunId === runId) return;

      if (result && chat.streamMsg === assistantMsg) adoptFinalMessage(assistantMsg, result);

      assistantMsg.streaming = false;
      chat.streaming = false;
      chat.streamMsg = null;

      // Refresh thread list ordering
      try {
        const threads = await invoke("list_chat_threads");
        if (Array.isArray(threads)) chat.threads = threads;
      } catch {
        // ignore
      }
      renderHeader();
      updateComposerState();
      renderMessages();
      scrollToBottom(true);
    } catch (error) {
      if (chat.cancelledRunId === runId) return;
      assistantMsg.streaming = false;
      assistantMsg.error = String(error);
      chat.streaming = false;
      chat.streamMsg = null;
      updateComposerState();
      renderMessages();
      scrollToBottom(true);
    }
  }

  /* Tauri Streaming Event Listeners */

  function bindStreamEvents() {
    if (chat.listenersBound) return;
    const listen = window.__TAURI__?.event?.listen;
    if (typeof listen !== "function") return;
    chat.listenersBound = true;

    const matchesActive = (payload) => {
      if (!chat.streamMsg || !chat.streaming) return false;
      if (payload && typeof payload === "object" && payload.thread_id && chat.threadId && payload.thread_id !== chat.threadId) {
        return false;
      }
      return true;
    };

    listen("chat-delta", ({ payload }) => {
      if (!matchesActive(payload)) return;
      const chunk = typeof payload === "string" ? payload : payload?.text ?? "";
      if (!chunk) return;
      chat.streamMsg.content += chunk;
      scheduleRenderMessages();
    });

    listen("chat-step", ({ payload }) => {
      if (!matchesActive(payload)) return;
      const step = payload?.step ?? payload;
      if (!step || !step.tool) return;
      const idx = chat.streamMsg.steps.findIndex((s) => s.id && step.id && s.id === step.id);
      if (idx >= 0) chat.streamMsg.steps[idx] = { ...chat.streamMsg.steps[idx], ...step };
      else chat.streamMsg.steps.push(step);
      scheduleRenderMessages();
    });

    listen("chat-proposal", ({ payload }) => {
      if (!matchesActive(payload)) return;
      const proposal = payload?.proposal ?? payload;
      if (!proposal || !proposal.kind) return;
      if (!chat.streamMsg.proposals.some((p) => p.id && proposal.id && p.id === proposal.id)) {
        chat.streamMsg.proposals.push(proposal);
      }
      scheduleRenderMessages();
    });

    listen("chat-citation", ({ payload }) => {
      if (!matchesActive(payload)) return;
      const citation = payload?.citation ?? payload;
      if (!citation || (!citation.id && !citation.title)) return;
      chat.streamMsg.citations.push(citation);
      scheduleRenderMessages();
    });

    listen("chat-done", ({ payload }) => {
      if (!matchesActive(payload)) return;
      if (payload?.message) adoptFinalMessage(chat.streamMsg, payload.message);
      chat.streamMsg.streaming = false;
      chat.streaming = false;
      chat.streamMsg = null;
      updateComposerState();
      renderMessages();
      scrollToBottom(true);
    });

    listen("chat-error", ({ payload }) => {
      if (!matchesActive(payload)) return;
      const errText = typeof payload === "string" ? payload : payload?.error ?? "Erreur pendant la génération";
      chat.streamMsg.streaming = false;
      chat.streamMsg.error = errText;
      chat.streaming = false;
      chat.streamMsg = null;
      updateComposerState();
      renderMessages();
    });
  }

  /* Resize handle (320px to 420px) */

  function setupResizer(handle) {
    handle.addEventListener("pointerdown", (event) => {
      event.preventDefault();
      const startX = event.clientX;
      const startWidth = chat.container.getBoundingClientRect().width;
      handle.setPointerCapture(event.pointerId);
      document.body.classList.add("is-resizing-chat");

      const onMove = (ev) => {
        const next = Math.max(320, Math.min(420, Math.round(startWidth + (startX - ev.clientX))));
        chat.container.style.setProperty("--chat-width", `${next}px`);
      };
      const onUp = () => {
        document.body.classList.remove("is-resizing-chat");
        handle.removeEventListener("pointermove", onMove);
        handle.removeEventListener("pointerup", onUp);
        handle.removeEventListener("pointercancel", onUp);
      };
      handle.addEventListener("pointermove", onMove);
      handle.addEventListener("pointerup", onUp);
      handle.addEventListener("pointercancel", onUp);
    });
  }

  /* Build panel DOM */

  function backendShortLabel(id) {
    const map = {
      claude: "Claude Code",
      agy: "Antigravity",
      gemini: "Gemini CLI",
      codex: "Codex CLI",
      api: "API",
      auto: "Auto",
    };
    return map[id] ?? id;
  }

  function backendLogo(id) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    const add = (tag, attrs) => {
      const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
      for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
      svg.append(node);
    };

    if (id === "claude") {
      // Anthropic / Claude starburst mark
      svg.setAttribute("class", "icon backend-logo is-claude");
      const rays = [
        [12, 12, 12, 2.8],
        [12, 12, 17.4, 4.6],
        [12, 12, 20.8, 9.2],
        [12, 12, 20.8, 14.8],
        [12, 12, 17.4, 19.4],
        [12, 12, 12, 21.2],
        [12, 12, 6.6, 19.4],
        [12, 12, 3.2, 14.8],
        [12, 12, 3.2, 9.2],
        [12, 12, 6.6, 4.6],
      ];
      for (const [x1, y1, x2, y2] of rays) {
        add("line", { x1, y1, x2, y2 });
      }
      add("circle", { cx: "12", cy: "12", r: "2.2", fill: "currentColor", stroke: "none" });
      return svg;
    }

    if (id === "gemini") {
      // Google Gemini 4-point star
      svg.setAttribute("class", "icon backend-logo is-filled");
      add("path", {
        d: "M12 2C12.55 7.45 16.55 11.45 22 12C16.55 12.55 12.55 16.55 12 22C11.45 16.55 7.45 12.55 2 12C7.45 11.45 11.45 7.45 12 2Z",
      });
      return svg;
    }

    if (id === "agy") {
      // Antigravity stylized delta + orbital arc
      svg.setAttribute("class", "icon backend-logo");
      add("path", { d: "M5.5 19.5 12 4.5l6.5 15" });
      add("path", { d: "M3.5 14.8c4.6 2.4 12.4 2.4 17 0" });
      return svg;
    }

    if (id === "codex") {
      // OpenAI / Codex hexagonal knot
      svg.setAttribute("class", "icon backend-logo is-filled");
      add("path", {
        d: "M22.28 9.82a5.98 5.98 0 0 0-.52-4.91 6.05 6.05 0 0 0-6.51-2.9A6.07 6.07 0 0 0 4.98 4.18a5.98 5.98 0 0 0-4 2.9 6.05 6.05 0 0 0 .74 7.1 5.98 5.98 0 0 0 .51 4.91 6.05 6.05 0 0 0 6.51 2.9 5.98 5.98 0 0 0 4.5 2.01 6.06 6.06 0 0 0 5.77-4.2 5.99 5.99 0 0 0 4-2.9 6.06 6.06 0 0 0-.75-7.07Zm-9.02 12.61a4.48 4.48 0 0 1-2.88-1.04l.14-.08 4.78-2.76a.8.8 0 0 0 .39-.68v-6.74l2.02 1.17a.07.07 0 0 1 .04.05v5.58a4.5 4.5 0 0 1-4.49 4.5ZM3.6 18.3a4.47 4.47 0 0 1-.54-3.01l.14.09 4.78 2.76a.77.77 0 0 0 .78 0l5.84-3.37v2.33a.08.08 0 0 1-.03.06l-4.84 2.79a4.5 4.5 0 0 1-6.14-1.65ZM2.34 7.9a4.49 4.49 0 0 1 2.37-1.97V11.6a.77.77 0 0 0 .39.68l5.81 3.35-2.02 1.17a.08.08 0 0 1-.07 0l-4.83-2.79A4.5 4.5 0 0 1 2.34 7.87Zm16.6 3.86-5.84-3.39 2.02-1.16a.08.08 0 0 1 .07 0l4.83 2.79a4.49 4.49 0 0 1-.68 8.1v-5.67a.79.79 0 0 0-.4-.67Zm2.01-3.02-.14-.09-4.77-2.78a.78.78 0 0 0-.79 0L9.41 9.23V6.9a.07.07 0 0 1 .03-.06l4.83-2.79a4.5 4.5 0 0 1 6.68 4.66ZM8.31 12.86l-2.02-1.16a.08.08 0 0 1-.04-.06V6.07a4.5 4.5 0 0 1 7.38-3.45l-.14.08-4.78 2.76a.8.8 0 0 0-.39.68Zm1.1-2.37 2.6-1.5 2.6 1.5v3l-2.6 1.5-2.6-1.5Z",
      });
      return svg;
    }

    if (id === "api") {
      // Cloud / Remote API
      svg.setAttribute("class", "icon backend-logo");
      add("path", { d: "M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z" });
      return svg;
    }

    // Auto (sparkles)
    svg.setAttribute("class", "icon backend-logo");
    add("path", { d: "M9.94 15.5A2 2 0 0 0 8.5 14.06l-6.14-1.58a.5.5 0 0 1 0-.96L8.5 9.94A2 2 0 0 0 9.94 8.5l1.58-6.14a.5.5 0 0 1 .96 0L14.06 8.5a2 2 0 0 0 1.44 1.44l6.14 1.58a.5.5 0 0 1 0 .96L15.5 14.06a2 2 0 0 0-1.44 1.44l-1.58 6.14a.5.5 0 0 1-.96 0Z" });
    return svg;
  }

  function renderBackendBtn(id) {
    if (!chat.refs.backendBtn) return;
    chat.refs.backendBtn.replaceChildren(
      backendLogo(id),
      el("span", { text: backendShortLabel(id) }),
    );
  }

  async function refreshBackend() {
    if (!chat.refs.backendBtn) return;
    try {
      const info = await invoke("detect_chat_backends");
      const eff = info?.effective ?? "claude";
      chat.effectiveBackend = eff;
      renderBackendBtn(eff);
      chat.refs.backendBtn.title = `Moteur actif : ${backendShortLabel(eff)} (${info?.configured === "auto" ? "auto" : "manuel"}). Cliquer pour changer.`;
      if (!chat.messages.length) renderMessages();
    } catch {
      const fallback = state.platform?.mobile ? "api" : "claude";
      chat.effectiveBackend = fallback;
      renderBackendBtn(fallback);
    }
  }

  function init(container) {
    const host = container || document.getElementById("chat-panel");
    if (!host) return;
    chat.container = host;
    if (chat.initialized) return;
    chat.initialized = true;

    const resizeHandle = el("div", { class: "chat-resizer", title: "Redimensionner le panneau" });
    setupResizer(resizeHandle);

    const threadTitle = el("span", { class: "chat-thread-title", text: "Nouvelle conversation" });
    const threadBtn = el(
      "button",
      {
        type: "button",
        class: "chat-thread-btn",
        title: "Changer de conversation",
        onclick: (e) => {
          e.stopPropagation();
          chat.threadMenuOpen = !chat.threadMenuOpen;
          renderThreadMenu();
        },
      },
      uiIcon("message-square"),
      threadTitle,
      uiIcon("chevron-down"),
    );

    const threadMenu = el("div", { class: "menu chat-thread-menu", role: "menu", hidden: true });

    const newBtn = el(
      "button",
      {
        type: "button",
        class: "icon-btn",
        title: "Nouvelle conversation",
        "aria-label": "Nouvelle conversation",
        onclick: () => {
          chat.threadMenuOpen = false;
          renderThreadMenu();
          startNewThread();
        },
      },
      uiIcon("plus"),
    );

    const deleteBtn = el(
      "button",
      {
        type: "button",
        class: "icon-btn",
        title: "Supprimer la conversation",
        "aria-label": "Supprimer la conversation",
        hidden: true,
      },
      uiIcon("trash"),
    );
    if (typeof armable === "function") armable(deleteBtn, deleteActiveThread);
    else deleteBtn.addEventListener("click", deleteActiveThread);

    const closeBtn = el(
      "button",
      {
        type: "button",
        class: "icon-btn",
        title: "Fermer (Échap / ⌘J)",
        "aria-label": "Fermer le chat",
        onclick: () => close(),
      },
      uiIcon("x"),
    );

    const header = el(
      "header",
      { class: "chat-head" },
      threadBtn,
      el("div", { class: "chat-head-actions" }, newBtn, deleteBtn, closeBtn),
      threadMenu,
    );

    const agentsRow = el("div", { class: "chat-agents", role: "tablist", "aria-label": "Agents" });
    const contextBar = el("div", { class: "chat-context" });
    const messagesFeed = el("div", { id: "chat-messages", class: "chat-messages", "aria-live": "polite" });

    const mentionPop = el("div", { class: "chat-mention-pop", role: "listbox", hidden: true });

    const textarea = el("textarea", {
      class: "chat-input",
      rows: "1",
      placeholder: "Pose une question sur tes notes...",
      "aria-label": "Message au chat",
    });

    textarea.addEventListener("input", () => {
      autosizeInput();
      updateComposerState();
      checkMentionTrigger();
    });

    textarea.addEventListener("paste", (event) => attachLinkedNotes(event.clipboardData?.getData("text/plain") ?? ""));

    textarea.addEventListener("keydown", (event) => {
      if (chat.mention.open) {
        const items = mentionCandidates();
        if (event.key === "ArrowDown") {
          event.preventDefault();
          if (items.length) {
            chat.mention.index = (chat.mention.index + 1) % items.length;
            renderMentionPicker();
          }
          return;
        }
        if (event.key === "ArrowUp") {
          event.preventDefault();
          if (items.length) {
            chat.mention.index = (chat.mention.index + items.length - 1) % items.length;
            renderMentionPicker();
          }
          return;
        }
        if (event.key === "Enter") {
          event.preventDefault();
          if (items[chat.mention.index]) pickMentionEntry(items[chat.mention.index]);
          return;
        }
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          closeMentionPicker();
          return;
        }
      }

      if (event.key === "Enter" && !event.shiftKey) {
        event.preventDefault();
        if (!chat.streaming) sendPrompt();
      } else if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        if (chat.streaming) stopStreaming();
        else if (chat.threadMenuOpen) {
          chat.threadMenuOpen = false;
          renderThreadMenu();
        } else close();
      }
    });

    const attachBtn = el(
      "button",
      {
        type: "button",
        class: "icon-btn icon-btn-sm",
        title: "Joindre une note (@)",
        "aria-label": "Joindre une note",
        onclick: () => {
          if (chat.mention.open) closeMentionPicker();
          else openMentionPicker(-1, "");
        },
      },
      uiIcon("at-sign"),
    );

    const agentBadge = el("span", { class: "chat-composer-agent", text: "Chat" });

    const backendBtn = el(
      "button",
      {
        type: "button",
        class: "chat-context-pill chat-backend-btn desktop-only",
        title: "Choisir le moteur IA (CLI local ou API)",
        onclick: async (event) => {
          event.stopPropagation();
          const info = await invoke("detect_chat_backends").catch(() => null);
          const clis = info?.clis ?? [];
          const options = [
            { value: "auto", label: "Auto (CLI local)", icon: backendLogo("auto") },
            ...clis.map((c) => ({
              value: c.id,
              label: c.installed ? c.label : `${c.label} (non installé)`,
              icon: backendLogo(c.id),
            })),
            { value: "api", label: "API (OpenRouter / Ollama)", icon: backendLogo("api") },
          ];
          if (typeof openMenu === "function") {
            openMenu(backendBtn, options, info?.configured ?? "auto", async (choice) => {
              await call("save_settings", {
                apiKey: null,
                model: state.settings.model || "",
                chatBackend: choice,
                chatCliModel: null,
                chatModel: null,
                chatBaseUrl: null,
              });
              state.settings = await call("get_settings");
              await refreshBackend();
              toast(`Moteur chat : ${backendShortLabel(choice)}`);
            });
          }
        },
      },
      backendLogo("auto"),
      el("span", { text: "Auto" }),
    );

    const sendBtn = el(
      "button",
      {
        type: "button",
        class: "btn btn-primary btn-sm chat-send-btn",
        disabled: true,
        title: "Envoyer (Entrée)",
        "aria-label": "Envoyer",
        onclick: () => {
          if (chat.streaming) stopStreaming();
          else sendPrompt();
        },
      },
      uiIcon("send"),
    );

    const composer = el(
      "div",
      { class: "chat-composer-wrap" },
      mentionPop,
      el(
        "div",
        { class: "chat-composer" },
        textarea,
        el(
          "div",
          { class: "chat-composer-foot" },
          attachBtn,
          agentBadge,
          backendBtn,
          sendBtn,
        ),
      ),
    );

    chat.refs = {
      threadTitle,
      threadMenu,
      deleteBtn,
      agents: agentsRow,
      context: contextBar,
      messages: messagesFeed,
      mentionPop,
      input: textarea,
      agentBadge,
      backendBtn,
      sendBtn,
    };

    host.replaceChildren(resizeHandle, header, agentsRow, contextBar, messagesFeed, composer);

    document.addEventListener("pointerdown", (event) => {
      if (chat.threadMenuOpen && !event.target.closest(".chat-head")) {
        chat.threadMenuOpen = false;
        renderThreadMenu();
      }
      if (chat.mention.open && !event.target.closest(".chat-composer-wrap")) {
        closeMentionPicker();
      }
    });

    bindStreamEvents();
    renderAgents();
    renderContextBar();
    renderMessages();
    updateComposerState();
    refreshBackend();
  }

  /* Public API */

  async function open({ agent, prompt, focus = true } = {}) {
    if (!chat.initialized) init(document.getElementById("chat-panel"));
    if (!chat.container) return;

    chat.open = true;
    chat.container.hidden = false;
    document.body.classList.add("chat-open");
    window.dispatchEvent(new CustomEvent("brain:chat-toggle", { detail: { open: true } }));

    await ensureLoaded();

    if (agent && chat.agents.some((a) => a.id === agent)) {
      if (prompt && chat.messages.length && chat.agent !== agent) {
        startNewThread();
      }
      chat.agent = agent;
      renderAgents();
    }

    onContextChange();
    renderMessages();

    if (prompt) {
      await sendPrompt(prompt);
    } else if (focus && !document.body.classList.contains("is-mobile")) {
      requestAnimationFrame(() => chat.refs.input?.focus());
    }
  }

  function close() {
    chat.open = false;
    chat.threadMenuOpen = false;
    closeMentionPicker();
    if (chat.container) chat.container.hidden = true;
    document.body.classList.remove("chat-open");
    window.dispatchEvent(new CustomEvent("brain:chat-toggle", { detail: { open: false } }));
  }

  function toggle(opts) {
    if (chat.open) close();
    else open(opts);
  }

  function isOpen() {
    return chat.open;
  }

  function onContextChange() {
    if (!chat.initialized) return;
    renderContextBar();
  }

  async function refreshThreads() {
    if (!chat.loaded) return;
    chat.threads = await invoke("list_chat_threads").catch(() => chat.threads);
    renderHeader();
  }

  window.BrainChat = {
    init,
    refreshThreads,
    open,
    close,
    toggle,
    isOpen,
    onContextChange,
    refreshBackend,
  };
})();
