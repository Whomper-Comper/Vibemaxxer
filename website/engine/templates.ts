import { iconSvg } from "./icons.ts";
import { escapeHtml } from "./markdown.ts";
import type {
  Frontmatter,
  HeadingItem,
  NavDropdown,
  NavItem,
  SidebarItem,
  SiteConfig,
} from "./types.ts";

function isDropdown(item: NavItem): item is NavDropdown {
  return "items" in item;
}

const SWATCHES: Array<{ id: string; label: string; color: string }> = [
  { id: "swarm", label: "Swarm (Blue)", color: "hsl(207, 65%, 68%)" },
  { id: "turquoise", label: "Turquoise", color: "#3fd2d0" },
  { id: "carnation", label: "Carnation", color: "#fb7185" },
  { id: "cerise", label: "Cerise", color: "#f472b6" },
  { id: "meadow", label: "Meadow", color: "#4ade80" },
  { id: "merlin", label: "Merlin", color: "#facc15" },
  { id: "violet", label: "Violet", color: "#a78bfa" },
];

const PRESETS: Array<{ id: string; label: string }> = [
  { id: "default", label: "Default" },
  { id: "catppuccin", label: "Catppuccin" },
  { id: "dracula", label: "Dracula" },
  { id: "monochrome", label: "Mono" },
  { id: "pvzf", label: "Pure Black" },
];

function renderNav(config: SiteConfig, currentPath: string): string {
  const navItemsHtml = config.nav
    .map((item, idx) => {
      if (isDropdown(item)) {
        const id = `nav-dd-${idx}`;
        const children = item.items
          .map((sub) => {
            const ext = sub.external ? ' target="_blank" rel="noopener noreferrer"' : "";
            const ic = sub.icon ? iconSvg(sub.icon, 15) : "";
            return `<a href="${escapeHtml(sub.link)}"${ext}>${ic}<span>${escapeHtml(sub.text)}</span></a>`;
          })
          .join("");
        return (
          `<li class="nav-dropdown-wrap">` +
            `<button type="button" class="nav-drop-btn" popovertarget="${id}" aria-controls="${id}">` +
              `${item.icon ? iconSvg(item.icon, 15) : ""}<span>${escapeHtml(item.text)}</span>${iconSvg("chevron-down", 14)}` +
            `</button>` +
            `<div id="${id}" class="nav-dropdown" popover="auto">${children}</div>` +
          `</li>`
        );
      }
      const active = currentPath === item.link ? ' aria-current="page"' : "";
      const ext = item.external ? ' target="_blank" rel="noopener noreferrer"' : "";
      return (
        `<li><a class="nav-link" href="${escapeHtml(item.link)}"${active}${ext}>` +
          `${item.icon ? iconSvg(item.icon, 15) : ""}<span>${escapeHtml(item.text)}</span>` +
        `</a></li>`
      );
    })
    .join("");

  const socials = config.socialLinks
    .map(
      (s) =>
        `<a class="nav-icon-btn" href="${escapeHtml(s.href)}" target="_blank" rel="noopener noreferrer" aria-label="${escapeHtml(s.label)}">${iconSvg(s.icon, 18)}</a>`,
    )
    .join("");

  const swatchesHtml = SWATCHES.map(
    (s) =>
      `<button type="button" class="tp-swatch" data-set-theme="${s.id}" style="--swatch-color:${s.color}" title="${escapeHtml(s.label)}" aria-label="${escapeHtml(s.label)}" aria-pressed="false"></button>`,
  ).join("");

  const presetsHtml = PRESETS.map(
    (p) =>
      `<button type="button" class="tp-preset-btn" data-set-preset="${p.id}" aria-pressed="false">${escapeHtml(p.label)}</button>`,
  ).join("");

  return (
    `<header class="VPNav">` +
      `<div class="VPNavBar">` +
        `<button type="button" id="drawer-open-btn" class="nav-mobile-menu" aria-label="Open menu" aria-expanded="false" aria-controls="mobile-drawer">${iconSvg("menu", 18)}</button>` +
        `<a class="nav-brand" href="/">` +
          (config.logo ? `<img src="${escapeHtml(config.logo)}" alt="">` : "") +
          `<span>${escapeHtml(config.shortTitle)}</span>` +
        `</a>` +
        `<button type="button" class="nav-search-btn" data-open-search aria-label="Search documentation">` +
          `${iconSvg("search", 15)}<span class="search-text">Search</span><kbd>Ctrl K</kbd>` +
        `</button>` +
        `<span class="nav-spacer"></span>` +
        `<nav aria-label="Primary"><ul class="nav-links">${navItemsHtml}</ul></nav>` +
        `<span class="nav-divider" aria-hidden="true"></span>` +
        `<div class="nav-dropdown-wrap">` +
          `<button type="button" class="nav-icon-btn" popovertarget="theme-popover" aria-label="Appearance and themes">${iconSvg("palette", 18)}</button>` +
          `<div id="theme-popover" class="theme-popover" popover="auto">` +
            `<div class="tp-section">` +
              `<p class="tp-label">Appearance</p>` +
              `<div class="tp-mode-list">` +
                `<button type="button" class="tp-mode-btn" data-set-appearance="light" aria-pressed="false"><span>${iconSvg("sun", 14)}Light</span>${iconSvg("check", 14, "tp-check")}</button>` +
                `<button type="button" class="tp-mode-btn" data-set-appearance="dark" aria-pressed="true"><span>${iconSvg("moon", 14)}Dark</span>${iconSvg("check", 14, "tp-check")}</button>` +
                `<button type="button" class="tp-mode-btn" data-set-appearance="amoled" aria-pressed="false"><span>${iconSvg("sparkles", 14)}AMOLED</span>${iconSvg("check", 14, "tp-check")}</button>` +
                `<button type="button" class="tp-mode-btn" data-set-appearance="system" aria-pressed="false"><span>${iconSvg("monitor", 14)}System</span>${iconSvg("check", 14, "tp-check")}</button>` +
              `</div>` +
            `</div>` +
            `<div class="tp-section"><p class="tp-label">Color Themes</p><div class="tp-swatches">${swatchesHtml}</div></div>` +
            `<div class="tp-section"><p class="tp-label">Theme Presets</p><div class="tp-presets">${presetsHtml}</div></div>` +
          `</div>` +
        `</div>` +
        socials +
      `</div>` +
    `</header>`
  );
}

