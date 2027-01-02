// Command line help and options. Part of ../chompzilla.mjs.

export const USAGE = `Usage:
  chompzilla status                                          load, memory, disk, and services that run or failed
  chompzilla logs <service> [--lines 60] [--grep <text>] [--since "1 hour ago"]
  chompzilla run "<command>"                                 runs it on the server; "-" reads a script from standard input
  chompzilla db <file> ["<SELECT ...>"] [--limit 30]         read-only SQLite; without SQL: tables, columns and row counts
  chompzilla db server:/path/on/server.db ["<SELECT ...>"]   the same for a database on the server
      --project <folder>    whose .env describes the server (default: current folder)
      --timeout <seconds>   default 100
      --full                no shortening`;

/** A mistake on the command line or in the settings: exit code 2. */
export class UsageError extends Error {}

const OPTIONS = {
  "--lines": { name: "lines", number: true, only: "logs" },
  "--grep": { name: "grep", only: "logs" },
  "--since": { name: "since", only: "logs" },
  "--limit": { name: "limit", number: true, only: "db" },
  "--project": { name: "project" },
  "--timeout": { name: "timeout", number: true },
};

/** What each command takes besides options, and what to say if it is missing or too much. */
const COMMANDS = {
  status: { min: 0, max: 0 },
  logs: { min: 1, max: 1, missing: "Which service? chompzilla status lists them.", extra: "Only one service at a time. Put a name with spaces in quotes." },
  run: { min: 1, max: 1, missing: 'Which command? For example: chompzilla run "df -h"', extra: "Put the whole command in quotes." },
  db: { min: 1, max: 2, missing: "Which database? A file, or server:/path/on/server.db", extra: "Put the whole SQL statement in quotes." },
};

/** Git Bash writes C:/Users as /c/Users. Only for paths on this computer, never for the server's. */
function localPath(p) {
  return process.platform === "win32" ? p.replace(/^\/([a-z])(?:\/|$)/i, (_, drive) => `${drive.toUpperCase()}:/`) : p;
}

export function parseArgs(argv) {
  const opts = { command: "", values: [], lines: 60, grep: "", since: "", limit: 30, project: "", timeout: 100, full: false, help: false };
  const used = [];
  for (let i = 0; i < argv.length; i++) {
    const [, flag, inline] = argv[i].match(/^(--[a-z-]+)(?:=([\s\S]*))?$/) || [];
    if (argv[i] === "-h" || flag === "--help") opts.help = true;
    else if (flag === "--full") opts.full = true;
    else if (flag) {
      const option = OPTIONS[flag];
      if (!option) throw new UsageError(`Unknown option: ${flag}`);
      const value = inline ?? argv[++i];
      if (value === undefined) throw new UsageError(`Missing value for ${flag}`);
      if (option.number && !/^[1-9]\d{0,6}$/.test(value)) throw new UsageError(`${flag} needs a whole number above 0, not "${value}"`);
      opts[option.name] = option.number ? Number(value) : flag === "--project" ? localPath(value) : value;
      used.push([flag, option.only]);
    } else if (!opts.command) opts.command = argv[i].toLowerCase();
    else opts.values.push(argv[i]);
  }
  if (opts.help || !opts.command || opts.command === "help") return { ...opts, help: true };

  const command = Object.hasOwn(COMMANDS, opts.command) && COMMANDS[opts.command];
  if (!command) throw new UsageError(`Unknown command: ${opts.command}. Use ${Object.keys(COMMANDS).join(", ")}.`);
  for (const [flag, only] of used) {
    if (only && only !== opts.command) throw new UsageError(`${flag} belongs to chompzilla ${only}.`);
  }
  if (opts.values.filter(Boolean).length < command.min) throw new UsageError(command.missing);
  if (opts.values.length > command.max) throw new UsageError(command.extra || `chompzilla ${opts.command} takes only options.`);
  if (opts.command === "db" && !opts.values[0].startsWith("server:")) opts.values[0] = localPath(opts.values[0]);
  return opts;
}
