// Makes output short enough to read: no colours, repeated lines folded, long text cut.
// Part of ../chompzilla.mjs.

const BUDGET = 4000;
const LONG_LINE = 300;
const LONGEST_BLOCK = 30;

const ESCAPES = /\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b\n]*(?:\x07|\x1b\\)|\x1b[ -/]*[0-~]|(?:#033|\^\[)\[[\d;]*m/g;

/** Plain text: without colours and control characters, and only the final state of a progress bar. */
export function plainText(text) {
  return text
    .replace(ESCAPES, "")
    .replace(/\r+\n/g, "\n")
    .replace(/^.*\r(?=.)/gm, "")
    .replace(/[\x00-\x08\x0b-\x1f\x7f]/g, "");
}

const DATE = "\\d{4}[-/]\\d\\d[-/]\\d\\d|\\d\\d/[A-Z][a-z]{2}/\\d{4}|[A-Z][a-z]{2} [ \\d]\\d";
const TIME = new RegExp(`\\[?(?:(?:${DATE})[T :]{1,2}|(?<!\\d))\\d\\d:\\d\\d:\\d\\d(?:[.,]\\d+)?(?: ?(?:Z|UTC|[+-]\\d\\d:?\\d\\d))?\\]?|\\b1[6-9]\\d{8}(?:\\d{3}|\\.\\d+)?\\b`, "g");
/** What changes every time a service is restarted. */
const RESTART = /(?<=\w)\[\d+\](?=:)|(?<=restart counter is at )\d+|(?<=: Consumed ).*/g;

/** What a line says, apart from when. Indentation counts, so closing brackets stay apart. */
const meaning = (line) => line.replace(TIME, "").replace(RESTART, "");
const clock = (line) => line.match(/(?<!\d)\d\d:\d\d:\d\d(?!\d)/)?.[0];

/** Folds lines, and blocks of up to 30 lines such as a crash report, that repeat right after each other. */
export function foldRepeats(lines) {
  const ids = new Map();
  const keys = lines.map((line) => {
    const key = meaning(line);
    if (!ids.has(key)) ids.set(key, ids.size);
    return ids.get(key);
  });
  const out = [];
  for (let i = 0; i < lines.length; ) {
    let best = { saved: 1 };
    for (let size = 1; size <= LONGEST_BLOCK && i + 2 * size <= lines.length; size++) {
      let same = 0;
      while (i + size + same < lines.length && keys[i + same] === keys[i + size + same]) same++;
      const extra = Math.floor(same / size);
      const saved = extra * size - (size > 1 ? 1 : 0);
      if (saved > best.saved) best = { saved, size, extra };
    }
    if (!best.size) {
      out.push(lines[i++]);
      continue;
    }
    const { size, extra } = best;
    const end = i + size * (extra + 1);
    const last = clock(lines[end - 1]);
    const until = last && last !== clock(lines[i]) ? `, last at ${last}` : "";
    if (size === 1) out.push(lines[i].trim() ? `${lines[i]}  (x${extra + 1}${until})` : "");
    else out.push(...lines.slice(i, i + size), `  (these ${size} lines ${extra} more time${extra > 1 ? "s" : ""}${until})`);
    i = end;
  }
  return out;
}

export function cut(text, max) {
  return text.length > max ? `${text.slice(0, max).trimEnd()}… (+${text.length - max})` : text;
}

/**
 * The short form of `text`: at most about 4,000 characters, from its start or its end.
 * `dropped` is the number of characters that were left out before. `fold: false` keeps repeated
 * lines, where each of them counts.
 */
export function shorten(text, { keep = "start", full = false, fold = true, budget = BUDGET, dropped = 0, hint = "--full shows everything" } = {}) {
  let lines = text.replace(/\n+$/, "").replace(/^(?:[ \t]*\n)+/, "").split("\n");
  const before = lines.length;
  if (!full) {
    if (fold) lines = foldRepeats(lines);
    const length = (l) => l.reduce((sum, line) => sum + line.length + 1, 0);
    if (length(lines) > budget) lines = lines.map((line) => cut(line, Math.max(LONG_LINE, Math.floor(budget / lines.length) - 20)));
    if (length(lines) > budget) {
      const order = keep === "end" ? lines.toReversed() : lines;
      let used = 0;
      const fits = order.findIndex((line) => (used += line.length + 1) > budget);
      const left = lines.length - fits;
      const kept = keep === "end" ? lines.slice(left) : lines.slice(0, fits);
      // A fold note makes no sense without its lines.
      const note = `… ${left}${dropped ? "+" : ""} ${keep === "end" ? "earlier" : "more"} line${left > 1 ? "s" : ""}; ${hint}`;
      return keep === "end" ? [note, ...kept].join("\n") : [...kept, note].join("\n");
    }
  }
  if (dropped) lines.splice(keep === "end" ? 0 : lines.length, 0, `… ${Math.ceil(dropped / 1000)},000 characters left out after line ${before}`);
  return lines.join("\n");
}
