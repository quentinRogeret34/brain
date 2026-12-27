export const IMAGE = /!\[([^\]\n]+)\]\(([^)\s]+)\)/g;

function lineImages(text, showsImage) {
  const images = [...text.matchAll(IMAGE)];
  const alone = !text.replace(IMAGE, "").trim();
  return alone && images.every(([, , url]) => showsImage(url)) ? images.length : 0;
}

/** The images that follow each other, on one line or several, with only blank lines between them. */
export function findGalleries(doc, showsImage) {
  const galleries = [];
  let inFence = false;
  let run = null;
  const close = () => {
    if (run?.count > 1) galleries.push({ from: run.from, to: run.to });
    run = null;
  };
  for (let n = 1; n <= doc.lines; n++) {
    const line = doc.line(n);
    if (/^\s*```/.test(line.text)) inFence = !inFence;
    else if (!inFence && !line.text.trim()) continue;
    const count = inFence ? 0 : lineImages(line.text, showsImage);
    if (!count) {
      close();
      continue;
    }
    run ??= { from: line.from, count: 0 };
    run.to = line.to;
    run.count += count;
  }
  close();
  return galleries;
}
