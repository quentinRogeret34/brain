//! Understands dictated French: "rappelle-moi demain à 9h d'appeler Paul" becomes a reminder.

use crate::reminders::{local_dt_to_ms, next_weekday_date};
use chrono::{DateTime, Datelike, Duration, Local, Months, NaiveDate, NaiveTime, Timelike, Weekday};
use serde::Serialize;

/// What a dictation means. The user always confirms it before anything is saved.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct VoiceIntent {
    /// The user asked to be reminded, as opposed to dictating a note.
    pub is_reminder: bool,
    /// What to be reminded of, or the whole dictation for a note.
    pub text: String,
    pub remind_at: Option<i64>,
    pub recurrence: Option<String>,
    /// No time was said: the one in `remind_at` is a default.
    pub time_guessed: bool,
}

/// Joins what a speech recognizer reports. After a pause, on-device recognition starts over with an
/// empty text, while server recognition keeps sending the whole dictation.
#[derive(Debug, Default)]
pub struct Transcript {
    finished: Vec<String>,
    current: String,
}

impl Transcript {
    pub fn update(&mut self, text: &str, utterance_ended: bool) -> String {
        let text = text.trim();
        if !text.is_empty() {
            if self.current.is_empty()
                && self.finished.last().is_some_and(|last| text.starts_with(last.as_str()))
            {
                self.finished.pop();
            }
            self.current = text.to_string();
        }
        if utterance_ended && !self.current.is_empty() {
            self.finished.push(std::mem::take(&mut self.current));
        }
        self.text()
    }

    pub fn text(&self) -> String {
        let parts = self.finished.iter().chain(std::iter::once(&self.current));
        parts.filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" ")
    }
}

#[derive(Clone, Copy, PartialEq)]
enum DayPart {
    Morning,
    Noon,
    Afternoon,
    Evening,
}

impl DayPart {
    fn default_time(self) -> NaiveTime {
        let hour = match self {
            DayPart::Morning => 9,
            DayPart::Noon => 12,
            DayPart::Afternoon => 14,
            DayPart::Evening => 18,
        };
        hm(hour, 0)
    }
}

#[derive(Default)]
struct When {
    in_minutes: Option<i64>,
    date: Option<NaiveDate>,
    time: Option<NaiveTime>,
    part: Option<DayPart>,
    recurrence: Option<&'static str>,
}

const REMINDER_PHRASES: &[&str] = &[
    "rappelle moi",
    "rappelles moi",
    "rappeler moi",
    "rappelez moi",
    "rappel moi",
    "peux me rappeler",
    "peux tu me rappeler",
    "pourrais me rappeler",
    "pourrais tu me rappeler",
    "fais moi penser",
    "fait moi penser",
    "peux me faire penser",
    "peux tu me faire penser",
    "mets un rappel",
    "mets moi un rappel",
    "met un rappel",
    "ajoute un rappel",
    "ajoute moi un rappel",
    "cree un rappel",
    "cree moi un rappel",
    "programme un rappel",
    "programme moi un rappel",
];
/// Too common in ordinary sentences to be trusted elsewhere than at the start.
const LEADING_PHRASES: &[&str] = &["rappel", "n'oublie pas", "ne pas oublier", "pas oublier"];
const FILLERS: &[&str] =
    &["euh", "alors", "bon", "ok", "donc", "et", "tu", "est ce que", "s'il te plait", "stp", "pour"];
const LINKS: &[&str] = &[
    "que je dois", "que je devrais", "qu'il faut que je", "qu'il faut", "que j'ai a", "qu'on doit", "que", "de", "a",
    "pour", "et",
];

pub fn interpret_voice(text: &str, now: DateTime<Local>) -> VoiceIntent {
    let original = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let spoken = original.replace("-moi", " moi").replace("-tu", " tu").replace("-ce", " ce");
    let words: Vec<&str> = spoken.split_whitespace().collect();
    let norm: Vec<String> = words.iter().map(|w| normalize(w)).collect();
    let mut used = vec![false; words.len()];

    let trigger = find_trigger(&norm);
    if let Some((start, len)) = trigger {
        used[start..start + len].fill(true);
    }
    let when = read_when(&norm, &mut used, now);
    let (remind_at, time_guessed) = match resolve(&when, now) {
        Some((ms, guessed)) => (Some(ms), guessed),
        None => (None, false),
    };
    let recurrence = when.recurrence.map(str::to_string);

    if trigger.is_none() {
        return VoiceIntent { is_reminder: false, text: original, remind_at, recurrence, time_guessed };
    }
    let kept: Vec<usize> = (0..words.len()).filter(|i| !used[*i]).collect();
    let task = clean_task(&kept.iter().map(|i| words[*i]).collect::<Vec<_>>());
    VoiceIntent {
        is_reminder: true,
        text: if task.is_empty() { original } else { task },
        remind_at,
        recurrence,
        time_guessed,
    }
}

