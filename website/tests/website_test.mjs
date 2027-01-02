import * as assert from "node:assert/strict";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";
import { buildSite } from "../engine/build.ts";
import { config } from "../site.config.ts";

const webRoot = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..");
const engineDir = path.join(webRoot, "engine");

const tmpOut = fs.mkdtempSync(path.join(os.tmpdir(), "vx-ssg-test-"));
try {
  const res = buildSite({ ...config, outDir: tmpOut }, engineDir);
  assert.ok(res.pagesBuilt >= 15, `expected >= 15 vx docs pages, got ${res.pagesBuilt}`);
  assert.equal(res.brokenLinks.length, 0, `broken links: ${JSON.stringify(res.brokenLinks)}`);
  assert.ok(fs.existsSync(path.join(tmpOut, "index.html")));
  assert.ok(fs.existsSync(path.join(tmpOut, "cli", "tesla", "index.html")));
  assert.ok(fs.existsSync(path.join(tmpOut, "cli", "dyson", "index.html")));
  assert.ok(fs.existsSync(path.join(tmpOut, "cli", "chompzilla", "index.html")));
  assert.ok(fs.existsSync(path.join(tmpOut, "guide", "t3-code", "index.html")));
  assert.ok(fs.existsSync(path.join(tmpOut, "search-index.json")));
  assert.ok(fs.existsSync(path.join(tmpOut, "robots.txt")));
  assert.ok(fs.existsSync(path.join(tmpOut, "sitemap.xml")));
  assert.ok(fs.existsSync(path.join(tmpOut, ".well-known", "security.txt")));

  const home = fs.readFileSync(path.join(tmpOut, "index.html"), "utf8");
  assert.ok(home.includes("Vibemaxxer"));
  assert.ok(home.includes("numb.dev"));
  assert.ok(home.includes('property="og:title"'));
  assert.ok(home.includes('application/ld+json'));

  const secTxt = fs.readFileSync(path.join(tmpOut, ".well-known", "security.txt"), "utf8");
  assert.ok(secTxt.includes("Canonical: https://vx.numb.dev/.well-known/security.txt"));

  const idx = JSON.parse(fs.readFileSync(path.join(tmpOut, "search-index.json"), "utf8"));
  assert.ok(Array.isArray(idx) && idx.length > 15);
  console.log(`PASS website_test: ${res.pagesBuilt} pages, ${res.searchSections} search sections, 0 broken links`);
} finally {
  fs.rmSync(tmpOut, { recursive: true, force: true });
}
