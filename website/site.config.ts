import * as path from "node:path";
import type { SiteConfig } from "./engine/types.ts";

const webRoot = path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1"));

export const config: SiteConfig = {
  siteId: "vx",
  title: "Vibemaxxer — Docs (vx.numb.dev)",
  shortTitle: "vx.numb.dev",
  description: "Commands, shared instructions and a safety guard for coding with AI agents on Windows. One setup for Antigravity and Claude Code, also inside T3 Code.",
  baseUrl: "https://vx.numb.dev",
  logo: "/assets/favicon.svg",
  favicon: "/assets/favicon.svg",
  heroEmblem: "/assets/vx-logo.svg",
  apiBase: "",
  repoUrl: "https://github.com/Whomper-Comper/Vibemaxxer",
  editUrlBase: "https://github.com/Whomper-Comper/Vibemaxxer/edit/main/website/content",
  nav: [
    { text: "Quick Start", link: "/guide/quick-start", icon: "rocket" },
    { text: "Commands", link: "/cli/", icon: "terminal" },
    { text: "For Agents", link: "/agent/rules", icon: "shield-check" },
    {
      text: "More",
      icon: "boxes",
      items: [
        { text: "T3 Code", link: "/guide/t3-code", icon: "layers" },
        { text: "Tesla", link: "/cli/tesla", icon: "shield-check" },
        { text: "Radiant", link: "/cli/radiant", icon: "radar" },
        { text: "Pharos", link: "/cli/pharos", icon: "search" },
        { text: "Magnetar", link: "/cli/magnetar", icon: "activity" },
        { text: "Dyson", link: "/cli/dyson", icon: "folder-tree" },
        { text: "Chompzilla", link: "/cli/chompzilla", icon: "database" },
        { text: "Window Apps", link: "/gui/launcher", icon: "monitor" },
        { text: "Discord-Antigravity-MCP", link: "/discord-mcp/", icon: "discord" },
      ],
    },
    { text: "numb.dev", link: "https://numb.dev", icon: "globe", external: true },
  ],
  sidebarTop: [
    { text: "Quick Start", link: "/guide/quick-start", icon: "rocket" },
    { text: "How It Fits Together", link: "/guide/architecture", icon: "layers" },
    { text: "Which Command?", link: "/cli/", icon: "compass" },
  ],
  sidebarGroups: [
    {
      text: "Guide",
      items: [
        { text: "Quick Start", link: "/guide/quick-start", icon: "rocket" },
        { text: "How It Fits Together", link: "/guide/architecture", icon: "layers" },
        { text: "T3 Code", link: "/guide/t3-code", icon: "layers" },
        { text: "Changing Vibemaxxer", link: "/guide/toolkit-guide", icon: "wrench" },
        { text: "Installer", link: "/guide/installer", icon: "package" },
      ],
    },
    {
      text: "Commands",
      items: [
        { text: "Which Command?", link: "/cli/", icon: "compass" },
        { text: "Tesla", link: "/cli/tesla", icon: "shield-check" },
        { text: "Radiant", link: "/cli/radiant", icon: "radar" },
        { text: "Pharos", link: "/cli/pharos", icon: "search" },
        { text: "Magnetar", link: "/cli/magnetar", icon: "activity" },
        { text: "Dyson", link: "/cli/dyson", icon: "folder-tree" },
        { text: "Chompzilla", link: "/cli/chompzilla", icon: "database" },
      ],
    },
    {
      text: "For Agents",
      items: [
        { text: "Rules", link: "/agent/rules", icon: "file-text" },
        { text: "Skills", link: "/agent/skills", icon: "sparkles" },
        { text: "Safety Guard & Pings", link: "/agent/hooks", icon: "lock" },
        { text: "Playbooks", link: "/agent/actions", icon: "play" },
        { text: "finish-push", link: "/agent/finish-push", icon: "git-commit" },
      ],
    },
    {
      text: "Window Apps & Deprecated",
      items: [
        { text: "Project Library", link: "/gui/launcher", icon: "folder-tree" },
        { text: "Czkawka-Lite", link: "/gui/czkawka-lite", icon: "hard-drive" },
        { text: "Bot Control Panel", link: "/gui/bot-panel", icon: "server" },
        { text: "Discord-Antigravity-MCP", link: "/discord-mcp/", icon: "discord", badge: "OLD" },
      ],
    },
  ],
  socialLinks: [
    { icon: "github", href: "https://github.com/Whomper-Comper/Vibemaxxer", label: "GitHub" },
  ],
  footer: {
    line1: "Vibemaxxer Documentation · Built with ANT",
    line2: "© 2026 vx.numb.dev · Part of numb.dev.",
    links: [
      { text: "numb.dev", href: "https://numb.dev", external: true },
      { text: "helios.numb.dev", href: "https://helios.numb.dev", external: true },
    ],
  },
  contentDir: path.join(webRoot, "content"),
  assetsDir: path.join(webRoot, "assets"),
  outDir: path.join(webRoot, "dist"),
  defaultAppearance: "dark",
  defaultTheme: "violet",
  defaultPreset: "default",
};
