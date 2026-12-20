export interface NavLink {
  text: string;
  link: string;
  icon?: string;
  external?: boolean;
}

export interface NavDropdown {
  text: string;
  icon?: string;
  items: NavLink[];
}

export type NavItem = NavLink | NavDropdown;

export interface SidebarItem {
  text: string;
  link: string;
  icon?: string;
  badge?: string;
  external?: boolean;
}

export interface SidebarGroup {
  text: string;
  icon?: string;
  collapsed?: boolean;
  items: SidebarItem[];
}

export interface SocialLink {
  icon: "github" | "discord" | "globe" | "mail";
  href: string;
  label: string;
}

export interface HeroAction {
  text: string;
  link: string;
  theme?: "brand" | "alt";
  external?: boolean;
}

export interface FeaturedCard {
  slug: string;
  title: string;
  badge?: string;
  accent?: string;
  icon?: string;
  details: string;
  meta?: string;
  links: Array<{ text: string; href: string; primary?: boolean; external?: boolean }>;
  githubRepo?: string;
}

export interface FeatureCard {
  title: string;
  details: string;
  link: string;
  icon: string;
  color?: string;
  external?: boolean;
}

export interface Frontmatter {
  title?: string;
  subtitle?: string;
  description?: string;
  layout?: "home" | "doc" | "page";
  category?: string;
  icon?: string;
  badge?: string;
  badgeLink?: string;
  toc?: boolean;
  feedback?: boolean;
  editPath?: string;
  prev?: { text: string; link: string } | false;
  next?: { text: string; link: string } | false;
  hero?: {
    name: string;
    tagline: string;
    imageAlt?: string;
    actions?: HeroAction[];
  };
  featuredTitle?: string;
  featured?: FeaturedCard[];
  featuresTitle?: string;
  features?: FeatureCard[];
}

export interface HeadingItem {
  level: number;
  text: string;
  id: string;
}

export interface SearchSection {
  id: string;
  pageTitle: string;
  pageUrl: string;
  category: string;
  icon: string;
  heading: string;
  headingId: string;
  url: string;
  snippet: string;
  text: string;
}

export interface SiteConfig {
  siteId: "numb" | "vx";
  title: string;
  shortTitle: string;
  description: string;
  baseUrl: string;
  logo?: string;
  favicon?: string;
  heroEmblem?: string;
  apiBase?: string;
  repoUrl?: string;
  editUrlBase?: string;
  nav: NavItem[];
  sidebarTop?: SidebarItem[];
  sidebarGroups: SidebarGroup[];
  socialLinks: SocialLink[];
  footer: {
    line1: string;
    line2: string;
    links?: Array<{ text: string; href: string; external?: boolean }>;
  };
  sidebarLegend?: Array<{ kind: "starred" | "index" | "section" | "cli"; label: string }>;
  contentDir: string;
  assetsDir?: string;
  outDir: string;
  defaultAppearance?: "dark" | "light" | "amoled" | "system";
  defaultTheme?: "swarm" | "turquoise" | "carnation" | "cerise" | "meadow" | "merlin" | "violet";
  defaultPreset?: "default" | "catppuccin" | "dracula" | "monochrome" | "pvzf";
}
