use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike, Weekday};
use serde::{Deserialize, Serialize};

pub const RECURRENCES: &[&str] = &["daily", "weekdays", "weekly", "monthly"];

const DAYS_FR: [&str; 7] = [
    "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
];
const MONTHS_FR: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Reminder {
    pub id: String,
    pub item_id: String,
    #[serde(default)]
    pub item_title: String,
    /// `"inline"` (parsed from `@rappel(...)` in body) or `"note"` (note-level reminder).
    pub source: String,
    pub line_index: Option<i64>,
    pub line_text: String,
    pub raw_tag: Option<String>,
    pub remind_at: i64,
    pub recurrence: Option<String>,
    /// `"pending"` | `"fired"` | `"done"` | `"dismissed"`
    pub status: String,
    pub snoozed_until: Option<i64>,
    pub fired_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncReminder {
    pub id: String,
    pub item_id: String,
    pub remind_at: i64,
    pub recurrence: Option<String>,
    pub status: String,
    pub snoozed_until: Option<i64>,
    pub fired_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DailyRitualConfig {
    pub enabled: bool,
    /// `"HH:MM"` in local time (default `"18:30"`).
    pub time: String,
    #[serde(default)]
    pub weekdays_only: bool,
    #[serde(default)]
    pub last_fired_date: Option<String>,
}

/// A notification to hand to the system ahead of time, for platforms that suspend the app.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledAlert {
    pub at: i64,
    pub kind: AlertKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AlertKind {
    Reminder(Box<Reminder>),
    Ritual,
}

impl Reminder {
    /// Title and body of the notification shown for this reminder.
    pub fn notification_text(&self) -> (String, String) {
        let item_title = self.item_title.trim();
        let title = if item_title.is_empty() {
            "Brain · Rappel".to_string()
        } else {
            format!("Rappel · {item_title}")
        };
        let body = if self.source == "note" {
            format!("Revoir la note « {item_title} »")
        } else {
            self.line_text.clone()
        };
        (title, body)
    }
}

impl Default for DailyRitualConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            time: "18:30".into(),
            weekdays_only: false,
            last_fired_date: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedReminderTag {
    pub line_index: usize,
    pub line_text: String,
    pub raw_tag: String,
    pub remind_at: i64,
    pub recurrence: Option<String>,
    pub is_task: bool,
    pub is_done: bool,
}

pub fn french_daily_title(date: NaiveDate) -> String {
    format!(
        "{} {} {} {}",
        DAYS_FR[date.weekday().num_days_from_monday() as usize],
        date.day(),
        MONTHS_FR[date.month0() as usize],
        date.year()
    )
}

pub fn normalize_recurrence(raw: &str) -> Option<String> {
    let cleaned = raw.trim().to_lowercase();
    let cleaned = cleaned.as_str();
    match cleaned {
        "daily" | "day" | "quotidien" | "quotidienne" | "tous les jours" | "chaque jour"
        | "every day" => Some("daily".into()),
        "weekdays" | "weekday" | "lun-ven" | "jours ouvrés" | "jours ouvres" | "semaine" => {
            Some("weekdays".into())
        }
        "weekly" | "week" | "hebdo" | "hebdomadaire" | "chaque semaine" | "toutes les semaines"
        | "every week" => Some("weekly".into()),
        "monthly" | "month" | "mensuel" | "mensuelle" | "chaque mois" | "tous les mois"
        | "every month" => Some("monthly".into()),
        _ => None,
    }
}

pub(crate) fn local_dt_to_ms(dt: NaiveDateTime) -> Option<i64> {
    let resolved = Local
        .from_local_datetime(&dt)
        .earliest()
        .or_else(|| Local.from_local_datetime(&dt).latest())?;
    Some(resolved.timestamp_millis())
}

pub fn format_canonical_tag(remind_at_ms: i64, recurrence: Option<&str>) -> String {
    let dt = DateTime::from_timestamp_millis(remind_at_ms)
        .map(|u| u.with_timezone(&Local))
        .unwrap_or_else(Local::now);
    let stamp = dt.format("%Y-%m-%d %H:%M");
    match recurrence.and_then(normalize_recurrence) {
        Some(rec) => format!("@rappel({stamp} | {rec})"),
        None => format!("@rappel({stamp})"),
    }
}

/// Parses an ISO or natural French/English reminder expression into `(epoch_ms, recurrence)`.
pub fn parse_reminder_spec(spec: &str, now: DateTime<Local>) -> Option<(i64, Option<String>)> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Split optional `| recurrence` suffix first.
    let (date_part, explicit_rec) = if let Some((left, right)) = trimmed.split_once('|') {
        (left.trim(), normalize_recurrence(right))
    } else {
        (trimmed, None)
    };

    // 1. Canonical ISO: YYYY-MM-DD [HH:MM] or YYYY-MM-DDTHH:MM
    if let Some(ms) = parse_iso_datetime(date_part) {
        return Some((ms, explicit_rec));
    }

    // 2. French slash date: DD/MM[/YYYY] [HH:MM | HHhMM]
    if let Some(ms) = parse_slash_datetime(date_part, now) {
        return Some((ms, explicit_rec));
    }

    // 3. Natural language (French & English).
    parse_natural_datetime(date_part, now, explicit_rec)
}

fn parse_iso_datetime(s: &str) -> Option<i64> {
    let normalized = s.trim().replace('T', " ");
    let mut parts = normalized.split_whitespace();
    let date_str = parts.next()?;
    let time_str = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").ok()?;
    let time = match time_str {
        Some(t) => parse_time_token(t)?,
        None => NaiveTime::from_hms_opt(9, 0, 0)?,
    };
    local_dt_to_ms(date.and_time(time))
}

fn parse_slash_datetime(s: &str, now: DateTime<Local>) -> Option<i64> {
    let mut parts = s.split_whitespace();
    let date_str = parts.next()?;
    let time_str = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let segs: Vec<&str> = date_str.split('/').collect();
    if segs.len() != 2 && segs.len() != 3 {
        return None;
    }
    let day: u32 = segs[0].parse().ok()?;
    let month: u32 = segs[1].parse().ok()?;
    let year: i32 = if segs.len() == 3 {
        let y: i32 = segs[2].parse().ok()?;
        if y < 100 { 2000 + y } else { y }
    } else {
        let candidate = NaiveDate::from_ymd_opt(now.year(), month, day)?;
        if candidate < now.date_naive() {
            now.year() + 1
        } else {
            now.year()
        }
    };
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let time = match time_str {
        Some(t) => parse_time_token(t)?,
        None => NaiveTime::from_hms_opt(9, 0, 0)?,
    };
    local_dt_to_ms(date.and_time(time))
}

fn parse_time_token(raw: &str) -> Option<NaiveTime> {
    let token = raw.trim().to_lowercase();
    let token = token.strip_prefix('à').or_else(|| token.strip_prefix('a')).unwrap_or(&token).trim();
    if let Some((h, m)) = token.split_once(':') {
        let hour: u32 = h.parse().ok()?;
        let min: u32 = m.parse().ok()?;
        return NaiveTime::from_hms_opt(hour, min, 0);
    }
    if let Some((h, m)) = token.split_once('h') {
        let hour: u32 = h.parse().ok()?;
        let min: u32 = if m.is_empty() { 0 } else { m.parse().ok()? };
        return NaiveTime::from_hms_opt(hour, min, 0);
    }
    None
}

fn parse_weekday_token(token: &str) -> Option<Weekday> {
    match token {
        "lundi" | "lun" | "monday" | "mon" => Some(Weekday::Mon),
        "mardi" | "mar" | "tuesday" | "tue" => Some(Weekday::Tue),
        "mercredi" | "mer" | "wednesday" | "wed" => Some(Weekday::Wed),
        "jeudi" | "jeu" | "thursday" | "thu" => Some(Weekday::Thu),
        "vendredi" | "ven" | "friday" | "fri" => Some(Weekday::Fri),
        "samedi" | "sam" | "saturday" | "sat" => Some(Weekday::Sat),
        "dimanche" | "dim" | "sunday" | "sun" => Some(Weekday::Sun),
        _ => None,
    }
}

fn parse_natural_datetime(
    s: &str,
    now: DateTime<Local>,
    explicit_rec: Option<String>,
) -> Option<(i64, Option<String>)> {
    let lower = s.trim().to_lowercase();

    // Relative: "dans 15m", "dans 1h", "dans 2h30", "in 30m"
    if let Some(rest) = lower.strip_prefix("dans ").or_else(|| lower.strip_prefix("in ")) {
        let rest = rest.trim();
        let minutes = parse_relative_minutes(rest)?;
        let target = now + Duration::minutes(minutes);
        return Some((target.timestamp_millis(), explicit_rec));
    }

    // Extract optional trailing/inline time token & keywords.
    let mut rec = explicit_rec;
    let mut rest = lower.as_str();
    for (prefix, rule) in [
        ("tous les jours", "daily"),
        ("chaque jour", "daily"),
        ("every day", "daily"),
        ("quotidien", "daily"),
        ("lun-ven", "weekdays"),
        ("jours ouvrés", "weekdays"),
        ("jours ouvres", "weekdays"),
        ("weekdays", "weekdays"),
        ("chaque semaine", "weekly"),
        ("every week", "weekly"),
        ("chaque mois", "monthly"),
        ("every month", "monthly"),
    ] {
        if let Some(after) = rest.strip_prefix(prefix) {
            rec = rec.or_else(|| Some(rule.into()));
            rest = after.trim();
            break;
        }
    }

    // "chaque lundi 9h" -> weekly on Monday
    if let Some(after) = rest.strip_prefix("chaque ").or_else(|| rest.strip_prefix("every ")) {
        let mut words = after.split_whitespace();
        if let Some(first) = words.next()
            && let Some(wd) = parse_weekday_token(first)
        {
            rec = rec.or_else(|| Some("weekly".into()));
            let time = words
                .find_map(parse_time_token)
                .unwrap_or_else(|| NaiveTime::from_hms_opt(9, 0, 0).unwrap());
            let target_date = next_weekday_date(now.date_naive(), wd);
            return local_dt_to_ms(target_date.and_time(time)).map(|ms| (ms, rec));
        }
    }

    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let parsed_time = tokens.iter().rev().find_map(|t| parse_time_token(t));

    // If a recurrence prefix was matched and only a time (or nothing) remains:
    if rec.is_some()
        && (tokens.is_empty()
            || tokens.iter().all(|t| parse_time_token(t).is_some() || *t == "à" || *t == "a"))
    {
        let time = parsed_time.unwrap_or_else(|| NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let mut date = now.date_naive();
        if let Some(ms) = local_dt_to_ms(date.and_time(time))
            && ms <= now.timestamp_millis()
        {
            date += Duration::days(1);
        }
        if rec.as_deref() == Some("weekdays") {
            while matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
                date += Duration::days(1);
            }
        }
        return local_dt_to_ms(date.and_time(time)).map(|ms| (ms, rec));
    }

    // "ce soir [20h]"
    if rest.starts_with("ce soir") || rest.starts_with("tonight") {
        let time = parsed_time.unwrap_or_else(|| NaiveTime::from_hms_opt(18, 0, 0).unwrap());
        return local_dt_to_ms(now.date_naive().and_time(time)).map(|ms| (ms, rec));
    }

    // "aujourd'hui [14h]" / "auj [14h]" / "today [14h]"
    if rest.starts_with("aujourd'hui")
        || rest.starts_with("aujourdhui")
        || rest.starts_with("auj")
        || rest.starts_with("today")
    {
        let time = parsed_time.unwrap_or_else(|| {
            if rest.contains("soir") {
                NaiveTime::from_hms_opt(18, 0, 0).unwrap()
            } else {
                NaiveTime::from_hms_opt(9, 0, 0).unwrap()
            }
        });
        return local_dt_to_ms(now.date_naive().and_time(time)).map(|ms| (ms, rec));
    }

    // "après-demain [9h]"
    if rest.starts_with("après-demain") || rest.starts_with("apres-demain") {
        let time = parsed_time.unwrap_or_else(|| NaiveTime::from_hms_opt(9, 0, 0).unwrap());
        let date = now.date_naive() + Duration::days(2);
        return local_dt_to_ms(date.and_time(time)).map(|ms| (ms, rec));
    }

    // "demain [matin|midi|soir|9h]" / "tomorrow"
    if rest.starts_with("demain") || rest.starts_with("tomorrow") {
        let time = parsed_time.unwrap_or_else(|| {
            if rest.contains("soir") {
                NaiveTime::from_hms_opt(18, 30, 0).unwrap()
            } else if rest.contains("midi") {
                NaiveTime::from_hms_opt(12, 0, 0).unwrap()
            } else {
                NaiveTime::from_hms_opt(9, 0, 0).unwrap()
            }
        });
        let date = now.date_naive() + Duration::days(1);
        return local_dt_to_ms(date.and_time(time)).map(|ms| (ms, rec));
    }

    // Weekday: "lundi 9h", "lundi prochain", "vendredi soir"
    if let Some(first) = tokens.first()
        && let Some(wd) = parse_weekday_token(first)
    {
        let time = parsed_time.unwrap_or_else(|| {
            if tokens.contains(&"soir") {
                NaiveTime::from_hms_opt(18, 0, 0).unwrap()
            } else {
                NaiveTime::from_hms_opt(9, 0, 0).unwrap()
            }
        });
        let mut date = next_weekday_date(now.date_naive(), wd);
        if date == now.date_naive()
            && let Some(ms) = local_dt_to_ms(date.and_time(time))
            && ms <= now.timestamp_millis()
        {
            date += Duration::days(7);
        }
        return local_dt_to_ms(date.and_time(time)).map(|ms| (ms, rec));
    }

    // Bare time only: "18h30" -> today if still ahead, otherwise tomorrow.
    if tokens.len() == 1
        && let Some(time) = parsed_time
    {
        let mut date = now.date_naive();
        if let Some(ms) = local_dt_to_ms(date.and_time(time))
            && ms <= now.timestamp_millis()
        {
            date += Duration::days(1);
        }
        return local_dt_to_ms(date.and_time(time)).map(|ms| (ms, rec));
    }

    None
}

fn parse_relative_minutes(rest: &str) -> Option<i64> {
    let s = rest.replace(' ', "");
    // e.g. "2h30", "1h", "15m", "15min", "2heures", "30minutes", "2j"
    if let Some((h, m)) = s.split_once('h') {
        let hours: i64 = h.parse().ok()?;
        let mins_part = m
            .trim_end_matches("minutes")
            .trim_end_matches("minute")
            .trim_end_matches("min")
            .trim_end_matches('m')
            .trim_end_matches("eures")
            .trim_end_matches("eure");
        let mins: i64 = if mins_part.is_empty() {
            0
        } else {
            mins_part.parse().ok()?
        };
        return Some(hours * 60 + mins);
    }
    for suffix in ["minutes", "minute", "min", "m"] {
        if let Some(num) = s.strip_suffix(suffix)
            && let Ok(mins) = num.parse::<i64>()
        {
            return Some(mins);
        }
    }
    for suffix in ["jours", "jour", "days", "day", "j", "d"] {
        if let Some(num) = s.strip_suffix(suffix)
            && let Ok(days) = num.parse::<i64>()
        {
            return Some(days * 24 * 60);
        }
    }
    None
}

pub(crate) fn next_weekday_date(from: NaiveDate, target: Weekday) -> NaiveDate {
    let cur = from.weekday().num_days_from_monday() as i64;
    let tgt = target.num_days_from_monday() as i64;
    let mut delta = (tgt - cur).rem_euclid(7);
    if delta == 0 {
        delta = 7;
    }
    from + Duration::days(delta)
}

/// Computes the next occurrence strictly after `max(now_ms, remind_at_ms)` in local time.
pub fn next_occurrence(remind_at_ms: i64, recurrence: &str, now_ms: i64) -> Option<i64> {
    let rule = normalize_recurrence(recurrence)?;
    let base = DateTime::from_timestamp_millis(remind_at_ms)?.with_timezone(&Local);
    let time = base.time();
    let threshold = now_ms.max(remind_at_ms);
    let threshold_dt = DateTime::from_timestamp_millis(threshold)?.with_timezone(&Local);

    let mut date = match rule.as_str() {
        "daily" | "weekdays" => {
            if base.date_naive() < threshold_dt.date_naive() {
                threshold_dt.date_naive() - Duration::days(1)
            } else {
                base.date_naive()
            }
        }
        "weekly" => {
            if base.date_naive() < threshold_dt.date_naive() {
                let days_behind = (threshold_dt.date_naive() - base.date_naive()).num_days();
                let weeks = (days_behind / 7).saturating_sub(1);
                base.date_naive() + Duration::days(weeks * 7)
            } else {
                base.date_naive()
            }
        }
        "monthly" => base.date_naive(),
        _ => return None,
    };

    for _ in 0..500 {
        date = match rule.as_str() {
            "daily" => date + Duration::days(1),
            "weekdays" => {
                let mut d = date + Duration::days(1);
                while matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
                    d += Duration::days(1);
                }
                d
            }
            "weekly" => date + Duration::days(7),
            "monthly" => add_one_month(date),
            _ => return None,
        };
        if let Some(ms) = local_dt_to_ms(date.and_time(time))
            && ms > threshold
        {
            return Some(ms);
        }
    }
    None
}

