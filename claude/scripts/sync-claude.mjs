// Shortcut for: ant Agent-Instructions/scripts/sync.mjs --agent claude [options]
import { runCli } from "../../Agent-Instructions/scripts/sync.mjs";

runCli(["--agent", "claude", ...process.argv.slice(2)]);
