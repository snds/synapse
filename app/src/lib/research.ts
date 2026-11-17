// Research my public work (Stage L item L6.3; SY-83): the plain parts, so `npm test` checks them
// with no browser. The engine is `sy_plan::research`; the service's methods are `research_links`,
// `research_run`, `research_ask` and `research_said`. What the person keeps goes to
// `interview_plan` as `found` (or their pasted bio as `bio`); nothing else reaches the setup.
// The step is kept in this browser's storage, beside the interview, so "Save and exit" comes back.
import type { ResearchBudget } from "../generated/ResearchBudget.ts";
import type { ResearchDropped } from "../generated/ResearchDropped.ts";
import type { ResearchFinding } from "../generated/ResearchFinding.ts";
import type { ResearchKept } from "../generated/ResearchKept.ts";

/** The research step as this window holds it. */
export type Saved = {
  /** The links as the person typed them. */
  links: string[];
  /** The last run's id, findings and drops; none before a search. */
  run: { id: string; findings: ResearchFinding[]; dropped: ResearchDropped } | null;
  /** The findings ticked to keep, by id. */
  kept: string[];
  /** `links`, or `bio` when a short bio is pasted instead. */
  mode: "links" | "bio";
  bio: string;
  /** What the person chose when they left the step: kept results, a bio, or skipped. */
  done: "kept" | "bio" | "skipped" | null;
  /** "Let my agent read these pages": off until the person ticks it. */
  agent: boolean;
};

export const EMPTY: Saved = { links: [], run: null, kept: [], mode: "links", bio: "", done: null, agent: false };

const STORE = "sy.research";
/** The most links one search reads, as the engine counts them. */
export const MAX_LINKS = 5;

export function load(storage: Pick<Storage, "getItem"> | undefined): Saved {
  try {
    const raw = storage?.getItem(STORE);
    if (!raw) return EMPTY;
    const v = JSON.parse(raw) as Saved;
    return Array.isArray(v.links) && Array.isArray(v.kept) ? { ...EMPTY, ...v, agent: v.agent === true } : EMPTY;
  } catch {
    return EMPTY;
  }
}

export function save(storage: Pick<Storage, "setItem" | "removeItem"> | undefined, s: Saved): void {
  try {
    storage?.setItem(STORE, JSON.stringify(s));
  } catch {
    // Not saved: the step goes on in this window.
  }
}

/** Forget the step: a new interview starts it again. */
export function clear(storage: Pick<Storage, "removeItem"> | undefined): void {
  try {
    storage?.removeItem(STORE);
  } catch {
    // Nothing kept.
  }
}

/** The web links in the interview's research answer, as the person wrote them. */
export function linksIn(text: string): string[] {
  const out: string[] = [];
  for (const w of text.split(/\s+/)) {
    const t = w.replace(/^[(<"']+|[)>"',;.!?]+$/g, "");
    if (/^https?:\/\/\S+$/i.test(t) && !out.includes(t)) out.push(t);
  }
  return out.slice(0, MAX_LINKS);
}

/** The links to start from: the ones saved here, or the interview's, or one blank field. */
export function startLinks(saved: Saved, answer: string | undefined): string[] {
  if (saved.links.length > 0) return saved.links;
  const found = linksIn(answer ?? "");
  return found.length > 0 ? found : [""];
}

/** The links worth sending: trimmed, with blank ones left out. */
export const filled = (links: string[]): string[] => links.map((l) => l.trim()).filter((l) => l.length > 0);

/** A new run's findings: the sure ones start ticked, unsure ones unticked. */
export function ran(s: Saved, run: { id: string; findings: ResearchFinding[]; dropped: ResearchDropped }): Saved {
  return { ...s, run, kept: run.findings.filter((f) => f.sure).map((f) => f.id), done: null };
}

/** The agent's checked findings, added to the run unticked; their drops are added to the count. */
export function added(s: Saved, findings: ResearchFinding[], dropped: ResearchDropped): Saved {
  if (!s.run) return s;
  const have = new Set(s.run.findings.map((f) => f.fact.toLowerCase()));
  const fresh = findings.filter((f) => !have.has(f.fact.toLowerCase())).map((f) => ({ ...f, id: `${s.run!.id}:${f.id}` }));
  const d = s.run.dropped;
  return {
    ...s,
    run: {
      ...s.run,
      findings: [...s.run.findings, ...fresh],
      dropped: { no_source: d.no_source + dropped.no_source, private: d.private + dropped.private, copied: d.copied + dropped.copied },
    },
  };
}

export function toggle(s: Saved, id: string, on: boolean): Saved {
  const kept = s.kept.filter((k) => k !== id);
  return { ...s, kept: on ? [...kept, id] : kept };
}

/** The findings kept, as `interview_plan` takes them. */
export function keptOf(s: Saved): ResearchKept[] {
  const on = new Set(s.kept);
  return (s.run?.findings ?? []).filter((f) => on.has(f.id)).map((f) => ({ fact: f.fact, source: f.source, template: f.template }));
}

/** What the setup gets from this step: kept findings, a bio, or nothing. */
export function extraOf(s: Saved): { found?: ResearchKept[]; bio?: string } {
  if (s.done === "kept") {
    const found = keptOf(s);
    return found.length > 0 ? { found } : {};
  }
  if (s.done === "bio" && s.bio.trim()) return { bio: s.bio.trim() };
  return {};
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** The line under a finding: its page and place, and "unsure" when it is. */
export const sourceLine = (f: ResearchFinding): string => `Source: ${f.shown} · ${f.place}${f.sure ? "" : " · unsure"}`;

/** What wasn't shown, or null when nothing was dropped. */
export function droppedLine(d: ResearchDropped | undefined): string | null {
  if (!d) return null;
  const parts: string[] = [];
  if (d.no_source) parts.push(`${plural(d.no_source, "guess", "guesses")} with no source`);
  if (d.private) parts.push(`${plural(d.private, "result")} with private details`);
  if (d.copied) parts.push(`${plural(d.copied, "result")} copied word for word`);
  return parts.length ? `Dropped: ${parts.join(" · ")}` : null;
}

/** The footer's state line. */
export function footerLine(s: Saved): string {
  if (s.mode === "bio") return "Step 2 of 4 · optional · a short bio instead";
  const total = s.run?.findings.length ?? 0;
  if (!s.run) return "Step 2 of 4 · optional · nothing searched yet";
  return `Step 2 of 4 · optional · ${s.kept.length} of ${total} results kept`;
}

/** The main button's words. */
export function keepLabel(s: Saved): string {
  if (s.mode === "bio") return "Use this bio";
  return s.kept.length === 0 ? "Continue with none" : `Keep ${plural(s.kept.length, "result")}`;
}

/** The limits, stated beside the links. */
export function budgetLine(b: ResearchBudget): string {
  const mb = Math.round((b.bytes / 1_000_000) * 10) / 10;
  return `Up to ${b.pages} pages, ${mb} MB and ${b.seconds} seconds. No sign-in, no cookies. Follows each site's robots.txt.`;
}

/** The consent control's line under it: what goes where. */
export const consentLine = (app: string): string => `The page text, without contact details, goes to ${app}.`;

/** Whether the agent may read the pages: only when the person ticked it and an agent app is connected. */
export const agentMayRead = (s: Saved, connected: boolean): boolean => s.agent === true && connected;
