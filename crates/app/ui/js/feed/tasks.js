import { call } from "../core/backend.js";
import { $, el, icon } from "../core/dom.js";
import { UNTITLED, state } from "../core/state.js";
import { TASK_LINE, plainText } from "../core/text.js";
import { openNote } from "../note/note.js";
import { refreshReminders } from "../reminders/reminders.js";
import { describeReminderTag, extractReminderTag, stripReminderTags } from "../reminders/tags.js";
import { renderScheduledSection } from "../reminders/views.js";
import { refreshBoards } from "../shell/sidebar.js";
import { renderFeed } from "./feed.js";

export function collectTasks(includeDone) {
  return state.allItems
    .filter((item) => item.body.includes(includeDone ? "[" : "[ ]"))
    .map((item) => ({
      item,
      tasks: item.body
        .split("\n")
        .map((line, index) => ({ match: TASK_LINE.exec(line), index }))
        .filter(({ match }) => match?.[3].trim() && (includeDone || match[2] === " "))
        .map(({ match, index }) => ({ index, done: match[2] !== " ", text: plainText(match[3]) || match[3] })),
    }))
    .filter((group) => group.tasks.length)
    .sort((a, b) => b.item.updated_at - a.item.updated_at);
}

export function renderTasks() {
  const scheduledCount = renderScheduledSection($("#tasks-reminders"));
  const groups = collectTasks($("#show-done").checked);
  const host = $("#tasks-groups") ?? $("#tasks");
  host.replaceChildren(
    ...groups.map(({ item, tasks }) =>
      el(
        "section",
        {},
        el("button", { class: "task-group-title", text: item.title || UNTITLED, onclick: () => openNote(item.id) }),
        ...tasks.map((task) => {
          const box = el("input", { type: "checkbox", "aria-label": task.text });
          box.checked = task.done;
          box.addEventListener("change", () => toggleTaskLine(item, task.index));
          const rawLine = item.body.split("\n")[task.index] || "";
          const tag = extractReminderTag(rawLine);
          const cleanText = tag ? stripReminderTags(task.text) || task.text : task.text;
          const badge = tag
            ? (() => {
                const info = describeReminderTag(tag.inner, task.done);
                return el(
                  "span",
                  { class: `task-reminder-pill is-${info.state}`, title: info.tooltip },
                  icon(info.recurrence ? "repeat" : "bell"),
                  el("span", { text: info.label }),
                );
              })()
            : null;
          return el("label", { class: task.done ? "task-row is-done" : "task-row" }, box, el("span", { class: "task-row-text", text: cleanText }), badge);
        }),
      ),
    ),
  );
  return groups.length + scheduledCount;
}

export async function toggleTaskLine(item, index) {
  const lines = item.body.split("\n");
  const match = TASK_LINE.exec(lines[index]);
  if (!match) return;
  lines[index] = `${match[1]}[${match[2] === " " ? "x" : " "}] ${match[3]}`;
  await call("save_item", { id: item.id, title: item.title, body: lines.join("\n") });
  await refreshBoards();
  await refreshReminders();
  renderFeed();
}