/// What to do with one utterance in the hands-free mode, where nothing is confirmed on screen.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", content = "text", rename_all = "snake_case")]
pub enum SpokenCommand {
    /// Leave the voice mode.
    Stop,
    /// Undo the last note or reminder, or drop the note being dictated.
    Cancel,
    /// Start a note dictated over several utterances.
    StartNote,
    /// Close the dictated note, after adding the words said before the closing phrase.
    EndNote(String),
    /// Apply the change that Brain just proposed.
    Accept,
    /// Drop the change that Brain just proposed.
    Refuse,
    Note(String),
    Reminder(String),
    Question(String),
}

const STOP_PHRASES: &[&str] = &[
    "stop", "stopp", "arrete", "arrete toi", "arrete d'ecouter", "au revoir", "quitte", "quitte le mode vocal",
    "ferme le mode vocal", "c'est tout", "merci c'est tout", "c'est tout merci",
];
const CANCEL_PHRASES: &[&str] = &[
    "annule", "annuler", "annule ca", "annule la note", "annule le rappel", "efface ca", "efface la note",
    "supprime ca", "supprime la note", "supprime le rappel", "oublie ca",
];
const END_NOTE_PHRASES: &[&str] = &[
    "termine", "terminer", "c'est termine", "note terminee", "fin de la note", "fin de note", "fin de la dictee",
    "enregistre", "enregistre la note", "j'ai termine", "j'ai fini", "c'est tout", "stop", "stopp",
];
/// Clear enough to close a note even at the end of a sentence.
const TRAILING_END_PHRASES: &[&str] = &["fin de la note", "fin de note", "fin de la dictee", "enregistre la note"];
const NOTE_PHRASES: &[&str] = &[
    "prends une note", "prend une note", "prenez une note", "prends note", "prend note", "prends en note", "note",
    "notes", "nouvelle note", "cree une note", "cree une nouvelle note", "ajoute une note", "fais une note",
    "je veux prendre une note", "je voudrais prendre une note", "tu peux noter", "peux tu noter", "tu peux prendre une note",
    "peux tu prendre une note",
];
const QUESTION_STARTS: &[&str] = &[
    "quel", "quelle", "quels", "quelles", "comment", "combien", "pourquoi", "est ce que", "est ce qu'il", "qu'est ce",
    "qu'est", "ai-je", "as tu", "c'est quoi", "c'est quand", "c'est qui", "resume", "resumes", "cherche", "recherche",
    "trouve", "retrouve", "explique", "liste", "dis moi", "donne moi", "parle moi", "montre moi", "lis moi", "compare",
    "question", "j'ai une question",
];
/// Verbs that ask for a change in the notes, as opposed to something to write down.
const CHANGE_STARTS: &[&str] = &[
    "ajoute", "ajoutes", "rajoute", "modifie", "corrige", "complete", "remplace", "renomme", "reformule", "reecris",
    "deplace", "classe", "range la note", "range cette note", "epingle", "archive", "mets a jour", "cree un board",
    "cree un tableau",
];
const ACCEPT_PHRASES: &[&str] = &[
    "ok", "okay", "d'accord", "c'est bon", "c'est ca", "c'est parfait", "parfait", "tres bien", "vas-y", "vas y", "allez-y",
    "allez y", "valide", "je valide", "tu peux valider", "confirme", "je confirme", "applique", "fais-le", "fais le",
    "ca marche", "ca me va", "bien sur",
];
const REFUSE_PHRASES: &[&str] =
    &["laisse tomber", "laisse", "ignore", "pas maintenant", "surtout pas", "pas du tout", "oublie", "ne fais rien"];
const ASKED_WORDS: &[&str] = &[
    "ce que", "ce qu'on", "ce qu'il", "ce qui", "quel", "quelle", "quels", "quelles", "comment", "pourquoi", "combien",
    "qui", "ou",
];

