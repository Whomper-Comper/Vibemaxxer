import * as fs from "node:fs";
import * as path from "node:path";
import { spawnSync } from "node:child_process";
import { parseMarkdown } from "./markdown.ts";
import { buildSearchIndex } from "./search-index.ts";
import { render404Page, renderDocPage, renderHomePage } from "./templates.ts";
import type { SearchSection, SiteConfig } from "./types.ts";

export interface BuildResult {
  pagesBuilt: number;
  searchSections: number;
  brokenLinks: Array<{ source: string; target: string }>;
  durationMs: number;
  rev: string;
}

function getGitRev(cwdDir: string): string {
  try {
    const res = spawnSync("git", ["-C", cwdDir, "rev-parse", "--short=8", "HEAD"], {
      encoding: "utf8",
    });
    if (res.status === 0 && res.stdout) return res.stdout.trim();
  } catch {
    // Fallback below
  }
  return "dev";
}

function walkMarkdown(dir: string, rootDir: string, out: string[] = []): string[] {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walkMarkdown(full, rootDir, out);
    } else if (entry.isFile() && entry.name.endsWith(".md")) {
      out.push(path.relative(rootDir, full).replace(/\\/g, "/"));
    }
  }
  return out.sort();
}

function copyDir(src: string, dst: string): void {
  if (!fs.existsSync(src)) return;
  fs.mkdirSync(dst, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const from = path.join(src, entry.name);
    const to = path.join(dst, entry.name);
    if (entry.isDirectory()) copyDir(from, to);
    else fs.copyFileSync(from, to);
  }
}

function relToRoute(rel: string): string {
  const noExt = rel.replace(/\.md$/, "");
  if (noExt === "index") return "/";
  if (noExt.endsWith("/index")) return `/${noExt.slice(0, -6)}/`;
  return `/${noExt}`;
}

function routeToOutFile(outDir: string, route: string): string {
  if (route === "/") return path.join(outDir, "index.html");
  const clean = route.replace(/^\/+/, "").replace(/\/+$/, "");
  return path.join(outDir, clean, "index.html");
}

function normalizeInternalTarget(target: string): string {
  const stripped = target.split("#")[0].split("?")[0];
  if (!stripped || stripped === "/") return "/";
  return stripped.replace(/\.html$/, "").replace(/\/+$/, "") || "/";
}

