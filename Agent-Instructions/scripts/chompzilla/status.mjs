// chompzilla status: one screen about the server. Part of ../chompzilla.mjs.

import { HELPERS, parsePm2, splitFacts } from "./remote.mjs";
import { runOnServer } from "./server.mjs";
import { chooseServer } from "./settings.mjs";
import { shorten } from "./shorten.mjs";

/** A disk this full is worth a line, whatever it is for. */
const FULL = 90;

export const STATUS_SCRIPT = `${HELPERS}
export LC_ALL=C
fact up "$(cut -d' ' -f1 /proc/uptime)"
fact load "$(cut -d' ' -f1-3 /proc/loadavg)" "$(nproc 2>/dev/null)"
awk '/^(MemTotal|MemAvailable|MemFree|SwapTotal|SwapFree):/ { print substr($1, 1, length($1) - 1), $2 }' /proc/meminfo | while read -r name kb; do fact mem "$name" "$kb"; done
# The name of a device can contain spaces, so the columns count from the end.
limit 10 df -Pk 2>/dev/null | awk 'NR > 1 && $1 !~ /^(tmpfs|devtmpfs|udev|overlay|shm|none|efivarfs)$/ && $NF !~ /^\\/(snap|dev|sys|proc|run|boot)(\\/|$)/ { print $NF, $(NF-4), $(NF-3), $(NF-1) }' | while read -r mount size used percent; do fact disk "$mount" "$size" "$used" "$percent"; done

# Everything that failed, and the state of each service that was installed by hand.
units() {
  systemctl "$1" list-units --state=failed --plain --no-legend --no-pager 2>/dev/null | awk '{ print ($1 ~ /^[a-zA-Z0-9]/ ? $1 : $2) }' | while read -r unit; do fact failed "$unit"; done
  local names
  names=$(systemctl "$1" list-units --type=service --all --plain --no-legend --no-pager 2>/dev/null | awk '{ print ($1 ~ /^[a-zA-Z0-9]/ ? $1 : $2) }')
  [ -n "$names" ] && systemctl "$1" show -p Id -p FragmentPath -p ActiveState -p SubState -p UnitFileState -p Type -p NRestarts -p MemoryCurrent -p ActiveEnterTimestampMonotonic -- $names 2>/dev/null |
    awk -v RS= -v FS='\\n' '/FragmentPath=(\\/etc\\/systemd\\/|\\/usr\\/local\\/|[^\\n]*\\/\\.config\\/systemd\\/)/ && !/(^|\\n)Id=snap[.-]/ { gsub("\\n", "\\t"); printf "\\037unit\\t%s\\n", $0 }'
}
if command -v systemctl >/dev/null; then units --system; units --user; fi

if have_docker; then
  ids=$(limit 10 "\${docker[@]}" ps -aq)
  [ -n "$ids" ] && limit 10 "\${docker[@]}" inspect -f '{{.Id}} {{.State.Status}} {{.RestartCount}} {{.HostConfig.RestartPolicy.Name}} {{.State.StartedAt}} {{.State.ExitCode}} {{.Name}}' $ids 2>/dev/null |
    while read -r id state restarts policy started code name; do
      bytes=$(cat /sys/fs/cgroup/system.slice/docker-"$id".scope/memory.current /sys/fs/cgroup/memory/docker/"$id"/memory.usage_in_bytes 2>/dev/null | head -n 1)
      fact docker "\${name#/}" "$state" "$restarts" "$policy" "$(date -d "$started" +%s 2>/dev/null)" "$code" "$bytes"
    done
fi
fact time "$(date +%s)"
pm2_lists`;

const gb = (bytes) => (bytes >= 1e11 ? Math.round(bytes / 2 ** 30) : (bytes / 2 ** 30).toFixed(1));
const size = (bytes) => (bytes >= 2 ** 30 ? `${gb(bytes)} GB` : `${Math.round(bytes / 2 ** 20)} MB`);

export function duration(secs) {
  for (const [length, name] of [[86400, "d"], [3600, "h"], [60, "min"]]) {
    if (secs >= length) return `${Math.floor(secs / length)} ${name}`;
  }
  return `${Math.max(0, Math.round(secs))} s`;
}

/** Puts [kind, name, state, memory, restarts, age] in columns, without empty space at the end. */
function table(rows) {
  const widths = rows[0]?.map((_, i) => Math.max(...rows.map((r) => r[i].length))) || [];
  return rows.map((r) => r.map((cell, i) => cell.padEnd(widths[i])).join("  ").trimEnd());
}

