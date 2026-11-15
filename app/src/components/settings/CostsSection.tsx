import { InputGroup, InputGroupAddon, InputGroupInput, InputGroupText } from "@unicron/ui";
import { useEffect, useState } from "react";
import { toast } from "@unicron/ui";
import { useCostLimits } from "@/shared/agent-fix";
import { Group, Row, ScopeMenu, SettingsPage } from "@/components/settings/Controls";
import { AgentToolsGroup } from "@/places/agents/AgentsView";
import { DEFAULT_LIMITS, likelyCost, limitsOf, RATE_PER_MILLION, usd, type CostLimits } from "@/lib/cost";

/** One dollar amount, saved when you leave the field. */
function Dollars({ id, label, value, onSave }: { id: string; label: string; value: number; onSave: (n: number) => void }) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => setDraft(String(value)), [value]);
  const commit = () => {
    const n = Number(draft);
    if (!Number.isFinite(n) || n <= 0) {
      setDraft(String(value));
      toast.error("A limit is an amount over $0.");
      return;
    }
    if (n !== value) onSave(n);
  };
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="type-meta text-muted-foreground">{label}</label>
      {/* The width sits on a wrapper, so Unicron's InputGroup keeps its own classes. */}
      <div className="w-32">
        <InputGroup>
          <InputGroupAddon><InputGroupText>$</InputGroupText></InputGroupAddon>
          <InputGroupInput id={id} inputMode="decimal" value={draft} onChange={(e) => setDraft(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && commit()} />
        </InputGroup>
      </div>
    </div>
  );
}

/**
 * Agent costs (Sean's app feedback, 2026-10-28): the least and most an agent run may spend, for
 * every agent. Each run's cost check shows them, and links here.
 */
export function CostsSection() {
  const pref = useCostLimits();
  const { limits } = pref;
  const save = (next: Partial<CostLimits>) => {
    const v = limitsOf({ ...limits, ...next });
    pref.set(v.per_file === DEFAULT_LIMITS.per_file && v.per_run === DEFAULT_LIMITS.per_run ? undefined : v);
    toast.success("Saved");
  };
  const example = likelyCost(100_000);
  return (
    <SettingsPage title="Agent tools and costs" description="The tools kept in every agent app, and how much an agent run may spend, whichever agent runs it. Before each run, you see its likely cost and these limits.">
      {/* Moved from Agents (Y-28): the switch that keeps the tools in every agent app, and Disconnect all. */}
      <AgentToolsGroup />
      <Group title="Cost limits">
        <Row
          label="Spending per run"
          description="From the most one file may cost to the most the whole run may cost. A file that reaches its limit stops; once the run reaches its limit, the files left aren't started."
          control={
            <div className="flex items-end gap-2">
              <Dollars id="cost-per-file" label="Each file" value={limits.per_file} onSave={(n) => save({ per_file: n })} />
              <span aria-hidden className="pb-2 text-muted-foreground">to</span>
              <Dollars id="cost-per-run" label="Each run" value={limits.per_run} onSave={(n) => save({ per_run: n })} />
            </div>
          }
          scope={<ScopeMenu label="cost limits" pref={pref as never} format={(v) => { const l = limitsOf(v); return `${usd(l.per_file)} to ${usd(l.per_run)}`; }} />}
        />
      </Group>
      <Group title="How the likely cost is worked out">
        <Row
          label="The same for every agent"
          description={`Tokens are counted from the files a run reads and writes. Dollars are a range, ${usd(RATE_PER_MILLION.low)} to ${usd(RATE_PER_MILLION.high)} for each million tokens, which covers what agents commonly charge. For example, ${example.tokens} is likely ${example.dollars}. What a run really cost shows when it ends.`}
        />
      </Group>
    </SettingsPage>
  );
}
