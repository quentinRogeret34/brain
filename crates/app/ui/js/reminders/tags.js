const REMINDER_TAG_RE = /@(?:rappel|remind|reminder)\(([^)\n]+)\)/gi;

const RECURRENCE_LABELS = {
  daily: "Quotidien",
  weekdays: "Lun–Ven",
  weekly: "Hebdo",
  monthly: "Mensuel",
};

const WEEKDAYS_FR = {
  lundi: 1, lun: 1, monday: 1, mon: 1,
  mardi: 2, mar: 2, tuesday: 2, tue: 2,
  mercredi: 3, mer: 3, wednesday: 3, wed: 3,
  jeudi: 4, jeu: 4, thursday: 4, thu: 4,
  vendredi: 5, ven: 5, friday: 5, fri: 5,
  samedi: 6, sam: 6, saturday: 6, sat: 6,
  dimanche: 0, dim: 0, sunday: 0, sun: 0,
};

const pad = (n) => String(n).padStart(2, "0");

export function localDateKey(d = new Date()) {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function localTimeStr(d) {
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function formatCanonicalTag(ms, recurrence = null) {
  const d = new Date(ms);
  const stamp = `${localDateKey(d)} ${localTimeStr(d)}`;
  return recurrence ? `@rappel(${stamp} | ${recurrence})` : `@rappel(${stamp})`;
}

function normalizeRecurrence(raw) {
  if (!raw) return null;
  const c = raw.trim().toLowerCase();
  if (["daily", "day", "quotidien", "quotidienne", "tous les jours", "chaque jour", "every day"].includes(c)) return "daily";
  if (["weekdays", "weekday", "lun-ven", "jours ouvrés", "jours ouvres", "semaine"].includes(c)) return "weekdays";
  if (["weekly", "week", "hebdo", "hebdomadaire", "chaque semaine", "toutes les semaines", "every week"].includes(c)) return "weekly";
  if (["monthly", "month", "mensuel", "mensuelle", "chaque mois", "tous les mois", "every month"].includes(c)) return "monthly";
  return null;
}

function parseTimeToken(raw) {
  if (!raw) return null;
  const t = raw.trim().toLowerCase().replace(/^[àa]\s*/, "");
  let m = /^(\d{1,2}):(\d{1,2})$/.exec(t);
  if (m) {
    const h = Number(m[1]), min = Number(m[2]);
    if (h >= 0 && h <= 23 && min >= 0 && min <= 59) return [h, min];
  }
  m = /^(\d{1,2})h(\d{1,2})?$/.exec(t);
  if (m) {
    const h = Number(m[1]), min = m[2] ? Number(m[2]) : 0;
    if (h >= 0 && h <= 23 && min >= 0 && min <= 59) return [h, min];
  }
  return null;
}

/** `Date` turns February 31 into March 3, where the Rust parser refuses it. */
function dayAt(year, month, day, [hours, minutes]) {
  const d = new Date(year, month - 1, day, hours, minutes);
  return d.getMonth() === month - 1 && d.getDate() === day ? d : null;
}

function nextWeekday(fromDate, targetJsDay) {
  const d = new Date(fromDate.getFullYear(), fromDate.getMonth(), fromDate.getDate());
  let delta = (targetJsDay - d.getDay() + 7) % 7;
  if (delta === 0) delta = 7;
  d.setDate(d.getDate() + delta);
  return d;
}

/** Mirrors brain_core::reminders::parse_reminder_spec: both are tested on core/src/reminder_examples.json. */
export function parseSpec(spec, now = new Date()) {
  const trimmed = (spec || "").trim();
  if (!trimmed) return null;

  let datePart = trimmed;
  let recurrence = null;
  if (trimmed.includes("|")) {
    const [left, right] = trimmed.split("|");
    datePart = left.trim();
    recurrence = normalizeRecurrence(right);
  }

  // 1. ISO YYYY-MM-DD [HH:MM | HHhMM]
  let m = /^(\d{4})-(\d{1,2})-(\d{1,2})(?:[T\s]+(\S+))?$/.exec(datePart);
  if (m) {
    const time = m[4] ? parseTimeToken(m[4]) : [9, 0];
    if (!time) return null;
    const d = dayAt(Number(m[1]), Number(m[2]), Number(m[3]), time);
    return d && { remindAt: d.getTime(), recurrence };
  }

  // 2. DD/MM[/YYYY] [HH:MM]
  m = /^(\d{1,2})\/(\d{1,2})(?:\/(\d{2,4}))?(?:\s+(\S+))?$/.exec(datePart);
  if (m) {
    const day = Number(m[1]), month = Number(m[2]);
    let year = m[3] ? Number(m[3]) : now.getFullYear();
    if (year < 100) year += 2000;
    const time = m[4] ? parseTimeToken(m[4]) : [9, 0];
    if (!time) return null;
    if (!m[3] && new Date(year, month - 1, day) < new Date(now.getFullYear(), now.getMonth(), now.getDate())) year += 1;
    const d = dayAt(year, month, day, time);
    return d && { remindAt: d.getTime(), recurrence };
  }

  // 3. Natural language
  const lower = datePart.toLowerCase();

  // Relative: "dans 15m", "dans 1h30", "dans 2 heures", "in 2h"
  m = /^(?:dans|in)\s+(.+)$/.exec(lower);
  if (m) {
    const compact = m[1].replace(/\s+/g, "");
    let mins = null;
    const hm = /^(\d+)h(?:eures?|(\d+)?(?:min|m|minutes?)?)$/.exec(compact);
    if (hm) mins = Number(hm[1]) * 60 + (hm[2] ? Number(hm[2]) : 0);
    const mm = /^(\d+)(?:minutes?|min|m)$/.exec(compact);
    if (mm) mins = Number(mm[1]);
    const dm = /^(\d+)(?:jours?|days?|j|d)$/.exec(compact);
    if (dm) mins = Number(dm[1]) * 1440;
    return mins === null ? null : { remindAt: now.getTime() + mins * 60_000, recurrence };
  }

  let rest = lower;
  for (const [prefix, rule] of [
    ["tous les jours", "daily"],
    ["chaque jour", "daily"],
    ["every day", "daily"],
    ["quotidien", "daily"],
    ["lun-ven", "weekdays"],
    ["jours ouvrés", "weekdays"],
    ["jours ouvres", "weekdays"],
    ["weekdays", "weekdays"],
    ["chaque semaine", "weekly"],
    ["every week", "weekly"],
    ["chaque mois", "monthly"],
    ["every month", "monthly"],
  ]) {
    if (rest.startsWith(prefix)) {
      recurrence = recurrence || rule;
      rest = rest.slice(prefix.length).trim();
      break;
    }
  }

  // "chaque lundi 9h"
  m = /^(?:chaque|every)\s+(\S+)(.*)$/.exec(rest);
  if (m && WEEKDAYS_FR[m[1]] !== undefined) {
    recurrence = recurrence || "weekly";
    const tokens = m[2].trim().split(/\s+/).filter(Boolean);
    const time = tokens.map(parseTimeToken).find(Boolean) || [9, 0];
    const d = nextWeekday(now, WEEKDAYS_FR[m[1]]);
    d.setHours(time[0], time[1], 0, 0);
    return { remindAt: d.getTime(), recurrence };
  }

  const tokens = rest.split(/\s+/).filter(Boolean);
  const parsedTime = [...tokens].reverse().map(parseTimeToken).find(Boolean);

  if (recurrence && (!tokens.length || tokens.every((t) => parseTimeToken(t) || t === "à" || t === "a"))) {
    const time = parsedTime || [9, 0];
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), time[0], time[1], 0, 0);
    if (d.getTime() <= now.getTime()) d.setDate(d.getDate() + 1);
    if (recurrence === "weekdays") {
      while (d.getDay() === 0 || d.getDay() === 6) d.setDate(d.getDate() + 1);
    }
    return { remindAt: d.getTime(), recurrence };
  }

  if (rest.startsWith("ce soir") || rest.startsWith("tonight")) {
    const time = parsedTime || [18, 0];
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), time[0], time[1], 0, 0);
    return { remindAt: d.getTime(), recurrence };
  }

  if (/^(?:auj|today)/.test(rest)) {
    const time = parsedTime || (rest.includes("soir") ? [18, 0] : [9, 0]);
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), time[0], time[1], 0, 0);
    return { remindAt: d.getTime(), recurrence };
  }

  if (/^(?:après-demain|apres-demain)/.test(rest)) {
    const time = parsedTime || [9, 0];
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 2, time[0], time[1], 0, 0);
    return { remindAt: d.getTime(), recurrence };
  }

  if (/^(?:demain|tomorrow)/.test(rest)) {
    const time = parsedTime || (rest.includes("soir") ? [18, 30] : rest.includes("midi") ? [12, 0] : [9, 0]);
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, time[0], time[1], 0, 0);
    return { remindAt: d.getTime(), recurrence };
  }

  if (tokens.length && WEEKDAYS_FR[tokens[0]] !== undefined) {
    const time = parsedTime || (tokens.includes("soir") ? [18, 0] : [9, 0]);
    const d = nextWeekday(now, WEEKDAYS_FR[tokens[0]]);
    d.setHours(time[0], time[1], 0, 0);
    return { remindAt: d.getTime(), recurrence };
  }

  if (tokens.length === 1 && parsedTime) {
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), parsedTime[0], parsedTime[1], 0, 0);
    if (d.getTime() <= now.getTime()) d.setDate(d.getDate() + 1);
    return { remindAt: d.getTime(), recurrence };
  }

  return null;
}

