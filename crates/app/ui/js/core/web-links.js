// Markdown links and images are matched whole, so that their address is not found again on its own.
const WEB_LINK =
  /(!?)\[([^\[\]\n]*)\]\((https?:\/\/(?:[^\s()]|\([^\s()]*\))+)(?:\s+"[^"\n]*")?\)|<(https?:\/\/[^\s<>]+)>|https?:\/\/[^\s<>"`|]+/gi;
const TRAILING = /[.,;:!?'’»*~\]]$/;

function trimAddress(text) {
  let url = text;
  while (TRAILING.test(url) || (url.endsWith(")") && url.split(")").length > url.split("(").length)) url = url.slice(0, -1);
  return url;
}

export function findWebLinks(text) {
  const links = [];
  for (const match of text.matchAll(WEB_LINK)) {
    const [whole, image, label, target, bracketed] = match;
    if (image || label?.startsWith("@")) continue;
    const url = target ?? bracketed ?? trimAddress(whole);
    if (!URL.canParse(url)) continue;
    const length = target || bracketed ? whole.length : url.length;
    links.push({ from: match.index, to: match.index + length, url, label: label?.trim() ?? "" });
  }
  return links;
}