function renderSidebarInner(config: SiteConfig, currentPath: string): string {
  const renderLink = (item: SidebarItem): string => {
    const active = currentPath === item.link ? ' aria-current="page"' : "";
    const ext = item.external ? ' target="_blank" rel="noopener noreferrer"' : "";
    const ic = item.icon ? iconSvg(item.icon, 15) : "";
    const badge = item.badge ? `<span class="sb-badge">${escapeHtml(item.badge)}</span>` : "";
    return `<li><a class="sb-link" href="${escapeHtml(item.link)}"${active}${ext}>${ic}<span>${escapeHtml(item.text)}</span>${badge}</a></li>`;
  };

  const topHtml = config.sidebarTop?.length
    ? `<ul class="sb-list">${config.sidebarTop.map(renderLink).join("")}</ul>`
    : "";

  const groupsHtml = config.sidebarGroups
    .map((g) => {
      const hasActive = g.items.some((it) => it.link === currentPath);
      const collapsed = g.collapsed && !hasActive ? "true" : "false";
      return (
        `<div class="sb-group" data-collapsed="${collapsed}">` +
          `<button type="button" class="sb-group-btn" aria-expanded="${collapsed === "false" ? "true" : "false"}">` +
            `<span>${escapeHtml(g.text)}</span>` +
            iconSvg("chevron-down", 14, "caret") +
          `</button>` +
          `<ul class="sb-list">${g.items.map(renderLink).join("")}</ul>` +
        `</div>`
      );
    })
    .join("");

  const legend = config.sidebarLegend ?? [
    { kind: "starred" as const, label: "Recommended" },
    { kind: "cli" as const, label: "CLI Command" },
    { kind: "section" as const, label: "Section Link" },
  ];
  const legendItems = legend
    .map((l) => {
      const ic =
        l.kind === "starred"
          ? `<span class="fmhy-marker fmhy-star">${iconSvg("star", 13)}</span>`
          : l.kind === "index"
            ? `<span class="fmhy-marker fmhy-index">${iconSvg("globe", 13)}</span>`
            : l.kind === "cli"
              ? `<span class="fmhy-marker fmhy-cli">${iconSvg("zap", 13)}</span>`
              : `<span class="fmhy-marker fmhy-repeat">${iconSvg("repeat", 13)}</span>`;
      return `<li>${ic}<span>${escapeHtml(l.label)}</span></li>`;
    })
    .join("");

  const legendCard =
    `<div class="sb-legend-card">` +
      `<p class="sb-legend-title">Marker Legend</p>` +
      `<ul class="sb-legend-items">${legendItems}</ul>` +
      `<label class="sb-opt-row"><span>Starred Only</span><input type="checkbox" class="sb-switch" data-filter-toggle="starred"></label>` +
      `<label class="sb-opt-row"><span>Commands Only</span><input type="checkbox" class="sb-switch" data-filter-toggle="cli"></label>` +
    `</div>`;

  return `${topHtml}${groupsHtml}${legendCard}`;
}

