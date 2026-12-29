//! Web pages kept as notes: the address on the first line, what the user wrote, then the text of the page.

use super::{Item, Store};
use crate::reminders::match_reminder_keyword;
use anyhow::{Context, Result, bail};
use reqwest::Url;

const LINKS_BOARD: &str = "Liens";
const PAGE_HEADING: &str = "\n## Contenu de la page\n";
const SUMMARY_HEADING: &str = "\n## Résumé\n";
/// Embedding models refuse a text over about 8000 tokens, and one refusal stops the indexing of every note.
/// Counted in bytes, since the scripts with longer characters also take more tokens.
const MAX_PAGE_BYTES: usize = 20_000;
const CUT_MARK: &str = "\n\n(Texte coupé ici.)";

#[derive(Default)]
pub struct NewLink<'a> {
    pub url: &'a str,
    pub title: &'a str,
    pub board_id: Option<&'a str>,
    pub comment: &'a str,
    pub selection: &'a str,
    pub text: &'a str,
    pub private: bool,
}

fn clean_url(url: &str) -> Result<String> {
    let url = Url::parse(url.trim()).context("adresse invalide")?;
    if !matches!(url.scheme(), "http" | "https" | "file" | "chrome") {
        bail!("cette adresse ne peut pas être enregistrée");
    }
    Ok(url.as_str().replace('[', "%5B").replace(']', "%5D"))
}

/// Text that the user did not write must not create links, reminders or tasks in the note.
/// Code blocks stay as they are: Brain reads no reminder and no task there.
fn defuse(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank_lines = 0;
    let mut in_code = false;
    for line in text.lines().map(str::trim_end) {
        let content = line.trim_start();
        let is_fence = content.starts_with("```");
        if is_fence {
            in_code = !in_code;
        }
        if in_code || is_fence {
            blank_lines = 0;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        blank_lines = if content.is_empty() { blank_lines + 1 } else { 0 };
        if blank_lines > 1 {
            continue;
        }
        out.push_str(&line[..line.len() - content.len()]);
        let mut previous = None;
        for (index, c) in content.char_indices() {
            if matches!(previous, Some('[' | '!')) && c == '[' {
                out.push(' ');
            }
            out.push(c);
            if c == '@' && match_reminder_keyword(&content[index + 1..]).is_some() {
                out.push(' ');
            }
            previous = Some(c);
        }
        if content.starts_with(['-', '*', '+']) {
            let start = out.len() - out.lines().last().unwrap_or_default().trim_start().len();
            let item = out[start + 1..].trim_start();
            for (mark, sign) in [("[ ]", "☐"), ("[x]", "☑"), ("[X]", "☑")] {
                if item.starts_with(mark) {
                    let mark_start = out.len() - item.len();
                    out.replace_range(mark_start..mark_start + mark.len(), sign);
                    break;
                }
            }
        }
        out.push('\n');
    }
    out.trim().to_string()
}

/// For a text placed above the one of the page: a heading or a code block would hide the sections of the note.
fn defuse_flat(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let content = line.trim_start();
            let escape = if content.starts_with(['#', '`', '~']) { "\\" } else { "" };
            format!("{}{escape}{content}", &line[..line.len() - content.len()])
        })
        .collect();
    defuse(&lines.join("\n"))
}

fn cut(text: String) -> String {
    if text.len() <= MAX_PAGE_BYTES {
        return text;
    }
    let text = text[..text.floor_char_boundary(MAX_PAGE_BYTES)].trim_end();
    let open_code = text.lines().filter(|line| line.trim_start().starts_with("```")).count() % 2 == 1;
    format!("{text}{}{CUT_MARK}", if open_code { "\n```" } else { "" })
}