export function presetTimestamps(now = new Date()) {
  const in15m = now.getTime() + 15 * 60_000;
  const in1h = now.getTime() + 60 * 60_000;

  const tonight = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 18, 0, 0, 0);
  if (tonight.getTime() <= now.getTime()) tonight.setHours(20, 0, 0, 0);
  if (tonight.getTime() <= now.getTime()) tonight.setDate(tonight.getDate() + 1);

  const tomorrowMorning = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 9, 0, 0, 0);
  const tomorrowEvening = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 18, 30, 0, 0);
  const nextMon = nextWeekday(now, 1);
  nextMon.setHours(9, 0, 0, 0);

  const dailyEvening = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 18, 30, 0, 0);
  if (dailyEvening.getTime() <= now.getTime()) dailyEvening.setDate(dailyEvening.getDate() + 1);

  return {
    in15m,
    in1h,
    tonight: tonight.getTime(),
    tomorrowMorning: tomorrowMorning.getTime(),
    tomorrowEvening: tomorrowEvening.getTime(),
    nextMon: nextMon.getTime(),
    dailyEvening: dailyEvening.getTime(),
  };
}

export function formatReminderLabel(ms, recurrence = null, done = false) {
  const now = new Date();
  const d = new Date(ms);
  const todayKey = localDateKey(now);
  const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  const tomorrowKey = localDateKey(tomorrow);
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  const yesterdayKey = localDateKey(yesterday);
  const targetKey = localDateKey(d);
  const hm = localTimeStr(d);
  const overdue = !done && ms <= now.getTime();

  let dayPart;
  if (targetKey === todayKey) dayPart = "Auj.";
  else if (targetKey === tomorrowKey) dayPart = "Demain";
  else if (targetKey === yesterdayKey) dayPart = "Hier";
  else {
    dayPart = new Intl.DateTimeFormat("fr", {
      weekday: "short",
      day: "numeric",
      month: "short",
    })
      .format(d)
      .replace(/\.$/, "");
  }

  const recSuffix = recurrence && RECURRENCE_LABELS[recurrence] ? ` · ${RECURRENCE_LABELS[recurrence]}` : "";
  const state = done ? "done" : overdue ? "overdue" : targetKey === todayKey ? "today" : "upcoming";
  const label = overdue && targetKey === todayKey ? `En retard · ${hm}${recSuffix}` : `${dayPart} · ${hm}${recSuffix}`;
  const full = new Intl.DateTimeFormat("fr", {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  }).format(d);
  return {
    label,
    tooltip: recurrence ? `${full} (${RECURRENCE_LABELS[recurrence] ?? recurrence})` : full,
    state,
    remindAt: ms,
    recurrence,
  };
}

