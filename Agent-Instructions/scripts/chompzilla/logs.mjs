// chompzilla logs: the newest log lines of a service. Part of ../chompzilla.mjs.

import { UsageError } from "./args.mjs";
import { HELPERS, splitFacts } from "./remote.mjs";
import { quote, runOnServer } from "./server.mjs";
import { chooseServer } from "./settings.mjs";
import { shorten } from "./shorten.mjs";

const KINDS = { systemd: "systemd service", docker: "Docker container", pm2: "PM2 app" };
const UNITS = { s: 1, m: 60, h: 3600, d: 86400, w: 604800 };

/** "2 hours ago", "90 min" and "3d" as seconds before now; null for a date such as "2027-01-01 10:00". */
export function secondsAgo(since) {
  const m = since.trim().match(/^(\d+)\s*(s|secs?|seconds?|m|mins?|minutes?|h|hrs?|hours?|d|days?|w|weeks?)(?:\s+ago)?$/i);
  return m ? Number(m[1]) * UNITS[m[2][0].toLowerCase()] : null;
}

/** Names from the command line only reach the script through quote(). */
export function logsScript({ name, lines, grep, since }) {
  const ago = since ? secondsAgo(since) : null;
  const start = !since ? "" : ago !== null ? `since=$(( $(date +%s) - ${ago} ))` : `since=$(date -d ${quote(since)} +%s 2>/dev/null) || { fact badtime; exit 0; }`;
  return `${HELPERS}
name=${quote(name)}
text=${quote(grep)}
lines=${lines}
since=
${start}
# A search looks through many more lines than it shows.
[ -n "$text" ] && search=50000 || search=$lines
pick() { if [ -n "$text" ]; then grep -iF -- "$text"; else cat; fi | tail -n "$lines"; }

show_journal() {
  local read=(journalctl "$1" -u "$2" --no-pager) range=(-n "$search")
  [ -n "$since" ] && range=(--since "@$since")
  # Without the right to read it, journalctl shows nothing and says so as an error.
  if [ "$1" = --system ] && "\${read[@]}" -n 1 2>&1 >/dev/null | grep -qiE 'not seeing messages|insufficient permission|permission denied'; then
    if sudo -n true 2>/dev/null; then read=(sudo -n "\${read[@]}"); else fact denied; fi
  fi
  "\${read[@]}" -q -a -o short-iso "\${range[@]}" 2>/dev/null | pick
}

show_container() {
  local range=(--tail "$search")
  [ -n "$since" ] && range=(--since "$since")
  "\${docker[@]}" logs -t "\${range[@]}" "$name" 2>&1 | pick
}

show_file() {
  local read=(tail -n "$search" "$2")
  [ -e "$2" ] && [ ! -r "$2" ] && read=(sudo -n "\${read[@]}")
  [ -e "$2" ] && fact file "$1" "$(date -r "$2" '+%F %T')"
  "\${read[@]}" 2>/dev/null | pick
}

case "$name" in
  *.service | *.timer | *.socket | *.path | *.mount | *.target | *.scope | *.slice) unit=$name ;;
  *) unit=$name.service ;;
esac
fact now "$(date '+%F %H:%M %Z')"

active=
for scope in --system --user; do
  state=$(systemctl "$scope" show -p LoadState -p ActiveState -p SubState -- "$unit" 2>/dev/null)
  case "$state" in
    *LoadState=loaded*) active=$(printf '%s\\n' "$state" | sed -n 's/^ActiveState=//p') && sub=$(printf '%s\\n' "$state" | sed -n 's/^SubState=//p'); break ;;
  esac
done
if [ -n "$active" ] && [ "$active" != inactive ]; then
  fact kind systemd "$active ($sub)"
  show_journal "$scope" "$unit"
  exit 0
fi

container=
have_docker && container=$("\${docker[@]}" inspect -f '{{.State.Status}}' -- "$name" 2>/dev/null)
if [ "$container" != running ]; then
  apps=$(pm2_lists)
  files=$(printf '%s\\n' "$apps" | node -e '
    let text = "";
    process.stdin.on("data", (d) => (text += d)).on("end", () => {
      for (const line of text.split("\\n")) {
        if (!line.includes("[{")) continue;
        for (const app of JSON.parse(line.slice(line.indexOf("[{")))) {
          if (app.name !== process.argv[1]) continue;
          console.log("status " + app.pm2_env.status);
          console.log("output " + app.pm2_env.pm_out_log_path);
          console.log("errors " + app.pm2_env.pm_err_log_path);
        }
      }
    });' "$name" 2>/dev/null)
  if [ -n "$files" ]; then
    fact kind pm2 "$(printf '%s\\n' "$files" | sed -n 's/^status //p' | sort | uniq -c | sed 's/^ *1 //; s/^ *//' | paste -sd, -)"
    # Both can go to the same file, and every instance can have its own.
    printf '%s\\n' "$files" | awk '/^(output|errors) / && !seen[substr($0, 8)]++' | while read -r label path; do show_file "$label" "$path"; done
    exit 0
  fi
fi
if [ -n "$container" ]; then
  fact kind docker "$container"
  show_container
elif [ -n "$active" ]; then
  fact kind systemd "$active ($sub)"
  show_journal "$scope" "$unit"
else
  { own_units; systemctl list-unit-files --type=service --no-legend --no-pager 2>/dev/null | awk '{ print $1 }' | grep -iF -- "$name"; } | sed 's/\\.service$//' | sort -u | while read -r n; do fact have "$n"; done
  have_docker && "\${docker[@]}" ps -a --format '{{.Names}}' 2>/dev/null | while read -r n; do fact have "$n"; done
  printf '%s\\n' "$apps" | grep -oE '"name":"[^"]+"' | cut -d'"' -f4 | sort -u | while read -r n; do fact have "$n"; done
fi`;
}

