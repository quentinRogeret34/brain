const routes = {};

/** `main.js` gives the functions that open the pages and panels, so that any part can call them without importing their module. */
export const setRoutes = (functions) => Object.assign(routes, functions);

export const go = (...args) => routes.go(...args);
export const back = (...args) => routes.back(...args);
export const openNote = (...args) => routes.openNote(...args);
export const openDaily = (...args) => routes.openDaily(...args);
export const newNote = (...args) => routes.newNote(...args);
export const openLink = (...args) => routes.openLink(...args);
export const openChat = (...args) => routes.openChat(...args);
export const toggleChat = (...args) => routes.toggleChat(...args);
export const openSettings = (...args) => routes.openSettings(...args);
export const openPalette = (...args) => routes.openPalette(...args);
