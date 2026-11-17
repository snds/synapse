// "Gather what I already know" in a plain browser (L1.7, SY-03): a gathering that finds six local
// sources, writes for a few seconds as a real run does, then leaves a proposal, so the draft page
// and its sources table can be tried. A topic with "nothing" in it finds nothing.
import type { GatherSource } from "../generated/GatherSource.ts";
import type { Gathering } from "../generated/Gathering.ts";
import type { SavedProposal } from "../lib/engine.ts";

type Planned = { g: Gathering; at: number; done: boolean };
const all = new Map<string, Planned>();
let counter = 0;

const hash = (seed: string) => `sha256:${Array.from({ length: 64 }, (_, i) => "0123456789abcdef"[(seed.charCodeAt(i % seed.length) + i * 7) % 16]).join("")}`;

const SOURCES: [string, string, string, string][] = [
  ["workspace", "07-projects/32-warpcore/RELEASE.md", "RELEASE", "The format and order"],
  ["workspace", "07-projects/28-lockdown/RELEASE.md", "RELEASE", 'The "who it affects" line'],
  ["workspace", "03-skills/session-end", "session-end", "Version and commit range"],
  ["superpowers", "skills/finishing-a-branch", "finishing-a-branch", "When to write the note"],
  ["workspace", "06-context/session-log-archive.md", "session-log-archive", "4 past release sessions"],
  ["workspace", "06-context/session-log.md", "session-log", "The log line habit"],
];

const slug = (t: string) => t.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "draft";
const title = (t: string) => t.replace(/\b\w/g, (c) => c.toUpperCase());

function outline(topic: string, kind: Gathering["kind"]): string {
  const head = kind === "skill" ? `---\nname: ${slug(topic)}\ndescription: What this workspace already knows about ${topic}, as steps to follow.\ntier: spoke\n---\n\n# ${title(slug(topic).replace(/-/g, " "))}\n` : `---\ntitle: ${title(topic)}\nstatus: draft\n---\n\n# ${title(topic)}\n`;
  return `${head}\n> **To be written.** Drafted by the harness compiler for a gathering from this workspace's own knowledge.\n\n## Summary\n\n_(the finding in two or three sentences)_\n\n## Sources & further reading\n\n_(the references)_\n`;
}

function written(topic: string, kind: Gathering["kind"], sources: GatherSource[]): string {
  const head = outline(topic, kind).split("\n> **To be written.**")[0];
  const lines = sources.map((s) => `${s.n}. \`${s.path}\` (from ${s.source}, \`${s.hash}\`) — ${s.took}`).join("\n");
  return `${head}
## What a release note holds

- One line on what changed, in plain words. [1] [2]
- Who it affects, and what they must do. [2]
- Version, date and the commit range. [3] [4]

## Where it goes

- RELEASE.md in the repo, newest first. [1] [5]
- One line in the session log. [6]

Warpcore puts the date first and Lockdown puts it last; this follows Warpcore, the newer one. [1] [2]

## Sources

${lines}
`;
}

function path(topic: string, kind: Gathering["kind"]): string {
  return kind === "skill" ? `03-skills/${slug(topic)}/SKILL.md` : `08-knowledge/writing/${slug(topic)}.md`;
}

function step(p: Planned, now: number, proposals: SavedProposal[]): Gathering {
  if (p.done || p.g.state !== "drafting" || now - p.at < 3500) return p.g;
  const sources = p.g.sources.map((s, i) => ({ ...s, took: SOURCES[i]?.[3] ?? "named in the draft" }));
  const text = written(p.g.topic, p.g.kind, sources);
  const id = `9${String(++counter).padStart(2, "0")}-gather-${slug(p.g.topic)}`;
  const file = p.g.path ?? path(p.g.topic, p.g.kind);
  proposals.push({
    id, title: `Add ${p.g.kind === "skill" ? `${slug(p.g.topic)} (skill)` : file.split("/").pop()}`,
    why: `A ${p.g.kind === "skill" ? "skill" : "knowledge note"} drafted from what the workspace already knows about "${p.g.topic}": ${sources.length} local sources, each named with its path and hash in the file's Sources. (proposed by claude-code through Synapse's MCP tools)`,
    created: new Date().toISOString(), state: "proposed", files: [file], written: [],
  });
  p.g = { ...p.g, state: "proposed", text, sources, proposal: id };
  p.done = true;
  return p.g;
}

/** Answers the `gather_*` methods; anything else is left to the rest of the sample. */
export function gatherApi(method: string, p: Record<string, unknown>, proposals: SavedProposal[]): unknown {
  switch (method) {
    case "gather_start": {
      const topic = String(p.topic ?? "").trim();
      if (!topic) throw new Error("say what to gather: a few words on the topic");
      const kind = p.kind === "skill" ? "skill" : "note";
      const id = `gather-sample-${Date.now()}-${all.size}`;
      const nothing = /nothing/i.test(topic);
      const sources: GatherSource[] = nothing ? [] : SOURCES.map(([source, at, name], i) => ({ n: i + 1, source, path: at, hash: hash(at), name, took: null }));
      const g: Gathering = {
        id, topic, kind, state: nothing ? "nothing-found" : "drafting", path: nothing ? null : path(topic, kind),
        text: nothing ? null : outline(topic, kind), sources, run: nothing ? null : `sample-run-${id}`, proposal: null, reasons: [],
        notes: nothing ? [] : ["skills-sh · release-notes-writer: isn't on this machine; nothing is fetched"],
      };
      all.set(id, { g, at: Date.now(), done: false });
      return g;
    }
    case "gather_run": {
      const planned = all.get(String(p.id));
      if (!planned) throw new Error(`no gathering ${String(p.id)}`);
      return step(planned, Date.now(), proposals);
    }
    default:
      return undefined;
  }
}