fn add_one_month(date: NaiveDate) -> NaiveDate {
    let (year, month) = if date.month() == 12 {
        (date.year() + 1, 1)
    } else {
        (date.year(), date.month() + 1)
    };
    let mut day = date.day();
    while day > 28 {
        if let Some(d) = NaiveDate::from_ymd_opt(year, month, day) {
            return d;
        }
        day -= 1;
    }
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(date + Duration::days(30))
}

/// Checks if the daily planning ritual should fire right now.
pub fn is_ritual_due(cfg: &DailyRitualConfig, now: DateTime<Local>) -> bool {
    if !cfg.enabled {
        return false;
    }
    if cfg.weekdays_only && matches!(now.weekday(), Weekday::Sat | Weekday::Sun) {
        return false;
    }
    let today = now.format("%Y-%m-%d").to_string();
    if cfg.last_fired_date.as_deref() == Some(today.as_str()) {
        return false;
    }
    let Some(target) = parse_time_token(&cfg.time) else {
        return false;
    };
    now.time().hour() > target.hour()
        || (now.time().hour() == target.hour() && now.time().minute() >= target.minute())
}

/// Next local times at which the evening ritual should ring, starting after `now`.
pub fn upcoming_rituals(cfg: &DailyRitualConfig, now: DateTime<Local>, count: usize) -> Vec<i64> {
    let Some(time) = parse_time_token(&cfg.time).filter(|_| cfg.enabled) else {
        return Vec::new();
    };
    let today = now.date_naive();
    let fired_today = cfg.last_fired_date.as_deref() == Some(today.format("%Y-%m-%d").to_string().as_str());
    today
        .iter_days()
        .skip(usize::from(fired_today))
        .take(14)
        .filter(|d| !cfg.weekdays_only || !matches!(d.weekday(), Weekday::Sat | Weekday::Sun))
        .filter_map(|d| local_dt_to_ms(d.and_time(time)))
        .filter(|at| *at > now.timestamp_millis())
        .take(count)
        .collect()
}

