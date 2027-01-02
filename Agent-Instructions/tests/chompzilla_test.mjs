// Tests for scripts/chompzilla.mjs. Nothing here connects to a server: a local bash takes the
// place of ssh, and small scripts take the place of systemctl, docker and the like.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { main } from "../scripts/chompzilla.mjs";
import { parseArgs } from "../scripts/chompzilla/args.mjs";
import { dbScript, parseCsv } from "../scripts/chompzilla/db-server.mjs";
import { compactLines, logsScript, secondsAgo } from "../scripts/chompzilla/logs.mjs";
import { isSecretName, maskSecrets } from "../scripts/chompzilla/mask.mjs";
import { runText } from "../scripts/chompzilla/run.mjs";
import { sshCommand, wrapScript } from "../scripts/chompzilla/server.mjs";
import { expandPath, parseEnv, readServer } from "../scripts/chompzilla/settings.mjs";
import { plainText, shorten } from "../scripts/chompzilla/shorten.mjs";
import { aliases, checkSql } from "../scripts/chompzilla/sql.mjs";
import { STATUS_SCRIPT } from "../scripts/chompzilla/status.mjs";

const windows = process.platform === "win32";
const base = fs.mkdtempSync(path.join(os.tmpdir(), "chompzilla test "));
const home = path.join(base, "home");
const project = path.join(base, "my project");
const stubs = path.join(base, "stubs");
const SERVER = "DEPLOY_HOST=192.0.2.10\nDEPLOY_USER=testuser\n";

const put = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text, { mode: 0o755 });
};
const bash = windows ? path.resolve(spawnSync("git", ["--exec-path"], { encoding: "utf8" }).stdout.trim(), "../../../bin/bash.exe") : "bash";
const posix = (p) => p.replace(/\\/g, "/").replace(/^([a-z]):/i, (_, drive) => `/${drive.toLowerCase()}`);
const installed = (program) => spawnSync(bash, ["-c", `command -v ${program}`], { encoding: "utf8" }).stdout.trim();

/** In place of ssh: bash on this computer, which finds the stand-in programs first. */
const local = (vars = "") => () => ({ program: bash, args: ["-c", `export STUBS="$0" PATH="$0:$PATH" ${vars}; exec bash -s`, posix(stubs)] });

/** Runs chompzilla in this process and returns what it printed and which stand-ins it called. */
async function chomp(argv, connect = local()) {
  const calls = path.join(stubs, "calls");
  fs.writeFileSync(calls, "");
  const { log, error } = console;
  const out = [];
  const err = [];
  console.log = (t) => out.push(t);
  console.error = (t) => err.push(t);
  try {
    const code = await main([...argv, "--project", project], { connect, home });
    return { code, out: out.join("\n"), err: err.join("\n"), calls: fs.readFileSync(calls, "utf8") };
  } finally {
    Object.assign(console, { log, error });
  }
}
const noServer = () => assert.fail("must not connect");