/// What to do with an utterance. `confirming` tells that Brain just asked to validate a change.
pub fn route_speech(text: &str, dictating: bool, confirming: bool, now: DateTime<Local>) -> SpokenCommand {
    let original = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let spoken = original.replace("-moi", " moi").replace("-tu", " tu").replace("-ce", " ce");
    // French typography isolates "?" and ":" as their own words.
    let words: Vec<&str> = spoken.split(' ').filter(|w| !normalize(w).is_empty()).collect();
    let norm: Vec<String> = words.iter().map(|w| normalize(w)).collect();
    let whole = norm.join(" ");
    let is_one_of = |phrases: &[&str]| phrases.contains(&whole.as_str());

    if dictating {
        if is_one_of(CANCEL_PHRASES) {
            return SpokenCommand::Cancel;
        }
        if is_one_of(END_NOTE_PHRASES) {
            return SpokenCommand::EndNote(String::new());
        }
        let closing = TRAILING_END_PHRASES.iter().find_map(|phrase| {
            let start = norm.len().checked_sub(phrase.split(' ').count())?;
            matches_at(&norm, start, phrase).map(|_| start)
        });
        return match closing {
            Some(start) => SpokenCommand::EndNote(words[..start].join(" ").trim_end_matches([',', ' ']).to_string()),
            None => SpokenCommand::Note(original),
        };
    }
    if is_one_of(STOP_PHRASES) {
        return SpokenCommand::Stop;
    }
    if confirming && let Some(answer) = read_confirmation(&norm) {
        return answer;
    }
    if is_one_of(CANCEL_PHRASES) {
        return SpokenCommand::Cancel;
    }

    let mut start = 0;
    while let Some(len) = FILLERS
        .iter()
        .filter(|f| !["est ce que", "tu", "pour"].contains(f))
        .filter_map(|filler| matches_at(&norm, start, filler))
        .max()
    {
        start += len;
    }
    let longest = |phrases: &[&str]| phrases.iter().filter_map(|phrase| matches_at(&norm, start, phrase)).max();

    if let Some(len) = longest(NOTE_PHRASES).filter(|len| norm.get(start + len).is_none_or(|next| next != "de")) {
        let rest = &words[start + len..];
        // "Note que Paul..." says what to note, "note à Paul" is already the content.
        let rest = if norm.get(start + len).is_some_and(|w| w == "a") { capitalize(&rest.join(" ")) } else { clean_task(rest) };
        return if rest.is_empty() { SpokenCommand::StartNote } else { SpokenCommand::Note(rest) };
    }
    if let Some((at, len)) = find_trigger(&norm) {
        let asks = ASKED_WORDS.iter().any(|phrase| matches_at(&norm, at + len, phrase).is_some());
        if !asks || interpret_voice(&original, now).remind_at.is_some() {
            return SpokenCommand::Reminder(original);
        }
        return SpokenCommand::Question(original);
    }
    // Whatever else is said about a proposal asks to change it.
    let asks = original.ends_with('?') || longest(QUESTION_STARTS).is_some() || longest(CHANGE_STARTS).is_some();
    if asks || confirming { SpokenCommand::Question(original) } else { SpokenCommand::Note(original) }
}

fn read_confirmation(norm: &[String]) -> Option<SpokenCommand> {
    let polite = ["merci", "s'il", "te", "plait", "alors"];
    let words: Vec<&str> = norm.iter().map(String::as_str).filter(|word| !polite.contains(word)).collect();
    let after = |opening: &str| words.iter().skip_while(|word| **word == opening).copied().collect::<Vec<_>>().join(" ");
    let answers = |opening: &str, phrases: &[&str]| {
        let rest = after(opening);
        phrases.contains(&rest.as_str()) || (rest.is_empty() && words.first() == Some(&opening))
    };
    if answers("oui", ACCEPT_PHRASES) {
        Some(SpokenCommand::Accept)
    } else if answers("non", REFUSE_PHRASES) || answers("non", CANCEL_PHRASES) {
        Some(SpokenCommand::Refuse)
    } else {
        None
    }
}

fn hm(hour: u32, minute: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(hour, minute, 0).unwrap_or_default()
}

/// Lowercase, without accents nor surrounding punctuation.
fn normalize(word: &str) -> String {
    let folded: String = word
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'û' | 'ù' => 'u',
            'ç' => 'c',
            '’' => '\'',
            other => other,
        })
        .collect();
    folded.trim_matches(|c: char| ".,;:!?…\"«»()".contains(c)).to_string()
}

fn matches_at(norm: &[String], at: usize, phrase: &str) -> Option<usize> {
    let parts: Vec<&str> = phrase.split(' ').collect();
    let slice = norm.get(at..at + parts.len())?;
    slice.iter().zip(&parts).all(|(word, part)| word == part).then_some(parts.len())
}

fn find_trigger(norm: &[String]) -> Option<(usize, usize)> {
    let anywhere = (0..norm.len())
        .find_map(|i| REMINDER_PHRASES.iter().find_map(|phrase| matches_at(norm, i, phrase)).map(|len| (i, len)));
    anywhere.or_else(|| LEADING_PHRASES.iter().find_map(|phrase| matches_at(norm, 0, phrase)).map(|len| (0, len)))
}

