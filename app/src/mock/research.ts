// Sample data for "Research my public work" (Stage L item L6.3; SY-83): the service's
// `research_links` and `research_run` as the engine answers them, for SY-83's links. In a plain
// browser nothing is fetched and no agent app is connected, so `research_ask` fails and the
// screen keeps Synapse's own findings.

const budget = { pages: 12, pages_per_link: 4, bytes: 2_000_000, page_bytes: 500_000, seconds: 30 };

const PRIVATE = /^(localhost|127\.|10\.|192\.168\.)|\.(local|internal|corp|lan)(\/|$)/i;

function link(given: string) {
  const g = given.trim();
  const bare = g.replace(/^https?:\/\//i, "");
  if (/^[a-z]+:/i.test(bare) && !/^[^/]+:\d+/.test(bare)) return { given: g, url: null, shown: g, reads: "Only web links are read", refused: true };
  if (/@/.test(bare.split("/")[0])) return { given: g, url: null, shown: g, reads: "A link with a sign-in name isn't read", refused: true };
  if (/[?&](token|key|secret|sig|auth|code)=/i.test(bare)) return { given: g, url: null, shown: bare, reads: "A link that carries a key or token isn't read", refused: true };
  if (PRIVATE.test(bare) || !bare.split("/")[0].includes(".")) return { given: g, url: null, shown: bare, reads: "A private address isn't public work", refused: true };
  return { given: g, url: /^https?:\/\//i.test(g) ? g : `https://${g}`, shown: bare.replace(/\/$/, ""), reads: "This page and up to 3 more under it", refused: false };
}

const finding = (id: string, fact: string, shown: string, place: string, sure: boolean, template: string | null) => ({
  id, fact, source: `https://${shown}`, shown, place, sure, template, by: "synapse",
});

/** The sample's answer to a research method, or undefined for any other method. */
export function researchApi(method: string, p: Record<string, unknown>): unknown {
  const given = Array.isArray(p.links) ? (p.links as string[]).filter((l) => typeof l === "string" && l.trim()) : [];
  switch (method) {
    case "research_links":
      return { links: given.map(link), budget };
    case "research_run": {
      const links = given.map(link);
      const read = links.filter((l) => !l.refused);
      const first = read[0]?.shown ?? "github.com/snds/workspace";
      const last = read[read.length - 1]?.shown ?? first;
      return {
        id: "r-sample",
        links: links.map((l) => ({ given: l.given, shown: l.shown, state: l.refused ? "refused" : "read", pages: l.refused ? 0 : 2, note: l.refused ? l.reads : "Read 2 pages" })),
        findings: read.length === 0 ? [] : [
          finding("agent-workspace", "Builds a workspace for AI agents", last, "description", true, "agent-workspace"),
          finding("markdown-notes", "Keeps notes in plain markdown", last, "a heading", true, "markdown-notes"),
          finding("design-systems", "Works on design systems", last, "paragraph 4", true, "design-systems"),
          finding("python", "Writes Python", first, "paragraph 2", false, "python"),
        ],
        dropped: { no_source: read.length === 0 ? 0 : 1, private: 0, copied: 0 },
        used: { pages: read.length * 2, requests: read.length * 3, bytes: read.length * 48_000, seconds: 2 },
        budget,
      };
    }
    case "research_ask":
      throw new Error("No agent app is connected in the sample.");
    default:
      return undefined;
  }
}
