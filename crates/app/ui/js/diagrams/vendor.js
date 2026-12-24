import { el } from "../core/dom.js";

const vendorScripts = new Map();

export function loadScript(src, name, ready) {
  if (!vendorScripts.has(src)) {
    const loading = new Promise((resolve, reject) => {
      const script = el("script", { src });
      script.onload = () => {
        ready?.();
        resolve();
      };
      script.onerror = () => {
        vendorScripts.delete(src);
        reject(new Error(`${name} n'a pas pu être chargé.`));
      };
      document.head.append(script);
    });
    vendorScripts.set(src, loading);
  }
  return vendorScripts.get(src);
}