function renderModals(config: SiteConfig): string {
  const mobileNavLinks = config.nav
    .flatMap((it) => (isDropdown(it) ? it.items : [it]))
    .map((it) => {
      const ext = it.external ? ' target="_blank" rel="noopener noreferrer"' : "";
      return `<li><a class="sb-link" href="${escapeHtml(it.link)}"${ext}>${it.icon ? iconSvg(it.icon, 15) : ""}<span>${escapeHtml(it.text)}</span></a></li>`;
    })
    .join("");

  return (
    `<dialog id="mobile-drawer" class="Drawer" aria-label="Navigation drawer">` +
      `<div class="Drawer-scroller">` +
        `<nav class="Drawer-sheet" aria-label="Mobile navigation">` +
          `<div class="drawer-head">` +
            `<span class="nav-brand">${escapeHtml(config.shortTitle)}</span>` +
            `<button type="button" id="drawer-close-btn" class="nav-icon-btn" aria-label="Close menu" autofocus>${iconSvg("x", 18)}</button>` +
          `</div>` +
          `<ul class="sb-list">${mobileNavLinks}</ul>` +
          renderSidebarInner(config, "") +
        `</nav>` +
      `</div>` +
    `</dialog>` +

    `<dialog id="search-dialog" class="vp-dialog" closedby="any" aria-label="Search documentation">` +
      `<div class="search-head">` +
        `<div class="search-input-wrap">` +
          iconSvg("search", 16) +
          `<input id="search-input" type="search" placeholder="Search docs, CLIs, guides..." autocomplete="off" autofocus>` +
          `<button type="button" id="search-exact-btn" class="search-tool-btn" title="Exact match" aria-label="Toggle exact match" aria-pressed="false">=</button>` +
          `<button type="button" id="search-clear-btn" class="search-tool-btn" title="Clear" aria-label="Clear search">${iconSvg("x", 14)}</button>` +
        `</div>` +
      `</div>` +
      `<div class="search-meta-bar">` +
        `<span id="search-count">Type to search...</span>` +
        `<button type="button" id="search-detail-btn" class="search-detail-btn" aria-pressed="true">${iconSvg("file-text", 13)}<span>Detailed view</span></button>` +
      `</div>` +
      `<div id="search-pills" class="search-pills"></div>` +
      `<div id="search-results" class="search-results"></div>` +
      `<div class="search-foot">` +
        `<span><kbd>↑</kbd><kbd>↓</kbd>navigate</span>` +
        `<span><kbd>↵</kbd>open</span>` +
        `<span><kbd>esc</kbd>close</span>` +
      `</div>` +
    `</dialog>` +

    `<dialog id="feedback-dialog" class="vp-dialog" closedby="any" aria-labelledby="fb-title">` +
      `<div class="fb-head">` +
        `<h1 id="fb-title">Send Feedback</h1>` +
        `<form method="dialog"><button type="submit" class="nav-icon-btn" aria-label="Close">${iconSvg("x", 18)}</button></form>` +
      `</div>` +
      `<form id="feedback-form" class="fb-form">` +
        `<input type="hidden" id="fb-page" name="pagePath" value="/">` +
        `<div class="fb-hp" aria-hidden="true"><label>Website<input name="website" tabindex="-1" autocomplete="off"></label></div>` +
        `<div class="fb-field"><label for="fb-category">Category</label>` +
          `<select id="fb-category" name="category">` +
            `<option value="docs">Docs Fix / Clarification</option>` +
            `<option value="bug">Bug Report</option>` +
            `<option value="suggestion">Suggestion</option>` +
            `<option value="other">Other</option>` +
          `</select>` +
        `</div>` +
        `<div class="fb-field"><label for="fb-message">Message</label>` +
          `<textarea id="fb-message" name="message" required placeholder="What should be fixed, added, or clarified on this page?"></textarea>` +
        `</div>` +
        `<div class="fb-field"><label for="fb-contact">Contact (optional)</label>` +
          `<input id="fb-contact" name="contact" type="text" placeholder="GitHub or Discord handle (optional)">` +
        `</div>` +
        `<div id="feedback-status" class="fb-status" hidden></div>` +
        `<div class="fb-actions">` +
          `<button type="button" class="VPButton alt" data-close-feedback>Cancel</button>` +
          `<button type="submit" class="VPButton brand">Send Feedback</button>` +
        `</div>` +
      `</form>` +
    `</dialog>`
  );
}

