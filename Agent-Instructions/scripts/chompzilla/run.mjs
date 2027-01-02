// chompzilla run: one command or script on the server. Part of ../chompzilla.mjs.

import fs from "node:fs";
import { UsageError } from "./args.mjs";
import { quote, runOnServer } from "./server.mjs";
import { chooseServer } from "./settings.mjs";
import { shorten } from "./shorten.mjs";

/** Linux accepts at most 128 KB for one argument. */
const LONGEST = 120_000;

function readInput() {
  let text = "";
  try {
    text = fs.readFileSync(0, "utf8");
  } catch {
    // Nothing is connected to standard input.
  }
  return text.replace(/^\uFEFF/, "").replace(/\r\n/g, "\n");
}

export function runText(command, seconds) {
  // The server stops it a little earlier than we stop waiting, so that nothing keeps running.
  const limit = Math.max(1, Math.floor(seconds - Math.min(3, seconds / 10)));
  return { limit, script: `limit ${limit} bash -c ${quote(command)}` };
}

export async function run(opts, { connect, home }) {
  const command = opts.values[0] === "-" ? readInput() : opts.values[0];
  if (!command.trim()) throw new UsageError("The script on standard input is empty.");
  if (Buffer.byteLength(command) > LONGEST) throw new UsageError("This script is too long to send (over 120 KB). Copy it to the server as a file first.");
  const server = chooseServer(opts.project, home);
  const { script, limit } = runText(command, opts.timeout);
  const result = await runOnServer(server, script, { seconds: opts.timeout, full: opts.full, connect });

  const late = result.late || ((result.code === 124 || result.code === 137) && result.secs >= limit);
  // What went wrong is at the end of the output.
  const keep = result.code === 0 ? "start" : "end";
  const { raw, dropped } = result.part(keep);
  const text = shorten(result.clean(raw), { keep, full: opts.full, dropped, hint: "--full shows everything, or use grep, head or tail" });
  if (text) console.log(text);
  if (late) {
    console.error(`Stopped after ${Math.round(result.secs)} s. Allow more with --timeout <seconds>, or start long work in the background: nohup <command> >/tmp/out.log 2>&1 &`);
    return 3;
  }
  if (result.lost) {
    console.error("The connection broke off. The command may still be running on the server.");
    return 255;
  }
  if (result.code || !text) console.log(`(${text ? "" : "no output"}${result.code && !text ? ", " : ""}${result.code ? `exit code ${result.code}` : ""})`);
  return result.code;
}
