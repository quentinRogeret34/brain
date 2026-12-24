import { el } from "../../core/dom.js";

export const none = {
  id: "none",
  label: "Désactivée",
  desc: "Local uniquement",
  icon: "lock",

  render: () =>
    el("p", {
      class: "field-hint sync-none-hint",
      text: "Tes notes et rappels restent uniquement sur cet appareil. Choisis un mode ci-dessus pour activer la synchronisation.",
    }),

  collect: () => ({ config: {} }),
};
