import { iconSvg } from "./icons.ts";
import type { Frontmatter, HeadingItem } from "./types.ts";

export interface ParsedMarkdown {
  frontmatter: Frontmatter;
  html: string;
  headings: HeadingItem[];
  internalLinks: string[];
  sections: Array<{ heading: string; headingId: string; text: string }>;
}

export function escapeHtml(input: string): string {
  return input
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export function slugify(text: string): string {
  return text
    .toLowerCase()
    .replace(/`([^`]*)`/g, "$1")
    .replace(/[^\w\s-]/g, "")
    .trim()
    .replace(/[\s_-]+/g, "-")
    .replace(/^-+|-+$/g, "") || "section";
}

function stripInlineMarkdown(md: string): string {
  return md
    .replace(/`([^`]+)`/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .replace(/__([^_]+)__/g, "$1")
    .replace(/\*([^*]+)\*/g, "$1")
    .replace(/~~([^~]+)~~/g, "$1")
    .replace(/[⭐🌐🔁⚡]/g, "")
    .trim();
}

// ---------------------------------------------------------------------------
// Minimal YAML frontmatter parser (handles objects, arrays, quotes, JSON values)
// ---------------------------------------------------------------------------
function parseScalar(raw: string): unknown {
  const s = raw.trim();
  if (s === "" || s === "null" || s === "~") return null;
  if (s === "true") return true;
  if (s === "false") return false;
  if (/^-?\d+(\.\d+)?$/.test(s)) return Number(s);
  if (
    (s.startsWith('"') && s.endsWith('"')) ||
    (s.startsWith("'") && s.endsWith("'"))
  ) {
    if (s.startsWith('"')) {
      try {
        return JSON.parse(s);
      } catch {
        return s.slice(1, -1);
      }
    }
    return s.slice(1, -1).replace(/''/g, "'");
  }
  if (s.startsWith("[") || s.startsWith("{")) {
    try {
      return JSON.parse(s);
    } catch {
      return s;
    }
  }
  return s;
}

function splitFrontmatter(src: string): { frontmatter: Frontmatter; body: string } {
  const normalized = src.replace(/\r\n/g, "\n");
  if (!normalized.startsWith("---\n")) {
    return { frontmatter: {}, body: normalized };
  }
  const endIdx = normalized.indexOf("\n---\n", 4);
  const endEof = normalized.endsWith("\n---") ? normalized.length - 4 : -1;
  const closeIdx = endIdx !== -1 ? endIdx : endEof;
  if (closeIdx === -1) {
    return { frontmatter: {}, body: normalized };
  }
  const yamlText = normalized.slice(4, closeIdx);
  const body = endIdx !== -1 ? normalized.slice(endIdx + 5) : "";
  const lines = yamlText.split("\n");

  const parseBlock = (startIdx: number, minIndent: number): { value: unknown; nextIdx: number } => {
    let i = startIdx;
    while (i < lines.length && (lines[i].trim() === "" || lines[i].trim().startsWith("#"))) i++;
    if (i >= lines.length) return { value: {}, nextIdx: i };

    const firstIndent = lines[i].match(/^ */)![0].length;
    if (firstIndent < minIndent) return { value: {}, nextIdx: i };

    const isArray = lines[i].trimStart().startsWith("- ");
    if (isArray) {
      const arr: unknown[] = [];
      while (i < lines.length) {
        if (lines[i].trim() === "" || lines[i].trim().startsWith("#")) {
          i++;
          continue;
        }
        const indent = lines[i].match(/^ */)![0].length;
        if (indent < firstIndent) break;
        if (indent > firstIndent) break;
        const trimmed = lines[i].trimStart();
        if (!trimmed.startsWith("- ")) break;
        const rest = trimmed.slice(2);
        const colonMatch = rest.match(/^([a-zA-Z0-9_-]+):\s*(.*)$/);
        if (colonMatch) {
          const obj: Record<string, unknown> = {};
          const key = colonMatch[1];
          const valRaw = colonMatch[2];
          i++;
          if (valRaw === "") {
            const nested = parseBlock(i, indent + 3);
            obj[key] = nested.value;
            i = nested.nextIdx;
          } else {
            obj[key] = parseScalar(valRaw);
          }
          while (i < lines.length) {
            if (lines[i].trim() === "" || lines[i].trim().startsWith("#")) {
              i++;
              continue;
            }
            const subIndent = lines[i].match(/^ */)![0].length;
            if (subIndent <= indent) break;
            const subLine = lines[i].trimStart();
            const subMatch = subLine.match(/^([a-zA-Z0-9_-]+):\s*(.*)$/);
            if (!subMatch) {
              i++;
              continue;
            }
            i++;
            if (subMatch[2] === "") {
              const nested = parseBlock(i, subIndent + 1);
              obj[subMatch[1]] = nested.value;
              i = nested.nextIdx;
            } else {
              obj[subMatch[1]] = parseScalar(subMatch[2]);
            }
          }
          arr.push(obj);
        } else {
          arr.push(parseScalar(rest));
          i++;
        }
      }
      return { value: arr, nextIdx: i };
    }

    const obj: Record<string, unknown> = {};
    while (i < lines.length) {
      if (lines[i].trim() === "" || lines[i].trim().startsWith("#")) {
        i++;
        continue;
      }
      const indent = lines[i].match(/^ */)![0].length;
      if (indent < firstIndent) break;
      if (indent > firstIndent) {
        i++;
        continue;
      }
      const trimmed = lines[i].trimStart();
      const match = trimmed.match(/^([a-zA-Z0-9_-]+):\s*(.*)$/);
      if (!match) {
        i++;
        continue;
      }
      const key = match[1];
      const valRaw = match[2];
      i++;
      if (valRaw === "") {
        const nested = parseBlock(i, indent + 1);
        obj[key] = nested.value;
        i = nested.nextIdx;
      } else {
        obj[key] = parseScalar(valRaw);
      }
    }
    return { value: obj, nextIdx: i };
  };

  const parsed = parseBlock(0, 0).value as Frontmatter;
  return { frontmatter: parsed ?? {}, body };
}

// ---------------------------------------------------------------------------
// Zero-dependency syntax highlighter (tokenizes safely on escaped text)
// ---------------------------------------------------------------------------
const LANG_KEYWORDS: Record<string, Set<string>> = {
  rust: new Set(["fn", "pub", "struct", "enum", "impl", "let", "mut", "const", "use", "mod", "match", "if", "else", "for", "while", "loop", "return", "async", "await", "where", "type", "trait", "true", "false", "Some", "None", "Ok", "Err", "Self", "self"]),
  js: new Set(["import", "export", "from", "const", "let", "var", "function", "return", "if", "else", "for", "of", "in", "while", "async", "await", "new", "try", "catch", "finally", "throw", "true", "false", "null", "undefined", "class", "extends", "type", "interface"]),
  python: new Set(["def", "class", "import", "from", "as", "return", "if", "elif", "else", "for", "in", "while", "with", "try", "except", "finally", "raise", "and", "or", "not", "True", "False", "None", "async", "await", "pass"]),
  powershell: new Set(["if", "else", "elseif", "foreach", "for", "while", "function", "param", "return", "try", "catch", "finally", "throw", "in", "and", "or", "not"]),
  bash: new Set(["if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "case", "esac", "function", "export", "local", "return", "exit", "set", "sudo", "cd", "echo", "curl", "git", "cargo", "ant", "systemctl", "nginx"]),
  sql: new Set(["SELECT", "FROM", "WHERE", "CREATE", "TABLE", "INDEX", "IF", "NOT", "EXISTS", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "PRIMARY", "KEY", "AUTOINCREMENT", "TEXT", "INTEGER", "REAL", "CHECK", "IN", "DEFAULT", "NULL", "ORDER", "BY", "DESC", "ASC", "LIMIT", "OFFSET", "AND", "OR", "ON", "JOIN"]),
  nginx: new Set(["server", "listen", "server_name", "location", "proxy_pass", "proxy_set_header", "proxy_http_version", "root", "try_files", "error_page", "return", "if", "add_header", "ssl_certificate", "ssl_certificate_key", "ssl_protocols", "ssl_prefer_server_ciphers", "set_real_ip_from", "real_ip_header", "expires", "geo", "default", "client_max_body_size"]),
};

function normalizeLang(raw: string): string {
  const l = raw.toLowerCase();
  if (["ts", "typescript", "js", "javascript", "mjs", "cjs", "jsx", "tsx"].includes(l)) return "js";
  if (["rs", "rust"].includes(l)) return "rust";
  if (["sh", "bash", "shell", "zsh"].includes(l)) return "bash";
  if (["ps1", "powershell", "pwsh"].includes(l)) return "powershell";
  if (["py", "python"].includes(l)) return "python";
  if (["yml", "yaml"].includes(l)) return "yaml";
  if (["conf", "nginx"].includes(l)) return "nginx";
  if (["env", "dotenv"].includes(l)) return "dotenv";
  if (["sql", "json", "toml", "css", "html", "xml"].includes(l)) return l;
  return "text";
}

function highlightLine(line: string, lang: string): string {
  if (lang === "text") return escapeHtml(line);

  // Full-line comments
  const trimmed = line.trimStart();
  if (
    (["bash", "powershell", "python", "toml", "yaml", "nginx", "dotenv"].includes(lang) && trimmed.startsWith("#")) ||
    (["rust", "js", "css"].includes(lang) && trimmed.startsWith("//")) ||
    (lang === "sql" && trimmed.startsWith("--"))
  ) {
    return `<span class="tok-com">${escapeHtml(line)}</span>`;
  }

  // TOML section headers
  if (lang === "toml" && /^\s*\[.*\]\s*$/.test(line)) {
    return `<span class="tok-key">${escapeHtml(line)}</span>`;
  }

  // Key=value for dotenv/toml
  if (lang === "dotenv" || lang === "toml") {
    const kv = line.match(/^(\s*[A-Za-z0-9_.-]+)(\s*=\s*)(.*)$/);
    if (kv) {
      return `<span class="tok-key">${escapeHtml(kv[1])}</span><span class="tok-pun">${escapeHtml(kv[2])}</span>${highlightInlineTokens(kv[3], lang)}`;
    }
  }

  // YAML key: value
  if (lang === "yaml") {
    const kv = line.match(/^(\s*-?\s*[A-Za-z0-9_.-]+)(:\s*)(.*)$/);
    if (kv) {
      return `<span class="tok-key">${escapeHtml(kv[1])}</span><span class="tok-pun">${escapeHtml(kv[2])}</span>${highlightInlineTokens(kv[3], lang)}`;
    }
  }

  return highlightInlineTokens(line, lang);
}

function highlightInlineTokens(line: string, lang: string): string {
  const kwSet = LANG_KEYWORDS[lang];
  // Match strings, flags, URLs, numbers, identifiers, or single chars
  const re = /("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`[^`]*`|https?:\/\/[^\s"'`)]+|\$[A-Za-z_][A-Za-z0-9_:]*|--?[A-Za-z][A-Za-z0-9-]*|\b\d+(?:\.\d+)?\b|\b[A-Za-z_][A-Za-z0-9_]*\b|.)/g;
  let out = "";
  let m: RegExpExecArray | null;
  while ((m = re.exec(line)) !== null) {
    const tok = m[0];
    if (tok.startsWith('"') || tok.startsWith("'") || tok.startsWith("`")) {
      out += `<span class="tok-str">${escapeHtml(tok)}</span>`;
    } else if (tok.startsWith("http://") || tok.startsWith("https://")) {
      out += `<span class="tok-str">${escapeHtml(tok)}</span>`;
    } else if (tok.startsWith("$") && (lang === "powershell" || lang === "bash" || lang === "nginx")) {
      out += `<span class="tok-var">${escapeHtml(tok)}</span>`;
    } else if (tok.startsWith("-") && tok.length > 1 && (lang === "powershell" || lang === "bash")) {
      out += `<span class="tok-flag">${escapeHtml(tok)}</span>`;
    } else if (/^\d/.test(tok)) {
      out += `<span class="tok-num">${escapeHtml(tok)}</span>`;
    } else if (kwSet && (kwSet.has(tok) || (lang === "sql" && kwSet.has(tok.toUpperCase())))) {
      out += `<span class="tok-kw">${escapeHtml(tok)}</span>`;
    } else {
      out += escapeHtml(tok);
    }
  }
  return out;
}

function parseHighlightSpec(spec: string): Set<number> {
  const set = new Set<number>();
  for (const part of spec.split(",")) {
    const trimmed = part.trim();
    const range = trimmed.match(/^(\d+)-(\d+)$/);
    if (range) {
      const a = Number(range[1]);
      const b = Number(range[2]);
      for (let n = a; n <= b; n++) set.add(n);
    } else if (/^\d+$/.test(trimmed)) {
      set.add(Number(trimmed));
    }
  }
  return set;
}

// ---------------------------------------------------------------------------
// Inline Markdown renderer (XSS-safe: escapes all non-syntax text)
// ---------------------------------------------------------------------------
function sanitizeUrl(raw: string): string {
  const trimmed = raw.trim();
  if (/^(https?:|mailto:|\/|#|\.\/|\.\.\/)/i.test(trimmed)) return trimmed;
  if (!trimmed.includes(":")) return trimmed;
  return "#";
}

function renderInline(raw: string, internalLinks: string[]): string {
  // Split around inline code spans first so inner markdown isn't touched
  const parts = raw.split(/(`[^`]+`)/g);
  let out = "";
  for (const part of parts) {
    if (part.startsWith("`") && part.endsWith("`") && part.length >= 2) {
      out += `<code>${escapeHtml(part.slice(1, -1))}</code>`;
      continue;
    }
    let s = escapeHtml(part);

    // Images ![alt](url)
    s = s.replace(/!\[([^\]]*)\]\(([^)]+)\)/g, (_m, alt, url) => {
      const clean = sanitizeUrl(url.replace(/&amp;/g, "&"));
      return `<img src="${escapeHtml(clean)}" alt="${alt}" loading="lazy">`;
    });

    // Links [text](url)
    s = s.replace(/\[([^\]]+)\]\(([^)]+)\)/g, (_m, label, url) => {
      const decoded = url.replace(/&amp;/g, "&").trim();
      const clean = sanitizeUrl(decoded);
      const isExternal = /^https?:\/\//i.test(clean);
      if (!isExternal && !clean.startsWith("mailto:") && !clean.startsWith("#")) {
        internalLinks.push(clean);
      }
      if (isExternal) {
        return `<a href="${escapeHtml(clean)}" target="_blank" rel="noopener noreferrer" class="vp-ext-link">${label}</a>`;
      }
      return `<a href="${escapeHtml(clean)}">${label}</a>`;
    });

    // Bold + italic
    s = s.replace(/\*\*\*([^*]+)\*\*\*/g, "<strong><em>$1</em></strong>");
    // Bold
    s = s.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
    // Italic (avoid breaking snake_case)
    s = s.replace(/(^|[\s(])\*([^*]+)\*(?=[\s).,;:!?]|$)/g, "$1<em>$2</em>");
    // Strikethrough
    s = s.replace(/~~([^~]+)~~/g, "<del>$1</del>");
    out += s;
  }
  return out;
}

// ---------------------------------------------------------------------------
// Block parser
// ---------------------------------------------------------------------------
function renderBlocks(
  lines: string[],
  ctx: {
    headings: HeadingItem[];
    slugCounts: Map<string, number>;
    internalLinks: string[];
    sections: Array<{ heading: string; headingId: string; text: string }>;
    currentHeading: string;
    currentHeadingId: string;
    sectionBuf: string[];
  },
): string {
  const html: string[] = [];
  let i = 0;

  const flushSection = () => {
    const joined = ctx.sectionBuf.join(" ").replace(/\s+/g, " ").trim();
    if (joined.length > 0) {
      ctx.sections.push({
        heading: ctx.currentHeading,
        headingId: ctx.currentHeadingId,
        text: joined,
      });
    }
    ctx.sectionBuf = [];
  };

  const uniqueSlug = (base: string): string => {
    const count = ctx.slugCounts.get(base) ?? 0;
    ctx.slugCounts.set(base, count + 1);
    return count === 0 ? base : `${base}-${count}`;
  };

  while (i < lines.length) {
    const line = lines[i];
    if (line.trim() === "") {
      i++;
      continue;
    }

    // Fenced code blocks
    const fence = line.match(/^```([^\n]*)$/);
    if (fence) {
      const meta = fence[1].trim();
      const langMatch = meta.match(/^([a-zA-Z0-9_+-]+)/);
      const rawLang = langMatch ? langMatch[1] : "text";
      const titleMatch = meta.match(/\[([^\]]+)\]/);
      const hlMatch = meta.match(/\{([0-9,\s-]+)\}/);
      const hlLines = hlMatch ? parseHighlightSpec(hlMatch[1]) : new Set<number>();
      const normLang = normalizeLang(rawLang);
      i++;
      const codeLines: string[] = [];
      while (i < lines.length && !lines[i].startsWith("```")) {
        codeLines.push(lines[i]);
        i++;
      }
      if (i < lines.length) i++; // closing fence
      const rawCode = codeLines.join("\n");
      ctx.sectionBuf.push(rawCode.slice(0, 400));
      const highlighted = codeLines
        .map((cl, idx) => {
          const lineHtml = highlightLine(cl, normLang) || " ";
          const cls = hlLines.has(idx + 1) ? ' class="line highlighted"' : ' class="line"';
          return `<span${cls}>${lineHtml}</span>`;
        })
        .join("\n");
      const label = titleMatch ? titleMatch[1] : rawLang !== "text" ? rawLang : "text";
      html.push(
        `<div class="vp-code-block" data-lang="${escapeHtml(rawLang)}">` +
          `<div class="vp-code-header">` +
            `<span class="vp-code-lang">${escapeHtml(label)}</span>` +
            `<button type="button" class="vp-copy-btn" data-copy aria-label="Copy code">` +
              `${iconSvg("copy", 14, "icon-copy")}${iconSvg("check", 14, "icon-check")}` +
              `<span class="copy-label">Copy</span>` +
            `</button>` +
          `</div>` +
          `<pre><code>${highlighted}</code></pre>` +
        `</div>`,
      );
      continue;
    }

    // FMHY custom containers: ::: info|tip|warning|danger|details [title]
    const container = line.match(/^:::\s*(info|tip|warning|danger|details)(?:\s+(.*))?$/i);
    if (container) {
      const kind = container[1].toLowerCase();
      const customTitle = (container[2] ?? "").trim();
      i++;
      const inner: string[] = [];
      let depth = 1;
      while (i < lines.length) {
        if (/^:::\s*(info|tip|warning|danger|details)\b/i.test(lines[i])) {
          depth++;
          inner.push(lines[i]);
        } else if (lines[i].trim() === ":::") {
          depth--;
          if (depth === 0) {
            i++;
            break;
          }
          inner.push(lines[i]);
        } else {
          inner.push(lines[i]);
        }
        i++;
      }
      const innerHtml = renderBlocks(inner, ctx);
      if (kind === "details") {
        const sum = escapeHtml(customTitle || "Details");
        html.push(`<details class="custom-block details"><summary>${sum}</summary><div class="custom-block-body">${innerHtml}</div></details>`);
      } else {
        const iconName =
          kind === "tip" ? "lightbulb" : kind === "warning" ? "alert-triangle" : kind === "danger" ? "flame" : "info";
        const titleText = escapeHtml(customTitle || kind.toUpperCase());
        html.push(
          `<div class="custom-block ${kind}">` +
            `<p class="custom-block-title">${iconSvg(iconName, 16)}<span>${titleText}</span></p>` +
            `<div class="custom-block-body">${innerHtml}</div>` +
          `</div>`,
        );
      }
      continue;
    }

    // ATX Headings
    const heading = line.match(/^(#{1,6})\s+(.+?)\s*#*$/);
    if (heading) {
      const level = heading[1].length;
      const rawText = heading[2].trim();
      const plain = stripInlineMarkdown(rawText);
      const id = uniqueSlug(slugify(plain));
      if (level >= 2 && level <= 3) {
        flushSection();
        ctx.currentHeading = plain;
        ctx.currentHeadingId = id;
        ctx.headings.push({ level, text: plain, id });
      } else if (level === 1 && !ctx.currentHeading) {
        ctx.currentHeading = plain;
        ctx.currentHeadingId = id;
      }
      const anchor = level >= 2
        ? `<a class="header-anchor" href="#${escapeHtml(id)}" aria-label="Permalink to ${escapeHtml(plain)}">#</a>`
        : "";
      const inner = renderInline(rawText, ctx.internalLinks);
      const tabAttr = level >= 2 ? ' tabindex="-1"' : "";
      html.push(`<h${level} id="${escapeHtml(id)}"${tabAttr}>${inner}${anchor}</h${level}>`);
      i++;
      continue;
    }

    // Horizontal rule
    if (/^(-{3,}|\*{3,}|_{3,})\s*$/.test(line)) {
      html.push("<hr>");
      i++;
      continue;
    }

    // Blockquote
    if (line.startsWith(">")) {
      const qLines: string[] = [];
      while (i < lines.length && lines[i].startsWith(">")) {
        qLines.push(lines[i].replace(/^>\s?/, ""));
        i++;
      }
      const innerHtml = renderBlocks(qLines, ctx);
      html.push(`<blockquote>${innerHtml}</blockquote>`);
      continue;
    }

    // GFM Table
    if (
      i + 1 < lines.length &&
      line.includes("|") &&
      /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)+\|?\s*$/.test(lines[i + 1])
    ) {
      const splitRow = (row: string): string[] => {
        const t = row.trim().replace(/^\|/, "").replace(/\|$/, "");
        return t.split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, "|"));
      };
      const headers = splitRow(line);
      const aligns = splitRow(lines[i + 1]).map((cell) => {
        if (cell.startsWith(":") && cell.endsWith(":")) return "center";
        if (cell.endsWith(":")) return "right";
        return "left";
      });
      i += 2;
      const rows: string[][] = [];
      while (i < lines.length && lines[i].trim() !== "" && lines[i].includes("|")) {
        rows.push(splitRow(lines[i]));
        i++;
      }
      ctx.sectionBuf.push(headers.map(stripInlineMarkdown).join(" "));
      for (const r of rows) ctx.sectionBuf.push(r.map(stripInlineMarkdown).join(" "));

      const thead =
        "<thead><tr>" +
        headers
          .map((h, idx) => `<th style="text-align:${aligns[idx] ?? "left"}">${renderInline(h, ctx.internalLinks)}</th>`)
          .join("") +
        "</tr></thead>";
      const tbody =
        "<tbody>" +
        rows
          .map(
            (r) =>
              "<tr>" +
              headers
                .map((_, idx) => `<td style="text-align:${aligns[idx] ?? "left"}">${renderInline(r[idx] ?? "", ctx.internalLinks)}</td>`)
                .join("") +
              "</tr>",
          )
          .join("") +
        "</tbody>";
      html.push(`<div class="vp-table-wrap"><table>${thead}${tbody}</table></div>`);
      continue;
    }

    // Unordered or Ordered List (with 1-level nesting support + FMHY semantic classes)
    const listMatch = line.match(/^(\s*)([-*+]|\d+\.)\s+(.*)$/);
    if (listMatch) {
      const ordered = /\d+\./.test(listMatch[2]);
      const baseIndent = listMatch[1].length;
      const tag = ordered ? "ol" : "ul";
      const itemsHtml: string[] = [];

      while (i < lines.length) {
        const cur = lines[i];
        if (cur.trim() === "") {
          // Allow single blank line if next line is indented or same list marker
          if (i + 1 < lines.length && /^(\s*)([-*+]|\d+\.)\s+/.test(lines[i + 1])) {
            const nextIndent = lines[i + 1].match(/^(\s*)/)![1].length;
            if (nextIndent === baseIndent) {
              i++;
              continue;
            }
          }
          break;
        }
        const m = cur.match(/^(\s*)([-*+]|\d+\.)\s+(.*)$/);
        if (!m || m[1].length < baseIndent) break;
        if (m[1].length > baseIndent) {
          // Nested list attached to previous item
          const subLines: string[] = [];
          while (i < lines.length) {
            const s = lines[i];
            if (s.trim() === "") break;
            const sm = s.match(/^(\s*)([-*+]|\d+\.)\s+/);
            if (sm && sm[1].length <= baseIndent) break;
            subLines.push(s.slice(Math.min(s.length, baseIndent + 2)));
            i++;
          }
          const subHtml = renderBlocks(subLines, ctx);
          if (itemsHtml.length > 0) {
            itemsHtml[itemsHtml.length - 1] = itemsHtml[itemsHtml.length - 1].replace(/<\/li>$/, `${subHtml}</li>`);
          }
          continue;
        }
        const itemOrdered = /\d+\./.test(m[2]);
        if (itemOrdered !== ordered) break;

        let itemText = m[3];
        i++;
        // Gather continuation lines indented deeper than marker
        while (i < lines.length && lines[i].trim() !== "") {
          const next = lines[i];
          if (/^(\s*)([-*+]|\d+\.)\s+/.test(next)) break;
          if (/^(#{1,6}\s|```|:::|>)/.test(next)) break;
          if (next.match(/^(\s*)/)![1].length >= baseIndent + 2) {
            itemText += " " + next.trim();
            i++;
          } else {
            break;
          }
        }

        // FMHY semantic markers & checkboxes
        const classes: string[] = [];
        let prefix = "";
        if (/^\[[xX]\]\s+/.test(itemText)) {
          prefix = `<input type="checkbox" checked disabled aria-label="Completed"> `;
          itemText = itemText.replace(/^\[[xX]\]\s+/, "");
          classes.push("task-item");
        } else if (/^\[\s\]\s+/.test(itemText)) {
          prefix = `<input type="checkbox" disabled aria-label="Pending"> `;
          itemText = itemText.replace(/^\[\s\]\s+/, "");
          classes.push("task-item");
        } else if (itemText.startsWith("⭐")) {
          classes.push("starred");
          prefix = `<span class="fmhy-marker fmhy-star" title="Recommended">${iconSvg("star", 14)}</span>`;
          itemText = itemText.replace(/^⭐\s*/, "");
        } else if (itemText.startsWith("🌐")) {
          classes.push("index-item");
          prefix = `<span class="fmhy-marker fmhy-index" title="Index / Hub">${iconSvg("globe", 14)}</span>`;
          itemText = itemText.replace(/^🌐\s*/, "");
        } else if (itemText.startsWith("🔁")) {
          classes.push("section-link");
          prefix = `<span class="fmhy-marker fmhy-repeat" title="Section Link">${iconSvg("repeat", 14)}</span>`;
          itemText = itemText.replace(/^🔁\s*/, "");
        } else if (itemText.startsWith("⚡")) {
          classes.push("cli-cmd");
          prefix = `<span class="fmhy-marker fmhy-cli" title="CLI Command">${iconSvg("zap", 14)}</span>`;
          itemText = itemText.replace(/^⚡\s*/, "");
        }

        ctx.sectionBuf.push(stripInlineMarkdown(itemText));
        const clsAttr = classes.length > 0 ? ` class="${classes.join(" ")}"` : "";
        itemsHtml.push(`<li${clsAttr}>${prefix}${renderInline(itemText, ctx.internalLinks)}</li>`);
      }
      html.push(`<${tag}>${itemsHtml.join("")}</${tag}>`);
      continue;
    }

    // Paragraph
    const pLines: string[] = [];
    while (i < lines.length && lines[i].trim() !== "") {
      const next = lines[i];
      if (/^(#{1,6}\s|```|:::|>|([-*+]|\d+\.)\s|(-{3,}|\*{3,}|_{3,})\s*$)/.test(next)) break;
      if (
        i + 1 < lines.length &&
        next.includes("|") &&
        /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)+\|?\s*$/.test(lines[i + 1])
      ) {
        break;
      }
      pLines.push(next.trim());
      i++;
    }
    const pText = pLines.join(" ");
    ctx.sectionBuf.push(stripInlineMarkdown(pText));
    html.push(`<p>${renderInline(pText, ctx.internalLinks)}</p>`);
  }

  flushSection();
  return html.join("\n");
}

export function parseMarkdown(source: string): ParsedMarkdown {
  const { frontmatter, body } = splitFrontmatter(source);
  const ctx = {
    headings: [] as HeadingItem[],
    slugCounts: new Map<string, number>(),
    internalLinks: [] as string[],
    sections: [] as Array<{ heading: string; headingId: string; text: string }>,
    currentHeading: frontmatter.title ?? "Overview",
    currentHeadingId: "",
    sectionBuf: [] as string[],
  };
  const html = renderBlocks(body.split("\n"), ctx);
  return {
    frontmatter,
    html,
    headings: ctx.headings,
    internalLinks: ctx.internalLinks,
    sections: ctx.sections,
  };
}