function renderFooter(config: SiteConfig, rev: string): string {
  const links = config.footer.links?.length
    ? " · " +
      config.footer.links
        .map((l) => {
          const ext = l.external ? ' target="_blank" rel="noopener noreferrer"' : "";
          return `<a href="${escapeHtml(l.href)}"${ext}>${escapeHtml(l.text)}</a>`;
        })
        .join(" · ")
    : "";
  return (
    `<footer class="VPFooter">` +
      `<p>${escapeHtml(config.footer.line1)}${links} <span class="footer-rev">(rev: ${escapeHtml(rev)})</span></p>` +
      `<p>${escapeHtml(config.footer.line2)}</p>` +
    `</footer>`
  );
}

function renderShell(
  config: SiteConfig,
  opts: {
    title: string;
    description: string;
    currentPath: string;
    bodyHtml: string;
    rev: string;
  },
): string {
  const defApp = config.defaultAppearance ?? "dark";
  const defTheme = config.defaultTheme ?? "swarm";
  const defPreset = config.defaultPreset ?? "default";
  const fullTitle = opts.currentPath === "/" ? `${config.title}` : `${opts.title} • ${config.shortTitle}`;
  const canonical = `${config.baseUrl.replace(/\/$/, "")}${opts.currentPath}`;
  const is404 = opts.currentPath === "/404";
  const robotsTag = is404
    ? `<meta name="robots" content="noindex, nofollow">`
    : `<meta name="robots" content="index, follow, max-image-preview:large">`;
  const ogType = opts.currentPath === "/" ? "website" : "article";
  const ldJson = is404
    ? ""
    : opts.currentPath === "/"
      ? JSON.stringify({
          "@context": "https://schema.org",
          "@type": "WebSite",
          name: config.shortTitle,
          url: config.baseUrl,
          description: opts.description,
        })
      : JSON.stringify({
          "@context": "https://schema.org",
          "@type": "TechArticle",
          headline: opts.title,
          description: opts.description,
          url: canonical,
          isPartOf: { "@type": "WebSite", name: config.shortTitle, url: config.baseUrl },
        });
  const ldScript = ldJson ? `<script type="application/ld+json">${ldJson.replace(/</g, "\\u003c")}</script>` : "";
  const faviconTag = config.favicon
    ? `<link rel="icon" href="${escapeHtml(config.favicon)}" type="image/svg+xml">`
    : "";

  return `<!doctype html>
<html lang="en" data-site="${escapeHtml(config.siteId)}" data-api-base="${escapeHtml(config.apiBase ?? "")}" data-appearance="${defApp}" data-theme="${defTheme}" data-preset="${defPreset}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <meta name="color-scheme" content="light dark">
  <script>
  try {
    var m = localStorage.getItem("numb-appearance") || "${defApp}";
    var t = localStorage.getItem("numb-theme") || "${defTheme}";
    var p = localStorage.getItem("numb-preset") || "${defPreset}";
    var meta = document.querySelector('meta[name="color-scheme"]');
    if (meta) meta.content = m === "system" ? "light dark" : (m === "light" ? "light" : "dark");
    var r = document.documentElement;
    r.dataset.appearance = m;
    r.dataset.theme = t;
    r.dataset.preset = p;
  } catch (e) {}
  </script>
  <title>${escapeHtml(fullTitle)}</title>
  <meta name="description" content="${escapeHtml(opts.description)}">
  ${robotsTag}
  <link rel="canonical" href="${escapeHtml(canonical)}">
  <meta property="og:type" content="${ogType}">
  <meta property="og:site_name" content="${escapeHtml(config.shortTitle)}">
  <meta property="og:title" content="${escapeHtml(fullTitle)}">
  <meta property="og:description" content="${escapeHtml(opts.description)}">
  <meta property="og:url" content="${escapeHtml(canonical)}">
  <meta name="twitter:card" content="summary">
  <meta name="twitter:title" content="${escapeHtml(fullTitle)}">
  <meta name="twitter:description" content="${escapeHtml(opts.description)}">
  ${ldScript}
  ${faviconTag}
  <link rel="stylesheet" href="/theme/fmhy.css">
</head>
<body>
  ${renderNav(config, opts.currentPath)}
  ${opts.bodyHtml}
  ${renderFooter(config, opts.rev)}
  ${renderModals(config)}
  <script type="module" src="/theme/app.js"></script>
</body>
</html>`;
}

