import React from "react";
import { createRoot } from "react-dom/client";
import { Excalidraw, exportToBlob, exportToSvg } from "@excalidraw/excalidraw";
import "@excalidraw/excalidraw/index.css";

export function mount(element, { initialData, theme, onChange }) {
  const root = createRoot(element);
  let api = null;
  root.render(
    React.createElement(Excalidraw, {
      initialData,
      theme,
      langCode: "fr-FR",
      onChange: (elements, appState, files) => onChange?.({ elements, appState, files }),
      excalidrawAPI: (value) => {
        api = value;
      },
      UIOptions: { canvasActions: { loadScene: false, saveToActiveFile: false, export: false, saveAsImage: false } },
    }),
  );
  return {
    api: () => api,
    unmount: () => root.unmount(),
  };
}

export { exportToBlob, exportToSvg };