/** The screen for the facts and lines that STATUS_SCRIPT printed. */
export function formatStatus({ facts, lines }) {
  const all = (name) => facts.filter((f) => f.values[0] === name).map((f) => f.values.slice(1));
  const uptime = Number(all("up")[0]?.[0]) || 0;
  const now = Number(all("time")[0]?.[0]) || 0;
  const out = [];

  const [load, cpus] = all("load")[0] || [];
  const mem = Object.fromEntries(all("mem").map(([name, kb]) => [name, kb * 1024]));
  const disks = all("disk").map(([mount, total, used, percent]) => ({ mount, text: `${mount} ${percent} of ${size(total * 1024)}`, percent: parseInt(percent, 10), used }));
  const free = mem.MemAvailable ?? mem.MemFree;
  out.push(
    [
      `up ${duration(uptime)}`,
      load && `load ${load}${cpus ? ` on ${cpus} CPU${cpus === "1" ? "" : "s"}` : ""}`,
      mem.MemTotal && `memory ${gb(mem.MemTotal - free)} of ${size(mem.MemTotal)} used`,
      mem.SwapTotal && `swap ${gb(mem.SwapTotal - mem.SwapFree)} of ${size(mem.SwapTotal)}`,
      ...disks.filter((d) => d.mount === "/").map((d) => `disk ${d.text}`),
    ].filter(Boolean).join(", ")
  );
  const full = [...new Map(disks.filter((d) => d.percent >= FULL).map((d) => [d.mount, d.text])).values()];
  if (full.length) out.push(`ALMOST FULL: ${full.join(", ")}`);
  const failed = all("failed").map(([unit]) => unit.replace(/\.service$/, ""));
  if (failed.length) out.push(`FAILED: ${failed.join(", ")}`);

  const rows = [];
  const times = (n) => (n > 0 ? `${n} restart${n > 1 ? "s" : ""}` : "");
  for (const fields of all("unit")) {
    const u = Object.fromEntries(fields.map((f) => [f.slice(0, f.indexOf("=")), f.slice(f.indexOf("=") + 1)]));
    // A service that a timer starts is done most of the time; only one that should run is missing.
    const stopped = u.ActiveState === "inactive" && u.UnitFileState === "enabled" && u.Type !== "oneshot";
    if ((u.ActiveState === "inactive" && !stopped) || u.SubState === "exited") continue;
    const bytes = /^\d{1,15}$/.test(u.MemoryCurrent) ? Number(u.MemoryCurrent) : 0;
    const age = u.ActiveState === "active" ? uptime - u.ActiveEnterTimestampMonotonic / 1e6 : -1;
    const state = stopped ? "STOPPED" : u.SubState === "auto-restart" ? "RESTARTING" : u.ActiveState === "failed" ? "FAILED" : u.SubState;
    rows.push(["systemd", u.Id.replace(/\.service$/, ""), state, bytes ? size(bytes) : "", times(u.NRestarts), age >= 0 ? `up ${duration(age)}` : ""]);
  }
  let asleep = 0;
  for (const [name, state, restarts, policy, started, code, bytes] of all("docker")) {
    if (["exited", "created"].includes(state) && ["no", ""].includes(policy)) asleep++;
    else {
      const running = state === "running";
      rows.push(["docker", name, running ? state : `${state.toUpperCase()}${state === "exited" ? ` (code ${code})` : ""}`, bytes ? size(Number(bytes)) : "", times(restarts), running && started ? `up ${duration(now - started)}` : ""]);
    }
  }
  for (const app of parsePm2(lines)) {
    const env = app.pm2_env || {};
    const online = env.status === "online";
    rows.push(["pm2", app.name, online ? "online" : String(env.status).toUpperCase(), app.monit?.memory ? size(app.monit.memory) : "", times(env.restart_time), online && env.pm_uptime ? `up ${duration(now - env.pm_uptime / 1000)}` : ""]);
  }
  out.push(...table(rows));
  if (asleep) out.push(`${asleep} stopped container${asleep > 1 ? "s" : ""} not shown`);
  if (!rows.length) out.push("No PM2 app, Docker container or service installed by hand. Others: chompzilla run \"systemctl list-units --type=service --state=running\"");
  return out.join("\n");
}

export async function status(opts, { connect, home }) {
  const server = chooseServer(opts.project, home);
  const result = await runOnServer(server, STATUS_SCRIPT, { seconds: opts.timeout, full: true, connect });
  const { raw } = result.part("start");
  console.log(shorten(result.clean(formatStatus(splitFacts(raw)), { names: true }), { full: opts.full }));
  if (result.late || result.lost) {
    console.error(result.late ? `Stopped after ${opts.timeout} seconds; the list is incomplete.` : "The connection broke off; the list is incomplete.");
    return result.late ? 3 : 255;
  }
  return 0;
}