export function renderHomePage(
  config: SiteConfig,
  fm: Frontmatter,
  contentHtml: string,
  rev: string,
): string {
  const hero = fm.hero ?? { name: config.title, tagline: config.description, actions: [] };
  const badgeHtml = fm.badge
    ? `<a class="hero-badge" href="${escapeHtml(fm.badgeLink ?? "/changelog")}" data-live-announcement>` +
        `<span class="dot" aria-hidden="true"></span>` +
        `<span data-announcement-text>${escapeHtml(fm.badge)}</span>` +
      `</a>`
    : "";
  const actionsHtml = (hero.actions ?? [])
    .map((a) => {
      const cls = `VPButton ${a.theme === "brand" ? "brand" : "alt"}`;
      const ext = a.external ? ' target="_blank" rel="noopener noreferrer"' : "";
      const arrow = a.external ? iconSvg("external-link", 14) : "";
      return `<a class="${cls}" href="${escapeHtml(a.link)}"${ext}><span>${escapeHtml(a.text)}</span>${arrow}</a>`;
    })
    .join("");
  const emblemHtml = config.heroEmblem
    ? `<div class="hero-image"><div class="hero-image-bg" aria-hidden="true"></div><img src="${escapeHtml(config.heroEmblem)}" alt="${escapeHtml(hero.imageAlt ?? config.shortTitle)}"></div>`
    : "";

  const featuredHtml = fm.featured?.length
    ? `<section class="VPFeatured">` +
        (fm.featuredTitle ? `<p class="section-eyebrow">${iconSvg("sparkles", 15)}<span>${escapeHtml(fm.featuredTitle)}</span></p>` : "") +
        `<div class="featured-grid">` +
          fm.featured
            .map((fc) => {
              const accent = fc.accent ? ` style="--card-accent:${escapeHtml(fc.accent)}"` : "";
              const links = fc.links
                .map((l) => {
                  const ext = l.external ? ' target="_blank" rel="noopener noreferrer"' : "";
                  const ic = l.external ? iconSvg("external-link", 13) : "";
                  return `<a class="fc-btn${l.primary ? " primary" : ""}" href="${escapeHtml(l.href)}"${ext}><span>${escapeHtml(l.text)}</span>${ic}</a>`;
                })
                .join("");
              return (
                `<article class="featured-card" data-project-slug="${escapeHtml(fc.slug)}"${accent}>` +
                  `<div class="fc-top">` +
                    `<div class="fc-icon">${iconSvg(fc.icon ?? "boxes", 22)}</div>` +
                    `<div class="fc-title-row">` +
                      `<h2>${escapeHtml(fc.title)}</h2>` +
                      `<span class="fc-status"><span class="dot" data-project-status-dot></span><span data-project-status-text>${escapeHtml(fc.badge ?? "Active")}</span></span>` +
                    `</div>` +
                  `</div>` +
                  `<p class="fc-details">${escapeHtml(fc.details)}</p>` +
                  `<div class="fc-meta" data-project-meta>${fc.meta ? `<span class="chip">${escapeHtml(fc.meta)}</span>` : ""}</div>` +
                  `<div class="fc-links">${links}</div>` +
                `</article>`
              );
            })
            .join("") +
        `</div>` +
      `</section>`
    : "";

  const featuresHtml = fm.features?.length
    ? `<section class="VPFeatures">` +
        `<p class="section-eyebrow"><span>${escapeHtml(fm.featuresTitle ?? "Or browse these pages")}</span>${iconSvg("sparkles", 15)}</p>` +
        `<div class="features-grid">` +
          fm.features
            .map((f) => {
              const ext = f.external ? ' target="_blank" rel="noopener noreferrer"' : "";
              const color = f.color ? ` style="--icon-color:${escapeHtml(f.color)}"` : "";
              return (
                `<a class="VPFeature" href="${escapeHtml(f.link)}"${ext}>` +
                  `<div class="feature-icon-box"${color}>${iconSvg(f.icon, 22)}</div>` +
                  `<h2>${escapeHtml(f.title)}</h2>` +
                  `<p>${escapeHtml(f.details)}</p>` +
                `</a>`
              );
            })
            .join("") +
        `</div>` +
      `</section>`
    : "";

  const extraMd = contentHtml.trim() ? `<section class="home-markdown vp-doc">${contentHtml}</section>` : "";

  const body =
    `<main class="VPHome">` +
      `<section class="VPHero">` +
        `<div class="hero-main">` +
          badgeHtml +
          `<h1 class="hero-name">${escapeHtml(hero.name)}</h1>` +
          `<p class="hero-tagline">${escapeHtml(hero.tagline)}</p>` +
          `<div class="hero-actions">${actionsHtml}</div>` +
        `</div>` +
        emblemHtml +
      `</section>` +
      featuredHtml +
      featuresHtml +
      extraMd +
    `</main>`;

  return renderShell(config, {
    title: fm.title ?? config.title,
    description: fm.description ?? config.description,
    currentPath: "/",
    bodyHtml: body,
    rev,
  });
}

