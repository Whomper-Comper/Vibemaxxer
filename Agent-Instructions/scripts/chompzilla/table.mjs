// Shows the result of a database query as short text. Part of ../chompzilla.mjs.
//
// A result is { columns, rows, more }. Cells are null, numbers, text, or one of
// { int } for a number too large for JavaScript, { blob } for a number of bytes and
// { text, more } for the start of a long text.

import { isSecretName, maskCell } from "./mask.mjs";
import { cut, shorten } from "./shorten.mjs";

const ROOM = 3900;

/** In a table of settings, the name of the secret is in another cell of the row. */
const LABEL = /^(?:key|name|setting|option|variable|field|id|k)$/i;
const CONTENT = /^(?:value|val|content|data|v)$/i;

export const thousands = (n) => String(n).replace(/\B(?=(\d{3})+$)/g, ",");

/** The text of every cell, without secrets. `sources` tells what renamed columns stand for. */
function cellTexts({ columns, rows }, clean, sources) {
  const labels = columns.flatMap((c, i) => (LABEL.test(c) ? [i] : []));
  return rows.map((row) => {
    const label = labels.map((i) => row[i]).find((v) => typeof v === "string" && isSecretName(v));
    return row.map((value, i) => {
      if (value === null) return { text: "NULL", more: 0 };
      if (value.blob !== undefined) return { text: `<${thousands(value.blob)} bytes>`, more: 0 };
      const name = columns[i];
      const plain = value.text ?? value;
      const hidden = [name, sources.get(name.toLowerCase()), label && CONTENT.test(name) ? label : null].some((n) => n && maskCell(n, plain) !== plain);
      return hidden ? { text: "***", more: 0 } : { text: clean(String(plain.int ?? plain)), more: value.more || 0 };
    });
  });
}

/** Cuts a text to `width` and says how much is missing. */
function fit({ text, more }, width) {
  const left = more + Math.max(0, text.length - width);
  return left ? `${text.slice(0, width).trimEnd()}… (+${thousands(left)})` : text;
}

const isNumber = (v) => v === null || typeof v === "number" || v.int !== undefined || (typeof v === "string" && /^-?\d+(?:\.\d+)?$/.test(v));

function asTable(result, names, cells, width) {
  const body = cells.map((row) => row.map((cell) => fit(cell, width).replace(/\r?\n/g, "\\n").replace(/\t/g, " ")));
  const numbers = names.map((_, i) => result.rows.every((row) => isNumber(row[i])) && result.rows.some((row) => row[i] !== null));
  const all = [names, ...body];
  const widths = names.map((_, i) => Math.max(...all.map((row) => row[i].length)));
  return all.map((row) => row.map((text, i) => (numbers[i] ? text.padStart(widths[i]) : text.padEnd(widths[i]))).join("  ").trimEnd()).join("\n");
}

const asLines = (names, [row], width) => row.map((cell, i) => `${names[i]}: ${fit(cell, width).replace(/\n/g, "\n  ")}`).join("\n");

/** A table, or "name: value" lines for a single row, with cells as long as there is room for. */
export function formatRows(result, { full = false, clean = (t) => t, sources = new Map() } = {}) {
  const names = result.columns.map((c) => cut(clean(c).replace(/\s+/g, " "), full ? Infinity : 40));
  if (!result.rows.length) return `No rows.${names.length ? ` Columns: ${names.join(", ")}` : ""}`;
  const cells = cellTexts(result, clean, sources);
  const single = cells.length === 1;
  const render = (width) => (single ? asLines(names, cells, width) : asTable(result, names, cells, width));
  if (full) return render(Infinity);
  let text = "";
  for (const width of single ? [3000, 1500, 800, 400, 200] : [200, 120, 80, 60, 40]) {
    text = render(width);
    if (text.length <= ROOM) break;
  }
  return shorten(text, { fold: false, hint: "--full shows everything, or select fewer columns" });
}

/** One line per table: how many rows, and its columns. */
export function formatTables(rows, { full = false, clean = (t) => t } = {}) {
  const lines = rows.map(([name, type, count, most, columns, error]) => {
    if (error) return `${name}: cannot be read (${error})`;
    if (type === "view") return `${name} (view): ${columns}`;
    const size = count <= 100_000 ? thousands(count) : most > count ? `100,000 to ${thousands(most)}` : "over 100,000";
    return `${name} (${size} row${Number(count) === 1 ? "" : "s"}): ${columns}`;
  });
  return lines.length ? shorten(clean(lines.join("\n")), { full, fold: false }) : "The database has no tables.";
}
