/* Touch gestures on the notes of a list. Each one is a shortcut for an action of the "..." menu. */
(() => {
  /** Left to the drawer and to the way back, which start from the edge of the screen. */
  const EDGE = 24;
  const SLOP = 10;
  const ACTION_WIDTH = 88;
  const TRIGGER = 72;
  const FULL_SWIPE = 0.55;
  const HOLD_MS = 450;
  const SLIDE_MS = 180;

  let gesture = null;
  let opened = null;

  const itemOf = (entry) => state.items.find((item) => item.id === entry.dataset.id);

  function move(entry, x, animated) {
    entry.classList.toggle("is-sliding", animated);
    entry.style.transform = x ? `translateX(${x}px)` : "";
  }

  function close(entry) {
    if (opened === entry) opened = null;
    move(entry, 0, true);
    setTimeout(() => {
      if (opened === entry || gesture?.entry === entry) return;
      entry.classList.remove("is-sliding");
      entry.querySelectorAll(".swipe-action").forEach((node) => node.remove());
    }, SLIDE_MS);
  }

  function addActions(entry) {
    if (entry.querySelector(".swipe-action")) return;
    const trash = el("button", { type: "button", class: "swipe-action is-trash", "aria-label": "Mettre à la corbeille" }, icon("trash"));
    trash.addEventListener("click", (event) => {
      event.stopPropagation();
      remove(entry);
    });
    const pin = el("div", { class: "swipe-action is-pin", "aria-hidden": "true" }, icon("pin"));
    entry.append(trash, pin);
  }

  function remove(entry) {
    opened = null;
    move(entry, -entry.offsetWidth, true);
    setTimeout(() => trashNote(entry.dataset.id).catch(() => close(entry)), SLIDE_MS);
  }

  function onStart(event) {
    cancel();
    const entry = event.target.closest(".entry:not(.is-static)");
    if (opened && opened !== entry) close(opened);
    const touch = event.touches[0];
    if (!entry || event.touches.length > 1 || touch.clientX < EDGE || event.target.closest(".swipe-action")) return;
    const item = itemOf(entry);
    if (!item) return;
    gesture = { entry, item, x: touch.clientX, y: touch.clientY, from: opened === entry ? -ACTION_WIDTH : 0, dx: 0, axis: null, held: false };
    if (event.target.closest(".entry-actions") || opened === entry) return;
    gesture.hold = setTimeout(() => {
      gesture.held = true;
      openEntryMenu(entry.querySelector(".entry-title"), item);
    }, HOLD_MS);
  }

  function onMove(event) {
    if (!gesture) return;
    const touch = event.touches[0];
    const dx = touch.clientX - gesture.x;
    const dy = touch.clientY - gesture.y;
    if (gesture.held) return event.preventDefault();
    if (!gesture.axis) {
      if (Math.hypot(dx, dy) < SLOP) return;
      clearTimeout(gesture.hold);
      if (Math.abs(dy) >= Math.abs(dx)) {
        if (gesture.from) close(gesture.entry);
        gesture = null;
        return;
      }
      gesture.axis = "x";
      closeFloating();
      addActions(gesture.entry);
    }
    event.preventDefault();
    const { entry } = gesture;
    gesture.dx = gesture.from + dx;
    // Beyond its trigger the pin has nothing more to reveal, so the row resists.
    const shown = gesture.dx > ACTION_WIDTH ? ACTION_WIDTH + (gesture.dx - ACTION_WIDTH) / 4 : gesture.dx;
    move(entry, shown, false);
    entry.querySelector(".is-trash").classList.toggle("is-armed", gesture.dx < -entry.offsetWidth * FULL_SWIPE);
    entry.querySelector(".is-pin").classList.toggle("is-armed", gesture.dx > TRIGGER);
  }

  function onEnd(event) {
    if (!gesture) return;
    clearTimeout(gesture.hold);
    const { entry, item, dx, axis, from, held } = gesture;
    gesture = null;
    // Otherwise the end of the gesture also counts as a tap, which opens the note.
    if (axis || held || from) event.preventDefault();
    if (held) return;
    if (!axis) {
      if (from) close(entry);
      return;
    }
    if (dx < -entry.offsetWidth * FULL_SWIPE) return remove(entry);
    if (dx < -TRIGGER) {
      opened = entry;
      return move(entry, -ACTION_WIDTH, true);
    }
    close(entry);
    if (dx > TRIGGER) togglePin(item);
  }

  function cancel() {
    if (!gesture) return;
    clearTimeout(gesture.hold);
    if (gesture.axis) close(gesture.entry);
    gesture = null;
  }

  const feed = $("#feed");
  feed.addEventListener("touchstart", onStart, { passive: true });
  feed.addEventListener("touchmove", onMove, { passive: false });
  feed.addEventListener("touchend", onEnd, { passive: false });
  feed.addEventListener("touchcancel", cancel);
})();