/** A date and time at the start of a line, with what separates it from the message. */
const STAMP = /^\[?(\d{4}-\d\d-\d\d)[T ](\d\d:\d\d:\d\d)(?:[.,]\d+)?(?: ?(?:Z|UTC|[+-]\d\d:?\d\d)\b)?\]?:?\s*(?:[-|]\s+)?/;
/** "2027-01-01T10:00:00+0000 hostname app[123]: message", as journalctl writes it. */
const JOURNAL = /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\S*) \S+ ([^\s:[]+(?: [^\s:[]+)*)(?:\[\d+\])?: ?/;

/** Leaves out what every line repeats: the date, the computer and the name of the program. */
export function compactLines(lines, { today = "", journal = false } = {}) {
  const entries = lines.map((line) => (journal ? line.match(JOURNAL) : null));
  const names = new Map();
  for (const entry of entries) {
    const program = entry?.[2];
    if (program && program !== "systemd") names.set(program, (names.get(program) || 0) + 1);
  }
  const [main] = [...names].sort((a, b) => b[1] - a[1])[0] || [];
  const out = [];
  let date = today;
  let indent = 0;
  for (const [i, line] of lines.entries()) {
    const entry = entries[i];
    if (entry) indent = entry[0].length;
    // A message of several lines is indented to where its first line starts.
    else if (indent && !line.slice(0, indent).trim()) {
      out.push(`  ${line.slice(indent)}`);
      continue;
    }
    const stamped = entry ? `${entry[1]} ${entry[2] === main ? "" : `${entry[2]}: `}` : line;
    const message = entry ? line.slice(entry[0].length) : "";
    const m = stamped.match(STAMP);
    if (!m) {
      out.push(line);
      continue;
    }
    if (m[1] !== date) out.push((date = m[1]));
    // The program often writes the time again itself.
    const rest = stamped.slice(m[0].length);
    out.push(entry ? `${m[2]} ${rest}${message.replace(STAMP, "")}` : `${m[2]} ${rest.replace(STAMP, "")}`);
  }
  return out;
}

export async function logs(opts, { connect, home }) {
  const [name] = opts.values;
  if (!/^[\w@][\w@.:/\\ -]{0,200}$/.test(name)) throw new UsageError(`"${name}" is not a service name.`);
  const server = chooseServer(opts.project, home);
  const script = logsScript({ name, lines: opts.lines, grep: opts.grep, since: opts.since });
  const result = await runOnServer(server, script, { seconds: opts.timeout, full: opts.full, connect });
  const { facts, lines } = splitFacts(result.part("end").raw);
  const fact = (wanted) => facts.find((f) => f.values[0] === wanted)?.values.slice(1);

  if (fact("badtime")) throw new UsageError(`"${opts.since}" is not a time. Examples: "1 hour ago", "2027-01-01 10:00".`);
  const kind = fact("kind");
  if (!kind) {
    if (result.late || result.lost) throw new Error(result.late ? `No answer within ${opts.timeout} seconds.` : "The connection broke off.");
    const names = facts.filter((f) => f.values[0] === "have").map((f) => f.values[1]);
    const close = names.filter((n) => n.toLowerCase().includes(name.toLowerCase()));
    const list = (close.length ? close : names).slice(0, 30).join(", ");
    console.error(`No systemd service, PM2 app or Docker container is called "${name}".${list ? ` ${close.length ? "Similar" : "There are"}: ${list}` : ""}`);
    return 1;
  }

  const now = fact("now")?.[0] || "";
  console.log(`${name}: ${KINDS[kind[0]]}, ${kind[1]}. Server time ${now}${kind[0] === "docker" ? ", log times in UTC" : ""}`);
  // PM2 keeps errors apart from other output. Each part gets its share of the space.
  const parts = facts.filter((f) => f.values[0] === "file");
  const sections = parts.length ? parts.map((f, i) => ({ title: `${f.values[1]}, last written ${f.values[2]}`, lines: lines.slice(f.at, parts[i + 1]?.at) })) : [{ lines }];
  let shown = 0;
  for (const { title, lines: part } of sections) {
    const compact = compactLines(result.clean(part.join("\n")).split("\n"), { today: now.slice(0, 10), journal: kind[0] === "systemd" }).join("\n").trim();
    if (!compact) continue;
    shown++;
    if (title) console.log(`-- ${title}`);
    console.log(shorten(compact, { keep: "end", full: opts.full, budget: 4000 / sections.length }));
  }
  if (!shown) {
    const filters = [opts.grep && `with "${opts.grep}"`, opts.since && `since "${opts.since}"`].filter(Boolean).join(" ");
    console.log(fact("denied") ? "Your user on the server may not read this log, and sudo asks for a password." : `No lines${filters ? ` ${filters}` : ""}.`);
  } else if (opts.since && kind[0] === "pm2") console.log("PM2 notes no times, so --since was not applied.");
  if (result.late) console.error(`Stopped after ${opts.timeout} seconds; the log is incomplete.`);
  return result.late ? 3 : 0;
}
