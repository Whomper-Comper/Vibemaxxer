// Which SQL `chompzilla db` accepts: one statement that only reads. Part of ../chompzilla.mjs.

import { UsageError } from "./args.mjs";

const TOKEN = /(--[^\n]*|\/\*[\s\S]*?(?:\*\/|$)|\s+)|('(?:[^']|'')*'?)|("(?:[^"]|"")*"?|`(?:[^`]|``)*`?|\[[^\]]*\]?)|([\p{L}_][\p{L}\p{N}_$]*)|\d[\w.]*|[\s\S]/gu;

/** PRAGMAs that only report something, and those of them that take a table, an index or a number. */
const REPORTS = /^(?:application_id|auto_vacuum|cache_size|collation_list|compile_options|data_version|database_list|encoding|foreign_keys|freelist_count|function_list|journal_mode|journal_size_limit|max_page_count|mmap_size|module_list|page_count|page_size|pragma_list|schema_version|secure_delete|synchronous|temp_store|user_version|wal_autocheckpoint)$/;
const REPORTS_ON = /^(?:foreign_key_check|foreign_key_list|index_info|index_list|index_xinfo|integrity_check|quick_check|table_info|table_list|table_xinfo)$/;

/** Functions of the sqlite3 program that reach files outside the database. */
const OUTSIDE = /^(?:load_extension|readfile|writefile|edit|fsdir|lsdir|zipfile|fts3_tokenizer)$/;

const ALLOWED = "Only one statement that reads is allowed: SELECT, WITH, EXPLAIN, or a PRAGMA such as table_info(users). Without SQL, chompzilla db lists the tables and columns.";

/** The parts of a statement with their depth in parentheses, without comments. */
function tokenize(sql) {
  const tokens = [];
  let depth = 0;
  for (const [text, skipped, string, quoted, word] of sql.matchAll(TOKEN)) {
    if (skipped) continue;
    if (text === ")") depth--;
    const kind = string ? "string" : quoted || word ? "name" : "other";
    tokens.push({ kind, text: quoted ? quoted.slice(1, -1).replace(/""/g, '"') : text, word: word?.toUpperCase(), depth });
    if (text === "(") depth++;
  }
  return tokens;
}

/** Throws a UsageError unless `sql` is one statement that reads. The database is opened read-only besides. */
export function checkSql(sql) {
  const tokens = tokenize(sql);
  while (tokens.at(-1)?.text === ";") tokens.pop();
  if (tokens.some((t) => t.kind === "other" && t.text === ";")) throw new UsageError(ALLOWED);
  const outside = tokens.find((t, i) => t.kind === "name" && OUTSIDE.test(t.text.toLowerCase()) && tokens[i + 1]?.text === "(");
  if (outside) throw new UsageError(`${outside.text}() is not allowed, because it reaches files outside the database.`);

  let words = tokens.map((t) => t.word);
  const first = words[0];
  if (first === "PRAGMA") {
    const rest = tokens.slice(tokens[2]?.text === "." ? 3 : 1);
    const name = rest[0]?.text.toLowerCase() || "";
    const argument = rest.length === 4 && rest[1].text === "(" && rest[3].text === ")";
    if (!(rest.length === 1 && (REPORTS.test(name) || REPORTS_ON.test(name))) && !(argument && REPORTS_ON.test(name))) throw new UsageError(ALLOWED);
    return;
  }
  // EXPLAIN describes a statement without running it. Only a PRAGMA would take effect.
  if (first === "EXPLAIN") words = words.slice(words[1] === "QUERY" && words[2] === "PLAN" ? 3 : 1);
  let verb = words[0];
  if (verb === "WITH") verb = tokens.slice(-words.length).find((t) => t.depth === 0 && /^(?:SELECT|VALUES|INSERT|REPLACE|UPDATE|DELETE)$/.test(t.word))?.word;
  const allowed = first === "EXPLAIN" ? /^(?:SELECT|VALUES|INSERT|REPLACE|UPDATE|DELETE)$/ : first === "WITH" ? /^(?:SELECT|VALUES)$/ : /^SELECT$/;
  if (!allowed.test(verb)) throw new UsageError(ALLOWED);
}

const END_OF_LIST = /^(?:FROM|WHERE|GROUP|HAVING|ORDER|LIMIT|UNION|INTERSECT|EXCEPT|WINDOW)$/;

/** What the new names in a statement stand for: "SELECT token AS t" gives t → "token". */
export function aliases(sql) {
  const names = new Map();
  const tokens = tokenize(sql);
  for (let i = 0; i < tokens.length; i++) {
    if (tokens[i].word !== "SELECT") continue;
    const { depth } = tokens[i];
    let item = [];
    for (let j = i + 1; j <= tokens.length; j++) {
      const t = tokens[j];
      const ends = !t || t.depth < depth || (t.depth === depth && (END_OF_LIST.test(t.word) || t.text === ";"));
      if (!ends && !(t.depth === depth && t.text === ",")) {
        item.push(t);
        continue;
      }
      const [before, last] = item.slice(-2);
      // "AS" can be left out. After a sign, the last word is part of the expression instead.
      if (last && last.kind !== "other" && (before.kind !== "other" || /^[)\w]/.test(before.text))) {
        const source = item.slice(0, before.word === "AS" ? -2 : -1);
        if (source.length) names.set(last.text.replace(/^'(.*)'$/s, "$1").toLowerCase(), source.map((s) => s.text).join(" "));
      }
      if (ends) break;
      item = [];
    }
  }
  return names;
}
