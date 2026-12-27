use brain_core::{CalendarEvent, ChatMessage, Proposal, Store, french_daily_title};
use chrono::{DateTime, Days, Local, NaiveDate, NaiveTime};
use std::collections::HashSet;

const SPOKEN_REMINDERS: usize = 15;
/// Local CLIs and spoken questions get the meetings of today and of the days after it.
const COMING_DAYS: u64 = 7;
const SPOKEN_FORMAT: &str = "### Format de la réponse
La question vient d'être posée à voix haute et ta réponse sera lue par une voix de synthèse. \
Réponds en français, en une à quatre phrases courtes, comme à l'oral : ni titre, ni liste, ni tableau, ni code, ni URL. \
Commence par la réponse. Cite les notes utilisées sous la forme [[Titre]] à l'intérieur des phrases. \
Si les notes ne contiennent pas la réponse, dis-le en une phrase. \
Si l'on te demande de créer ou de changer quelque chose dans les notes, prépare une seule proposition et dis en une phrase ce qu'elle change, \
sans en lire le contenu ni prétendre que c'est fait : Brain demande ensuite l'accord à voix haute.";
/// How many characters of the active note, then of all the attached ones, go in the prompt.
#[derive(Clone, Copy)]
pub(crate) struct NoteBudget {
    active: usize,
    attached: usize,
}

impl NoteBudget {
    pub(crate) const API: Self = Self { active: 6_000, attached: ATTACHED_NOTE_CHARS };
    /// Local CLIs have no tool to read the rest of a note. The prompt is a single argument, which Linux caps at 128 KiB.
    pub(crate) const CLI: Self = Self { active: 40_000, attached: 20_000 };
}

/// What the conversation is about: a note, a board or everything.
#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    pub(crate) kind: &'a str,
    pub(crate) id: Option<&'a str>,
}
const ATTACHED_NOTE_CHARS: usize = 3_500;
const PAST_PROPOSALS: usize = 8;

fn note_excerpt(body: &str, limit: usize) -> String {
    let total = body.chars().count();
    if total <= limit {
        return body.to_string();
    }
    let start: String = body.chars().take(limit).collect();
    format!("{start}\n[Note coupée ici : il manque {} caractères]", total - limit)
}

pub(crate) fn build_chat_context(
    store: &Store,
    budget: NoteBudget,
    scope: Scope,
    attached_ids: &[String],
    prompt: &str,
) -> (String, Vec<(String, String)>) {
    let mut sections = Vec::new();
    let mut included_ids = HashSet::new();

    if scope.kind == "note"
        && let Some(id) = scope.id
        && let Ok(Some(item)) = store.get_item(id)
    {
        if item.private {
            sections.push("Note active : [PRIVÉE - contenu exclu du cloud par sécurité]".to_string());
        } else {
            included_ids.insert(item.id.clone());
            let body = note_excerpt(&item.body, budget.active);
            sections.push(format!(
                "### Note active (id: {}, titre: « {} »)\n{}",
                item.id, item.title, body
            ));
        }
    } else if scope.kind == "board"
        && let Some(bid) = scope.id
        && let Ok(items) = store.list_items(Some(bid))
    {
        let list: Vec<String> = items
            .into_iter()
            .filter(|i| !i.private)
            .take(20)
            .map(|i| {
                let snippet: String = i.body.chars().take(160).collect();
                format!("- [[{}]] (id: {}) : {}", i.title, i.id, snippet.replace('\n', " "))
            })
            .collect();
        if !list.is_empty() {
            sections.push(format!("### Notes du board courant\n{}", list.join("\n")));
        }
    }

    let attached_chars = ATTACHED_NOTE_CHARS.max(budget.attached / attached_ids.len().max(1));
    for aid in attached_ids {
        if included_ids.contains(aid) {
            continue;
        }
        if let Ok(Some(item)) = store.get_item(aid)
            && !item.private
        {
            included_ids.insert(item.id.clone());
            let body = note_excerpt(&item.body, attached_chars);
            sections.push(format!(
                "### Note jointe (id: {}, titre: « {} »)\n{}",
                item.id, item.title, body
            ));
        }
    }

    if let Ok(hits) = store.search_text(prompt, 6) {
        let extra: Vec<String> = hits
            .into_iter()
            .filter(|i| !i.private && !included_ids.contains(&i.id))
            .take(4)
            .map(|i| {
                let snippet: String = i.body.chars().take(240).collect();
                format!("- [[{}]] (id: {}) : {}", i.title, i.id, snippet.replace('\n', " "))
            })
            .collect();
        if !extra.is_empty() {
            sections.push(format!("### Extraits pertinents trouvés localement\n{}", extra.join("\n")));
        }
    }

    let known: Vec<(String, String)> = store
        .shared_notes()
        .unwrap_or_default()
        .into_iter()
        .filter(|note| !note.title.trim().is_empty())
        .map(|note| (note.id, note.title))
        .collect();

    (sections.join("\n\n"), known)
}

