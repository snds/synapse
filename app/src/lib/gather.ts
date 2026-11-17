// "Gather what I already know" (Stage L item L1.7, plan 18 §3.1; SY-03's main column): what the
// draft page says about a gathering. Plain functions, so `npm test` checks them with no browser.
import type { GatherSource } from "../generated/GatherSource.ts";
import type { Gathering } from "../generated/Gathering.ts";

export type GatherKind = "note" | "skill";

/**
 * The topic of a request to gather, or null when the words ask for something else:
 * "Gather what I already know about release notes" → "release notes".
 */
export function gatherTopic(prompt: string): string | null {
  const m = /^\s*gather\s+(?:up\s+)?what\s+(?:i|we)\s+(?:already\s+)?know\s+(?:about|on)\s+(.+?)[\s.?!]*$/is.exec(prompt);
  if (!m) return null;
  const topic = m[1].replace(/\s+/g, " ").trim().replace(/^["“']|["”']$/g, "");
  return topic ? topic : null;
}

/** The page's title from the topic: its first letter raised ("Release notes"). */
export function draftTitle(topic: string): string {
  const t = topic.trim();
  return t ? t[0].toLocaleUpperCase() + t.slice(1) : "New draft";
}

/** A hash as the table shows it: its kind and the first twelve characters ("sha256:9f2c41ab03de"). */
export function shortHash(hash: string): string {
  const [kind, value] = hash.includes(":") ? hash.split(":", 2) : ["", hash];
  return `${kind ? `${kind}:` : ""}${value.slice(0, 12)}`;
}

/** About how many tokens a text is: four bytes a token, as the engine counts. */
export function tokens(text: string): number {
  return Math.ceil(new TextEncoder().encode(text).length / 4);
}

/** The draft's overline: "Workspace // New note // draft". */
export function overline(g: Pick<Gathering, "kind" | "state">): string {
  return `Workspace // New ${g.kind} // ${g.state === "proposed" ? "proposal" : "draft"}`;
}

/** The code block's label: the path, what it is, and its size ("08-knowledge/…/x.md // draft // 312 tok"). */
export function blockLabel(g: Pick<Gathering, "path" | "text" | "state">): string {
  const what = g.state === "proposed" ? "proposed" : g.state === "drafting" ? "outline" : "draft";
  return `${g.path ?? "No place yet"} // ${what} // ${tokens(g.text ?? "")} tok`;
}

/** The plain sentence under the title: what the page holds and that nothing is saved. */
export function subtitle(g: Pick<Gathering, "state" | "sources">): string {
  switch (g.state) {
    case "drafting":
      return `Writing from ${g.sources.length} local ${g.sources.length === 1 ? "source" : "sources"}. Nothing is saved.`;
    case "proposed":
      return "Drafted from your workspace. Saved as a proposal; nothing is written until you approve it.";
    case "nothing-found":
      return "Nothing in your workspace or your switched-on sources mentions this yet.";
    case "refused":
      return "The draft didn't pass its checks, so nothing was proposed.";
    case "failed":
      return "The agent stopped before the draft was written. Nothing was proposed.";
  }
}

/** The head's status badge. */
export function stateLabel(g: Pick<Gathering, "state">): string {
  const words: Record<Gathering["state"], string> = {
    drafting: "Writing",
    proposed: "Proposal saved",
    "nothing-found": "Nothing found",
    refused: "Not proposed",
    failed: "Stopped",
  };
  return words[g.state];
}

/** The sources table's title: what it found while writing, what it used once written. */
export const sourcesTitle = (g: Pick<Gathering, "state">): string =>
  g.state === "proposed" ? "Sources it used // all local" : "Sources it found // all local";

/** Where one source is: the workspace's own path, or the source's id and its key. */
export function whereOf(s: Pick<GatherSource, "source" | "path">): string {
  return s.source === "workspace" ? s.path : `${s.source} · ${s.path}`;
}

/** Whether "Make it a skill" is offered: a note that was drafted (written or not) from sources. */
export const offersSkill = (g: Pick<Gathering, "kind" | "state">): boolean =>
  g.kind === "note" && (g.state === "proposed" || g.state === "refused");
