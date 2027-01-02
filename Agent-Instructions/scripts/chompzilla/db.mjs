// chompzilla db: reads a SQLite database here or on the server. Part of ../chompzilla.mjs.

import { spawn } from "node:child_process";
import path from "node:path";
import { UsageError } from "./args.mjs";
import { readOnServer } from "./db-server.mjs";
import { maskSecrets } from "./mask.mjs";
import { chooseServer, expandPath, firstBytes } from "./settings.mjs";
import { plainText } from "./shorten.mjs";
import { aliases, checkSql } from "./sql.mjs";
import { formatRows, formatTables } from "./table.mjs";

const COLUMNS = `(SELECT group_concat(name || CASE type WHEN '' THEN '' ELSE ' ' || type END || CASE WHEN pk THEN ' PK' ELSE '' END, ', ') FROM pragma_table_info({text}))`;
// Counting stops after 100,000 rows. From there on, the first and the last row number tell how many there can be.
const TABLE = `SELECT {text}, 'table', n, CASE WHEN n > 100000 THEN {most} END, ${COLUMNS} FROM (SELECT count(*) AS n FROM (SELECT 1 FROM {name} LIMIT 100001))`;
const MOST = "(SELECT max(rowid) FROM {name}) - (SELECT min(rowid) FROM {name}) + 1";
const VIEW = `SELECT {text}, 'view', NULL, NULL, ${COLUMNS}`;
const text = (sql) => `'${sql.replace(/'/g, "''")}'`;

/** Gives the name and type of each table, and a query for the rest. The helper tables of a search index are left out. */
const TABLES = `SELECT name, type, replace(replace(replace(CASE type WHEN 'view' THEN ${text(VIEW)} ELSE ${text(TABLE)} END,
  '{most}', CASE WHEN sql LIKE '%WITHOUT%ROWID%' OR sql LIKE 'CREATE VIRTUAL%' THEN 'NULL' ELSE ${text(MOST)} END),
  '{name}', '"' || replace(name, '"', '""') || '"'), '{text}', quote(name)) AS query
FROM sqlite_master AS t WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite~_%' ESCAPE '~' AND NOT EXISTS (
  SELECT 1 FROM sqlite_master AS v WHERE v.sql LIKE 'CREATE VIRTUAL%' AND substr(t.name, 1, length(v.name)) = v.name
  AND substr(t.name, length(v.name) + 1) IN ('_data', '_idx', '_content', '_docsize', '_config', '_segments', '_segdir', '_stat', '_node', '_parent', '_rowid'))
ORDER BY name`;

function readHere(file, request, seconds) {
  const header = firstBytes(file, 20);
  if (!header) throw new UsageError(`There is no file ${file}, or it cannot be read.`);
  // Without a -wal file, no program has the database open. Read as immutable, none is left behind.
  const wal = header[18] === 2 && header[19] === 2;
  const local = /^(?:[a-z]:|\/(?!\/))/i.test(file);
  const address = `file:///${file.replace(/\\/g, "/").replace(/^\//, "").split("/").map((p, i) => (i ? encodeURIComponent(p) : p)).join("/")}?mode=ro&immutable=1`;
  const input = JSON.stringify({ ...request, file: wal && local && !firstBytes(`${file}-wal`) ? address : file });

  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [path.join(import.meta.dirname, "db-reader.mjs")], { stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
    const decoder = new TextDecoder();
    let out = "";
    let errors = "";
    const timer = setTimeout(() => {
      child.kill();
      resolve({ late: true });
    }, seconds * 1000);
    child.stdout.on("data", (data) => (out += decoder.decode(data, { stream: true })));
    child.stderr.on("data", (data) => (errors += data));
    child.on("error", reject);
    child.on("close", () => {
      clearTimeout(timer);
      try {
        resolve(JSON.parse(out));
      } catch {
        reject(new Error(`The database could not be read. ${errors.trim().split("\n").pop()}`.trim()));
      }
    });
    child.stdin.end(input);
  });
}

function explain(error) {
  if (/not a database/i.test(error)) return "This file is not a SQLite database, or it is encrypted.";
  if (/database (?:table )?is locked/i.test(error)) return "Another program is writing to the database and locks it. Try again.";
  return /no such (?:table|column)/i.test(error) ? `${error}. Without SQL, chompzilla db lists the tables and columns.` : error;
}

export async function db(opts, { connect, home }) {
  const [target, sql = ""] = opts.values;
  const listing = !sql.trim();
  if (!listing) checkSql(sql);
  const request = listing ? { sql: TABLES, each: true, limit: 500, cut: 0 } : { sql, each: false, limit: opts.limit, cut: opts.full ? 0 : 4000 };

  let clean = (t) => maskSecrets(plainText(t));
  let result;
  if (target.startsWith("server:")) {
    const file = target.slice("server:".length);
    if (!file) throw new UsageError("Which file? For example: server:/var/lib/app/app.db");
    const server = chooseServer(opts.project, home);
    ({ result, clean } = await readOnServer(server, file, request, { seconds: opts.timeout, full: opts.full, connect }));
  } else result = await readHere(expandPath(target, process.cwd(), home), request, opts.timeout);

  if (result.late) {
    console.error(`Stopped after ${opts.timeout} seconds. Ask for less, for example with WHERE, or allow more with --timeout <seconds>.`);
    return 3;
  }
  if (result.error) throw new Error(clean(explain(result.error)));
  console.log(listing ? formatTables(result.rows, { full: opts.full, clean }) : formatRows(result, { full: opts.full, clean, sources: aliases(sql) }));
  if (result.more) console.log(listing ? "There are more tables." : `There are more rows: --limit ${opts.limit * 10} shows more, and count(*) counts them.`);
  if (result.unread) console.log(`${result.unread} more could not be read.`);
  return 0;
}
