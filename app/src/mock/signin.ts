// The sample's agent sign-ins (D274, L6.13): Claude Code is connected; Codex, Gemini CLI and
// Copilot CLI are installed; Cursor's CLI isn't (SY-106). A sign-in moves on with time, as the
// service's does when the app asks: the browser for 2 seconds, the check for 2 more, then connected.
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { BridgeKind } from "@/generated/BridgeKind";
import type { SigninFacts } from "@/generated/SigninFacts";
import type { SigninFlow } from "@/generated/SigninFlow";

const FACTS: SigninFacts[] = [
  { kind: "claude-code", label: "Claude Code", account: "Your Claude plan (Pro or Max), or a Console account", signs_in_at: "claude.ai, in your browser", method: "browser", command: "claude auth login", answers_go_to: "Anthropic", writes_with: "Claude Haiku", install: "curl -fsSL https://claude.ai/install.sh | bash", download: "claude.com/claude-code" },
  { kind: "codex", label: "Codex CLI", account: "Your ChatGPT plan, or an OpenAI API key", signs_in_at: "chatgpt.com, in your browser", method: "browser", command: "codex login", answers_go_to: "OpenAI", writes_with: "Codex's default model", install: "npm install -g @openai/codex", download: "developers.openai.com/codex/cli" },
  { kind: "cursor-cli", label: "Cursor CLI", account: "Your Cursor account", signs_in_at: "cursor.com, in your browser", method: "browser", command: "agent login", answers_go_to: "Cursor, and the model provider it picks", writes_with: "Cursor's default model", install: "curl https://cursor.com/install -fsS | bash", download: "cursor.com/docs/cli/installation" },
  { kind: "gemini-cli", label: "Gemini CLI", account: "Your Google account (Gemini Code Assist), or a Gemini API key", signs_in_at: "accounts.google.com: run gemini in a terminal and choose Sign in with Google", method: "terminal", command: "gemini", answers_go_to: "Google", writes_with: "Gemini CLI's default model", install: "npm install -g @google/gemini-cli", download: "geminicli.com" },
  { kind: "copilot-cli", label: "Copilot CLI", account: "Your GitHub account, with a Copilot plan", signs_in_at: "github.com/login/device, with a one-time code", method: "device-code", command: "copilot login --device-code", answers_go_to: "GitHub, and the model provider Copilot picks", writes_with: "Copilot's default model", install: "npm install -g @github/copilot", download: "docs.github.com/copilot/how-tos/copilot-cli" },
];

const MISSING: BridgeKind[] = ["cursor-cli"];
const connected: BridgeAccount[] = [
  { id: "claude-code@personal", kind: "claude-code", program: null, command: [], folder: null, identity: null, model: null, endpoint: null, signed_in_as: "sean@example.com · max plan" },
];
const flows = new Map<string, { flow: SigninFlow; opened: number | null }>();
let n = 0;

function moved(f: { flow: SigninFlow; opened: number | null }): SigninFlow {
  if (f.opened === null || ["connected", "failed", "cancelled", "not-installed", "ready"].includes(f.flow.step)) return f.flow;
  const t = Date.now() - f.opened;
  const base = { id: f.flow.id, account: f.flow.account, facts: f.flow.facts };
  if (t < 2000) return f.flow;
  if (t < 4000) return { ...base, step: "checking", signed_in: "passed", runs: t < 3000 ? "running" : "passed", writes: t < 3000 ? "waiting" : "running" };
  if (!connected.some((a) => a.id === f.flow.account))
    connected.push({ id: f.flow.account, kind: f.flow.facts.kind, program: null, command: [], folder: null, identity: null, model: null, endpoint: null, signed_in_as: "sean@example.com" });
  f.flow = { ...base, step: "connected", signed_in_as: "sean@example.com" };
  return f.flow;
}

/** Answers the `bridge_signin_*` and `bridge_writers` methods; anything else is left to the rest. */
export function signinApi(method: string, p: Record<string, unknown>): unknown {
  switch (method) {
    case "bridge_signin_apps":
      return FACTS.map((facts) => ({ facts, found: MISSING.includes(facts.kind) ? null : `/opt/homebrew/bin/${facts.command.split(" ")[0]}`, accounts: connected.filter((a) => a.kind === facts.kind), signed_in: p.status && !MISSING.includes(facts.kind) && facts.kind !== "copilot-cli" ? connected.some((a) => a.kind === facts.kind) : null }));
    case "bridge_signin_begin": {
      const facts = FACTS.find((f) => f.kind === p.kind);
      if (!facts) throw new Error(`${String(p.kind)} doesn't connect through a sign-in of its own`);
      const id = `signin-sample-${++n}`;
      const flow: SigninFlow = { id, account: `${facts.kind}@${String(p.name ?? "personal")}`, facts, step: MISSING.includes(facts.kind) ? "not-installed" : "ready" };
      flows.set(id, { flow, opened: null });
      return flow;
    }
    case "bridge_signin_open": {
      const f = flows.get(String(p.flow));
      if (!f) throw new Error(`no sign-in ${String(p.flow)}`);
      if (f.flow.step === "not-installed") return f.flow;
      f.opened = Date.now();
      const base = { id: f.flow.id, account: f.flow.account, facts: f.flow.facts };
      f.flow = f.flow.facts.method === "device-code"
        ? { ...base, step: "code", code: "WDJB-MJHT", url: "https://github.com/login/device", expires_in_s: 900 }
        : { ...base, step: "browser", url: f.flow.facts.method === "terminal" ? null : "https://claude.ai/oauth/authorize?code=true&client_id=sample" };
      return f.flow;
    }
    case "bridge_signin_state": {
      const f = flows.get(String(p.flow));
      if (!f) throw new Error(`no sign-in ${String(p.flow)}`);
      return moved(f);
    }
    case "bridge_signin_cancel": {
      const f = flows.get(String(p.flow));
      if (!f) return false;
      f.flow = { id: f.flow.id, account: f.flow.account, facts: f.flow.facts, step: "cancelled" };
      return true;
    }
    case "bridge_writers":
      return { writers: [], choice: { by: "matching" } };
    default:
      return undefined;
  }
}