fn clean_task(words: &[&str]) -> String {
    let norm: Vec<String> = words.iter().map(|w| normalize(w)).collect();
    let mut start = 0;
    while let Some(len) =
        FILLERS.iter().chain(LINKS).filter_map(|phrase| matches_at(&norm, start, phrase)).max()
    {
        start += len;
    }
    let mut end = words.len();
    while end > start && ["a", "le", "de", "pour", "et", "que", ""].contains(&norm[end - 1].as_str()) {
        end -= 1;
    }
    let joined = words[start..end].join(" ");
    let task = joined.trim_matches(|c: char| c.is_whitespace() || ".,;:!?…".contains(c));
    let task = ["d'", "d’", "D'", "D’", "qu'", "qu’"].iter().find_map(|p| task.strip_prefix(p)).unwrap_or(task);
    capitalize(task)
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn number(word: &str) -> Option<u32> {
    let words = [
        ("un", 1), ("une", 1), ("deux", 2), ("trois", 3), ("quatre", 4), ("cinq", 5), ("six", 6), ("sept", 7),
        ("huit", 8), ("neuf", 9), ("dix", 10), ("onze", 11), ("douze", 12), ("treize", 13), ("quatorze", 14),
        ("quinze", 15), ("seize", 16), ("dix-sept", 17), ("dix-huit", 18), ("dix-neuf", 19), ("vingt", 20),
        ("vingt-cinq", 25), ("trente", 30), ("quarante", 40), ("quarante-cinq", 45), ("cinquante", 50), ("premier", 1),
    ];
    word.strip_suffix("er")
        .unwrap_or(word)
        .parse()
        .ok()
        .or_else(|| words.iter().find(|(name, _)| *name == word).map(|(_, value)| *value))
}

fn weekday(word: &str) -> Option<Weekday> {
    let days = [
        ("lundi", Weekday::Mon), ("mardi", Weekday::Tue), ("mercredi", Weekday::Wed), ("jeudi", Weekday::Thu),
        ("vendredi", Weekday::Fri), ("samedi", Weekday::Sat), ("dimanche", Weekday::Sun),
    ];
    let word = word.strip_suffix('s').unwrap_or(word);
    days.iter().find(|(name, _)| *name == word).map(|(_, day)| *day)
}

fn month(word: &str) -> Option<u32> {
    let months = [
        "janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre",
        "decembre",
    ];
    months.iter().position(|name| *name == word).map(|i| i as u32 + 1)
}

fn day_part(word: &str) -> Option<DayPart> {
    match word.strip_suffix('s').unwrap_or(word) {
        "matin" | "matinee" => Some(DayPart::Morning),
        "midi" => Some(DayPart::Noon),
        "apres-midi" | "aprem" => Some(DayPart::Afternoon),
        "soir" | "soiree" => Some(DayPart::Evening),
        _ => None,
    }
}

/// Reads "14h30", "14:30", "14 heures 30", "9 heures et demie", "midi". Returns the word count too.
fn read_clock(norm: &[String], at: usize) -> Option<(NaiveTime, usize)> {
    let word = norm.get(at)?.as_str();
    let next = |n: usize| norm.get(at + n).map_or("", String::as_str);
    let half = |from: usize| ["demi", "demie"].contains(&next(from + 1)) && next(from) == "et";
    if word == "midi" || word == "minuit" {
        let hour = if word == "midi" { 12 } else { 0 };
        return Some(if half(1) { (hm(hour, 30), 3) } else { (hm(hour, 0), 1) });
    }
    if let Some((h, m)) = word.split_once(['h', ':']) {
        let hour: u32 = h.parse().ok()?;
        if m.is_empty() {
            if let Some(minute) = next(1).parse::<u32>().ok().filter(|m| next(1).len() == 2 && *m < 60) {
                return NaiveTime::from_hms_opt(hour, minute, 0).map(|t| (t, 2));
            }
            return NaiveTime::from_hms_opt(hour, 0, 0).map(|t| (t, 1));
        }
        return NaiveTime::from_hms_opt(hour, m.parse().ok()?, 0).map(|t| (t, 1));
    }
    let hour = number(word)?;
    if !["h", "heure", "heures"].contains(&next(1)) {
        return None;
    }
    let time = NaiveTime::from_hms_opt(hour, 0, 0)?;
    if half(2) {
        return Some((time + Duration::minutes(30), 4));
    }
    if next(2) == "et" && next(3) == "quart" {
        return Some((time + Duration::minutes(15), 4));
    }
    if next(2) == "moins" && next(3) == "le" && next(4) == "quart" {
        return Some((time - Duration::minutes(15), 5));
    }
    match number(next(2)).filter(|m| *m < 60 && *m > 1) {
        Some(minute) => Some((time + Duration::minutes(minute.into()), 3)),
        None => Some((time, 2)),
    }
}

/// Reads what follows "dans": minutes from now, or a date for days and longer.
fn read_delay(norm: &[String], at: usize, now: DateTime<Local>) -> Option<(When, usize)> {
    let word = norm.get(at)?.as_str();
    let next = |n: usize| norm.get(at + n).map_or("", String::as_str);
    let minutes = |value: i64, len: usize| Some((When { in_minutes: Some(value), ..Default::default() }, len));
    let on = |date: Option<NaiveDate>, len: usize| Some((When { date, ..Default::default() }, len));
    if word == "un" && next(1) == "quart" && next(2) == "d'heure" {
        return minutes(15, 3);
    }
    if word == "une" && next(1) == "demi-heure" {
        return minutes(30, 2);
    }
    if word == "une" && ["demi", "demie"].contains(&next(1)) && next(2) == "heure" {
        return minutes(30, 3);
    }
    if let Some((h, m)) = word.split_once('h') {
        let extra = if m.is_empty() { 0 } else { m.parse().ok()? };
        return minutes(h.parse::<i64>().ok()? * 60 + extra, 1);
    }
    let (value, unit, len) = match number(word) {
        Some(value) => (value, next(1), 2),
        None => {
            let digits = word.find(|c: char| !c.is_ascii_digit())?;
            (word[..digits].parse().ok()?, &word[digits..], 1)
        }
    };
    let today = now.date_naive();
    match unit {
        "min" | "mn" | "minute" | "minutes" => minutes(value.into(), len),
        "heure" | "heures" if next(2) == "et" && next(3).starts_with("demi") => minutes(i64::from(value) * 60 + 30, 4),
        "heure" | "heures" => match number(next(2)).filter(|m| *m > 1 && *m < 60) {
            Some(extra) => minutes(i64::from(value) * 60 + i64::from(extra), 3),
            None => minutes(i64::from(value) * 60, len),
        },
        "jour" | "jours" => on(today.checked_add_signed(Duration::days(value.into())), len),
        "semaine" | "semaines" => on(today.checked_add_signed(Duration::weeks(value.into())), len),
        "mois" => on(today.checked_add_months(Months::new(value)), len),
        _ => None,
    }
}

/// Reads "24 décembre 2026", "1er janvier", "24/12".
fn read_calendar_date(norm: &[String], at: usize, today: NaiveDate) -> Option<(NaiveDate, usize)> {
    let word = norm.get(at)?.as_str();
    let (day, month_number, mut len) = match word.split_once('/') {
        Some((d, m)) => (d.parse().ok()?, m.parse().ok()?, 1),
        None => (number(word)?, month(norm.get(at + 1)?)?, 2),
    };
    if let Some(year) = norm.get(at + len).and_then(|w| w.parse::<i32>().ok()).filter(|y| (2000..2200).contains(y)) {
        len += 1;
        return NaiveDate::from_ymd_opt(year, month_number, day).map(|date| (date, len));
    }
    let date = NaiveDate::from_ymd_opt(today.year(), month_number, day)?;
    let date = if date < today { date.with_year(today.year() + 1)? } else { date };
    Some((date, len))
}

fn read_when(norm: &[String], used: &mut [bool], now: DateTime<Local>) -> When {
    let today = now.date_naive();
    let mut when = When::default();
    let mut i = 0;
    while i < norm.len() {
        let word = norm[i].as_str();
        let next = |n: usize| norm.get(i + n).map_or("", String::as_str);
        let after_date = i > 0 && used[i - 1] && (when.date.is_some() || when.part.is_some() || when.recurrence.is_some());
        let mut len = 0;

        if used[i] {
            i += 1;
            continue;
        }
        if when.recurrence.is_none() && ["tous", "toutes", "chaque"].contains(&word) {
            let skip = if word == "chaque" { 1 } else { 2 };
            let unit = next(skip);
            if word == "chaque" || next(1) == "les" {
                len = skip + 1;
                match unit.strip_suffix('s').unwrap_or(unit) {
                    "jour" if next(skip + 1).starts_with("ouvre") => {
                        when.recurrence = Some("weekdays");
                        len += 1;
                    }
                    "jour" => when.recurrence = Some("daily"),
                    "semaine" => when.recurrence = Some("weekly"),
                    "moi" => when.recurrence = Some("monthly"),
                    _ => {
                        if let Some(day) = weekday(unit) {
                            when.recurrence = Some("weekly");
                            when.date = Some(next_weekday_date(today, day));
                        } else if let Some(part) = day_part(unit) {
                            when.recurrence = Some("daily");
                            when.part = Some(part);
                        } else {
                            len = 0;
                        }
                    }
                }
            }
        }
        if len == 0 && when.recurrence.is_none() {
            for phrase in ["du lundi au vendredi", "en semaine"] {
                if let Some(n) = matches_at(norm, i, phrase) {
                    when.recurrence = Some("weekdays");
                    len = n;
                }
            }
        }
        if len == 0
            && word == "dans"
            && when.date.is_none()
            && when.in_minutes.is_none()
            && let Some((delay, n)) = read_delay(norm, i + 1, now)
        {
            when.in_minutes = delay.in_minutes;
            when.date = delay.date;
            len = n + 1;
        }
        if len == 0 && when.date.is_none() {
            let lead = usize::from(["le", "ce", "pour"].contains(&word));
            if word == "demain" {
                when.date = Some(today + Duration::days(1));
                len = 1;
            } else if word == "apres-demain" || matches_at(norm, i, "apres demain").is_some() {
                when.date = Some(today + Duration::days(2));
                len = if word == "apres-demain" { 1 } else { 2 };
            } else if word == "aujourd'hui" {
                when.date = Some(today);
                len = 1;
            } else if let Some(n) = matches_at(norm, i, "la semaine prochaine") {
                when.date = Some(next_weekday_date(today, Weekday::Mon));
                len = n;
            } else if let Some(day) = weekday(next(lead)) {
                when.date = Some(next_weekday_date(today, day));
                len = lead + 1;
                if next(len).starts_with("prochain") {
                    len += 1;
                }
                if let Some((date, n)) = read_calendar_date(norm, i + len, today) {
                    when.date = Some(date);
                    len += n;
                }
            } else if let Some((date, n)) = read_calendar_date(norm, i + lead, today) {
                when.date = Some(date);
                len = lead + n;
            }
        }
        if len == 0 && when.part.is_none() {
            let lead = usize::from(["ce", "cet", "cette", "le", "du", "au", "a"].contains(&word));
            let here = lead == 1 && ["ce", "cet", "cette"].contains(&word);
            if let Some(part) = day_part(next(lead)).filter(|p| here || after_date && *p != DayPart::Noon) {
                when.part = Some(part);
                if here && when.date.is_none() && when.recurrence.is_none() {
                    when.date = Some(today);
                }
                len = lead + 1;
            } else if after_date && word == "dans" && next(1) == "la" && day_part(next(2)).is_some() {
                when.part = day_part(next(2));
                len = 3;
            }
        }
        if len == 0 && when.time.is_none() {
            let lead = usize::from(["a", "vers", "pour", "des"].contains(&word));
            if (lead == 1 || after_date)
                && let Some((time, n)) = read_clock(norm, i + lead)
            {
                when.time = Some(time);
                len = lead + n;
                if ["du", "de"].contains(&next(len)) {
                    let last = next(len + 1).strip_prefix("l'").unwrap_or(next(len + 1));
                    if let Some(part) = day_part(last) {
                        when.part = Some(part);
                        len += 2;
                    }
                }
            }
        }
        used[i..i + len].fill(true);
        i += len.max(1);
    }
    when
}

fn resolve(when: &When, now: DateTime<Local>) -> Option<(i64, bool)> {
    if let Some(minutes) = when.in_minutes {
        return Some(((now + Duration::minutes(minutes)).timestamp_millis(), false));
    }
    if when.date.is_none() && when.time.is_none() && when.part.is_none() && when.recurrence.is_none() {
        return None;
    }
    let default = when.part.map_or(hm(9, 0), DayPart::default_time);
    let mut time = when.time.unwrap_or(default);
    let late = matches!(when.part, Some(DayPart::Afternoon | DayPart::Evening));
    // Nobody asks to be reminded at 3 in the morning without saying so.
    let implied_afternoon = when.part.is_none() && (1..=6).contains(&time.hour());
    if when.time.is_some() && (late && (1..12).contains(&time.hour()) || implied_afternoon) {
        time += Duration::hours(12);
    }
    let today = now.date_naive();
    let mut date = when.date.unwrap_or(today);
    let mut at = local_dt_to_ms(date.and_time(time))?;
    if at <= now.timestamp_millis() {
        if when.date == Some(today) && when.time.is_none() {
            return Some(((now + Duration::hours(1)).timestamp_millis(), true));
        }
        date += Duration::days(1);
        at = local_dt_to_ms(date.and_time(time))?;
    }
    if when.recurrence == Some("weekdays") {
        while matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
            date += Duration::days(1);
        }
        at = local_dt_to_ms(date.and_time(time))?;
    }
    Some((at, when.time.is_none()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    /// Monday 21 December 2026, 10:00.
    fn monday() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 21, 10, 0, 0).unwrap()
    }

    fn check(said: &str, task: &str, at: &str) {
        let intent = interpret_voice(said, monday());
        let got = intent.remind_at.map(|ms| {
            DateTime::from_timestamp_millis(ms).unwrap().with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string()
        });
        assert!(intent.is_reminder, "{said}");
        assert_eq!((intent.text.as_str(), got.as_deref().unwrap_or("")), (task, at), "{said}");
    }

    #[test]
    fn understands_spoken_reminders() {
        check("Rappelle-moi demain que je dois faire les courses.", "Faire les courses", "2026-12-22 09:00");
        check("rappel moi demain que je dois faire les courses", "Faire les courses", "2026-12-22 09:00");
        check("Rappelle-moi d'appeler Paul vendredi à 14h30", "Appeler Paul", "2026-12-25 14:30");
        check("Rappelle-moi vendredi à 14 heures 30 d’appeler Paul", "Appeler Paul", "2026-12-25 14:30");
        check("Demain soir, rappelle-moi de sortir les poubelles", "Sortir les poubelles", "2026-12-22 18:00");
        check("Fais-moi penser à prendre le pain ce soir à 7 heures", "Prendre le pain", "2026-12-21 19:00");
        check("Est-ce que tu peux me rappeler dans 2 heures de relancer Julie", "Relancer Julie", "2026-12-21 12:00");
        check("Peux-tu me rappeler demain de relancer Julie", "Relancer Julie", "2026-12-22 09:00");
        check("Rappelle-moi dans une demi-heure d'éteindre le four", "Éteindre le four", "2026-12-21 10:30");
        check("Rappelle-moi dans un quart d'heure de bouger", "Bouger", "2026-12-21 10:15");
        check("Rappelle-moi dans 20 minutes de bouger", "Bouger", "2026-12-21 10:20");
        check("Rappelle-moi dans une heure et demie de bouger", "Bouger", "2026-12-21 11:30");
        check("Rappelle-moi dans 3 jours à midi de payer le loyer", "Payer le loyer", "2026-12-24 12:00");
        check("Rappelle-moi le 2 janvier à 9 h 15 que j'ai rendez-vous", "J'ai rendez-vous", "2027-01-02 09:15");
        check("Rappelle-moi le 1er février de renouveler l'assurance", "Renouveler l'assurance", "2027-02-01 09:00");
        check("N'oublie pas d'acheter du lait demain matin à 8h", "Acheter du lait", "2026-12-22 08:00");
        check("Mets un rappel pour le dentiste après-demain à 3h", "Le dentiste", "2026-12-23 15:00");
        check("Rappelle-moi à 8h du matin de courir", "Courir", "2026-12-22 08:00");
        check("Rappelle-moi lundi prochain de rendre le dossier", "Rendre le dossier", "2026-12-28 09:00");
        check("Rappelle-moi d'acheter 2 baguettes", "Acheter 2 baguettes", "");
    }

    #[test]
    fn understands_recurrence() {
        let rule = |said: &str| interpret_voice(said, monday()).recurrence;
        check("Rappelle-moi tous les jours à 20h de lire", "Lire", "2026-12-21 20:00");
        check("Rappelle-moi tous les mardis à 18h d'aller au sport", "Aller au sport", "2026-12-22 18:00");
        check("Rappelle-moi tous les soirs de lire", "Lire", "2026-12-21 18:00");
        assert_eq!(rule("Rappelle-moi tous les jours à 20h de lire").as_deref(), Some("daily"));
        assert_eq!(rule("Rappelle-moi chaque mardi d'aller au sport").as_deref(), Some("weekly"));
        assert_eq!(rule("Rappelle-moi tous les mois de payer le loyer").as_deref(), Some("monthly"));
        assert_eq!(rule("Rappelle-moi en semaine à 8h de pointer").as_deref(), Some("weekdays"));
    }

    #[test]
    fn a_plain_dictation_stays_a_note() {
        let said = "Réunion produit : on garde 2 heures pour la démo, Paul doit me rappeler";
        let note = interpret_voice("Idée pour le site, mettre la recherche en haut.", monday());
        assert!(!note.is_reminder);
        assert_eq!(note.text, "Idée pour le site, mettre la recherche en haut.");
        assert_eq!(note.remind_at, None);
        let meeting = interpret_voice(said, monday());
        assert!(!meeting.is_reminder && meeting.remind_at.is_none());
        let dated = interpret_voice("Réunion avec Paul demain à 14h", monday());
        assert!(!dated.is_reminder && dated.remind_at.is_some());
    }

    #[test]
    fn this_evening_is_never_in_the_past() {
        let night = Local.with_ymd_and_hms(2026, 12, 21, 21, 0, 0).unwrap();
        let intent = interpret_voice("Rappelle-moi ce soir de fermer le garage", night);
        assert_eq!(intent.remind_at, Some((night + Duration::hours(1)).timestamp_millis()));
        assert!(intent.time_guessed);
    }

    #[test]
    fn transcript_survives_recognizer_restarts() {
        let mut on_device = Transcript::default();
        on_device.update("Bonjour", false);
        assert_eq!(on_device.update("Bonjour Paul", true), "Bonjour Paul");
        assert_eq!(on_device.update("", false), "Bonjour Paul");
        assert_eq!(on_device.update("On se voit", false), "Bonjour Paul On se voit");
        assert_eq!(on_device.update("On se voit demain", true), "Bonjour Paul On se voit demain");

        let mut server = Transcript::default();
        server.update("Bonjour Paul", true);
        assert_eq!(server.update("Bonjour Paul on se voit", true), "Bonjour Paul on se voit");
    }

    #[test]
    fn routes_hands_free_speech() {
        use SpokenCommand::*;
        let route = |said: &str| route_speech(said, false, false, monday());
        let note = |said: &str, text: &str| assert_eq!(route(said), Note(text.into()), "{said}");
        let question = |said: &str| assert_eq!(route(said), Question(said.into()), "{said}");
        let reminder = |said: &str| assert_eq!(route(said), Reminder(said.into()), "{said}");

        note("Note que Paul préfère le mardi.", "Paul préfère le mardi");
        note("Prends une note : acheter du pain", "Acheter du pain");
        note("Alors, note qu'il faut refaire la page d'accueil", "Refaire la page d'accueil");
        note("Idée pour le site, mettre la recherche en haut.", "Idée pour le site, mettre la recherche en haut.");
        note("Note de frais à envoyer lundi.", "Note de frais à envoyer lundi.");
        assert_eq!(route("Prends une note."), StartNote);
        assert_eq!(route("Nouvelle note"), StartNote);

        question("Qu'est-ce que j'ai noté sur le budget ?");
        question("Résume mes notes sur le projet Atlas.");
        question("Quels sont mes rappels de demain");
        question("Paul a répondu ?");
        question("Rappelle-moi ce que j'ai écrit sur Paul.");
        question("Peux-tu me rappeler comment lancer le serveur ?");
        reminder("Rappelle-moi demain à 9h d'appeler Paul.");
        reminder("Est-ce que tu peux me rappeler dans 2 heures de relancer Julie ?");
        reminder("Rappelle-moi d'acheter du pain");

        question("Ajoute du lait à ma liste de courses.");
        question("Renomme la note budget en budget 2027.");
        note("Ajoute une note : appeler Julie", "Appeler Julie");

        assert_eq!(route("Stop."), Stop);
        assert_eq!(route("Merci, c'est tout."), Stop);
        assert_eq!(route("Annule ça !"), Cancel);
        assert_eq!(route("Oui, vas-y."), Note("Oui, vas-y.".into()));
    }

    #[test]
    fn a_proposal_is_only_applied_on_a_clear_yes() {
        use SpokenCommand::*;
        let route = |said: &str| route_speech(said, false, true, monday());
        for said in ["Oui.", "Oui, vas-y !", "Ok, merci.", "C'est bon.", "Je valide.", "Oui oui, d'accord."] {
            assert_eq!(route(said), Accept, "{said}");
        }
        for said in ["Non.", "Non merci.", "Annule.", "Non, laisse tomber.", "Pas maintenant."] {
            assert_eq!(route(said), Refuse, "{said}");
        }
        for said in ["Oui mais mets plutôt lundi.", "C'est pas bon.", "Bon.", "Non, dans l'autre note.", "Plutôt mardi."] {
            assert_eq!(route(said), Question(said.into()), "{said}");
        }
        assert_eq!(route("Stop."), Stop);
        assert_eq!(route("Note que Paul est d'accord."), Note("Paul est d'accord".into()));
    }

    #[test]
    fn a_dictated_note_keeps_everything_until_closed() {
        use SpokenCommand::*;
        let route = |said: &str| route_speech(said, true, false, monday());
        for said in ["Pourquoi changer de fournisseur ?", "Rappelle-moi le contexte.", "Le projet est terminé."] {
            assert_eq!(route(said), Note(said.into()));
        }
        assert_eq!(route("Terminé."), EndNote(String::new()));
        assert_eq!(route("On valide lundi, fin de la note."), EndNote("On valide lundi".into()));
        assert_eq!(route("Annule la note."), Cancel);
    }
}