/// Extracts all `@rappel(...)` / `@remind(...)` / `@reminder(...)` tags from a Markdown body.
pub fn parse_inline_reminders(body: &str) -> Vec<ParsedReminderTag> {
    parse_inline_reminders_at(body, Local::now())
}

pub fn parse_inline_reminders_at(body: &str, now: DateTime<Local>) -> Vec<ParsedReminderTag> {
    let mut out = Vec::new();
    let mut in_fence = false;

    for (line_index, line) in body.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }

        let (is_task, is_done, clean_base) = parse_task_prefix(line);
        let tags = find_tags_in_line(line);
        if tags.is_empty() {
            continue;
        }
        let line_text = strip_reminder_tags(clean_base).trim().to_string();
        for (raw_tag, inner) in tags {
            if let Some((remind_at, recurrence)) = parse_reminder_spec(&inner, now) {
                out.push(ParsedReminderTag {
                    line_index,
                    line_text: line_text.clone(),
                    raw_tag,
                    remind_at,
                    recurrence,
                    is_task,
                    is_done,
                });
            }
        }
    }
    out
}

fn parse_task_prefix(line: &str) -> (bool, bool, &str) {
    let trimmed = line.trim_start();
    for marker in ["- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "* [x] ", "* [X] "] {
        if let Some(rest) = trimmed.strip_prefix(marker) {
            let done = !marker.contains("[ ]");
            return (true, done, rest);
        }
    }
    for prefix in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return (false, false, rest);
        }
    }
    (false, false, trimmed)
}