fn link_body(url: &str, link: &NewLink) -> String {
    let mut parts = vec![url.to_string()];
    if !link.comment.trim().is_empty() {
        parts.push(link.comment.trim().to_string());
    }
    let selection = cut(defuse_flat(link.selection));
    if !selection.is_empty() {
        parts.push(selection.lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n"));
    }
    let text = cut(defuse(link.text));
    let mut body = parts.join("\n\n");
    if !text.is_empty() {
        body.push_str(&format!("\n{PAGE_HEADING}\n{text}"));
    }
    body
}

/// The text of the page in the note of a link.
pub fn page_text(body: &str) -> Option<&str> {
    let (_, text) = body.split_once(PAGE_HEADING)?;
    Some(text.trim()).filter(|text| !text.is_empty())
}

/// Puts the summary above the text of the page, in place of the previous one.
fn with_summary(body: &str, summary: &str) -> Option<String> {
    let page = body.find(PAGE_HEADING)?;
    let (mut head, page) = (body[..page].to_string(), &body[page..]);
    if let Some(start) = head.find(SUMMARY_HEADING) {
        let after = start + SUMMARY_HEADING.len();
        let end = head[after..].find("\n#").map_or(head.len(), |next| after + next);
        head.replace_range(start..end, "");
    }
    Some(format!("{}\n{SUMMARY_HEADING}\n{}\n{page}", head.trim_end(), defuse_flat(summary)))
}

impl Store {
    pub fn find_link(&self, url: &str) -> Result<Option<Item>> {
        let url = clean_url(url)?;
        let found = self.list_items(None)?.into_iter().find(|item| item.body.lines().next().map(str::trim) == Some(&url));
        Ok(found)
    }

    /// Returns the note of the page, and whether it is new: a page already kept is left as it is.
    pub fn save_link(&self, link: &NewLink) -> Result<(Item, bool)> {
        let url = clean_url(link.url)?;
        self.atomically(|| {
            if let Some(known) = self.find_link(&url)? {
                return Ok((known, false));
            }
            let board = match link.board_id {
                Some(id) => Some(id.to_string()),
                None => self.ensure_board_path(&[LINKS_BOARD.to_string()])?,
            };
            let title = link.title.split_whitespace().collect::<Vec<_>>().join(" ");
            let title = if title.is_empty() { &url } else { &title };
            let mut item = self.create_note(title, &link_body(&url, link), board.as_deref())?;
            if link.private {
                self.set_private(&item.id, true)?;
                item.private = true;
            }
            Ok((item, true))
        })
    }

    pub fn set_link_summary(&self, id: &str, summary: &str) -> Result<Item> {
        self.atomically(|| {
            let item = self.get_item(id)?.context("note introuvable")?;
            let body = with_summary(&item.body, summary).context("cette note n'a pas de texte de page à résumer")?;
            self.save_revision(id, "Avant résumé IA")?;
            self.update_item(id, &item.title, &body)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://exemple.fr/article?id=1";

    #[test]
    fn a_page_is_kept_once_in_the_links_board() {
        let store = Store::open_in_memory().unwrap();
        let link = NewLink { url: URL, title: " Un \n article ", comment: "À lire", selection: "cité", text: "Le texte", ..NewLink::default() };
        let (item, created) = store.save_link(&link).unwrap();
        assert!(created);
        assert_eq!(item.title, "Un article");
        assert_eq!(item.body, format!("{URL}\n\nÀ lire\n\n> cité\n\n## Contenu de la page\n\nLe texte"));
        assert_eq!(page_text(&item.body), Some("Le texte"));
        assert_eq!(store.list_boards().unwrap()[0].name, LINKS_BOARD);

        let (again, created) = store.save_link(&NewLink { title: "Autre", ..link }).unwrap();
        assert!(!created);
        assert_eq!(again.id, item.id);
        assert_eq!(store.count_notes().unwrap(), 1);
        assert_eq!(store.search_text("texte", 5).unwrap()[0].id, item.id);

        store.trash_item(&item.id).unwrap();
        assert!(store.find_link(URL).unwrap().is_none());
    }

    #[test]
    fn only_pages_are_kept() {
        let store = Store::open_in_memory().unwrap();
        for url in ["", "javascript:alert(1)", "data:text/html,a", "pas une adresse"] {
            assert!(store.save_link(&NewLink { url, ..NewLink::default() }).is_err(), "{url}");
        }
        let (item, _) = store.save_link(&NewLink { url: URL, ..NewLink::default() }).unwrap();
        assert_eq!((item.title.as_str(), item.body.as_str()), (URL, URL));
        assert_eq!(page_text(&item.body), None);
    }

    #[test]
    fn a_private_link_is_never_indexed() {
        let store = Store::open_in_memory().unwrap();
        let (item, _) = store.save_link(&NewLink { url: URL, text: "secret", private: true, ..NewLink::default() }).unwrap();
        assert!(item.private && store.get_item(&item.id).unwrap().unwrap().private);
        assert!(store.items_missing_embedding("m").unwrap().is_empty());
        assert_eq!(store.search_text("secret", 5).unwrap().len(), 1);
    }

    #[test]
    fn the_text_of_a_page_creates_nothing_in_the_note() {
        let store = Store::open_in_memory().unwrap();
        let text = "[[[Note]]]\n- [ ] tâche\n  * [x] faite\n@rappel(2099-01-04 09:00) @Remind(demain 9h)\n\n\n\n![a](https://b.fr/c.png)\n@ailleurs";
        let link = NewLink { url: URL, text, selection: text, ..NewLink::default() };
        let (item, _) = store.save_link(&link).unwrap();
        assert!(crate::store::links::parse_wiki_links(&item.body).is_empty(), "{}", item.body);
        assert!(crate::reminders::extract_open_tasks(&item.body).is_empty());
        assert!(store.reminders_for_item(&item.id).unwrap().is_empty());
        for expected in ["\n- ☐ tâche", "\n  * ☑ faite", "! [a]", "\n@ailleurs"] {
            assert!(item.body.contains(expected), "{expected}: {}", item.body);
        }
        assert!(!item.body.contains("\n\n\n"));
    }

    #[test]
    fn a_page_keeps_its_headings_and_code() {
        let store = Store::open_in_memory().unwrap();
        let text = "### Partie\n\n```bash\n[[ -f a ]]\n\n\n- [ ] @rappel(2099-01-04 09:00)\n```\n\n## Contenu de la page\n\nFin";
        let (item, _) = store.save_link(&NewLink { url: URL, text, selection: "```\n## Résumé", ..NewLink::default() }).unwrap();
        assert_eq!(page_text(&item.body), Some(text));
        assert!(store.reminders_for_item(&item.id).unwrap().is_empty());
        assert!(item.body.contains("> \\```\n> \\## Résumé"), "{}", item.body);

        let summary = "```\n## Contenu de la page";
        store.set_link_summary(&item.id, summary).unwrap();
        let body = store.set_link_summary(&item.id, "Bref").unwrap().body;
        assert_eq!(page_text(&body), Some(text));
        assert!(!body.contains(summary) && body.contains("## Résumé\n\nBref\n\n## Contenu"), "{body}");
    }

    #[test]
    fn a_long_page_is_cut_between_two_characters() {
        let text = cut("é".repeat(MAX_PAGE_BYTES));
        assert_eq!(text.trim_end_matches(CUT_MARK).len(), MAX_PAGE_BYTES);
        assert!(text.ends_with(CUT_MARK));
        assert_eq!(cut("court".into()), "court");
        assert!(cut(format!("```\n{}", "a".repeat(MAX_PAGE_BYTES))).ends_with(&format!("a\n```{CUT_MARK}")));
    }

    #[test]
    fn a_new_summary_replaces_the_previous_one() {
        let store = Store::open_in_memory().unwrap();
        let (item, _) = store.save_link(&NewLink { url: URL, comment: "Avis", text: "Le texte", ..NewLink::default() }).unwrap();
        store.set_link_summary(&item.id, "Premier\n\n- point").unwrap();
        let body = store.set_link_summary(&item.id, "Second [[Note]]").unwrap().body;
        assert_eq!(body, format!("{URL}\n\nAvis\n\n## Résumé\n\nSecond [ [Note]]\n\n## Contenu de la page\n\nLe texte"));
        assert_eq!(store.list_revisions(&item.id).unwrap().len(), 2);

        let plain = store.create_note("Note", "texte", None).unwrap();
        assert!(store.set_link_summary(&plain.id, "Résumé").is_err());
    }
}
