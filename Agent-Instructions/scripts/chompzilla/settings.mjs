// Which server a project uses, read from its .env. Part of ../chompzilla.mjs.
//
// ANT also loads the .env of the folder it starts in into process.env. Those values are
// never used here, because they can belong to another project.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { UsageError } from "./args.mjs";

const NAMES = [
  { host: "DEPLOY_HOST", user: "DEPLOY_USER", port: "DEPLOY_PORT", key: "DEPLOY_SSH_KEY_PATH" },
  { host: "SSH_HOST", user: "SSH_USER", port: "SSH_PORT", key: "SSH_KEY_PATH" },
];

/**
 * The first bytes of a file, or null if there is none. On Windows, existsSync and statSync
 * of ANT 18.1 miss paths with accents; opening the file finds them.
 */
export function firstBytes(file, count = 1) {
  let handle;
  try {
    handle = fs.openSync(file, "r");
    const bytes = Buffer.alloc(count);
    return bytes.subarray(0, fs.readSync(handle, bytes, 0, count, 0));
  } catch {
    return null;
  } finally {
    if (handle !== undefined) fs.closeSync(handle);
  }
}

export function parseEnv(text) {
  const values = {};
  for (const line of text.replace(/^\uFEFF/, "").split(/\r?\n/)) {
    const m = line.match(/^\s*(?:export\s+)?(\w+)\s*=\s*(?:"([^"]*)"|'([^']*)'|(.*?))\s*(?:\s#.*)?$/);
    if (m) values[m[1]] = m[2] ?? m[3] ?? m[4];
  }
  return values;
}

/** Understands ~, $HOME and %USERPROFILE%. A relative path starts at the folder of the .env. */
export function expandPath(value, folder, home = os.homedir(), env = process.env) {
  const p = value.replace(/%(\w+)%/g, (whole, name) => (/^(userprofile|home)$/i.test(name) ? home : env[name] ?? whole)).replace(/^(?:~|\$HOME|\$\{HOME\}|\$env:USERPROFILE)(?=$|[\\/])/i, () => home);
  return path.resolve(folder, p);
}

/**
 * The folders whose .env can describe the project: the folder itself, its parents up to the
 * top of the Git checkout and, for a worktree, the main checkout (Git leaves .env out of a
 * worktree).
 */
function projectFolders(start) {
  const folders = [];
  for (let dir = start; ; dir = path.dirname(dir)) {
    folders.push(dir);
    try {
      const main = fs.readFileSync(path.join(dir, ".git"), "utf8").match(/^gitdir:\s*(.+?)[\\/]\.git[\\/]worktrees[\\/]/m);
      return main ? [...folders, path.resolve(dir, main[1])] : folders;
    } catch (e) {
      if (e.code === "EISDIR") return folders; // .git is a folder: this is the top
    }
    if (path.dirname(dir) === dir) return [start]; // not a Git checkout
  }
}

/** The .env in the Vibemaxxer repository, which `vibemaxxer sync` notes in source.json. */
function vibemaxxerFolder(home) {
  try {
    return JSON.parse(fs.readFileSync(path.join(home, ".vibemaxxer", "source.json"), "utf8")).repo;
  } catch {
    return null;
  }
}

function describe(folder, home) {
  let env;
  try {
    env = parseEnv(fs.readFileSync(path.join(folder, ".env"), "utf8"));
  } catch {
    return null;
  }
  const names = NAMES.find((n) => env[n.host]);
  return names ? { names, file: path.join(folder, ".env"), host: env[names.host], user: env[names.user] || "", port: env[names.port] || "22", key: env[names.key] || "" } : null;
}

/**
 * Finds and checks the description of the server. Messages name variables, never values.
 * `shared` is true if the project has none and the one in the Vibemaxxer repository is used.
 */
export function readServer(project, { home = os.homedir(), env = process.env } = {}) {
  const start = path.resolve(project || ".");
  try {
    fs.readdirSync(start);
  } catch {
    throw new UsageError(`The folder ${project} does not exist.`);
  }
  const repo = vibemaxxerFolder(home);
  const folders = projectFolders(start);
  const own = folders.map((f) => describe(f, home)).find(Boolean);
  const found = own || (repo && describe(repo, home));
  if (!found) {
    throw new UsageError(
      `No server is described. Add DEPLOY_HOST, DEPLOY_USER, DEPLOY_PORT and DEPLOY_SSH_KEY_PATH to the .env in ${start}` +
        (repo ? `, or SSH_HOST, SSH_USER, SSH_PORT and SSH_KEY_PATH to the .env in ${repo} for all projects.` : ".")
    );
  }

  const { names, file, port } = found;
  const where = own ? "the project's .env" : "the .env of the Vibemaxxer repository";
  const [, userInHost, host] = found.host.match(/^(?:([^@]*)@)?(.*)$/);
  const user = found.user || userInHost || "";
  if (!user) throw new UsageError(`${names.user} is missing in ${where}.`);
  // Both end up as arguments of ssh, where a leading "-" would be an option.
  if (!/^[a-z0-9_][\w.-]*\$?$/i.test(user)) throw new UsageError(`${names.user} in ${where} is not a user name.`);
  if (!/^[a-z0-9:][a-z0-9.:_-]*$/i.test(host)) throw new UsageError(`${names.host} in ${where} is not a host name or IP address.`);
  if (!/^\d{1,5}$/.test(port) || !(Number(port) > 0 && Number(port) < 65536)) throw new UsageError(`${names.port} in ${where} is not a port number.`);
  const key = found.key && expandPath(found.key, path.dirname(file), home, env);
  if (key && !firstBytes(key)) throw new UsageError(`The key file named in ${names.key} (${where}) cannot be read.`);
  return { host, user, port, key, names, where, shared: !own };
}

/** The server for a command. Says so before anything happens on one the project did not choose itself. */
export function chooseServer(project, home) {
  const server = readServer(project, { home });
  if (server.shared) console.error("This project describes no server. Using the one in the .env of the Vibemaxxer repository.");
  return server;
}
