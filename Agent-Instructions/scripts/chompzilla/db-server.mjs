// Reads a SQLite database on the server, with Python or the sqlite3 program. Part of ../chompzilla.mjs.

import { UsageError } from "./args.mjs";
import { FACT, splitFacts } from "./remote.mjs";
import { quote, runOnServer } from "./server.mjs";
import { cut } from "./shorten.mjs";

/** Does on the server what db-reader.mjs does here, and stops a slow query itself. */
export const PYTHON = `import json, os, pathlib, sqlite3, sys, time
file = sys.argv[1]
request = json.loads(sys.stdin.buffer.read().decode("utf-8"))
end = time.time() + request["seconds"]

def plain(value):
    if isinstance(value, bytes):
        return {"blob": len(value)}
    if isinstance(value, int) and abs(value) >= 2 ** 53:
        return {"int": str(value)}
    if isinstance(value, float) and value - value != 0:
        return str(value)
    if isinstance(value, str) and 0 < request["cut"] < len(value):
        return {"text": value[:request["cut"]], "more": len(value) - request["cut"]}
    return value

def read(query, most):
    cursor = db.execute(query)
    rows = cursor.fetchmany(most + 1)
    return {"columns": [c[0] for c in cursor.description or []], "rows": [[plain(v) for v in row] for row in rows[:most]], "more": len(rows) > most}

try:
    with open(file, "rb") as f:
        wal = f.read(20)[18:] == b"\\2\\2"
    # Without a -wal file, no program has the database open. Read as immutable, none is left behind.
    alone = "&immutable=1" if wal and not os.path.exists(file + "-wal") else ""
    db = sqlite3.connect(pathlib.Path(file).as_uri() + "?mode=ro" + alone, uri=True, timeout=5)
    db.text_factory = lambda text: text.decode("utf-8", "replace")
    db.set_progress_handler(lambda: time.time() > end, 10000)
    db.execute("PRAGMA query_only=ON")
    result = read(request["sql"], request["limit"])
    if request["each"]:
        rows = []
        for name, kind, query in result["rows"]:
            try:
                rows += read(query, 1)["rows"]
            except sqlite3.Error as e:
                rows.append([name, kind, None, None, None, str(e)])
        result["rows"] = rows
    db.close()
except Exception as e:
    result = {"late": True} if time.time() > end else {"error": str(e)}
print("\\x1fresult\\t" + json.dumps(result))
`;

/** What the sqlite3 program prints for NULL. */
const NULL = "\x02";

/** The path, the query and everything else from the command line only reach the script through quote(). */
export function dbScript(file, { sql, each, limit, cut: longest, seconds }) {
  const request = JSON.stringify({ sql, each, limit, cut: longest, seconds });
  const explain = /^\s*(?:explain|pragma)\b/i.test(sql);
  const query = each ? `SELECT query || ';' FROM (${sql})` : explain ? sql : `SELECT * FROM (\n${sql.replace(/[;\s]+$/, "")}\n) LIMIT ${limit + 1}`;
  return `
fact() { local IFS=$'\\t'; printf '\\037%s\\n' "$*"; }
file=${quote(file)}
case "$file" in '~/'*) file=$HOME/\${file#'~/'} ;; /*) ;; *) file=$HOME/$file ;; esac
cd /
me=$(id -un)
owner=$(stat -Lc %U -- "$file" 2>/dev/null) || owner=$(sudo -n stat -Lc %U -- "$file" 2>/dev/null) || { fact missing; exit 0; }

# Files that another user, above all root, leaves next to the database can lock the service out
# of it. So unless this user can simply read everything, the owner of the file does it.
as=()
switch=
if [ "$me" = root ]; then
  [ "$owner" = root ] || { switch=1; as=(runuser -u "$owner" --); }
elif [ "$me" != "$owner" ]; then
  [ -r "$file" ] || switch=1
  [ -e "$file-wal" ] && { [ -r "$file-wal" ] && [ -r "$file-shm" ] || switch=1; }
  [ -n "$switch" ] && as=(sudo -n -u "$owner")
fi
if [ -n "$switch" ]; then
  [ "$owner" = root ] && { fact root; exit 0; }
  "\${as[@]}" true 2>/dev/null || { fact denied "$owner"; exit 0; }
fi

if "\${as[@]}" python3 -I -c 'import json, pathlib, sqlite3' 2>/dev/null; then
  printf '%s' ${quote(request)} | limit ${seconds + 5} "\${as[@]}" python3 -I -c ${quote(PYTHON)} "$file"
  exit 0
fi
"\${as[@]}" sqlite3 -version >/dev/null 2>&1 || { fact noprogram; exit 0; }
uri=\${file//%/%25}; uri=\${uri//\\?/%3f}; uri="file:\${uri//#/%23}?mode=ro"
if [ "$("\${as[@]}" head -c 20 -- "$file" | tail -c 2 | od -An -tx1 | tr -d ' ')" = 0202 ] && ! "\${as[@]}" test -e "$file-wal"; then uri="$uri&immutable=1"; fi
read_with() { limit ${seconds} "\${as[@]}" sqlite3 -batch -init /dev/null -readonly -nullvalue $'\\002' "$@"; }
${
  each
    ? `queries=$(read_with -list -noheader "$uri" ${quote(query)}) || { fact error; printf '%s\\n' "$queries"; exit 0; }
fact queries "$(printf '%s\\n' "$queries" | grep -c '^SELECT ')"
fact csv
printf '%s\\n' "$queries" | read_with -csv -noheader "$uri" 2>/dev/null`
    : `fact csv
read_with -csv -header "$uri" ${quote(query)} | head -c ${longest ? 400_000 : 50_000_000}
code=\${PIPESTATUS[0]}
echo
fact code "$code"`
}`;
}

