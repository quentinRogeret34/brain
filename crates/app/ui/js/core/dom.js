export const $ = (selector) => document.querySelector(selector);
export const SVG_NS = "http://www.w3.org/2000/svg";

export function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === null || value === false) continue;
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value === true ? "" : value);
  }
  node.append(...children.filter(Boolean));
  return node;
}

export function icon(name) {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", "icon");
  svg.setAttribute("aria-hidden", "true");
  const use = document.createElementNS(SVG_NS, "use");
  use.setAttribute("href", `#i-${name}`);
  svg.append(use);
  return svg;
}

export function autosize(textarea) {
  textarea.style.height = "auto";
  textarea.style.height = `${textarea.scrollHeight}px`;
}

// Icon buttons that destroy something need a second click; native confirm() would block the webview.
export function armable(button, onConfirm) {
  let original = null;
  let timer = null;
  const disarm = () => {
    clearTimeout(timer);
    button.classList.remove("is-armed");
    if (original) button.replaceChildren(...original);
    original = null;
  };
  button.addEventListener("click", async (event) => {
    event.stopPropagation();
    if (original) {
      disarm();
      await onConfirm();
      return;
    }
    original = [...button.childNodes];
    button.classList.add("is-armed");
    button.textContent = "Confirmer";
    timer = setTimeout(disarm, 3000);
  });
  return button;
}
