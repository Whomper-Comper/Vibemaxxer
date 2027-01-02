// Reads a SQLite database on this computer. db.mjs starts this as a program of its own, because
// only ending the program stops a query that takes too long. Part of ../chompzilla.mjs.
//
// Standard input: { file, sql, each, limit, cut } as JSON. Standard output: a result for table.mjs
// or { error }. With `each`, the query gives statements, and the result is the rows of them all.

import fs from "node:fs";
import { DatabaseSync } from "node:sqlite";

const { file, sql, each, limit, cut } = JSON.parse(fs.readFileSync(0, "utf8"));

function plain(value) {
  if (typeof value === "bigint") return Number.isSafeInteger(Number(value)) ? Number(value) : { int: String(value) };
  if (value instanceof Uint8Array) return { blob: value.length };
  if (typeof value === "number" && !Number.isFinite(value)) return String(value);
  if (typeof value === "string" && cut && value.length > cut) return { text: value.slice(0, cut), more: value.length - cut };
  return value;
}

function read(db, query, most) {
  const statement = db.prepare(query);
  statement.setReadBigInts(true);
  statement.setReturnArrays(true);
  const rows = [];
  let more = false;
  for (const row of statement.iterate()) {
    more = rows.length === most;
    if (more) break;
    rows.push(row.map(plain));
  }
  return { columns: statement.columns().map((c) => c.name), rows, more };
}

let result;
try {
  const db = new DatabaseSync(file, { readOnly: true, timeout: 5000 });
  result = read(db, sql, limit);
  if (each) {
    result.rows = result.rows.flatMap(([name, type, query]) => {
      try {
        return read(db, query, 1).rows;
      } catch (e) {
        return [[name, type, null, null, null, e.message]];
      }
    });
  }
} catch (e) {
  result = { error: e.message };
}
fs.writeSync(1, JSON.stringify(result));
