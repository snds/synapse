// Connecting an agent app through its own sign-in (D274, L6.13): what the four-step dialog says at
// each step (SY-96 to SY-99, SY-105), and when the app isn't installed (SY-106) or the sign-in
// didn't finish (SY-107). The service moves the sign-in on; these only word it.
import type { SigninFlow } from "../generated/SigninFlow.ts";
import type { SigninMark } from "../generated/SigninMark.ts";

/** The step's number in the four ("2 of 4"), or none for a screen outside them. */
export function stepNumber(f: SigninFlow): number | null {
  switch (f.step) {
    case "ready":
      return 1;
    case "browser":
    case "code":
    case "failed":
      return 2;
    case "checking":
      return 3;
    case "connected":
      return 4;
    default:
      return null;
  }
}

/** The line above the title: `CONNECT // CODEX · 2 OF 4` (the dialog sets it in caps). */
export function overline(f: SigninFlow): string {
  const n = stepNumber(f);
  return `Connect // ${f.facts.label}${n ? ` · ${n} of 4` : ""}`;
}

/** The dialog's title at each step, as the designs word it. */
export function titleOf(f: SigninFlow): string {
  const app = f.facts.label;
  switch (f.step) {
    case "not-installed":
      return `${app} isn't on this computer`;
    case "ready":
      return `Sign in to ${app}`;
    case "browser":
      return "Finish signing in";
    case "code":
      return f.url.includes("github.com") ? "Enter the code on GitHub" : "Enter the code";
    case "checking":
      return `Checking ${app}`;
    case "connected":
      return `${app} is connected`;
    case "failed":
      return `${app} isn't connected yet`;
    case "cancelled":
      return `${app} isn't connected`;
  }
}

/** Whether the service is still working on it, so the dialog keeps asking. */
export const waiting = (f: SigninFlow): boolean => f.step === "browser" || f.step === "code" || f.step === "checking";

type StepStatus = "done" | "current" | "upcoming" | "failed";
const STATUS: Record<SigninMark, StepStatus> = { waiting: "upcoming", running: "current", passed: "done", failed: "failed" };

/** Step 3's three lines: signed in, runs without a window, writes a test suggestion. */
export function checkLines(f: SigninFlow): { title: string; status: StepStatus }[] {
  if (f.step !== "checking") return [];
  return [
    { title: "Signed in", status: STATUS[f.signed_in] },
    { title: "Runs without a window", status: STATUS[f.runs] },
    { title: "Writes a test suggestion", status: STATUS[f.writes] },
  ];
}

/** A row in Settings › Agent sign-ins: who it's signed in as, or what it would sign in with. */
export function signinRowMeta(a: { facts: { account: string; writes_with: string }; found: string | null; accounts: { id: string; signed_in_as: string | null }[] }): string {
  const mine = a.accounts[0];
  if (mine) return `${mine.signed_in_as ?? "Signed in"} · writes with ${a.facts.writes_with}`;
  if (!a.found) return "Not installed";
  return a.facts.account;
}

/** The agent apps that connect through their own sign-in, by their id in the app catalog. */
const SIGNS_IN: readonly string[] = ["claude-code", "codex", "cursor-cli", "gemini-cli", "copilot-cli"];

/** An app's bridge kind when it connects through its own sign-in; null for the rest. */
export function signsIn(app: string): "claude-code" | "codex" | "cursor-cli" | "gemini-cli" | "copilot-cli" | null {
  return SIGNS_IN.includes(app) ? (app as "claude-code" | "codex" | "cursor-cli" | "gemini-cli" | "copilot-cli") : null;
}