/// What became of the changes proposed in a conversation, and the notes they are about, latest first.
/// Without it, the assistant creates again a note that it already created.
pub(crate) fn list_past_proposals(store: &Store, messages: &[ChatMessage]) -> (String, Vec<String>) {
    let mut lines = Vec::new();
    let mut note_ids: Vec<String> = Vec::new();
    let proposals = messages.iter().rev().flat_map(|message| {
        serde_json::from_str::<Vec<Proposal>>(&message.proposals_json).unwrap_or_default()
    });
    for proposal in proposals.take(PAST_PROPOSALS) {
        let target = proposal.payload["item_id"].as_str();
        let note = target
            .and_then(|id| store.get_item(id).ok().flatten())
            .filter(|note| !note.private && note.deleted_at.is_none());
        let outcome = match (proposal.status.as_str(), &note) {
            ("applied", None) if target.is_some() => "appliquée, mais la note a été supprimée ou rendue privée depuis".into(),
            ("applied", Some(note)) => format!("appliquée à [[{}]] (id: {})", note.title, note.id),
            ("applied", None) => "appliquée".into(),
            ("ignored", _) => "refusée par l'utilisateur".into(),
            _ => "pas de validation enregistrée, vérifie le contenu actuel des notes".to_string(),
        };
        lines.push(format!("- {} : {outcome}", proposal.title));
        if let Some(note) = note.filter(|note| !note_ids.contains(&note.id)) {
            note_ids.push(note.id);
        }
    }
    if lines.is_empty() {
        return (String::new(), note_ids);
    }
    let section = format!(
        "\n\n### Changements déjà proposés dans cette conversation, du plus récent au plus ancien\n\
        Pour compléter ou corriger une de ces notes, modifie-la : n'en crée pas une deuxième.\n{}",
        lines.join("\n")
    );
    (section, note_ids)
}

/// Local CLIs have no tool to list the boards, so the agents that file notes get them up front.
pub(crate) fn list_boards_for_filing(store: &Store) -> String {
    let names: Vec<String> = store
        .board_paths()
        .unwrap_or_default()
        .into_iter()
        .map(|(id, path)| {
            let name = path.last().cloned().unwrap_or_default();
            format!("- {name} (chemin: {}, id: {id})", serde_json::json!(path))
        })
        .collect();
    if names.is_empty() {
        return String::new();
    }
    format!("\n\n### Boards disponibles\n{}", names.join("\n"))
}

/// Today, which every question about a date depends on.
pub(crate) fn build_now(now: DateTime<Local>) -> String {
    format!("\n\n### Maintenant\n{}, {}", french_daily_title(now.date_naive()), now.format("%Y-%m-%d %H:%M"))
}

/// Local CLIs cannot ask for the meetings, and a spoken answer should not wait for a tool.
pub(crate) fn list_coming_events(store: &Store, now: DateTime<Local>) -> String {
    let today = now.date_naive();
    let last = today.checked_add_days(Days::new(COMING_DAYS)).unwrap_or(today);
    let events = describe_events(store, today, last).unwrap_or_default();
    if events.is_empty() {
        return String::new();
    }
    format!("\n\n### Agenda des {COMING_DAYS} prochains jours\n- {}", events.join("\n- "))
}

