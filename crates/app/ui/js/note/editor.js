import { $ } from "../core/dom.js";

let blockVersion = 0;

/** The text of the open note. `editor-setup.js` creates it, so that the modules it calls can use it. */
export let editor = null;

export function createEditor(options) {
  editor = BrainEditor.create($("#body"), { ...options, blockVersion: () => blockVersion });
}

/** Draws the diagrams and drawings of the open note again. */
export function redrawBlocks() {
  blockVersion++;
  editor.refreshBlocks();
}