/** What the stand-in programs do. Like real ones, they show less without sudo. */
const STUBS = {
  sudo: `echo "sudo $*" | head -n 1 >> "$STUBS/calls"
[ -n "$NO_SUDO" ] && exit 1
while :; do case "$1" in -n | -H) shift ;; -u) shift 2 ;; *) break ;; esac; done
AS_ROOT=1 exec "$@"`,
  id: `echo "\${ME:-testuser}"`,
  stat: `[ -z "$HIDDEN" ] || [ -n "$AS_ROOT" ] || exit 1
[ -n "$HIDDEN" ] || [ -e "$4" ] || exit 1
echo "\${OWNER:-testuser}"`,
  runuser: `echo "runuser $*" | head -n 1 >> "$STUBS/calls"; shift 3; exec "$@"`,
  systemctl: `block() { printf 'Id=%s\\nActiveState=%s\\nSubState=%s\\nFragmentPath=/etc/systemd/system/x\\nUnitFileState=%s\\nType=%s\\nNRestarts=%s\\nMemoryCurrent=%s\\nActiveEnterTimestampMonotonic=1000000\\n\\n' "$@"; }
case "$*" in
  "--system show -p LoadState"*" app.service") printf 'LoadState=loaded\\nActiveState=active\\nSubState=running\\n' ;;
  *"show -p LoadState"*) printf 'LoadState=not-found\\nActiveState=inactive\\nSubState=dead\\n' ;;
  "--system list-units --state=failed"*) echo '● backup.service loaded failed failed Nightly backup' ;;
  "--system list-units --type=service"*) echo 'app.service loaded active running App' ;;
  "--system show -p Id"*)
    block app.service active running enabled simple 3 125829120
    block crash.service activating auto-restart enabled simple 57 '[not set]'
    block testuser.service inactive dead enabled simple 0 '[not set]'
    block cleanup.service inactive dead enabled oneshot 0 '[not set]' ;;
esac`,
  journalctl: `[ -n "$AS_ROOT" ] || { echo "Hint: You are currently not seeing messages from other users and the system." >&2; exit; }
cat "$STUBS/journal"`,
  docker: `[ -n "$AS_ROOT" ] || { echo "permission denied while trying to connect to the Docker daemon" >&2; exit 1; }
case "$1 $2" in
  "ps -aq") echo aaa ;;
  "ps -a") echo web ;;
  "inspect -f") case "$*" in *RestartCount*) echo 'aaa running 2 always 2027-01-01T01:00:00Z 0 /web' ;; *" web") echo running ;; *) exit 1 ;; esac ;;
  "logs -t") echo '2027-01-01T09:59:59.123Z 2027-01-01 09:59:59,120 - ERROR - no connection, password=hunter2x' ;;
esac`,
  ps: `echo "testuser PM2 v5.3.0: God Daemon (/home/testuser/.pm2)"`,
  pm2: `echo ">>>> In-memory PM2 is out-of-date"
echo '[{"name":"bot","monit":{"memory":94371840},"pm2_env":{"status":"online","restart_time":1,"pm_out_log_path":"'"$STUBS"'/bot-out.log","pm_err_log_path":"'"$STUBS"'/bot error.log"}}]'`,
  node: `exec "${posix(process.execPath)}" "$@"`,
  df: `printf '%s\\n' 'Filesystem 1024-blocks Used Available Capacity Mounted on' '/dev/sda1 50629832 22783424 27846408 46% /' '/dev/sdb1 103081248 98937248 4144000 96% /var/data'`,
};

