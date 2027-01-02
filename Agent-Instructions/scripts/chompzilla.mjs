// chompzilla — servers and databases in one command, with short output.
//
//   chompzilla status                       load, memory, disk, and services that run or failed
//   chompzilla logs <service>               newest log lines of a systemd service, PM2 app or Docker container
//   chompzilla run "<command>"              runs a command on the server
//   chompzilla db <file|server:/path>       reads a SQLite database, and never writes to it
//
// The server is described in the project's .env. Its address, user and key never appear in the
// output, and passwords and tokens are masked. Exit codes: 0 fine, 1 failed, 2 wrong usage or
// settings, 3 out of time, 255 no connection. `run` passes on the exit code of its command.

import path from "node:path";
import { parseArgs, USAGE, UsageError } from "./chompzilla/args.mjs";
import { db } from "./chompzilla/db.mjs";
import { logs } from "./chompzilla/logs.mjs";
import { run } from "./chompzilla/run.mjs";
import { ConnectionError } from "./chompzilla/server.mjs";
import { status } from "./chompzilla/status.mjs";

const COMMANDS = { status, logs, run, db };

/** Runs one command and returns its exit code. Tests replace `connect`, which starts ssh, and the home folder. */
export async function main(argv, { connect, home } = {}) {
  try {
    const opts = parseArgs(argv);
    if (opts.help) {
      console.log(USAGE);
      return opts.command || argv.length ? 0 : 2;
    }
    return await COMMANDS[opts.command](opts, { connect, home });
  } catch (e) {
    console.error(e.message);
    return e instanceof UsageError ? 2 : e instanceof ConnectionError ? 255 : 1;
  }
}

if (path.basename(process.argv[1] || "").toLowerCase() === "chompzilla.mjs") process.exit(await main(process.argv.slice(2)));
