/* Runs in the page, after the libraries of vendor/. Chrome gives its last value to the popup. */
(() => {
  const MIN_ARTICLE_CHARS = 200;

  const converter = new TurndownService({ headingStyle: "atx", codeBlockStyle: "fenced", bulletListMarker: "-", hr: "---" });
  converter.use(turndownPluginGfm.tables);
  // The escapes would show in the editor of Brain, which displays the Markdown itself.
  converter.escape = (text) => text;
  converter.remove(["script", "style", "noscript", "button", "form", "iframe"]);
  // Brain would load each picture and visit each link when the note opens.
  converter.addRule("no-media", { filter: ["img", "picture", "video", "audio"], replacement: () => "" });
  converter.addRule("link-text", { filter: "a", replacement: (content) => content });
  converter.addRule("heading", {
    filter: ["h1", "h2", "h3", "h4", "h5", "h6"],
    // The levels 1 and 2 belong to the note.
    replacement: (content, node) => {
      const text = content.replace(/\s+/g, " ").trim();
      return text ? `\n\n${"#".repeat(Math.min(Math.max(Number(node.nodeName[1]) + 1, 3), 6))} ${text}\n\n` : "";
    },
  });
  converter.addRule("item", {
    filter: "li",
    replacement: (content, node) => {
      const list = node.parentNode;
      const rank = [...list.children].indexOf(node);
      const mark = list.nodeName === "OL" ? `${Number(list.getAttribute("start") || 1) + rank}. ` : "- ";
      const text = content.trim().replace(/\n{2,}/g, "\n").replace(/\n/g, `\n${" ".repeat(mark.length)}`);
      return text ? `${mark}${text}\n` : "";
    },
  });
  converter.addRule("code-block", {
    filter: "pre",
    replacement: (_, node) => {
      const code = node.textContent.replace(/^\n+|\s+$/g, "");
      if (!code) return "";
      const classes = [node.querySelector("code"), node, node.parentElement, node.parentElement?.parentElement]
        .map((element) => element?.getAttribute("class") ?? "")
        .join(" ");
      const [, language = ""] = classes.match(/\b(?:language|lang|highlight-source)-([\w+#]+)/) ?? [];
      const fence = "`".repeat(Math.max(3, ...[...code.matchAll(/`{3,}/g)].map(([ticks]) => ticks.length + 1)));
      return `\n\n${fence}${language === "plaintext" ? "" : language}\n${code}\n${fence}\n\n`;
    },
  });

  const selection = getSelection().toString();
  try {
    const article = new Readability(document.cloneNode(true), { keepClasses: true }).parse();
    if (article && article.textContent.trim().length > MIN_ARTICLE_CHARS) {
      return { selection, title: article.title, text: converter.turndown(article.content) };
    }
  } catch (error) {
    console.warn("Brain:", error);
  }
  const main = document.querySelector("main, [role=main]")?.innerText.trim() ?? "";
  return { selection, title: "", text: main.length > MIN_ARTICLE_CHARS ? main : (document.body?.innerText ?? main) };
})();