export function describeReminderTag(inner, done = false) {
  const parsed = parseSpec(inner);
  if (!parsed) {
    return { label: inner, tooltip: inner, state: done ? "done" : "upcoming", remindAt: null, recurrence: null };
  }
  return formatReminderLabel(parsed.remindAt, parsed.recurrence, done);
}

export function stripReminderTags(text) {
  return (text || "").replace(REMINDER_TAG_RE, "").replace(/\s{2,}/g, " ").trim();
}

export function extractReminderTag(text) {
  REMINDER_TAG_RE.lastIndex = 0;
  const m = REMINDER_TAG_RE.exec(text || "");
  return m ? { raw: m[0], inner: m[1].trim() } : null;
}

/** Autocomplete options for CodeMirror when typing `@rappel...` or `@remind...`. */
export function completeReminderQuery(raw) {
  const lower = (raw || "").trim().toLowerCase();
  const isPrefix = !lower || "rappel".startsWith(lower) || "remind".startsWith(lower) || "reminder".startsWith(lower);
  const exprMatch = /^(?:rappel|remind|reminder)\s+(.+)$/i.exec(raw || "");
  if (!isPrefix && !exprMatch) return [];

  const presets = presetTimestamps();
  const options = [];

  if (exprMatch) {
    const expr = exprMatch[1].trim();
    const parsed = parseSpec(expr);
    if (parsed) {
      const desc = formatReminderLabel(parsed.remindAt, parsed.recurrence);
      const tag = formatCanonicalTag(parsed.remindAt, parsed.recurrence);
      options.push({
        label: `Rappel · ${desc.label}`,
        detail: tag,
        insert: tag,
      });
    }
  }

  const basePresets = [
    { label: "Rappel · Demain matin", detail: "09:00", insert: formatCanonicalTag(presets.tomorrowMorning) },
    { label: "Rappel · Ce soir", detail: localTimeStr(new Date(presets.tonight)), insert: formatCanonicalTag(presets.tonight) },
    { label: "Rappel · Dans 1 heure", detail: localTimeStr(new Date(presets.in1h)), insert: formatCanonicalTag(presets.in1h) },
    { label: "Rappel · Lundi prochain", detail: "09:00", insert: formatCanonicalTag(presets.nextMon) },
    { label: "Rappel · Tous les jours (18:30)", detail: "Quotidien", insert: formatCanonicalTag(presets.dailyEvening, "daily") },
    { label: "Rappel · Choisir une date…", detail: "@rappel", pick: true },
  ];

  if (!lower) {
    // Bare `@`: keep compact so connector mentions also fit nicely.
    return [basePresets[0], basePresets[2], basePresets[5]];
  }
  return [...options, ...basePresets];
}
