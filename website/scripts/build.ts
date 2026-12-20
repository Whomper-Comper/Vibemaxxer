import * as path from "node:path";
import { buildSite } from "../engine/build.ts";
import { config } from "../site.config.ts";

const webRoot = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..");
const engineDir = path.join(webRoot, "engine");

const res = buildSite(config, engineDir);
console.log(
  JSON.stringify({
    site: config.siteId,
    pagesBuilt: res.pagesBuilt,
    searchSections: res.searchSections,
    brokenLinks: res.brokenLinks,
    durationMs: res.durationMs,
    rev: res.rev,
  }),
);
if (res.brokenLinks.length > 0) {
  console.error("Broken internal links detected:", res.brokenLinks);
  process.exit(1);
}
