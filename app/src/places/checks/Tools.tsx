// Checks' Tools view (item 7): doctor, the harness and the nightly rebuild, when the workspace has
// them. Each shows its last run; Run starts one in the background, and a run that writes asks
// first. A failed run's issues join Checks. The list and a run's details stand in the list + detail
// frame; what they hold is today's until the tools are rebuilt (the briefs' Y-10).
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AppFrameInset, Badge, Button, CodeBlock, ConfirmDialog, EmptyState, IconTile, ListRow, SectionHeader, Skeleton, StatusOrb, type StatusOrbState, toast, useAppFrame } from "@unicron/ui";
import { DetailSheet, Fact, SheetSection } from "@/components/DetailSheet";
import { api, mcpServersQuery, toolJobsQuery, toolsQuery } from "@/lib/engine";
import { busy, canWords, confirmText, HEALTH_TOOLS, lastRun, offered, outcome, type Offered, type ToolInfo, type ToolJob } from "@/lib/tools";
import { Gone, ListDetail, useAddressSelection, useBlockInHead } from "@/shared/list-detail";
import { PlaceHead } from "@/shared/PlaceHead";
import { ClockTime, metaLine } from "@/shared/ClockTime";

type RunState = "passed" | "failed" | "running" | "never";
export const stateOf = (j?: ToolJob): RunState => (!j ? "never" : j.state === "running" ? "running" : j.passed ? "passed" : "failed");
const RUN: Record<RunState, { word: string; tone: "success" | "critical" | "live" | "neutral" }> = {
  passed: { word: "Passed", tone: "success" },
  failed: { word: "Failed", tone: "critical" },
  running: { word: "Running", tone: "live" },
  never: { word: "Not run", tone: "neutral" },
};

/** A run's state as a mark (the list's rows, canvas v66). */
const ORB: Record<RunState, StatusOrbState> = { passed: "done", failed: "failed", running: "working", never: "idle" };

/** A run's state as its word, in its tone. */
export function RunState({ job }: { job?: ToolJob }) {
  const s = RUN[stateOf(job)];
  return <Badge tone={s.tone}>{s.word}</Badge>;
}

/** One tool run: when, how it went, what it printed and the issues it raised. */
export function RunDetails({ job, onClose }: { job?: ToolJob; onClose: () => void }) {
  const label = job && HEALTH_TOOLS.find((h) => h.tool === job.tool && h.run === job.run)?.label;
  const failed = job?.state === "done" && !job.passed;
  return (
    <DetailSheet
      open={!!job}
      onClose={onClose}
      wide
      kind="Tool run"
      badge={job && <RunState job={job} />}
      title={label ?? (job ? `${job.tool} ${job.run}` : "")}
      description={job && <span className="font-mono">{job.tool} {job.run}</span>}
    >
      {job && (
        <>
          <SheetSection title="The run" defaultOpen>
            <dl className="flex flex-col gap-1.5">
              <Fact label="Started">{new Date(job.started).toLocaleString()}</Fact>
              <Fact label="Outcome">{outcome(job)}</Fact>
              <Fact label="Changes">{job.safety === "read-only" ? "None: read-only" : job.safety === "writes-workspace" ? "Writes workspace files" : "Writes outside the workspace"}</Fact>
              <Fact label="Network">{job.network ? "Uses it" : "None"}</Fact>
            </dl>
          </SheetSection>
          {job.issues.length > 0 && (
            <SheetSection title="Issues it raised" count={job.issues.length} defaultOpen>
              <ul className="flex flex-col gap-2 text-sm">
                {job.issues.map((i, n) => (
                  <li key={n} className="flex flex-col gap-0.5">
                    <span>{i.summary}</span>
                    <span className="font-mono type-meta text-muted-foreground">{i.check}</span>
                  </li>
                ))}
              </ul>
            </SheetSection>
          )}
          <SheetSection title="Output" defaultOpen={!failed || !job.stderr}>
            <CodeBlock code={job.stdout || "(nothing printed)"} label="Output" wrap />
          </SheetSection>
          {job.stderr && (
            <SheetSection title="Errors" defaultOpen={failed}>
              <CodeBlock code={job.stderr} label="Errors" wrap />
            </SheetSection>
          )}
        </>
      )}
    </DetailSheet>
  );
}

