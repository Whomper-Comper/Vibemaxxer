// Shell functions that `status` and `logs` run on the server. They only read.
// Part of ../chompzilla.mjs.

/** Starts a line that carries a fact for us, so that it cannot be confused with a log line. */
export const FACT = "\x1f";

export const HELPERS = `
fact() { local IFS=$'\\t'; printf '\\037%s\\n' "$*"; }

# Docker, with sudo only if this user may not ask it.
docker=(docker)
have_docker() {
  command -v docker >/dev/null || return 1
  limit 10 docker ps >/dev/null 2>&1 && return
  docker=(sudo -n docker)
  limit 10 sudo -n docker ps >/dev/null 2>&1
}

# One JSON list per user who runs PM2. Asking PM2 when it does not run would start it.
pm2_lists() {
  local user
  for user in $(ps -eo user:32=,args= 2>/dev/null | awk '/God Daemon \\(/ { print $1 }' | sort -u); do
    if [ "$user" = "$(id -un)" ]; then
      limit 20 pm2 jlist
    else
      limit 20 sudo -n -H -u "$user" env PATH="$PATH" pm2 jlist
    fi 2>/dev/null
    echo
  done
}

# Services someone installed by hand, as opposed to those of the system.
own_units() { find /etc/systemd/system -maxdepth 1 -type f -name '*.service' ! -name 'snap*' -printf '%f\\n' 2>/dev/null; }
`;

/** Splits output into facts ([name, ...values]) and the lines between them. */
export function splitFacts(raw) {
  const facts = [];
  const lines = [];
  for (const line of raw.split("\n")) {
    if (line.startsWith(FACT)) facts.push({ values: line.slice(1).split("\t"), at: lines.length });
    else lines.push(line);
  }
  return { facts, lines };
}

/** The apps in the JSON lists of PM2, which can come after messages such as "PM2 is out of date". */
export function parsePm2(lines) {
  return lines.flatMap((line) => {
    const start = line.search(/\[\{/);
    try {
      return start < 0 ? [] : JSON.parse(line.slice(start));
    } catch {
      return [];
    }
  });
}