/// One line per event, from a day to another, both included.
pub(crate) fn describe_events(store: &Store, from: NaiveDate, to: NaiveDate) -> anyhow::Result<Vec<String>> {
    let midnight = |day: NaiveDate| {
        day.and_time(NaiveTime::MIN).and_local_timezone(Local).earliest().map_or(0, |at| at.timestamp_millis())
    };
    let after = to.checked_add_days(Days::new(1)).unwrap_or(to);
    Ok(store.calendar_events(midnight(from), midnight(after))?.iter().map(describe_event).collect())
}

fn describe_event(event: &CalendarEvent) -> String {
    let local = |ms: i64| DateTime::from_timestamp_millis(ms).unwrap_or_default().with_timezone(&Local);
    let (start, end) = (local(event.starts_at), local(event.ends_at));
    let day = |at: DateTime<Local>| format!("{} ({})", french_daily_title(at.date_naive()), at.format("%Y-%m-%d"));
    let last_day = local((event.ends_at - 1).max(event.starts_at));
    let when = match (event.all_day, start.date_naive() == last_day.date_naive()) {
        (true, true) => format!("{}, toute la journée", day(start)),
        (true, false) => format!("du {} au {}", day(start), day(last_day)),
        (false, true) => format!("{}, {} à {}", day(start), start.format("%H:%M"), end.format("%H:%M")),
        (false, false) => format!("du {} {} au {} {}", day(start), start.format("%H:%M"), day(end), end.format("%H:%M")),
    };
    let mut line = format!("{when} : {}", event.title);
    if !event.location.is_empty() {
        line.push_str(&format!(", lieu : {}", event.location.replace('\n', " ")));
    }
    if !event.attendees.is_empty() {
        line.push_str(&format!(", avec {}", event.attendees.join(", ")));
    }
    if event.join_url.is_some() {
        line.push_str(", en visio");
    }
    format!("{line} (calendrier {})", event.calendar)
}

