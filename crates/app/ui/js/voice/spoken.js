import { addDays } from "../core/dates.js";

const TITLE_MAX = 60;

export function tomorrowMorning() {
  const day = addDays(new Date(), 1);
  day.setHours(9, 0, 0, 0);
  return day;
}

export function splitTitle(value) {
  const sentence = value.split(/(?<=[.!?])\s|\n/)[0];
  if (sentence.length <= TITLE_MAX) {
    return { title: sentence.replace(/[.\s]+$/, ""), body: value.slice(sentence.length).trim() };
  }
  return { title: `${sentence.slice(0, TITLE_MAX).replace(/\s+\S*$/, "")}...`, body: value };
}
