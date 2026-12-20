import * as path from "node:path";
import { startDevServer } from "../engine/dev.ts";
import { config } from "../site.config.ts";

const webRoot = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..");
const engineDir = path.join(webRoot, "engine");

startDevServer({
  config,
  engineDir,
  port: Number(process.env.PORT || 4174),
  proxyOrigin: process.env.API_PROXY || "http://127.0.0.1:8090",
});