try {
  for (const [name, text] of Object.entries(STUBS)) put(path.join(stubs, name), `#!/bin/bash\n${text}\n`);
  put(path.join(stubs, "journal"), [1, 2, 3].map((s) => `2027-01-01T10:00:0${s}+0000 myhost app[123]: \x1b[2m2027-01-01T10:00:0${s}.607253Z\x1b[0m \x1b[33m WARN\x1b[0m database is locked\n`).join("") + "2027-01-01T10:00:07+0000 myhost app[130]: Listening on 192.0.2.10:8080\n");
  put(path.join(stubs, "bot-out.log"), "bot is online\n");
  put(path.join(stubs, "bot error.log"), "TypeError: x is not a function\n");
  put(path.join(project, ".env"), SERVER);
  fs.mkdirSync(path.join(project, ".git"));
  fs.mkdirSync(home);

  // 1. Command line. Git Bash passes /c/Users/... on as it is; only the two paths on this computer change.
  {
    const drive = windows ? "C:" : "/c";
    const opts = parseArgs(["db", "/c/Users/testuser/my app/app.db", "SELECT '/c/x'", "--project", "/c/Users/testuser/my app"]);
    assert.equal(opts.project, `${drive}/Users/testuser/my app`);
    assert.deepEqual(opts.values, [`${drive}/Users/testuser/my app/app.db`, "SELECT '/c/x'"]);
    assert.equal(parseArgs(["db", "server:/c/app.db"]).values[0], "server:/c/app.db");
    assert.equal(parseArgs(["logs", "app", "--grep", "/c/api"]).grep, "/c/api");
    assert.equal(parseArgs(["run", "/c/run.sh"]).values[0], "/c/run.sh");
    for (const argv of [["run", "ls", "-la"], ["logs"], ["status", "--lines", "5"], ["logs", "app", "--lines", "0"], ["dance"], ["run", "ls", "--nope"]]) {
      const res = await chomp(argv, noServer);
      assert.equal(res.code, 2, argv.join(" "));
      assert.ok(res.err, argv.join(" "));
    }
    assert.match((await chomp(["--help"], noServer)).out, /chompzilla db <file>/);
  }

  // 2. Settings: the project's own .env, from a folder inside it, else the one of the Vibemaxxer repository
  {
    assert.deepEqual(parseEnv(`A="x # y" # note\nexport B='c d'\nC=e f # note\n# D=1\nE=\n`), { A: "x # y", B: "c d", C: "e f", E: "" });
    const key = path.join(home, ".ssh", "my key");
    put(key, "key");
    for (const value of ["~/.ssh/my key", "%USERPROFILE%\\.ssh\\my key".replace(/\\/g, windows ? "\\" : "/"), "$HOME/.ssh/my key", key]) assert.equal(expandPath(value, project, home), key, value);

    const other = path.join(base, "other");
    const inner = path.join(other, "src", "deep");
    fs.mkdirSync(inner, { recursive: true });
    fs.mkdirSync(path.join(other, ".git"));
    // ANT puts the .env of the folder it starts in into process.env. That can be another project's.
    process.env.DEPLOY_HOST = "198.51.100.7";
    process.env.DEPLOY_USER = "wrong";
    assert.throws(() => readServer(inner, { home }), /No server is described\. Add DEPLOY_HOST.*other/);
    const repo = path.join(base, "repo");
    put(path.join(home, ".vibemaxxer", "source.json"), JSON.stringify({ repo }));
    put(path.join(repo, ".env"), 'SSH_HOST="shared.example.com"\nSSH_USER=testuser\nSSH_PORT=2222\nSSH_KEY_PATH="~/.ssh/my key"\n');
    const shared = readServer(inner, { home });
    assert.deepEqual([shared.host, shared.port, shared.key, shared.shared], ["shared.example.com", "2222", key, true]);
    put(path.join(other, ".env"), "DEPLOY_HOST=app.example.com\nDEPLOY_USER=testuser\n");
    const own = readServer(inner, { home });
    assert.deepEqual([own.host, own.port, own.key, own.shared], ["app.example.com", "22", "", false]);
    const worktree = path.join(base, "worktree");
    put(path.join(worktree, ".git"), `gitdir: ${other.replace(/\\/g, "/")}/.git/worktrees/worktree\n`);
    assert.equal(readServer(worktree, { home }).host, "app.example.com");
    // Values that ssh would take for options are refused, and no message repeats a value.
    for (const line of ["DEPLOY_HOST=-oProxyCommand=evil", "DEPLOY_USER=-evil", "DEPLOY_PORT=evil", "DEPLOY_SSH_KEY_PATH=~/evil"]) {
      put(path.join(other, ".env"), `${SERVER}${line}\n`);
      assert.throws(() => readServer(other, { home }), (e) => e.message.includes(line.split("=")[0]) && !e.message.includes("evil"), line);
    }
    fs.rmSync(path.join(home, ".vibemaxxer"), { recursive: true });
  }

  // 3. Secrets are masked, and harmless text is left alone
  {
    const S = "hunter2value9";
    const lines = [`PASSWORD=${S}`, `DB_PASS=${S} and ${S}`, `"token": "${S}"`, `{\\"token\\":\\"${S}\\"}`, `--password ${S}`, `--token=${S}`, `Authorization: Bearer ${S}`, `api-key=${S}`, `?token=${S}&page=2`, `postgres://app:${S}@db/x`, `User Id=x;Password=${S};Encrypt=true`, `Environment=DISCORD_TOKEN=${S}`, `STRIPE_KEY=${S}`, `Cookie: sid=${S}`, `token: Some("${S}")`, `-----BEGIN ${"PRIVATE"} KEY-----\n${S}\n-----END ${"PRIVATE"} KEY-----`];
    for (const line of lines) assert.ok(!maskSecrets(line).includes(S), line);
    assert.equal(maskSecrets(`?token=${S}&page=2`), "?token=***&page=2");
    for (const [start, rest] of [["gh", "p_"], ["sk", "-proj-"], ["AK", "IA"], ["eyJ", "hbGciOiJIUzI1NiJ9.eyJzdWIi."]]) {
      const token = start + rest + "A1B2".repeat(rest === "IA" ? 4 : 9);
      assert.equal(maskSecrets(`got ${token} here`), "got *** here", start);
    }
    for (const line of ["token expired", "Invalid token: signature does not match", "total_tokens: 1523", "password: ${DB_PASSWORD}", "PWD=/var/www", "GET /tokens 200", "key: value", "tokenizer=fast"]) assert.equal(maskSecrets(line), line);
    for (const [name, secret] of [["password_hash", 1], ["refreshToken", 1], ["API_KEY", 1], ["token_expires_at", 0], ["max_tokens", 0], ["primary_key", 0], ["has_password", 0]]) assert.equal(isSecretName(name), !!secret, name);
  }

  // 4. Short output
  {
    assert.equal(plainText("\x1b[31mred\x1b[0m\r\n10%\r50%\rdone\n"), "red\ndone\n");
    assert.equal(shorten("10:00:01 down\n10:00:02 down\n10:00:09 down\nup"), "10:00:01 down  (x3, last at 10:00:09)\nup");
    const crash = (m) => `12:0${m}:00 start\n12:0${m}:01 crash\n  at main.js:5`;
    assert.match(shorten([0, 1, 2, 3].map(crash).join("\n")), /^12:00:00 start\n12:00:01 crash\n {2}at main\.js:5\n {2}\(these 3 lines 3 more times/);
    const long = Array.from({ length: 2000 }, (_, i) => `line ${i} ${"x".repeat(i % 50)}`).join("\n");
    const start = shorten(long);
    const end = shorten(long, { keep: "end" });
    assert.ok(start.length < 4200 && start.startsWith("line 0") && /… \d+ more lines; --full/.test(start));
    assert.ok(end.length < 4200 && end.endsWith("x") && end.includes("line 1999") && /^… \d+ earlier lines/.test(end));
    assert.ok(shorten("y".repeat(9000)).length < 4200);
    assert.equal(shorten(long, { full: true }), long);
    assert.equal(secondsAgo("2 hours ago"), 7200);
    assert.equal(secondsAgo("2027-01-01 10:00"), null);
    assert.deepEqual(compactLines(["2027-01-01T10:00:00+0000 host app[1]: 2027-01-01 10:00:00 hi"], { today: "2027-01-01", journal: true }), ["10:00:00 hi"]);
  }

  // 5. Only one statement that reads
  {
    for (const sql of ["SELECT 1;", "select ';' as x -- ; done", "WITH a AS (SELECT 1) SELECT * FROM a", "WITH RECURSIVE a(n) AS (VALUES (1)) SELECT n FROM a", "EXPLAIN QUERY PLAN DELETE FROM t", "PRAGMA table_info(users)", "PRAGMA main.journal_mode", "/* DROP */ SELECT \"delete\" FROM t", "SELECT replace(a, 'x', 'y') FROM t"]) assert.doesNotThrow(() => checkSql(sql), sql);
    for (const sql of ["DELETE FROM t", "ATTACH 'x.db' AS x", "SELECT 1; DROP TABLE t", "WITH a AS (SELECT 1) DELETE FROM t", "PRAGMA journal_mode=DELETE", "PRAGMA user_version(5)", "PRAGMA wal_checkpoint", "EXPLAIN PRAGMA journal_mode", "VACUUM INTO 'x'", "SELECT writefile('x', 'y')", 'SELECT "load_extension"(\'x\')', "-- SELECT\nDROP TABLE t", ".tables", ""]) assert.throws(() => checkSql(sql), /allowed/, sql);
    assert.deepEqual([...aliases("SELECT id, u.token AS t, hex(token) h, count(*) FROM users u")], [["t", "u . token"], ["h", "hex ( token )"]]);
    assert.deepEqual(parseCsv('a,b\r\n"x ""y""\nz",\x02\r\n,1\r\n'), [["a", "b"], ['x "y"\nz', null], ["", "1"]]);
  }

  // 6. A database on this computer, in a folder with a space
  const file = path.join(project, "app.db");
  const wal = path.join(project, "wal.db");
  {
    const db = new DatabaseSync(file);
    db.exec(`CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT, token TEXT, note TEXT, photo BLOB);
      INSERT INTO users VALUES (1, 'alice', 'tok-abcdef', 'one' || char(10) || 'two', x'0102'), (9007199254740993, 'bob', NULL, 'password=hunter2x', NULL), (3, 'eve', 'tok-ghijkl', '${"long ".repeat(200)}', NULL);
      CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT) WITHOUT ROWID;
      INSERT INTO settings VALUES ('theme', 'dark'), ('smtp_password', 'hunter2x');
      CREATE TABLE "odd ""name" (a); CREATE VIEW recent AS SELECT id FROM users;
      CREATE TABLE numbers (n INTEGER PRIMARY KEY);
      WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM c WHERE n < 120000) INSERT INTO numbers SELECT n FROM c;
      DELETE FROM numbers WHERE n BETWEEN 5 AND 15;`);
    db.close();
    const log = new DatabaseSync(wal);
    log.exec("PRAGMA journal_mode=WAL; CREATE TABLE t (a); INSERT INTO t VALUES (1), (2)");
    log.close();
    const tables = 'numbers (100,000 to 120,000 rows): n INTEGER PK\nodd "name (0 rows): a\nrecent (view): id INTEGER\nsettings (2 rows): key TEXT PK, value TEXT\nusers (3 rows): id INTEGER PK, name TEXT, token TEXT, note TEXT, photo BLOB';
    assert.equal((await chomp(["db", file], noServer)).out, tables);

    const users = (await chomp(["db", file, "SELECT * FROM users ORDER BY name"], noServer)).out;
    assert.match(users, /^ +id {2}name {3}token {2}note/);
    assert.match(users, /^ +1 {2}alice {2}\*{3} {4}one\\ntwo .*<2 bytes>$/m);
    assert.match(users, /^9007199254740993 {2}bob {4}NULL {3}password=\*{3} +NULL$/m);
    assert.ok(!/tok-|hunter2x/.test(users) && /\(\+[\d,]+\)/.test(users) && users.length < 4200);
    assert.ok((await chomp(["db", file, "SELECT note FROM users WHERE id = 3", "--full"], noServer)).out.includes("long ".repeat(199)));
    assert.equal((await chomp(["db", file, "SELECT name, token t, length(token) n FROM users WHERE id = 1"], noServer)).out, "name: alice\nt: ***\nn: 10");
    assert.equal((await chomp(["db", file, "SELECT * FROM settings"], noServer)).out, "key            value\nsmtp_password  ***\ntheme          dark");
    assert.match((await chomp(["db", file, "SELECT n FROM numbers", "--limit", "2"], noServer)).out, /^n\n1\n2\nThere are more rows: --limit 20 /);
    assert.equal((await chomp(["db", file, "SELECT * FROM settings WHERE 0"], noServer)).out, "No rows. Columns: key, value");

    // Reading leaves no files next to a database in WAL mode, which could get in the way of its program.
    assert.equal((await chomp(["db", wal, "SELECT sum(a) AS s FROM t"], noServer)).out, "s: 3");
    assert.deepEqual(fs.readdirSync(project).filter((f) => /^wal/.test(f)), ["wal.db"]);

    const endless = "WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM c) SELECT count(*) FROM c";
    for (const [argv, code, message] of [[[file, "DROP TABLE users"], 2, /Only one statement that reads/], [[file, "SELECT x FROM users"], 1, /no such column: x/], [[path.join(project, ".env")], 1, /not a SQLite database/], [[path.join(project, "none.db")], 2, /There is no file/], [[file, endless, "--timeout", "1"], 3, /Stopped after 1 second/]]) {
      const res = await chomp(["db", ...argv], noServer);
      assert.equal(res.code, code, argv.join(" "));
      assert.match(res.err, message);
    }
  }

  // 7. ssh never asks anything, and a key path with a space stays one argument
  {
    const { args } = sshCommand({ host: "192.0.2.10", user: "testuser", port: "2222", key: "C:\\my keys\\id" });
    for (const option of ["BatchMode=yes", "ConnectTimeout=15", "StrictHostKeyChecking=accept-new"]) assert.ok(args.includes(option), option);
    assert.deepEqual(args.slice(-8), ["-i", "C:\\my keys\\id", "-p", "2222", "-l", "testuser", "192.0.2.10", "bash -s"]);
    const res = await chomp(["run", "true"], () => ({ program: bash, args: ["-c", "echo 'testuser@192.0.2.10: Permission denied (publickey).' >&2; exit 255"] }));
    assert.equal(res.code, 255);
    assert.match(res.err, /rejected the login\. Check DEPLOY_USER and DEPLOY_SSH_KEY_PATH/);
  }

  // 8. Every script for the server is valid bash, whatever the values from the command line
  const evil = `it's "$(touch pwned)" \`touch pwned\` \\ $HOME\n; touch pwned #`;
  {
    const query = { sql: evil, each: false, limit: 30, cut: 4000, seconds: 10 };
    const scripts = { status: STATUS_SCRIPT, logs: logsScript({ name: evil, lines: 60, grep: evil, since: evil }), run: runText(evil, 100).script, query: dbScript(evil, query), tables: dbScript(evil, { ...query, each: true }) };
    for (const [name, script] of Object.entries(scripts)) {
      const res = spawnSync(bash, ["-n"], { input: wrapScript(script, "mark"), encoding: "utf8" });
      assert.equal(res.status, 0, `${name}: ${res.stderr}`);
    }
  }

  // 9. run: the exact command, its exit code, and nothing that identifies the server
  {
    const quoted = (await chomp(["run", `printf '%s\\n' "$(echo inner)" 'it'"'"'s' '$HOME'`])).out;
    assert.equal(quoted, "inner\nit's\n$HOME");
    const res = await chomp(["run", "echo testuser on 192.0.2.10 in $HOME; echo DB_TOKEN=abcdefgh12 >&2; exit 7"]);
    assert.deepEqual([res.code, res.out], [7, "<user> on <server> in ~\nDB_TOKEN=***\n(exit code 7)"]);
    assert.equal((await chomp(["run", "true"])).out, "(no output)");
    const many = await chomp(["run", "seq 1 5000; exit 1"]);
    assert.ok(many.code === 1 && many.out.length < 4300 && /\n5000\n\(exit code 1\)$/.test(many.out));
    const slow = await chomp(["run", "echo begun; sleep 20", "--timeout", "3"]);
    assert.deepEqual([slow.code, slow.out], [3, "begun"]);
    assert.match(slow.err, /--timeout/);
  }

  // 10. logs finds out what a service is, and uses sudo only if reading without it fails
  {
    const app = await chomp(["logs", "app"]);
    assert.match(app.out, /^app: systemd service, active \(running\)/);
    assert.match(app.out, /10:00:01 WARN database is locked {2}\(x3, last at 10:00:03\)\n10:00:07 Listening on <server>:8080$/);
    assert.match(app.calls, /^sudo -n journalctl --system -u app\.service/m);
    assert.match((await chomp(["logs", "app", "--grep", "LISTENING"])).out, /\n(?:2027-01-01\n)?10:00:07 Listening[^\n]*$/);
    assert.match((await chomp(["logs", "app", "--grep", evil])).out, /No lines with/);
    assert.match((await chomp(["logs", "web"])).out, /Docker container, running[\s\S]*09:59:59 ERROR - no connection, password=\*{3}$/);
    assert.match((await chomp(["logs", "bot"])).out, /PM2 app, online[\s\S]*-- output[\s\S]*bot is online\n-- errors[\s\S]*TypeError: x is not a function$/);
    const missing = await chomp(["logs", "we"]);
    assert.equal(missing.code, 1);
    assert.match(missing.err, /is called "we"\. Similar: web$/);
    for (const argv of [["app; touch pwned"], ["-evil"], ["app", "--since", "yesterdayish"]]) assert.equal((await chomp(["logs", ...argv])).code, 2, argv.join(" "));
  }

  // 11. status on one screen. The service named like the user keeps its name.
  {
    const { out } = await chomp(["status"]);
    for (const line of [/^up .*disk \/ 46% of 48\.3 GB$/m, /^ALMOST FULL: \/var\/data 96%/m, /^FAILED: backup$/m, /^systemd {2}app +running +120 MB {2}3 restarts/m, /^systemd {2}crash +RESTARTING +57 restarts/m, /^systemd {2}testuser +STOPPED$/m, /^docker +web +running +2 restarts/m, /^pm2 +bot +online +90 MB +1 restart$/m]) assert.match(out, line);
    assert.ok(!/cleanup/.test(out) && out.length < 1500);
  }

  // 12. A database on the server: the same answer from Python and from the sqlite3 program
  const sqlite3 = installed("sqlite3");
  const python = installed("python3");
  // The Windows program does not know /c/ inside an address.
  if (windows && sqlite3) put(path.join(stubs, "sqlite3"), `#!/bin/bash\nargs=()\nfor a; do args+=("$(printf '%s' "$a" | sed -E '1s#^file:/([a-z])/#file:///\\1:/#')"); done\nexec "${sqlite3}" "\${args[@]}"\n`);
  put(path.join(stubs, "python3"), `#!/bin/bash\n[ -z "$NO_PYTHON" ] && exec "${python || "false"}" "$@"\nexit 127\n`);
  const onServer = (f) => `server:${posix(f)}`;
  for (const vars of [python && "X=1", sqlite3 && "NO_PYTHON=1"].filter(Boolean)) {
    assert.match((await chomp(["db", onServer(file)], local(vars))).out, /^numbers \(100,000 to 120,000 rows\): n INTEGER PK\nodd "name \(0 rows\): a\nrecent \(view\): id INTEGER\nsettings/, vars);
    const sql = `SELECT name, token AS t, 'it''s $(touch pwned) \`x\`' AS odd FROM users ORDER BY name -- end`;
    assert.equal((await chomp(["db", onServer(file), sql, "--limit", "2"], local(vars))).out, "name   t     odd\nalice  ***   it's $(touch pwned) `x`\nbob    NULL  it's $(touch pwned) `x`\nThere are more rows: --limit 20 shows more, and count(*) counts them.", vars);
    const wrong = await chomp(["db", onServer(file), "SELECT x FROM users"], local(vars));
    assert.ok(wrong.code === 1 && /^no such column: x\./.test(wrong.err), wrong.err);
    assert.equal((await chomp(["db", onServer(wal), "SELECT sum(a) AS s FROM t"], local(vars))).out, "s: 3", vars);
    assert.deepEqual(fs.readdirSync(project).filter((f) => /^wal/.test(f)), ["wal.db"], vars);
  }

  // 13. Files next to a database must belong to its owner, so never root, and nobody else, creates them
  if (python) {
    const one = (f, vars) => chomp(["db", onServer(f), "SELECT 1 AS one"], local(vars));
    assert.match((await one(wal, "ME=root OWNER=svc")).calls, /^runuser -u svc -- python3/m);
    assert.equal((await one(wal, "OWNER=svc")).calls, "");
    fs.writeFileSync(`${wal}-wal`, "");
    assert.match((await one(wal, "OWNER=svc")).calls, /^sudo -n -u svc python3/m);
    const hidden = path.join(project, "hidden.db");
    assert.match((await one(hidden, "HIDDEN=1 OWNER=root")).err, /never opens one as root/);
    assert.match((await one(hidden, "HIDDEN=1 OWNER=svc NO_SUDO=1")).err, /no such file/);
  }

  const leftovers = [process.cwd(), base, project, home].filter((dir) => fs.readdirSync(dir).includes("pwned"));
  assert.deepEqual(leftovers, [], "text from the command line was run as a command");
  console.log(`CHOMPZILLA_TESTS_PASSED${python ? "" : " (no python3 here)"}${sqlite3 ? "" : " (no sqlite3 here)"}`);
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