export function buildSite(config: SiteConfig, engineDir: string): BuildResult {
  const start = performance.now();
  const outDir = path.resolve(config.outDir);
  const contentDir = path.resolve(config.contentDir);
  const rev = getGitRev(path.dirname(contentDir));

  // Clean previous dist safely
  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });

  // Copy theme & static assets
  copyDir(path.join(engineDir, "theme"), path.join(outDir, "theme"));
  if (config.assetsDir) copyDir(path.resolve(config.assetsDir), path.join(outDir, "assets"));

  // Build flat ordered list for Previous/Next pager
  const orderedPages = [
    ...(config.sidebarTop ?? []),
    ...config.sidebarGroups.flatMap((g) => g.items),
  ].filter((it) => !it.external && it.link.startsWith("/"));

  const files = walkMarkdown(contentDir, contentDir);
  const validRoutes = new Set<string>(["/"]);
  const linkChecks: Array<{ source: string; target: string }> = [];
  const searchSections: SearchSection[] = [];
  const renderedRoutes: string[] = [];

  // Pre-collect valid routes so link validation works across all pages
  for (const rel of files) {
    const route = relToRoute(rel);
    validRoutes.add(normalizeInternalTarget(route));
  }

  for (const rel of files) {
    const raw = fs.readFileSync(path.join(contentDir, rel), "utf8");
    const parsed = parseMarkdown(raw);
    const fm = parsed.frontmatter;
    const route = relToRoute(rel);
    renderedRoutes.push(route);

    for (const lnk of parsed.internalLinks) {
      linkChecks.push({ source: rel, target: lnk });
    }

    let html = "";
    if (fm.layout === "home") {
      html = renderHomePage(config, fm, parsed.html, rev);
      for (const f of fm.features ?? []) {
        if (!f.external && f.link.startsWith("/")) {
          linkChecks.push({ source: rel, target: f.link });
        }
      }
      for (const a of fm.hero?.actions ?? []) {
        if (!a.external && a.link.startsWith("/")) {
          linkChecks.push({ source: rel, target: a.link });
        }
      }
    } else {
      const idx = orderedPages.findIndex(
        (p) => normalizeInternalTarget(p.link) === normalizeInternalTarget(route),
      );
      const pager = {
        prev: idx > 0 ? { text: orderedPages[idx - 1].text, link: orderedPages[idx - 1].link } : undefined,
        next:
          idx >= 0 && idx + 1 < orderedPages.length
            ? { text: orderedPages[idx + 1].text, link: orderedPages[idx + 1].link }
            : undefined,
      };
      const fmWithEdit = fm.editPath ? fm : { ...fm, editPath: rel };
      html = renderDocPage(config, fmWithEdit, parsed.html, parsed.headings, route, pager, rev);
    }

    const outFile = routeToOutFile(outDir, route);
    fs.mkdirSync(path.dirname(outFile), { recursive: true });
    fs.writeFileSync(outFile, html, "utf8");

    // Collect search sections
    const pageTitle = fm.title ?? config.shortTitle;
    const category = fm.category ?? (fm.layout === "home" ? "Overview" : "Docs");
    const icon = fm.icon ?? "file-text";
    for (let sIdx = 0; sIdx < parsed.sections.length; sIdx++) {
      const sec = parsed.sections[sIdx];
      searchSections.push({
        id: `${route}#${sIdx}`,
        pageTitle,
        pageUrl: route,
        category,
        icon,
        heading: sec.heading,
        headingId: sec.headingId,
        url: sec.headingId ? `${route}#${sec.headingId}` : route,
        snippet: sec.text,
        text: sec.text,
      });
    }
  }

  // Validate internal links
  const brokenLinks: Array<{ source: string; target: string }> = [];
  for (const check of linkChecks) {
    if (check.target.startsWith("/api/") || check.target.startsWith("/admin")) continue;
    if (check.target.startsWith("/assets/")) {
      const assetPath = path.join(outDir, check.target.replace(/^\/+/, ""));
      if (!fs.existsSync(assetPath)) brokenLinks.push(check);
      continue;
    }
    const norm = normalizeInternalTarget(check.target);
    if (!validRoutes.has(norm)) brokenLinks.push(check);
  }

  // Emit 404.html, search-index.json, sitemap.xml, robots.txt, build-meta.json
  fs.writeFileSync(path.join(outDir, "404.html"), render404Page(config, rev), "utf8");
  fs.writeFileSync(
    path.join(outDir, "search-index.json"),
    JSON.stringify(buildSearchIndex(searchSections)),
    "utf8",
  );

  const base = config.baseUrl.replace(/\/$/, "");
  const today = new Date().toISOString().slice(0, 10);
  const sitemapUrls = renderedRoutes
    .map((r) => {
      const prio = r === "/" ? "1.0" : r.startsWith("/docs/") || r.startsWith("/cli/") ? "0.8" : "0.7";
      return `  <url><loc>${base}${r}</loc><lastmod>${today}</lastmod><changefreq>weekly</changefreq><priority>${prio}</priority></url>`;
    })
    .join("\n");
  fs.writeFileSync(
    path.join(outDir, "sitemap.xml"),
    `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${sitemapUrls}\n</urlset>\n`,
    "utf8",
  );
  fs.writeFileSync(
    path.join(outDir, "robots.txt"),
    `User-agent: *\nAllow: /\nDisallow: /admin\nDisallow: /api/admin/\nSitemap: ${base}/sitemap.xml\n`,
    "utf8",
  );

  // RFC 9116 /.well-known/security.txt
  const wkDir = path.join(outDir, ".well-known");
  fs.mkdirSync(wkDir, { recursive: true });
  const contactUrl = config.repoUrl
    ? `${config.repoUrl.replace(/\/$/, "")}`
    : "https://github.com/Whomper-Comper";
  const securityTxt = [
    `Contact: ${contactUrl}`,
    `Contact: https://numb.dev/status`,
    `Expires: 2027-12-31T23:59:59.000Z`,
    `Preferred-Languages: en`,
    `Canonical: ${base}/.well-known/security.txt`,
    `Policy: https://numb.dev/docs/infra/oracle-vm`,
    "",
  ].join("\n");
  fs.writeFileSync(path.join(wkDir, "security.txt"), securityTxt, "utf8");
  fs.writeFileSync(
    path.join(outDir, "build-meta.json"),
    JSON.stringify({
      siteId: config.siteId,
      rev,
      pages: renderedRoutes.length,
      searchSections: searchSections.length,
      builtAt: new Date().toISOString(),
    }),
    "utf8",
  );

  return {
    pagesBuilt: renderedRoutes.length,
    searchSections: searchSections.length,
    brokenLinks,
    durationMs: Math.round(performance.now() - start),
    rev,
  };
}
