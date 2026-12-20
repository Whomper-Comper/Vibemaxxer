import * as path from "node:path";
import type { SiteConfig } from "./engine/types.ts";

const webRoot = path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1"));

export const config: SiteConfig = {
  siteId: "vx",
  title: "Vibemaxxer — Docs (vx.numb.dev)",
  shortTitle: "vx.numb.dev",
  description: "Documentation for Vibemaxxer: 4 merged Rust agent CLIs, 16 global rules, 11 skills, 2 hooks, 4 actions, Discord MCP, and 3 native egui GUIs.",
  baseUrl: "https://vx.numb.dev",
  logo: "/assets/favicon.svg",
  favicon: "/assets/favicon.svg",
  heroEmblem: "/assets/vx-logo.svg",
  apiBase: "",
  repoUrl: "https://github.com/Whomper-Comper/Vibemaxxer",
  editUrlBase: "https://github.com/Whomper-Comper/Vibemaxxer/edit/main/website/content",
  nav: [
    { text: "Quick Start", link: "/guide/quick-start", icon: "rocket" },
    { text: "CLIs", link: "/cli/", icon: "terminal" },
    { text: "Rules & Skills", link: "/agent/rules", icon: "shield-check" },
    {
      text: "Components",
      icon: "boxes",
      items: [
        { text: "Tesla (Tests & Hygiene)", link: "/cli/tesla", icon: "shield-check" },
        { text: "Radiant (Map & Trail)", link: "/cli/radiant", icon: "radar" },
        { text: "Pharos (Env & Tokens)", link: "/cli/pharos", icon: "compass" },
        { text: "Magnetar (Clean & Ports)", link: "/cli/magnetar", icon: "trash-2" },
        { text: "Discord-Antigravity-MCP", link: "/discord-mcp/", icon: "discord" },
        { text: "Native egui GUIs", link: "/gui/launcher", icon: "monitor" },
      ],
    },
    { text: "numb.dev", link: "https://numb.dev", icon: "globe", external: true },
  ],
  sidebarTop: [
    { text: "Quick Start", link: "/guide/quick-start", icon: "rocket" },
    { text: "Architecture", link: "/guide/architecture", icon: "layers" },
    { text: "CLI Quick Router", link: "/cli/", icon: "terminal" },
  ],
  sidebarGroups: [
    {
      text: "Core Agent CLIs",
      items: [
        { text: "Task → Tool Router", link: "/cli/", icon: "compass" },
        { text: "Tesla", link: "/cli/tesla", icon: "shield-check", badge: "RUST" },
        { text: "Radiant", link: "/cli/radiant", icon: "radar", badge: "RUST" },
        { text: "Pharos", link: "/cli/pharos", icon: "search", badge: "RUST" },
        { text: "Magnetar", link: "/cli/magnetar", icon: "trash-2", badge: "RUST" },
      ],
    },
    {
      text: "Agent Instructions & Flow",
      items: [
        { text: "16 Universal Rules", link: "/agent/rules", icon: "file-text" },
        { text: "11 Skills", link: "/agent/skills", icon: "sparkles" },
        { text: "Lifecycle Hooks", link: "/agent/hooks", icon: "lock" },
        { text: "Action Playbooks", link: "/agent/actions", icon: "play" },
        { text: "finish-push Ship Flow", link: "/agent/finish-push", icon: "git-commit" },
      ],
    },
    {
      text: "Desktop GUIs & Discord",
      items: [
        { text: "Antigravity Launcher", link: "/gui/launcher", icon: "folder-tree" },
        { text: "Czkawka-Lite", link: "/gui/czkawka-lite", icon: "hard-drive" },
        { text: "Bot Control Panel", link: "/gui/bot-panel", icon: "server" },
        { text: "Discord-Antigravity-MCP", link: "/discord-mcp/", icon: "discord" },
      ],
    },
    {
      text: "Maintainers & Links",
      items: [
        { text: "Toolkit Guide", link: "/guide/toolkit-guide", icon: "wrench" },
        { text: "CLI Installer", link: "/guide/installer", icon: "package" },
        { text: "numb.dev Portal", link: "https://numb.dev", icon: "globe", external: true },
        { text: "Helios Live", link: "https://helios.numb.dev", icon: "trophy", external: true },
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