/** Rows of text from the CSV that sqlite3 prints. */
export function parseCsv(text) {
  const rows = [];
  let row = [];
  for (const [, quoted, plain, end] of text.matchAll(/(?:"((?:[^"]|"")*)"|([^,\r\n]*))(,|\r?\n|$)/g)) {
    if (!end && !row.length && !quoted && !plain) break;
    row.push(quoted !== undefined ? quoted.replace(/""/g, '"') : plain === NULL ? null : plain);
    if (end === ",") continue;
    rows.push(row);
    row = [];
  }
  return rows;
}

/** Runs the query on the server. Returns { result, clean }, or throws if the file cannot be read there. */
export async function readOnServer(server, file, request, { seconds, full, connect }) {
  // A little less time than we wait, so that the answer is the reason and not our own limit.
  const limit = Math.max(1, Math.floor(seconds - Math.min(5, seconds / 5)));
  const ran = await runOnServer(server, dbScript(file, { ...request, seconds: limit }), { seconds, full: true, connect });
  const { facts, lines } = splitFacts(ran.part("start").raw);
  const fact = (name) => facts.find((f) => f.values[0] === name)?.values.slice(1);
  const clean = (text) => ran.clean(text, { names: true });
  // "Error: in prepare, no such table: x", and then the statement again with a pointer to the place.
  const message = (from) => {
    const text = clean(lines.slice(from).join("\n")).trim();
    return text.match(/^(?:\w+ )?error:? (?:in prepare, |stepping, |near line \d+: )*(.+)/im)?.[1] || cut(text, 1000);
  };

  if (fact("missing")) throw new UsageError("There is no such file on the server, or your user there may not see it.");
  if (fact("root")) throw new Error("This database belongs to root, and your user may not read it. chompzilla never opens one as root. Copy it to a place your user can read first.");
  if (fact("denied")) throw new Error(`Your user may not read this database, and sudo does not let it act as the owner (${clean(fact("denied")[0])}) without a password.`);
  if (fact("noprogram")) throw new Error("The server has neither Python 3 nor the sqlite3 program. Install one: sudo apt install sqlite3");
  if (ran.late) return { result: { late: true }, clean };
  if (ran.lost) throw new Error("The connection broke off.");
  if (fact("result")) return { result: JSON.parse(fact("result")[0]), clean };

  const csv = facts.find((f) => f.values[0] === "csv");
  const code = Number(fact("code")?.[0] || 0);
  if (code === 124 || code === 137) return { result: { late: true }, clean };
  // 141 is sqlite3 stopped by head, because there was too much to send.
  if (!csv || (code && code !== 141)) return { result: { error: message(csv?.at || 0) || "The database could not be read." }, clean };
  const rows = parseCsv(lines.slice(csv.at).join("\n").trimEnd());
  if (request.each) return { result: { columns: [], rows, more: false, unread: Number(fact("queries")[0]) - rows.length }, clean };
  const [columns = [], ...cells] = rows;
  if (code === 141) cells.pop();
  return { result: { columns, rows: cells.slice(0, request.limit), more: code === 141 || cells.length > request.limit }, clean };
}
