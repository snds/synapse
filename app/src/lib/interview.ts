// The interview (Stage L item L6.2; SY-82, SY-84): the plain parts, so `npm test` checks them with
// no browser. The engine is `sy_plan::interview` and the service's methods are `interview_next`,
// `interview_ask`, `interview_said` and `interview_plan`; these are the words the screens show and
// the thread the person builds, kept in this browser's storage so "Save and exit" can come back.
import type { InterviewProgress } from "../generated/InterviewProgress.ts";
import type { InterviewReply } from "../generated/InterviewReply.ts";
import type { InterviewTopic } from "../generated/InterviewTopic.ts";
import type { TailoredRow } from "../generated/TailoredRow.ts";
import type { TailoredSize } from "../generated/TailoredSize.ts";

/** A question as it was put to the person: by the agent in its own words, or the script's. */
export type Asked = { key: string; question: string; follow_up: boolean; text: string; agent: boolean; at: string };

/** A reply, with when it was given. */
export type Given = InterviewReply & { at: string };

/** One interview in progress: what was asked and what was answered, in order. */
export type Session = { asked: Asked[]; replies: Given[] };

export const EMPTY: Session = { asked: [], replies: [] };

/** A step's key: its question, and whether it is the follow-up. */
export const stepKey = (question: string, followUp: boolean): string => `${question}${followUp ? ":follow-up" : ""}`;

/** The replies as the service takes them. */
export const repliesOf = (s: Session): InterviewReply[] => s.replies.map(({ question, follow_up, text }) => ({ question, follow_up, text }));

/** The thread to show: each question, then its reply, in the order they happened. */
export function thread(s: Session): ({ kind: "asked"; asked: Asked } | { kind: "reply"; reply: Given })[] {
  const out: ({ kind: "asked"; asked: Asked } | { kind: "reply"; reply: Given })[] = [];
  for (const a of s.asked) {
    out.push({ kind: "asked", asked: a });
    const r = s.replies.find((x) => stepKey(x.question, x.follow_up) === a.key);
    if (r) out.push({ kind: "reply", reply: r });
  }
  return out;
}

/** Whether the step showing has been put to the person yet. */
export const isAsked = (s: Session, key: string): boolean => s.asked.some((a) => a.key === key);

/** The session with one more question put. A question is put once. */
export function ask(s: Session, a: Asked): Session {
  return isAsked(s, a.key) ? s : { ...s, asked: [...s.asked, a] };
}

/** The session with the person's reply to the last question put. Blank is a skip. */
export function answer(s: Session, text: string, at: string): Session {
  const last = s.asked[s.asked.length - 1];
  if (!last || s.replies.some((r) => stepKey(r.question, r.follow_up) === last.key)) return s;
  return { ...s, replies: [...s.replies, { question: last.question, follow_up: last.follow_up, text: text.trim() || "skip", at }] };
}

/** The session with some answers rewritten (SY-84's "Change something"). A blank one is a skip; follow-ups stay. */
export function changed(s: Session, answers: Record<string, string>): Session {
  return {
    ...s,
    replies: s.replies.map((r) => (r.follow_up || answers[r.question] === undefined ? r : { ...r, text: answers[r.question].trim() || "skip" })),
  };
}

/** "Question 4 of 7". */
export const questionLine = (p: InterviewProgress): string => `Question ${Math.min(p.current, p.total)} of ${p.total}`;

/** "About 8 minutes left", from the engine's estimate of the person's time. */
export function minutesLeft(p: InterviewProgress): string {
  if (p.left_seconds <= 0) return "No questions left";
  const m = Math.round(p.left_seconds / 60);
  return m <= 1 ? "About a minute left" : `About ${m} minutes left`;
}

/** The bar's share, 0 to 100: questions answered of the total. */
export const share = (p: InterviewProgress): number => (p.total ? Math.round((p.answered / p.total) * 100) : 0);

/** A topic's state as Unicron's Step shows it. A skipped topic is done, and says so. */
export function topicStep(t: InterviewTopic): { status: "done" | "current" | "upcoming"; label: string | null } {
  switch (t.state) {
    case "done":
      return { status: "done", label: null };
    case "skipped":
      return { status: "done", label: "Skipped" };
    case "current":
      return { status: "current", label: null };
    default:
      return { status: "upcoming", label: null };
  }
}

/** A message's meta line: who, when, and whether it is a follow-up ("Synapse // 14:05 // follow-up"). */
export function meta(who: string, time: string, followUp = false): string {
  return [who, time, followUp ? "follow-up" : ""].filter(Boolean).join(" // ");
}

/** SY-84's part names. */
export const PART_LABEL: Record<string, string> = {
  contract: "Contract",
  method: "Method",
  skills: "Skills",
  filing: "Filing",
  connectors: "Connectors",
  checks: "Checks",
  about: "About you",
};

/** A row's "from your answer" cell: the person's words in quotes, or the question's name. */
export function fromCell(r: TailoredRow): string {
  if (!r.from) return "Skipped";
  return r.part === "about" ? r.from : `“${r.from}”`;
}

/** A token count in short form: 1259 as "1.3k". */
export function shortCount(n: number): string {
  if (n < 1000) return String(n);
  const k = n / 1000;
  return `${k >= 10 ? Math.round(k) : Math.round(k * 10) / 10}k`;
}

/** The skills metric's line: "5 base + 11 for you". */
export const skillsLine = (s: TailoredSize): string => `${s.base_skills} base + ${Math.max(0, s.skills - s.base_skills)} for you`;

/** The line under the metrics: the closest persona, named only as context (D263). */
export function closestLine(closest: { name: string }, runnerUp: { name: string | null } | null, added: number): string {
  const extra = runnerUp?.name && added > 0 ? `, plus ${added === 1 ? "one part" : `${added} parts`} from your answers` : "";
  return `Closest starter persona: ${closest.name}${extra}.`;
}

const STORE = "sy.interview.v1";

/** The saved interview, or an empty one. Storage can be missing or refuse; the interview still runs. */
export function load(storage: Pick<Storage, "getItem"> | undefined): Session {
  try {
    const raw = storage?.getItem(STORE);
    if (!raw) return EMPTY;
    const v = JSON.parse(raw) as Session;
    return Array.isArray(v.asked) && Array.isArray(v.replies) ? v : EMPTY;
  } catch {
    return EMPTY;
  }
}

export function save(storage: Pick<Storage, "setItem" | "removeItem"> | undefined, s: Session): void {
  try {
    if (s.asked.length === 0 && s.replies.length === 0) storage?.removeItem(STORE);
    else storage?.setItem(STORE, JSON.stringify(s));
  } catch {
    // Not saved: the interview goes on in this window.
  }
}

/** This window's storage, when it has one. */
export function storage(): Storage | undefined {
  try {
    return typeof localStorage === "undefined" ? undefined : localStorage;
  } catch {
    return undefined;
  }
}