export function ToolsView({ run }: { run?: string }) {
  const frame = useAppFrame();
  const blockHere = useBlockInHead();
  const tools = useQuery(toolsQuery);
  const jobs = useQuery(toolJobsQuery);
  const queries = useQueryClient();
  const [, select] = useAddressSelection("run");
  const [asking, setAsking] = useState<Offered | null>(null);
  const start = useMutation({
    mutationFn: ({ o, allow }: { o: Offered; allow: boolean }) => api<ToolJob>("tool_run", { tool: o.tool, run: o.run, allow_write: allow }),
    onSuccess: (job, { o }) => {
      void queries.invalidateQueries({ queryKey: ["tool_jobs"] });
      toast(job.state === "running" ? `${o.label} is running` : `${o.label}: ${outcome(job)}`);
    },
    onError: (e, { o }) => toast.error(`${o.label} didn't start: ${e instanceof Error ? e.message : String(e)}`),
  });
  const list = offered(tools.data ?? []);
  const all = jobs.data ?? [];
  const open = all.find((j) => j.id === run);
  const lost = !!run && !open && !!jobs.data;

  return (
    <ListDetail
      label="Tools"
      thing="a tool's last run"
      open={!!open || lost}
      onBack={() => select(undefined)}
      list={
        <>
          {/* Tools stands under Library in the sidebar (canvas v66), so its head carries no Checks views. */}
          <PlaceHead title="Tools" waiting={blockHere} />
          {tools.isPending ? (
            <AppFrameInset>
              <div className="flex flex-col gap-5" aria-busy aria-label="Reading the workspace's tools">
                <Skeleton variant="row" />
                <Skeleton variant="row" />
                <Skeleton variant="row" />
              </div>
            </AppFrameInset>
          ) : tools.isError ? (
            <AppFrameInset>
              <EmptyState tone="critical" overline="Tools" title="Couldn't read the workspace's tools." body={String(tools.error)} actionLabel="Try again" onAction={() => void tools.refetch()} />
            </AppFrameInset>
          ) : list.length === 0 ? (
            <AppFrameInset>
              <EmptyState overline="Tools · 0" title="No workspace tools." body="Doctor, the harness and the nightly rebuild show here once the workspace has a tool.json for each." />
            </AppFrameInset>
          ) : (
            <AppFrameInset>
            <SectionHeader id="tools-runs" title="Checks you can run" />
            <ul aria-labelledby="tools-runs" className="rule-box mb-8 flex flex-col rounded-xl bg-surface-raised py-1">
              {list.map((o) => {
                const last = lastRun(all, o.tool, o.run);
                const going = busy(all, o.tool);
                const writes = o.info.safety !== "read-only";
                const facts = metaLine(last ? <ClockTime at={last.started} prefix={outcome(last)} /> : "Not run yet", o.info.network && "uses the network", writes && "writes files");
                const state = stateOf(last);
                return (
                  <ListRow
                    key={`${o.tool} ${o.run}`}
                    render={<li />}
                    leading={<StatusOrb size="sm" state={ORB[state]} label={RUN[state].word} />}
                    title={o.label}
                    meta={facts}
                    detail={o.does}
                    selected={frame.split && !!last && open?.id === last.id}
                    // A tool that has never run has no run to open.
                    onClick={last ? () => select(last.id) : undefined}
                    action={
                      <Button
                        variant="ghost"
                        size="sm"
                        aria-label={`${going ? "Running" : "Run"} ${o.label}`}
                        loading={going}
                        disabled={going || start.isPending}
                        onClick={() => (writes ? setAsking(o) : start.mutate({ o, allow: false }))}
                      >
                        {going ? "Running" : "Run"}
                      </Button>
                    }
                  />
                );
              })}
            </ul>
            </AppFrameInset>
          )}
          {tools.data && <Scripts tools={tools.data} />}
          <McpServers />
          <ConfirmDialog
            open={!!asking}
            onOpenChange={(next) => !next && setAsking(null)}
            title={`${asking?.label ?? "Run"}?`}
            description={asking ? `${asking.does} ${confirmText(asking) ?? ""}` : ""}
            confirmLabel={asking?.label ?? "Run"}
            onConfirm={() => {
              if (asking) start.mutate({ o: asking, allow: true });
              setAsking(null);
            }}
          />
        </>
      }
      detail={
        lost ? (
          <AppFrameInset>
            <Gone onBack={() => select(undefined)} />
          </AppFrameInset>
        ) : (
          <RunDetails key={open?.id} job={open} onClose={() => select(undefined)} />
        )
      }
    />
  );
}

/** A card of rows under its own head, as the canvas lists tools (v66). */
function Card({ id, title, children }: { id: string; title: string; children: React.ReactNode }) {
  return (
    <AppFrameInset>
      <section aria-labelledby={id} className="flex flex-col pb-8">
        <SectionHeader id={id} title={title} />
        <ul aria-labelledby={id} className="rule-box flex flex-col rounded-xl bg-surface-raised py-1">{children}</ul>
      </section>
    </AppFrameInset>
  );
}

/** The workspace's other tools (each with a `tool.json`), with what they can do. Run from a terminal or an agent. */
function Scripts({ tools }: { tools: ToolInfo[] }) {
  const rest = tools.filter((t) => !HEALTH_TOOLS.some((h) => h.tool === t.name));
  if (rest.length === 0) return null;
  return (
    <Card id="tools-scripts" title="Workspace scripts">
      {rest.map((t) => (
        <ListRow
          key={t.name}
          render={<li />}
          leading={<IconTile size="s" icon="terminal" />}
          title={<span className="font-mono">{t.name}</span>}
          meta={metaLine(t.entry, canWords(t.runs).join(" · "))}
          detail={t.description ?? undefined}
        />
      ))}
    </Card>
  );
}

/**
 * The MCP servers the workspace's agent settings name: what each runs, or where it is reached.
 * Read from the settings files only; nothing is started here.
 */
function McpServers() {
  const servers = useQuery(mcpServersQuery);
  if (servers.isPending) return null;
  if (servers.isError) {
    return (
      <AppFrameInset>
        <div className="pb-8">
          <EmptyState tone="critical" overline="MCP servers" title="Couldn't read the agent settings." body={String(servers.error)} actionLabel="Try again" onAction={() => void servers.refetch()} />
        </div>
      </AppFrameInset>
    );
  }
  const list = servers.data ?? [];
  if (list.length === 0) {
    return (
      <AppFrameInset>
        <div className="pb-8">
          <EmptyState overline="MCP servers" title="No MCP servers." body="Servers named in .mcp.json, .cursor/mcp.json or .claude/settings.json show here." />
        </div>
      </AppFrameInset>
    );
  }
  return (
    <Card id="tools-mcp" title="MCP servers">
      {list.map((m) => (
        <ListRow
          key={`${m.file}#${m.name}`}
          render={<li />}
          leading={<IconTile size="s" icon={m.remote ? "api" : "plug"} />}
          title={<span className="font-mono">{m.name}</span>}
          meta={metaLine(m.remote ? "Remote" : "Runs on this machine", m.file)}
          detail={<span className="font-mono [overflow-wrap:anywhere]">{m.detail}</span>}
        />
      ))}
    </Card>
  );
}
