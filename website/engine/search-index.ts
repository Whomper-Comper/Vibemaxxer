import type { SearchSection } from "./types.ts";

export interface SearchIndexEntry {
  id: string;
  title: string;
  section: string;
  category: string;
  icon: string;
  url: string;
  snippet: string;
  q: string;
}

export function buildSearchIndex(sections: SearchSection[]): SearchIndexEntry[] {
  return sections.map((s) => {
    const clean = s.text.replace(/\s+/g, " ").trim();
    const snippet = clean.length > 180 ? `${clean.slice(0, 177).trimEnd()}...` : clean;
    const q = `${s.pageTitle} ${s.heading} ${s.category} ${clean.slice(0, 600)}`.toLowerCase();
    return {
      id: s.id,
      title: s.pageTitle,
      section: s.heading,
      category: s.category,
      icon: s.icon,
      url: s.url,
      snippet,
      q,
    };
  });
}
