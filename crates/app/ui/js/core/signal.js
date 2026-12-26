/** Something that happens in one part of the app, and what the other parts do then. */
export function signal() {
  const listeners = [];
  return {
    on: (listener) => listeners.push(listener),
    emit: (...args) => Promise.all(listeners.map((listener) => listener(...args))),
  };
}