/// Scans a single line for `@rappel(...)`, `@remind(...)`, `@reminder(...)` outside inline code.
fn find_tags_in_line(line: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_code = false;

    while i < bytes.len() {
        if bytes[i] == b'`' {
            in_code = !in_code;
            i += 1;
            continue;
        }
        if !in_code && bytes[i] == b'@' {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if prev_ok {
                let tail = &line[i + 1..];
                if let Some((keyword_len, after_paren)) = match_reminder_keyword(tail)
                    && let Some(close_rel) = after_paren.find(')')
                {
                    let inner = &after_paren[..close_rel];
                    if !inner.trim().is_empty() {
                        let end = i + 1 + keyword_len + 1 + close_rel + 1;
                        found.push((line[i..end].to_string(), inner.trim().to_string()));
                        i = end;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    found
}

pub(crate) fn match_reminder_keyword(tail: &str) -> Option<(usize, &str)> {
    let lower = tail.to_ascii_lowercase();
    for kw in ["rappel", "reminder", "remind"] {
        if lower.starts_with(kw) && tail.as_bytes().get(kw.len()) == Some(&b'(') {
            return Some((kw.len(), &tail[kw.len() + 1..]));
        }
    }
    None
}

pub fn strip_reminder_tags(text: &str) -> String {
    let tags = find_tags_in_line(text);
    if tags.is_empty() {
        return text.to_string();
    }
    let mut cleaned = text.to_string();
    for (raw, _) in tags {
        cleaned = cleaned.replacen(&raw, "", 1);
    }
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Replaces `old_raw_tag` on `line_index` (or first matching line if shifted) with `new_raw_tag`.
pub fn replace_tag_in_body(
    body: &str,
    line_index: usize,
    old_raw_tag: &str,
    new_raw_tag: &str,
) -> Option<String> {
    let mut lines: Vec<String> = body.split('\n').map(String::from).collect();
    if let Some(line) = lines.get_mut(line_index)
        && line.contains(old_raw_tag)
    {
        *line = line.replacen(old_raw_tag, new_raw_tag, 1);
        return Some(lines.join("\n"));
    }
    for line in &mut lines {
        if line.contains(old_raw_tag) {
            *line = line.replacen(old_raw_tag, new_raw_tag, 1);
            return Some(lines.join("\n"));
        }
    }
    None
}

/// Checks an unchecked Markdown task `- [ ]` at `line_index` into `- [x]`.
pub fn check_task_line_in_body(body: &str, line_index: usize) -> Option<String> {
    let mut lines: Vec<String> = body.split('\n').map(String::from).collect();
    let line = lines.get_mut(line_index)?;
    if let Some(idx) = line.find("[ ]") {
        let prefix = line[..idx].trim();
        if prefix == "-" || prefix == "*" || prefix == "+" {
            line.replace_range(idx..idx + 3, "[x]");
            return Some(lines.join("\n"));
        }
    }
    None
}

/// Collects unchecked `- [ ] ...` task lines from a note body.
pub fn extract_open_tasks(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let (is_task, is_done, _) = parse_task_prefix(line);
        if is_task && !is_done {
            out.push(line.trim().to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed_now() -> DateTime<Local> {
        // Monday 2026-12-21 14:30 local
        let naive = NaiveDate::from_ymd_opt(2026, 12, 21)
            .unwrap()
            .and_hms_opt(14, 30, 0)
            .unwrap();
        Local.from_local_datetime(&naive).earliest().unwrap()
    }

    #[test]
    fn parses_iso_and_recurrence_tags() {
        let now = fixed_now();
        let body = "\
- [ ] Préparer le déploiement @rappel(2026-12-22 09:00)
- [x] Déjà fait @remind(2026-12-21 10:00)
- Rituel du soir @rappel(2026-12-21 18:30 | daily)
`code @rappel(2026-12-25 10:00)`
```
@rappel(2026-12-25 10:00)
```
";
        let parsed = parse_inline_reminders_at(body, now);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].line_index, 0);
        assert_eq!(parsed[0].line_text, "Préparer le déploiement");
        assert!(parsed[0].is_task && !parsed[0].is_done);
        assert_eq!(parsed[0].recurrence, None);

        assert_eq!(parsed[1].line_index, 1);
        assert!(parsed[1].is_task && parsed[1].is_done);

        assert_eq!(parsed[2].line_index, 2);
        assert_eq!(parsed[2].line_text, "Rituel du soir");
        assert_eq!(parsed[2].recurrence.as_deref(), Some("daily"));
    }

    /// `reminders/tags.js` reads the same examples, so that the note shows the date the reminder will have.
    #[test]
    fn understands_the_shared_examples() {
        #[derive(serde::Deserialize)]
        struct Examples {
            now: String,
            understood: Vec<(String, String, Option<String>)>,
            refused: Vec<String>,
        }
        let examples: Examples = serde_json::from_str(include_str!("reminder_examples.json")).unwrap();
        let at = |stamp: &str| {
            let naive = NaiveDateTime::parse_from_str(stamp, "%Y-%m-%d %H:%M").unwrap();
            Local.from_local_datetime(&naive).unwrap()
        };
        let now = at(&examples.now);
        for (spec, stamp, recurrence) in examples.understood {
            let expected = Some((at(&stamp).timestamp_millis(), recurrence));
            assert_eq!(parse_reminder_spec(&spec, now), expected, "{spec}");
        }
        for spec in examples.refused {
            assert_eq!(parse_reminder_spec(&spec, now), None, "{spec}");
        }
    }

    #[test]
    fn parses_natural_french_expressions() {
        let now = fixed_now();
        let (ms_tomorrow, rec) = parse_reminder_spec("demain 9h", now).unwrap();
        let dt = DateTime::from_timestamp_millis(ms_tomorrow)
            .unwrap()
            .with_timezone(&Local);
        assert_eq!(dt.format("%Y-%m-%d %H:%M").to_string(), "2026-12-22 09:00");
        assert_eq!(rec, None);

        let (ms_in, _) = parse_reminder_spec("dans 1h30", now).unwrap();
        let dt_in = DateTime::from_timestamp_millis(ms_in)
            .unwrap()
            .with_timezone(&Local);
        assert_eq!(dt_in.format("%Y-%m-%d %H:%M").to_string(), "2026-12-21 16:00");

        let (ms_daily, rec_daily) = parse_reminder_spec("tous les jours 18h30", now).unwrap();
        let dt_daily = DateTime::from_timestamp_millis(ms_daily)
            .unwrap()
            .with_timezone(&Local);
        assert_eq!(
            dt_daily.format("%Y-%m-%d %H:%M").to_string(),
            "2026-12-21 18:30"
        );
        assert_eq!(rec_daily.as_deref(), Some("daily"));

        let (ms_fri, rec_fri) = parse_reminder_spec("vendredi 14h30", now).unwrap();
        let dt_fri = DateTime::from_timestamp_millis(ms_fri)
            .unwrap()
            .with_timezone(&Local);
        assert_eq!(
            dt_fri.format("%Y-%m-%d %H:%M").to_string(),
            "2026-12-25 14:30"
        );
        assert_eq!(rec_fri, None);
    }

    #[test]
    fn computes_next_occurrence_for_weekdays() {
        // Friday 2026-12-25 09:00 -> next weekday is Monday 2026-12-28 09:00
        let fri = NaiveDate::from_ymd_opt(2026, 12, 25)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        let fri_ms = local_dt_to_ms(fri).unwrap();
        let next = next_occurrence(fri_ms, "weekdays", fri_ms).unwrap();
        let dt = DateTime::from_timestamp_millis(next)
            .unwrap()
            .with_timezone(&Local);
        assert_eq!(dt.format("%Y-%m-%d %H:%M").to_string(), "2026-12-28 09:00");
    }

    #[test]
    fn replaces_tag_and_checks_task_in_body() {
        let body = "- [ ] Call Pierre @rappel(2026-12-21 15:00)\nAutre ligne";
        let updated = replace_tag_in_body(
            body,
            0,
            "@rappel(2026-12-21 15:00)",
            "@rappel(2026-12-22 09:00)",
        )
        .unwrap();
        assert_eq!(
            updated,
            "- [ ] Call Pierre @rappel(2026-12-22 09:00)\nAutre ligne"
        );
        let checked = check_task_line_in_body(&updated, 0).unwrap();
        assert_eq!(
            checked,
            "- [x] Call Pierre @rappel(2026-12-22 09:00)\nAutre ligne"
        );
    }

    #[test]
    fn ritual_due_respects_time_and_last_fired_date() {
        let now = fixed_now(); // 14:30 Monday
        let mut cfg = DailyRitualConfig {
            enabled: true,
            time: "18:30".into(),
            weekdays_only: true,
            last_fired_date: None,
        };
        assert!(!is_ritual_due(&cfg, now));
        cfg.time = "14:00".into();
        assert!(is_ritual_due(&cfg, now));
        cfg.last_fired_date = Some("2026-12-21".into());
        assert!(!is_ritual_due(&cfg, now));
    }
}