/// What a spoken question needs up front, since local CLIs cannot search the notes themselves.
pub(crate) fn build_spoken_context(store: &Store) -> String {
    let date = |ms: i64| {
        DateTime::from_timestamp_millis(ms)
            .map(|at| at.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default()
    };
    let visible = store.shared_notes().unwrap_or_default();
    let visible_ids: HashSet<&str> = visible.iter().map(|note| note.id.as_str()).collect();
    let mut sections = vec![SPOKEN_FORMAT.to_string()];

    let reminders: Vec<String> = store
        .list_reminders(false)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| visible_ids.contains(r.item_id.as_str()))
        .take(SPOKEN_REMINDERS)
        .map(|r| format!("- {} : {} (note [[{}]])", date(r.remind_at), r.line_text, r.item_title))
        .collect();
    if !reminders.is_empty() {
        sections.push(format!("### Rappels à venir\n{}", reminders.join("\n")));
    }

    let recent: Vec<String> = visible
        .iter()
        .filter(|note| !note.title.trim().is_empty())
        .take(10)
        .map(|note| format!("- {} : [[{}]]", date(note.updated_at), note.title))
        .collect();
    if !recent.is_empty() {
        sections.push(format!("### Notes modifiées récemment\n{}", recent.join("\n")));
    }
    sections.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_context_says_when_the_active_note_is_cut() {
        let store = Store::open_in_memory().unwrap();
        let note = store.create_note("Longue", &"é".repeat(50), None).unwrap();
        let scope = Scope { kind: "note", id: Some(&note.id) };
        let context = |active| build_chat_context(&store, NoteBudget { active, attached: 0 }, scope, &[], "question").0;
        assert!(context(50).contains(&"é".repeat(50)) && !context(50).contains("Note coupée"));
        assert!(context(40).contains("il manque 10 caractères"), "{}", context(40));
    }

    #[test]
    fn a_conversation_knows_the_notes_it_created() {
        let store = Store::open_in_memory().unwrap();
        let thread = store.create_chat_thread("Bébé", "chat", "all", None).unwrap();
        let propose = |id: &str, title: &str, payload: serde_json::Value| {
            let proposals = serde_json::json!([{ "id": id, "kind": "create_note", "title": title, "summary": "", "payload": payload, "status": "pending" }]);
            store.append_chat_message(&thread.id, "assistant", "", "[]", &proposals.to_string(), "[]").unwrap();
        };
        let past = || list_past_proposals(&store, &store.list_chat_messages(&thread.id).unwrap());
        assert_eq!(past(), (String::new(), Vec::new()));

        let [kept, trashed, secret] = ["Habits", "Doublon", "Secret"].map(|title| store.create_note(title, "", None).unwrap().id);
        for (id, note) in [("p1", &kept), ("p2", &trashed), ("p3", &secret)] {
            propose(id, &format!("Créer {id}"), serde_json::json!({ "title": "x" }));
            store.settle_proposal(id, "applied", Some(note)).unwrap();
        }
        propose("p4", "Créer p4", serde_json::json!({ "title": "x" }));
        store.settle_proposal("p4", "ignored", None).unwrap();
        propose("p5", "Modifier p5", serde_json::json!({ "item_id": kept }));
        store.trash_item(&trashed).unwrap();
        store.set_private(&secret, true).unwrap();

        let (section, notes) = past();
        assert_eq!(notes, std::slice::from_ref(&kept));
        assert!(section.contains(&format!("- Créer p1 : appliquée à [[Habits]] (id: {kept})")), "{section}");
        assert_eq!(section.matches("supprimée ou rendue privée").count(), 2, "{section}");
        assert!(section.contains("- Créer p4 : refusée") && section.contains("- Modifier p5 : pas de validation"), "{section}");
        assert!(!section.contains("Secret"), "{section}");
    }

    #[test]
    fn attached_notes_share_what_the_backend_can_take() {
        let store = Store::open_in_memory().unwrap();
        let ids: Vec<String> = ["Un", "Deux"]
            .map(|title| store.create_note(title, &"é".repeat(8_000), None).unwrap().id)
            .to_vec();
        let scope = Scope { kind: "all", id: None };
        let context = |budget| build_chat_context(&store, budget, scope, &ids, "question").0;
        assert!(!context(NoteBudget::CLI).contains("Note coupée"));
        assert!(context(NoteBudget::API).contains("il manque 4500 caractères"));
    }

    #[test]
    fn spoken_context_lists_reminders_and_leaves_private_notes_out() {
        let store = Store::open_in_memory().unwrap();
        let tag = "@rappel(2099-01-04 09:00)";
        store.create_note("Appels", &format!("- [ ] Appeler Paul {tag}"), None).unwrap();
        let secret = store.create_note("Santé", &format!("- [ ] Voir le docteur {tag}"), None).unwrap();
        store.set_private(&secret.id, true).unwrap();

        let context = build_spoken_context(&store);
        assert!(context.contains("2099-01-04 09:00 : ") && context.contains("Appeler Paul"), "{context}");
        assert!(!context.contains("docteur") && !context.contains("Santé"), "{context}");
    }

    #[test]
    fn the_agenda_says_when_and_with_whom() {
        let store = Store::open_in_memory().unwrap();
        let now = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap().and_hms_opt(8, 0, 0).unwrap().and_local_timezone(Local).unwrap();
        let hour = 3_600_000;
        let event = |title: &str, starts_at: i64, hours: i64| CalendarEvent {
            id: title.into(),
            connector: "ical".into(),
            calendar: "Travail".into(),
            title: title.into(),
            starts_at,
            ends_at: starts_at + hours * hour,
            all_day: hours == 24,
            location: String::new(),
            join_url: None,
            attendees: Vec::new(),
        };
        let start = now.timestamp_millis();
        let mut meeting = event("Point produit", start + 2 * hour, 1);
        meeting.attendees = vec!["Léa".into(), "Paul".into()];
        let events = [meeting, event("Férié", start - 8 * hour, 24), event("Trop loin", start + 9 * 24 * hour, 1)];
        store.replace_calendar_events("ical", &events).unwrap();

        let agenda = list_coming_events(&store, now);
        let today = now.format("%Y-%m-%d");
        assert!(agenda.contains(&format!("({today}), 10:00 à 11:00 : Point produit, avec Léa, Paul (calendrier Travail)")), "{agenda}");
        assert!(agenda.contains(&format!("({today}), toute la journée : Férié")), "{agenda}");
        assert!(!agenda.contains("Trop loin"), "{agenda}");
        assert_eq!(list_coming_events(&Store::open_in_memory().unwrap(), now), "");
    }
}
