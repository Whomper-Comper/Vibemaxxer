/* FMHY-Replica Client Runtime (numb.dev & vx.numb.dev) — Zero dependencies */
(() => {
  const root = document.documentElement;
  const siteId = root.dataset.site || "numb";
  const apiBase = root.dataset.apiBase || "";

  // -------------------------------------------------------------------------
  // 1. Appearance, Color Theme & Preset Switcher (persisted + cross-tab sync)
  // -------------------------------------------------------------------------
  const applyThemeState = (appearance, theme, preset) => {
    const meta = document.querySelector('meta[name="color-scheme"]');
    if (meta) {
      meta.content =
        appearance === "system"
          ? "light dark"
          : appearance === "light"
            ? "light"
            : "dark";
    }
    root.dataset.appearance = appearance;
    root.dataset.theme = theme;
    root.dataset.preset = preset;
    document.querySelectorAll("[data-set-appearance]").forEach((btn) => {
      btn.setAttribute("aria-pressed", String(btn.dataset.setAppearance === appearance));
    });
    document.querySelectorAll("[data-set-theme]").forEach((btn) => {
      btn.setAttribute("aria-pressed", String(btn.dataset.setTheme === theme));
    });
    document.querySelectorAll("[data-set-preset]").forEach((btn) => {
      btn.setAttribute("aria-pressed", String(btn.dataset.setPreset === preset));
    });
  };

  const readStoredTheme = () => {
    try {
      return {
        appearance: localStorage.getItem("numb-appearance") || root.dataset.appearance || "dark",
        theme: localStorage.getItem("numb-theme") || root.dataset.theme || "swarm",
        preset: localStorage.getItem("numb-preset") || root.dataset.preset || "default",
      };
    } catch {
      return {
        appearance: root.dataset.appearance || "dark",
        theme: root.dataset.theme || "swarm",
        preset: root.dataset.preset || "default",
      };
    }
  };

  const saveTheme = (next) => {
    try {
      localStorage.setItem("numb-appearance", next.appearance);
      localStorage.setItem("numb-theme", next.theme);
      localStorage.setItem("numb-preset", next.preset);
    } catch {
      // Storage blocked — apply in-memory only
    }
    applyThemeState(next.appearance, next.theme, next.preset);
  };

  applyThemeState(...Object.values(readStoredTheme()));

  document.addEventListener("click", (e) => {
    const aBtn = e.target.closest("[data-set-appearance]");
    if (aBtn) {
      const s = readStoredTheme();
      s.appearance = aBtn.dataset.setAppearance;
      saveTheme(s);
      return;
    }
    const tBtn = e.target.closest("[data-set-theme]");
    if (tBtn) {
      const s = readStoredTheme();
      s.theme = tBtn.dataset.setTheme;
      s.preset = "default";
      saveTheme(s);
      return;
    }
    const pBtn = e.target.closest("[data-set-preset]");
    if (pBtn) {
      const s = readStoredTheme();
      s.preset = pBtn.dataset.setPreset;
      saveTheme(s);
      return;
    }
  });

  window.addEventListener("storage", (e) => {
    if (["numb-appearance", "numb-theme", "numb-preset"].includes(e.key || "")) {
      const s = readStoredTheme();
      applyThemeState(s.appearance, s.theme, s.preset);
    }
  });

  // Fallback popover positioning when CSS Anchor Positioning isn't supported
  if (!CSS.supports("position-area", "block-end")) {
    document.querySelectorAll("[popover].nav-dropdown, [popover].theme-popover").forEach((pop) => {
      pop.addEventListener("toggle", (ev) => {
        if (ev.newState !== "open") return;
        const trigger = document.querySelector(`[popovertarget="${pop.id}"]`);
        if (!trigger) return;
        const tr = trigger.getBoundingClientRect();
        const pr = pop.getBoundingClientRect();
        let top = tr.bottom + 8;
        if (top + pr.height > window.innerHeight - 8) top = Math.max(8, tr.top - pr.height - 8);
        let left = tr.right - pr.width;
        left = Math.max(8, Math.min(left, window.innerWidth - pr.width - 8));
        pop.style.top = `${top}px`;
        pop.style.left = `${left}px`;
      });
    });
  }

  // Fallback light-dismiss for <dialog closedby="any"> (Safari)
  if (!("closedBy" in HTMLDialogElement.prototype)) {
    const outside = (e, dlg) => {
      const r = dlg.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    document.querySelectorAll('dialog[closedby="any"]').forEach((dlg) => {
      let pressedOut = false;
      dlg.addEventListener("pointerdown", (e) => { pressedOut = outside(e, dlg); });
      dlg.addEventListener("pointerup", (e) => { if (pressedOut && outside(e, dlg)) dlg.close(); });
    });
  }

  // -------------------------------------------------------------------------
  // 2. Sidebar Collapsible Groups & Filter Toggles
  // -------------------------------------------------------------------------
  document.addEventListener("click", (e) => {
    const gBtn = e.target.closest(".sb-group-btn");
    if (!gBtn) return;
    const grp = gBtn.closest(".sb-group");
    if (!grp) return;
    const collapsed = grp.dataset.collapsed === "true";
    grp.dataset.collapsed = collapsed ? "false" : "true";
    gBtn.setAttribute("aria-expanded", String(collapsed));
  });

  const bindFilterToggle = (id, cls) => {
    document.querySelectorAll(`[data-filter-toggle="${id}"]`).forEach((input) => {
      input.addEventListener("change", () => {
        document.body.classList.toggle(cls, input.checked);
        document.querySelectorAll(`[data-filter-toggle="${id}"]`).forEach((other) => {
          if (other !== input) other.checked = input.checked;
        });
      });
    });
  };
  bindFilterToggle("starred", "filter-starred");
  bindFilterToggle("cli", "filter-cli");

  // -------------------------------------------------------------------------
  // 3. Copy Code Button
  // -------------------------------------------------------------------------
  document.addEventListener("click", async (e) => {
    const btn = e.target.closest("[data-copy]");
    if (!btn) return;
    const block = btn.closest(".vp-code-block");
    const code = block?.querySelector("pre code");
    if (!code) return;
    try {
      await navigator.clipboard.writeText(code.textContent || "");
      btn.classList.add("copied");
      const lbl = btn.querySelector(".copy-label");
      if (lbl) lbl.textContent = "Copied";
      setTimeout(() => {
        btn.classList.remove("copied");
        if (lbl) lbl.textContent = "Copy";
      }, 1500);
    } catch {
      // Clipboard unavailable
    }
  });

  // -------------------------------------------------------------------------
  // 4. Mobile Navigation Drawer (scroll-snap <dialog>)
  // -------------------------------------------------------------------------
  const drawer = document.getElementById("mobile-drawer");
  const drawerOpenBtn = document.getElementById("drawer-open-btn");
  const drawerCloseBtn = document.getElementById("drawer-close-btn");
  if (drawer && drawerOpenBtn && drawerCloseBtn) {
    const scroller = drawer.querySelector(".Drawer-scroller");
    const sheet = drawer.querySelector(".Drawer-sheet");
    const openDrawer = async () => {
      drawer.showModal();
      if (!CSS.supports("scroll-initial-target", "nearest")) {
        scroller.scrollTo({ left: scroller.offsetWidth, behavior: "instant" });
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      }
      scroller.scrollTo({ left: 0, behavior: "auto" });
    };
    const closeDrawer = () => {
      scroller.scrollTo({ left: scroller.offsetWidth, behavior: "auto" });
    };
    const threshold = 1 / Math.max(window.innerWidth, 1);
    const io = new IntersectionObserver(
      (entries) => {
        const entry = entries[entries.length - 1];
        if (!entry) return;
        if (entry.intersectionRatio < threshold && drawer.open) {
          drawer.close();
          drawerOpenBtn.setAttribute("aria-expanded", "false");
        } else if (entry.intersectionRatio >= 0.99) {
          drawerOpenBtn.setAttribute("aria-expanded", "true");
        }
      },
      { root: drawer, threshold: [threshold, 1] },
    );
    io.observe(sheet);
    if (!CSS.supports("animation-timeline: scroll()")) {
      scroller.addEventListener("scroll", () => {
        const ratio = 1 - scroller.scrollLeft / Math.max(sheet.offsetWidth, 1);
        drawer.style.setProperty("--drawer-backdrop", String(Math.max(0, Math.min(1, ratio))));
      });
    }
    drawerOpenBtn.addEventListener("click", openDrawer);
    drawerCloseBtn.addEventListener("click", closeDrawer);
    drawer.addEventListener("click", (ev) => {
      if (!sheet.contains(ev.target)) closeDrawer();
    });
    drawer.addEventListener("cancel", (ev) => {
      if (ev.cancelable) {
        ev.preventDefault();
        closeDrawer();
      }
    });
  }

  // -------------------------------------------------------------------------
  // 5. Scrollspy Right Outline (scroll-target-group + IntersectionObserver)
  // -------------------------------------------------------------------------
  const asideLinks = Array.from(document.querySelectorAll(".aside-nav a"));
  if (asideLinks.length > 0) {
    if (CSS.supports("scroll-target-group: auto")) {
      const syncAria = () => {
        const cur = document.querySelector(".aside-nav a:target-current");
        asideLinks.forEach((l) => l.setAttribute("aria-current", l === cur ? "true" : "false"));
      };
      syncAria();
      document.addEventListener("scrollend", syncAria);
    } else {
      const targets = asideLinks
        .map((a) => document.getElementById((a.getAttribute("href") || "").slice(1)))
        .filter(Boolean);
      const observer = new IntersectionObserver(
        (entries) => {
          entries.forEach((entry) => {
            if (!entry.isIntersecting) return;
            const id = entry.target.id;
            asideLinks.forEach((l) => {
              const active = l.getAttribute("href") === `#${id}`;
              l.classList.toggle("target-current", active);
              l.setAttribute("aria-current", active ? "true" : "false");
            });
          });
        },
        { rootMargin: "-20% 0px -70% 0px", threshold: 0 },
      );
      targets.forEach((t) => observer.observe(t));
    }
  }

  // -------------------------------------------------------------------------
  // 6. Local Search Modal (VPLocalSearchBox replica)
  // -------------------------------------------------------------------------
  const searchDlg = document.getElementById("search-dialog");
  const searchInput = document.getElementById("search-input");
  const searchResults = document.getElementById("search-results");
  const searchCount = document.getElementById("search-count");
  const searchPills = document.getElementById("search-pills");
  const exactBtn = document.getElementById("search-exact-btn");
  const detailBtn = document.getElementById("search-detail-btn");
  const clearBtn = document.getElementById("search-clear-btn");

  let searchIndex = null;
  let searchLoading = false;
  let exactMode = false;
  let detailedView = true;
  let activeCategory = "All";
  let selectedIdx = 0;

  const escRe = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const escHtml = (s) =>
    s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

  const highlightText = (text, terms) => {
    let out = escHtml(text);
    for (const t of terms) {
      if (!t || t.length < 2) continue;
      out = out.replace(new RegExp(`(${escRe(t)})`, "gi"), "<mark>$1</mark>");
    }
    return out;
  };

  const ensureIndex = async () => {
    if (searchIndex || searchLoading) return;
    searchLoading = true;
    try {
      const res = await fetch("/search-index.json");
      searchIndex = await res.json();
    } catch {
      searchIndex = [];
    } finally {
      searchLoading = false;
    }
  };

  const renderSearch = () => {
    if (!searchResults || !searchCount || !searchPills || !searchInput) return;
    if (!searchIndex) {
      searchResults.innerHTML = '<div class="search-empty">Loading search index...</div>';
      return;
    }
    const rawQ = searchInput.value.trim().toLowerCase();
    const terms = exactMode ? (rawQ ? [rawQ] : []) : rawQ.split(/\s+/).filter(Boolean);

    const matchedAll = rawQ
      ? searchIndex.filter((item) => {
          const hay = item.q || "";
          if (exactMode) return hay.includes(rawQ);
          return terms.every((t) => hay.includes(t));
        })
      : searchIndex.slice(0, 18);

    const counts = new Map();
    counts.set("All", matchedAll.length);
    for (const it of matchedAll) {
      counts.set(it.category, (counts.get(it.category) || 0) + 1);
    }
    if (!counts.has(activeCategory)) activeCategory = "All";

    searchPills.innerHTML = "";
    for (const [cat, cnt] of counts.entries()) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "search-pill" + (cat === activeCategory ? " active" : "");
      b.textContent = `${cat} ${cnt}`;
      b.addEventListener("click", () => {
        activeCategory = cat;
        selectedIdx = 0;
        renderSearch();
      });
      searchPills.appendChild(b);
    }

    const filtered = activeCategory === "All"
      ? matchedAll
      : matchedAll.filter((it) => it.category === activeCategory);

    searchCount.textContent = rawQ
      ? `Showing ${filtered.length} match${filtered.length === 1 ? "" : "es"}`
      : `Quick jump (${filtered.length} sections)`;

    if (filtered.length === 0) {
      searchResults.innerHTML = `<div class="search-empty">No results for "${escHtml(rawQ)}".</div>`;
      return;
    }
    if (selectedIdx >= filtered.length) selectedIdx = 0;

    searchResults.innerHTML = filtered
      .slice(0, 40)
      .map((it, idx) => {
        const cls = "search-result" + (idx === selectedIdx ? " selected" : "");
        const crumb =
          `<div class="sr-crumb"><span class="hash">#</span>` +
          `<span>${highlightText(it.title, terms)}</span>` +
          (it.section && it.section !== it.title
            ? `<span class="sep">›</span><span>${highlightText(it.section, terms)}</span>`
            : "") +
          `</div>`;
        const snip = detailedView && it.snippet
          ? `<p class="sr-snippet">${highlightText(it.snippet, terms)}</p>`
          : "";
        return `<a class="${cls}" href="${escHtml(it.url)}" data-result-idx="${idx}">${crumb}${snip}</a>`;
      })
      .join("");
  };

  const openSearch = async () => {
    if (!searchDlg) return;
    if (!searchDlg.open) searchDlg.showModal();
    searchInput?.focus();
    await ensureIndex();
    renderSearch();
  };

  document.querySelectorAll("[data-open-search]").forEach((btn) => {
    btn.addEventListener("click", openSearch);
  });
  searchInput?.addEventListener("input", () => { selectedIdx = 0; renderSearch(); });
  exactBtn?.addEventListener("click", () => {
    exactMode = !exactMode;
    exactBtn.setAttribute("aria-pressed", String(exactMode));
    renderSearch();
  });
  detailBtn?.addEventListener("click", () => {
    detailedView = !detailedView;
    detailBtn.setAttribute("aria-pressed", String(detailedView));
    renderSearch();
  });
  clearBtn?.addEventListener("click", () => {
    if (searchInput) searchInput.value = "";
    activeCategory = "All";
    selectedIdx = 0;
    searchInput?.focus();
    renderSearch();
  });

  window.addEventListener("keydown", (e) => {
    const target = e.target;
    const isTyping = target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT" || target.isContentEditable);
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      openSearch();
      return;
    }
    if (!isTyping && e.key === "/" && (!searchDlg || !searchDlg.open)) {
      e.preventDefault();
      openSearch();
      return;
    }
    if (searchDlg?.open) {
      const items = searchResults?.querySelectorAll(".search-result") || [];
      if (e.key === "ArrowDown" && items.length > 0) {
        e.preventDefault();
        selectedIdx = (selectedIdx + 1) % items.length;
        items.forEach((el, i) => el.classList.toggle("selected", i === selectedIdx));
        items[selectedIdx].scrollIntoView({ block: "nearest" });
      } else if (e.key === "ArrowUp" && items.length > 0) {
        e.preventDefault();
        selectedIdx = (selectedIdx - 1 + items.length) % items.length;
        items.forEach((el, i) => el.classList.toggle("selected", i === selectedIdx));
        items[selectedIdx].scrollIntoView({ block: "nearest" });
      } else if (e.key === "Escape") {
        e.preventDefault();
        searchDlg.close();
      } else if (e.key === "Enter" && items[selectedIdx] && document.activeElement === searchInput) {
        e.preventDefault();
        const href = items[selectedIdx].getAttribute("href");
        if (href) {
          searchDlg.close();
          window.location.href = href;
        }
      }
    }
  });

  // -------------------------------------------------------------------------
  // 7. Feedback Dialog (POST /api/feedback)
  // -------------------------------------------------------------------------
  const fbDlg = document.getElementById("feedback-dialog");
  const fbForm = document.getElementById("feedback-form");
  const fbStatus = document.getElementById("feedback-status");
  document.querySelectorAll("[data-open-feedback]").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (!fbDlg) return;
      if (fbStatus) {
        fbStatus.hidden = true;
        fbStatus.className = "fb-status";
      }
      const pageInput = document.getElementById("fb-page");
      if (pageInput) pageInput.value = window.location.pathname;
      if (!fbDlg.open) fbDlg.showModal();
    });
  });

  document.querySelectorAll("[data-close-feedback]").forEach((btn) => {
    btn.addEventListener("click", () => fbDlg?.close());
  });

  fbForm?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const submitBtn = fbForm.querySelector('button[type="submit"]');
    const fd = new FormData(fbForm);
    const payload = {
      site: siteId,
      pagePath: String(fd.get("pagePath") || window.location.pathname),
      category: String(fd.get("category") || "docs"),
      message: String(fd.get("message") || "").trim(),
      contact: String(fd.get("contact") || "").trim(),
      website: String(fd.get("website") || ""),
    };
    if (payload.message.length < 4) {
      if (fbStatus) {
        fbStatus.hidden = false;
        fbStatus.className = "fb-status err";
        fbStatus.textContent = "Please write a few words before sending.";
      }
      return;
    }
    if (submitBtn) submitBtn.disabled = true;
    try {
      const res = await fetch(`${apiBase}/api/feedback`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify(payload),
      });
      if (!res.ok) {
        const err = await res.json().catch(() => ({}));
        throw new Error(err.error || `HTTP ${res.status}`);
      }
      fbForm.reset();
      if (fbStatus) {
        fbStatus.hidden = false;
        fbStatus.className = "fb-status ok";
        fbStatus.textContent = "Feedback saved — thanks for the note!";
      }
      setTimeout(() => fbDlg?.close(), 1200);
    } catch (err) {
      if (fbStatus) {
        fbStatus.hidden = false;
        fbStatus.className = "fb-status err";
        fbStatus.textContent = `Could not send feedback (${err.message}). Backend may be offline in local static preview.`;
      }
    } finally {
      if (submitBtn) submitBtn.disabled = false;
    }
  });

  // -------------------------------------------------------------------------
  // 8. Progressive Live Hydration (/api/public/bootstrap) — degrades silently
  // -------------------------------------------------------------------------
  const hydrate = async () => {
    try {
      const ctrl = new AbortController();
      const timer = setTimeout(() => ctrl.abort(), 3000);
      const res = await fetch(`${apiBase}/api/public/bootstrap?site=${encodeURIComponent(siteId)}`, {
        signal: ctrl.signal,
      });
      clearTimeout(timer);
      if (!res.ok) return;
      const data = await res.json();

      // Update homepage announcement pill
      const badgeEl = document.querySelector("[data-live-announcement]");
      if (badgeEl && data.announcement) {
        if (!data.announcement.enabled) {
          badgeEl.hidden = true;
        } else {
          badgeEl.hidden = false;
          const textEl = badgeEl.querySelector("[data-announcement-text]");
          if (textEl) textEl.textContent = data.announcement.badgeText;
          if (data.announcement.href) badgeEl.setAttribute("href", data.announcement.href);
        }
      }

      // Update project cards with live GitHub stars & Helios health
      if (Array.isArray(data.projects)) {
        for (const p of data.projects) {
          const card = document.querySelector(`[data-project-slug="${p.slug}"]`);
          if (!card) continue;
          const metaEl = card.querySelector("[data-project-meta]");
          if (metaEl && p.github) {
            const parts = [];
            if (p.github.stars > 0) parts.push(`<span class="chip">★ ${p.github.stars}</span>`);
            if (p.github.primaryLanguage) parts.push(`<span class="chip">${escHtml(p.github.primaryLanguage)}</span>`);
            if (p.github.latestSha) parts.push(`<span class="chip">${escHtml(p.github.latestSha.slice(0, 7))}</span>`);
            if (parts.length > 0) metaEl.innerHTML = parts.join("");
          }
          if (p.slug === "helios" && typeof data.heliosOk === "boolean") {
            const statusText = card.querySelector("[data-project-status-text]");
            const statusDot = card.querySelector("[data-project-status-dot]");
            if (statusText) statusText.textContent = data.heliosOk ? "Live at helios.numb.dev" : "helios.numb.dev (checking)";
            if (statusDot) {
              statusDot.classList.toggle("ok", data.heliosOk);
              statusDot.classList.toggle("down", !data.heliosOk);
            }
          }
        }
      }

      // Update /status page metrics if present
      const sHelios = document.querySelector('[data-status-val="helios"]');
      if (sHelios) sHelios.textContent = data.heliosOk ? "ONLINE" : "DEGRADED";
      const sApi = document.querySelector('[data-status-val="api"]');
      if (sApi) sApi.textContent = "ONLINE";
      const sBuild = document.querySelector('[data-status-val="projects"]');
      if (sBuild && Array.isArray(data.projects)) sBuild.textContent = String(data.projects.length);
      const sStars = document.querySelector('[data-status-val="stars"]');
      if (sStars && Array.isArray(data.projects)) {
        const totalStars = data.projects.reduce((acc, p) => acc + (p.github?.stars || 0), 0);
        sStars.textContent = String(totalStars);
      }
    } catch {
      // Static-only mode or offline API — leave build-time content untouched
    }
  };
  hydrate();
})();
