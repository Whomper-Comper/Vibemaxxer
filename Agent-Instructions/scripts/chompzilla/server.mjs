// Runs scripts on the server through the system's ssh. Part of ../chompzilla.mjs.

import { spawn } from "node:child_process";
import path from "node:path";
import { UsageError } from "./args.mjs";
import { maskSecrets } from "./mask.mjs";
import { firstBytes } from "./settings.mjs";
import { plainText } from "./shorten.mjs";

const CONNECT_SECS = 15;

/** The server was not reached. The message names settings, never their values. */
export class ConnectionError extends Error {}

/** Makes any text one literal argument for bash. */
export function quote(value) {
  if (String(value).includes("\0")) throw new UsageError("Text with NUL characters cannot be sent to the server.");
  return `'${String(value).replace(/'/g, `'\\''`)}'`;
}

/** Windows' own ssh, whichever shell started this: Git Bash would find another one. */
function sshProgram() {
  const own = path.join(process.env.SystemRoot || "", "System32", "OpenSSH", "ssh.exe");
  return process.platform === "win32" && firstBytes(own) ? own : "ssh";
}

export function sshCommand({ host, user, port, key }) {
  const options = ["BatchMode=yes", `ConnectTimeout=${CONNECT_SECS}`, "StrictHostKeyChecking=accept-new", "ServerAliveInterval=15", "ServerAliveCountMax=3"];
  if (key) options.push("IdentitiesOnly=yes");
  return { program: sshProgram(), args: ["-T", ...options.flatMap((o) => ["-o", o]), ...(key ? ["-i", key] : []), "-p", port, "-l", user, host, "bash -s"] };
}

/**
 * The script with a mark before and after its output. They show that the connection worked, give
 * the exit code, and separate the output from greetings. Nothing it runs can read the rest of
 * the script as input, and errors stay in order with the other output.
 */
export function wrapScript(script, mark) {
  return `trap 'printf "\\036${mark} end %s\\036" "$?"' EXIT
exec 2>&1
printf '\\036${mark} begin %s|%s\\036' "$SSH_CONNECTION" "$HOME"
limit() { if command -v timeout >/dev/null; then timeout -k 5 "$@"; else shift; "$@"; fi; }
# A connection without a login shell misses the folders of nvm, Bun and administrator programs.
for dir in $(ls -d "$HOME"/.nvm/versions/node/*/bin 2>/dev/null | sort -rV) "$HOME"/.local/bin "$HOME"/.bun/bin /usr/local/bin /usr/local/sbin /usr/sbin /sbin /snap/bin; do
  case ":$PATH:" in *":$dir:"*) ;; *) [ -d "$dir" ] && PATH="$PATH:$dir" ;; esac
done
export PATH
main() {
${script}
}
main </dev/null
`.replace(/\r\n/g, "\n");
}

/** Keeps the beginning and the end of the output, however long it gets. */
class Output {
  head = "";
  tail = "";
  length = 0;
  constructor(full) {
    this.max = full ? 50_000_000 : 200_000;
  }
  add(text) {
    this.length += text.length;
    const room = this.max - this.head.length;
    if (room > 0) this.head += text.slice(0, room);
    this.tail = (this.tail + text).slice(-Math.min(this.max, 200_000));
  }
}

const words = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/**
 * Replaces what identifies the server and its user. `root` stays, it is the same everywhere. With
 * { names: true } the user stays too, for a list of services: one can be called like its user.
 */
export function hideServer(server, connection = "", home = "") {
  const [client, , address] = connection.split(" ");
  const rules = [];
  const add = (value, pattern, name) => value && rules.push({ pattern: new RegExp(pattern(words(value)), "gi"), name });
  const whole = (v) => `(?<![\\w.:-])${v}(?![\\w:-]|\\.\\w)`;
  const isLocal = (ip) => !ip || /^(?:127\.|::1$)/.test(ip);
  for (const key of new Set([server.key, server.key?.replace(/\\/g, "/"), server.key?.replace(/\\/g, "\\\\")])) add(key, (v) => v, "<key>");
  // A port can follow an address, so a colon only counts as part of IPv6 ones.
  const host = (v) => (v.includes(":") ? whole(v) : `(?<![\\w.-])${v}(?![\\w-]|\\.\\w)`);
  add(server.host, host, "<server>");
  if (!isLocal(address)) add(address, host, "<server>");
  if (!isLocal(client)) add(client, host, "<your address>");
  if (home.length > 1) add(home, (v) => `${v}(?![\\w.-])`, "~");
  if (server.user !== "root") {
    add(`/home/${server.user}`, (v) => `${v}(?![\\w.-])`, "~");
    add(server.user, (v) => `(?<![\\w./\\\\-])${v}(?![\\w/\\\\-]|\\.\\w)`, "<user>");
  }
  return (text, { names = false } = {}) => rules.reduce((t, { pattern, name }) => (names && name === "<user>" ? t : t.replace(pattern, () => name)), text);
}

function explain(stderr, code, server) {
  const { host, user, port, key } = server.names;
  const problems = [
    [/could not resolve hostname|name or service not known|no such host/i, `The address in ${host} cannot be found. Check it, and the internet connection of this computer.`],
    [/remote host identification has changed|host key verification failed/i, `The server has another identity (host key) than before. If it was reinstalled, remove the old one with ssh-keygen -R <address from ${host}>. Otherwise do not connect.`],
    [/unprotected private key|bad permissions/i, `ssh ignores the key in ${key}, because other users can read the file. Allow only this user to read it.`],
    [/load key.*(?:invalid format|libcrypto|unsupported)/i, `ssh cannot read the key in ${key}. It needs a private key in OpenSSH format, not a .pub or .ppk file.`],
    [/permission denied|too many authentication failures/i, `The server rejected the login. Check ${user} and ${key}. A key with a passphrase only works through ssh-agent.`],
    [/connection refused/i, `The server is there, but nothing accepts SSH on this port. Check ${port}.`],
    [/timed? ?out|no route to host|network is unreachable/i, `The server did not answer within ${CONNECT_SECS} seconds. Check ${host} and ${port}, and whether its firewall lets this computer in.`],
    [/kex_exchange|connection (?:closed|reset)/i, "The server ended the connection before the login. It may limit how often you can connect; wait a minute."],
  ];
  const known = problems.find(([pattern]) => pattern.test(stderr));
  if (known) return known[1];
  if (code === 127) return "The server has no bash, which chompzilla needs.";
  const last = stderr.trim().split(/\r?\n/).pop();
  return `ssh could not connect${last ? `: ${last}` : ` (exit code ${code})`}`;
}

/**
 * Runs a bash script on the server and returns:
 *   code     its exit code, or null if it did not finish: `late` after the time limit, `lost` if
 *            the connection broke off
 *   part     part("start") or part("end") gives { raw, dropped }, which is everything if it is short
 *   clean    makes raw text fit to show: plain, without secrets and without the server's identity
 */
export function runOnServer(server, script, { seconds, full = false, connect = sshCommand }) {
  const mark = crypto.randomUUID();
  const { program, args } = connect(server);
  const out = new Output(full);
  const decoder = new TextDecoder();
  const started = Date.now();
  let hide = hideServer(server);
  let pending = "";
  let errors = "";
  let begun = false;
  let done = false;

  return new Promise((resolve, reject) => {
    const child = spawn(program, args, { stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
    const finish = (result) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      child.kill();
      if (begun) {
        out.add(pending);
        const part = (keep) => {
          const raw = keep === "end" && out.length > out.head.length ? out.tail : out.head;
          return { raw, dropped: out.length - raw.length };
        };
        resolve({ code: null, late: false, lost: false, secs: (Date.now() - started) / 1000, part, clean: (text, options) => hide(maskSecrets(plainText(text)), options), ...result });
      } else {
        const message = result.late ? `The server did not answer within ${seconds} seconds.` : result.message || explain(errors, result.exit, server);
        reject(new ConnectionError(hide(plainText(message))));
      }
    };
    const timer = setTimeout(() => finish({ late: true }), seconds * 1000);

    child.stdout.on("data", (data) => {
      if (done) return;
      pending += decoder.decode(data, { stream: true });
      if (!begun) {
        const m = pending.match(new RegExp(`\\x1e${mark} begin ([^|\\x1e]*)\\|([^\\x1e]*)\\x1e`));
        if (!m) return;
        begun = true;
        hide = hideServer(server, m[1], m[2]);
        pending = pending.slice(m.index + m[0].length);
      }
      const end = pending.match(new RegExp(`\\x1e${mark} end (\\d+)\\x1e`));
      if (end) {
        // Programs the script left running can keep the connection open, so this does not wait for them.
        pending = pending.slice(0, end.index);
        finish({ code: Number(end[1]) });
      } else {
        out.add(pending.slice(0, -80)); // the rest could be half of the mark
        pending = pending.slice(-80);
      }
    });
    child.stderr.on("data", (data) => (errors = (errors + data).slice(-20_000)));
    child.stdin.on("error", () => {}); // ssh ended before it read the script; "close" says why
    child.on("error", (e) => finish({ message: e.code === "ENOENT" ? "ssh is not installed. In Windows: Settings > System > Optional features > OpenSSH Client." : e.message }));
    child.on("close", (exit) => finish({ exit, lost: true }));
    child.stdin.end(wrapScript(script, mark));
  });
}