export function renderDocPage(
  config: SiteConfig,
  fm: Frontmatter,
  contentHtml: string,
  headings: HeadingItem[],
  currentPath: string,
  pager: { prev?: { text: string; link: string }; next?: { text: string; link: string } },
  rev: string,
): string {
  const showAside = fm.toc !== false && headings.length > 0;
  const asideHtml = showAside
    ? `<aside class="VPDoc-aside" aria-label="On this page">` +
        `<p class="aside-title">On this page</p>` +
        `<nav class="aside-nav" aria-label="Table of contents">` +
          headings
            .map(
              (h) =>
                `<a class="aside-link level-${h.level}" href="#${escapeHtml(h.id)}">${escapeHtml(h.text)}</a>`,
            )
            .join("") +
        `</nav>` +
      `</aside>`
    : "";

  const headerHtml = fm.title
    ? `<div class="fmhy-page-header">` +
        `<h1>${escapeHtml(fm.title)}</h1>` +
        (fm.subtitle ? `<p class="subtitle">${escapeHtml(fm.subtitle)}</p>` : "") +
      `</div>`
    : "";

  const feedbackHtml = fm.feedback !== false
    ? `<div class="feedback-widget">` +
        `<div class="fw-icon">${iconSvg("mail", 18)}</div>` +
        `<div class="fw-copy"><strong>Got feedback?</strong><span>Report a broken link, outdated flag, or suggestion for this page.</span></div>` +
        `<button type="button" class="fw-btn" data-open-feedback>Share Feedback</button>` +
      `</div>`
    : "";

  const editHref = config.editUrlBase && fm.editPath
    ? `${config.editUrlBase.replace(/\/$/, "")}/${fm.editPath.replace(/^\//, "")}`
    : "";

  const prevLink = fm.prev === false ? undefined : (fm.prev ?? pager.prev);
  const nextLink = fm.next === false ? undefined : (fm.next ?? pager.next);
  const footerHtml =
    `<div class="VPDocFooter">` +
      (editHref
        ? `<div class="doc-edit-row"><a href="${escapeHtml(editHref)}" target="_blank" rel="noopener noreferrer">${iconSvg("code", 14)}<span>Edit this page on GitHub</span></a></div>`
        : "") +
      ((prevLink || nextLink)
        ? `<div class="doc-pager">` +
            (prevLink
              ? `<a class="pager-card prev" href="${escapeHtml(prevLink.link)}"><span class="pager-desc">Previous page</span><span class="pager-title">← ${escapeHtml(prevLink.text)}</span></a>`
              : `<span></span>`) +
            (nextLink
              ? `<a class="pager-card next" href="${escapeHtml(nextLink.link)}"><span class="pager-desc">Next page</span><span class="pager-title">${escapeHtml(nextLink.text)} →</span></a>`
              : "") +
          `</div>`
        : "") +
    `</div>`;

  const body =
    `<div class="VPDoc${showAside ? "" : " no-aside"}">` +
      `<aside class="VPSidebar" aria-label="Sidebar">${renderSidebarInner(config, currentPath)}</aside>` +
      `<main class="VPDoc-main">` +
        `<article class="content-container">` +
          headerHtml +
          feedbackHtml +
          `<div class="vp-doc">${contentHtml}</div>` +
          footerHtml +
        `</article>` +
      `</main>` +
      asideHtml +
    `</div>`;

  return renderShell(config, {
    title: fm.title ?? config.shortTitle,
    description: fm.description ?? fm.subtitle ?? config.description,
    currentPath,
    bodyHtml: body,
    rev,
  });
}

export function render404Page(config: SiteConfig, rev: string): string {
  const body =
    `<main class="VPHome" style="display:flex;align-items:center;justify-content:center;padding:80px 24px;text-align:center;">` +
      `<div style="max-width:460px;">` +
        `<p style="font-family:var(--vp-font-family-mono);font-size:13px;color:var(--vp-c-brand-1);margin:0 0 8px;">404</p>` +
        `<h1 class="hero-name" style="font-size:2.4rem;">Page not found</h1>` +
        `<p class="hero-tagline" style="margin:12px auto 24px;">That documentation route does not exist.</p>` +
        `<div class="hero-actions" style="justify-content:center;">` +
          `<a class="VPButton brand" href="/">Go Home</a>` +
          `<button type="button" class="VPButton alt" data-open-search>Search Docs</button>` +
        `</div>` +
      `</div>` +
    `</main>`;
  return renderShell(config, {
    title: "404 Not Found",
    description: "Page not found.",
    currentPath: "/404",
    bodyHtml: body,
    rev,
  });
}
