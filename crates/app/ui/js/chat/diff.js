export function computeLineDiff(oldText, newText) {
  const a = (oldText || "").replace(/\r\n/g, "\n").split("\n");
  const b = (newText || "").replace(/\r\n/g, "\n").split("\n");
  // Cap matrix size for responsiveness on very long notes
  if (a.length * b.length > 60000) {
    const out = [];
    const maxLen = Math.max(a.length, b.length);
    for (let i = 0; i < maxLen; i += 1) {
      if (a[i] === b[i]) out.push({ kind: "same", text: a[i] });
      else {
        if (i < a.length) out.push({ kind: "del", text: a[i] });
        if (i < b.length) out.push({ kind: "add", text: b[i] });
      }
    }
    return out;
  }

  const m = a.length;
  const n = b.length;
  const dp = Array.from({ length: m + 1 }, () => new Uint16Array(n + 1));
  for (let i = m - 1; i >= 0; i -= 1) {
    for (let j = n - 1; j >= 0; j -= 1) {
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }

  const ops = [];
  let i = 0;
  let j = 0;
  while (i < m && j < n) {
    if (a[i] === b[j]) {
      ops.push({ kind: "same", text: a[i] });
      i += 1;
      j += 1;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      ops.push({ kind: "del", text: a[i] });
      i += 1;
    } else {
      ops.push({ kind: "add", text: b[j] });
      j += 1;
    }
  }
  while (i < m) ops.push({ kind: "del", text: a[i++] });
  while (j < n) ops.push({ kind: "add", text: b[j++] });

  // Keep changed lines + 1 line of context around each change
  const keep = new Set();
  ops.forEach((op, idx) => {
    if (op.kind !== "same") {
      if (idx > 0) keep.add(idx - 1);
      keep.add(idx);
      if (idx + 1 < ops.length) keep.add(idx + 1);
    }
  });

  const compact = [];
  let skipped = false;
  ops.forEach((op, idx) => {
    if (keep.has(idx)) {
      compact.push(op);
      skipped = false;
    } else if (!skipped) {
      compact.push({ kind: "sep", text: "…" });
      skipped = true;
    }
  });
  return compact;
}
