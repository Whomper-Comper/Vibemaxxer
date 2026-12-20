import * as fs from "node:fs";
import * as path from "node:path";
import { buildSite } from "./build.ts";
import type { SiteConfig } from "./types.ts";

const MIME: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".webp": "image/webp",
  ".ico": "image/x-icon",
  ".xml": "application/xml; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
};

export function startDevServer(opts: {
  config: SiteConfig;
  engineDir: string;
  port: number;
  proxyOrigin?: string;
}): void {
  const outDir = path.resolve(opts.config.outDir);
  const runBuild = () => {
    try {
      const res = buildSite(opts.config, opts.engineDir);
      const warn = res.brokenLinks.length ? ` (${res.brokenLinks.length} broken links!)` : "";
      console.log(`[fmhy-ssg] built ${res.pagesBuilt} pages in ${res.durationMs}ms${warn}`);
    } catch (err) {
      console.error("[fmhy-ssg] build error:", err);
    }
  };
  runBuild();

  // Lightweight polling watcher (reliable across Windows editors & ANT 17.0)
  const watchDirs = [path.resolve(opts.config.contentDir), path.join(opts.engineDir, "theme")];
  let debounce: ReturnType<typeof setTimeout> | null = null;
  for (const dir of watchDirs) {
    if (!fs.existsSync(dir)) continue;
    try {
      fs.watch(dir, { recursive: true }, () => {
        if (debounce) clearTimeout(debounce);
        debounce = setTimeout(runBuild, 150);
      });
    } catch {
      // fs.watch unsupported — initial build still served
    }
  }

  Ant.serve({
    port: opts.port,
    hostname: "127.0.0.1",
    async fetch(req: Request): Promise<Response> {
      const url = new URL(req.url);
      if (opts.proxyOrigin && (url.pathname.startsWith("/api/") || url.pathname.startsWith("/admin"))) {
        try {
          const target = `${opts.proxyOrigin.replace(/\/$/, "")}${url.pathname}${url.search}`;
          const fwdHeaders = new Headers();
          req.headers.forEach((v, k) => {
            const lk = k.toLowerCase();
            if (lk === "host" || lk === "content-length" || lk === "connection") return;
            fwdHeaders.set(k, v);
          });
          const bodyBytes =
            req.method === "GET" || req.method === "HEAD" ? undefined : await req.arrayBuffer();
          const upstream = await fetch(target, {
            method: req.method,
            headers: fwdHeaders,
            body: bodyBytes && bodyBytes.byteLength > 0 ? bodyBytes : undefined,
          });
          const respBytes = await upstream.arrayBuffer();
          const respHeaders = new Headers();
          upstream.headers.forEach((v, k) => {
            const lk = k.toLowerCase();
            if (lk === "content-encoding" || lk === "transfer-encoding") return;
            respHeaders.set(k, v);
          });
          return new Response(respBytes, {
            status: upstream.status,
            headers: respHeaders,
          });
        } catch (err) {
          console.error("[fmhy-ssg] proxy error:", err);
          return new Response(JSON.stringify({ error: "Backend offline" }), {
            status: 502,
            headers: { "content-type": "application/json" },
          });
        }
      }

      const rel = decodeURIComponent(url.pathname).replace(/^\/+/, "");
      const candidates = [
        path.join(outDir, rel),
        path.join(outDir, rel, "index.html"),
        path.join(outDir, `${rel}.html`),
      ];
      for (const cand of candidates) {
        const resolved = path.resolve(cand);
        if (!resolved.startsWith(outDir)) continue;
        if (fs.existsSync(resolved) && fs.statSync(resolved).isFile()) {
          const ext = path.extname(resolved).toLowerCase();
          return new Response(fs.readFileSync(resolved), {
            headers: {
              "content-type": MIME[ext] ?? "application/octet-stream",
              "cache-control": "no-store",
            },
          });
        }
      }
      const notFound = path.join(outDir, "404.html");
      if (fs.existsSync(notFound)) {
        return new Response(fs.readFileSync(notFound), {
          status: 404,
          headers: { "content-type": "text/html; charset=utf-8" },
        });
      }
      return new Response("Not Found", { status: 404 });
    },
  });

  console.log(`[fmhy-ssg] ${opts.config.shortTitle} preview -> http://127.0.0.1:${opts.port}`);
}
