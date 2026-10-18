// Resuming a project (Sean's UI review, F9): the "last time on…" recall and the prompt an agent
// gets, built from the baton, the newest entry of the project's timeline, and any tickets you add.
import type { Moment } from "@/generated/Moment";
import type { Project } from "@/generated/Project";
import type { Ticket } from "@/generated/Ticket";

/** Words that mean a baton field says nothing. */
const NOTHING = /^(none|nothing|n\/a|-|—)\.?$/i;
export const says = (v?: string | null): v is string => !!v && !NOTHING.test(v.trim());

/** The newest entry someone wrote (history or a session), not a bare commit. */
export function lastEntry(moments: Moment[]): Moment | undefined {
  return moments.find((m) => m.kind !== "commit");
}

/** A session block's own summary line, else its text, flattened to one paragraph. */
export function gist(m: Moment, max = 600): string {
  const summary = /^Summary:\s*(.+)$/m.exec(m.body)?.[1];
  const text = (summary ?? m.body)
    .split("\n")
    .filter((l) => !/^(SessionID|Date|Machine|Surface|Agent|Project\(s\)|--- SESSION BLOCK ---):?/.test(l.trim()))
    .join(" ")
    .replace(/\s+/g, " ")
    .trim();
  return text.length > max ? text.slice(0, max - 1).trimEnd() + "…" : text;
}

/** The recall's parts, for the page and for the prompt. */
export type Recall = {
  when?: string;
  who?: string;
  what?: string;
  detail?: string;
  heading?: string;
  next?: string;
  decisions?: string;
  blocked?: string;
};

export function recall(project: Project, moments: Moment[]): Recall {
  const last = lastEntry(moments);
  const f = project.fields;
  return {
    when: last?.date?.slice(0, 10),
    who: last?.agent ?? undefined,
    what: last?.title,
    detail: last ? gist(last) || undefined : says(f.last_action) ? f.last_action : undefined,
    heading: says(f.current_focus) ? f.current_focus : says(f.tldr) ? f.tldr : undefined,
    next: says(f.next_action) ? f.next_action : undefined,
    decisions: says(f.open_decisions) ? f.open_decisions : undefined,
    blocked: says(f.blocked_on) ? f.blocked_on : undefined,
  };
}

/**
 * The prompt an agent resumes with. It names the baton to read first, so the agent re-anchors on
 * the workspace's own state (AGENTS.md's handoff protocol) instead of trusting this summary alone.
 */
export function composePrompt(project: Project, moments: Moment[], tickets: Ticket[] = [], note = ""): string {
  const r = recall(project, moments);
  const out: string[] = [`Resume ${project.title}.`, ""];
  const said = [r.when, r.who].filter(Boolean).join(", ");
  out.push(`Last time on ${project.title}${said ? ` (${said})` : ""}: ${r.what ?? "no entry yet"}.`);
  if (r.detail) out.push(r.detail);
  out.push("");
  if (r.heading) out.push(`Where it was heading: ${r.heading}`);
  if (r.next) out.push(`Next action: ${r.next}`);
  if (r.decisions) out.push(`Open decisions: ${r.decisions}`);
  if (r.blocked) out.push(`Blocked on: ${r.blocked}`);
  if (tickets.length) {
    out.push("", "Open tickets to consider:");
    for (const t of tickets) out.push(`- ${t.kind === "pull" ? "PR" : "Issue"} #${t.number}: ${t.title} (${t.url})`);
  }
  if (note.trim()) out.push("", note.trim());
  out.push("", `Read ${project.path} first (its Live handoff), and follow the workspace's AGENTS.md read order before acting.`);
  // The long-term tier (decision-memory-tiers): named whenever the project has one, so an agent
  // asked about anything older looks there before deciding there's no record.
  const index = longTermIndex(project, moments);
  if (index) {
    out.push(`For anything before the recent entries, read the long-term tier first: ${index}, then 06-context/session-log-archive.md. Don't assume there's no record until you have.`);
  }
  return out.join("\n").replace(/\n{3,}/g, "\n\n").trim();
}

/** The project's long-term index (`history/README.md`), when its history has been split. */
export function longTermIndex(project: Project, moments: Moment[]): string | undefined {
  const dir = project.path.replace(/SESSION-STATE\.md$/, "");
  return moments.some((m) => m.tier === "long-term" && m.source.startsWith(`${dir}history/`)) ? `${dir}history/README.md` : undefined;
}

/** "today", "yesterday", "3 days ago", else the date in the device's locale. */
export function ago(iso: string | null | undefined, now = Date.now()): string {
  if (!iso) return "";
  const t = Date.parse(iso.length === 10 ? `${iso}T12:00:00` : iso);
  if (Number.isNaN(t)) return iso;
  const days = Math.floor((new Date(now).setHours(0, 0, 0, 0) - new Date(t).setHours(0, 0, 0, 0)) / 86_400_000);
  if (days <= 0) return "today";
  if (days === 1) return "yesterday";
  if (days < 7) return `${days} days ago`;
  return new Date(t).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}
