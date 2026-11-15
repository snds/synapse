import brand from "@brand/brand.json";
import { useMutation, useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  Badge, Button, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger, Icon, IconButton, Input, NativeSelect,
  NativeSelectOption, Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle, Spinner, Switch,
} from "@unicron/ui";
import { lazy, Suspense, useState } from "react";
import { toast } from "@unicron/ui";
import { Group, More, PersonaDot, Row, SettingsPage } from "@/components/settings/Controls";
import { Later } from "@/components/settings/Later";
import { laterWhy, usePersonas, useUpkeep, useWorkspaces, useWrite } from "@/components/settings/store";
import { SetupSection } from "@/components/SetupSection";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { ruleFiles, SCHEDULES, type Upkeep, type WorkspaceInfo } from "@/lib/connections";
import { api, filesQuery, sampleOnly } from "@/lib/engine";
import type { SetupStatus } from "@/lib/setup";

/** A moment in this device's own words. */
const when = (iso: string) => new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" }).format(new Date(iso));

const RuleEditor = lazy(() => import("@/components/settings/RuleEditor"));

/** Workspaces on this device: open one, say which persona it belongs to, add or forget one. */
export function WorkspacesSection() {
  const list = useWorkspaces();
  const personas = usePersonas();
  const open = useWrite<WorkspaceInfo[]>("workspaces", "workspace_open", "Switching workspaces");
  const update = useWrite<WorkspaceInfo[]>("workspaces", "workspace_update", "Changing a workspace");
  const forget = useWrite<WorkspaceInfo[]>("workspaces", "workspace_forget", "Forgetting a workspace");
  return (
    <SettingsPage
      title="Workspaces"
      description="The workspaces on this device. One is open at a time; each can belong to a persona, so its agents use that persona's accounts."
      actions={
        <DropdownMenu>
          <DropdownMenuTrigger render={<Button />}><Icon name="add" /> Add a workspace</DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem render={<Link to="/create" />}><Icon name="add--alt" /> Create a new one…</DropdownMenuItem>
            <DropdownMenuItem render={<Link to="/import" />}><Icon name="download" /> Import an existing one…</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      }
    >
      <Group>
        {list.data?.map((w) => {
          const persona = personas.data?.find((p) => p.id === w.persona);
          return (
            <div key={w.path} className="flex items-center gap-4 p-4">
              <span className="flex size-9 shrink-0 items-center justify-center rounded-md bg-accent"><Icon name={w.open ? "folder--open" : "folder"} /></span>
              <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className="flex items-center gap-2 font-medium">
                  {w.name}
                  {w.open && <Badge variant="outline">Open</Badge>}
                </span>
                <span className="truncate text-xs text-muted-foreground">
                  <span className="font-mono">{w.path}</span>
                  {w.remote && <> · syncs with {w.remote}</>}
                  {w.files !== null && <> · {w.files.toLocaleString()} files</>}
                </span>
              </div>
              <Later why={update.why}>
                <NativeSelect aria-label={`Persona for ${w.name}`} value={w.persona ?? ""} disabled={!!update.why}
                  onChange={(e) => update.mutate({ path: w.path, patch: { persona: e.target.value || null } })}>
                  <NativeSelectOption value="">Any persona</NativeSelectOption>
                  {personas.data?.map((p) => <NativeSelectOption key={p.id} value={p.id}>{p.label}</NativeSelectOption>)}
                </NativeSelect>
              </Later>
              {persona && <PersonaDot color={persona.color} />}
              {!w.open && (
                <Later why={open.why}>
                  <Button variant="outline" disabled={!!open.why} onClick={() => open.mutate({ path: w.path }, { onSuccess: (r) => r && toast.success(`${w.name} is open`) })}>Open</Button>
                </Later>
              )}
              <DropdownMenu>
                <DropdownMenuTrigger render={<IconButton label={`More for ${w.name}`} icon="overflow-menu--horizontal" />} />
                <DropdownMenuContent align="end" width="auto">
                  {w.open && <DropdownMenuItem render={<Link to="/merge" />}><Icon name="workspace--import" /> Import into this workspace…</DropdownMenuItem>}
                  <DropdownMenuItem onClick={() => void navigator.clipboard.writeText(w.path).then(() => toast.success("Path copied"))}><Icon name="copy" /> Copy its path</DropdownMenuItem>
                  {!w.open && !forget.why && (
                    <DropdownMenuItem onClick={() => forget.mutate({ path: w.path }, { onSuccess: (r) => r && toast.success(`${w.name} forgotten. Its files are untouched.`) })}>
                      <Icon name="subtract--alt" /> Forget (keeps its files)
                    </DropdownMenuItem>
                  )}
                </DropdownMenuContent>
              </DropdownMenu>
            </div>
          );
        })}
      </Group>
    </SettingsPage>
  );
}

/**
 * Rules and instructions (D150): the Markdown files agents read, grouped by who reads them, each one
 * click from an editor. They're the workspace's own files, so a change here is a change there.
 */
export function RulesSection() {
  const files = useQuery(filesQuery);
  const [open, setOpen] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const groups = ruleFiles((files.data ?? []).map((e) => e.path).filter((p) => p.toLowerCase().includes(filter.toLowerCase())));
  return (
    <SettingsPage
      title="Rules and instructions"
      description="What every agent reads before it works here: the workspace's rules, what each app adds, and how you like to work. Click one to edit it; it saves as you type."
      actions={
        <div className="w-48">
          <Input aria-label="Filter rule files" placeholder="Filter" value={filter} onChange={(e) => setFilter(e.target.value)} />
        </div>
      }
    >
      {files.isPending && <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading the workspace…</p>}
      {groups.map(({ group, paths }) => (
        <Group key={group.id} title={group.label} description={group.note}>
          {paths.map((p) => (
            <button key={p} type="button" onClick={() => setOpen(p)}
              className="flex items-center gap-3 p-4 text-left outline-none hover:bg-state-hover focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset">
              <Icon name="document" />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="font-medium">{p.split("/").pop()}</span>
                <span className="truncate font-mono text-xs text-muted-foreground">{p}</span>
              </span>
              <span className="text-xs text-muted-foreground">Edit</span>
              <Icon name="chevron--right" />
            </button>
          ))}
        </Group>
      ))}
      {files.data && groups.length === 0 && <p className="text-sm text-muted-foreground">No rule files match.</p>}
      <More label="Where rules come from">
        <p className="text-sm text-muted-foreground">
          Every agent reads the workspace's AGENTS.md first. An app's own file (CLAUDE.md, a Cursor rule) adds to it and never overrides a wall. To see any
          other file of the workspace, open the <Link to="/library" className="underline">Library</Link>.
        </p>
      </More>
      <Sheet open={!!open} onOpenChange={(o) => !o && setOpen(null)}>
        <SheetContent beforeContent={<TitleBarDragStrip />} size="xl">
          <div className="flex min-h-0 flex-1 flex-col">
            <SheetHeader>
              <p className="type-overline text-muted-foreground">Rule file</p>
              <SheetTitle>{open?.split("/").pop()}</SheetTitle>
              <SheetDescription>Saves as you type. If it changes elsewhere meanwhile, you'll get both versions to merge.</SheetDescription>
            </SheetHeader>
            {open && (
              <Suspense fallback={<p className="flex items-center gap-2 p-6 text-sm text-muted-foreground"><Spinner /> Opening the editor…</p>}>
                <RuleEditor path={open} />
              </Suspense>
            )}
          </div>
        </SheetContent>
      </Sheet>
    </SettingsPage>
  );
}

/**
 * Upkeep (D151): what keeps the workspace in shape on this device, as a sweep you can start and a
 * schedule you can set. Installers, pins and the doctor are how it works, not what you manage; they
 * stay one disclosure away for anyone curious.
 */
export function UpkeepSection() {
  const upkeep = useUpkeep();
  const setup = useQuery({ queryKey: ["setup"], queryFn: () => api<SetupStatus>("setup") });
  const set = useWrite<Upkeep>("upkeep", "upkeep_set", "Changing upkeep");
  const scanWhy = laterWhy("A full sweep");
  const scan = useMutation({
    mutationFn: async () => {
      if (scanWhy) return null;
      await new Promise((r) => setTimeout(r, 900)); // the sample sweep takes a moment, as a real one would
      return sampleOnly<Upkeep>("upkeep_scan");
    },
    onSuccess: (r) => {
      if (!r) return;
      void upkeep.refetch();
      toast.success(r.last ? `Checked. ${r.last.fixed} fixed, ${r.last.waiting} waiting for you.` : "Checked.");
    },
  });
  const u = upkeep.data;
  const waiting = setup.data?.requests.filter((r) => r.state === "waiting") ?? [];
  return (
    <SettingsPage title="Upkeep" description={`${brand.name} keeps the workspace's hooks, rules and identities set up on this device, so you don't have to. It checks on a schedule and whenever you ask.`}>
      <div className="flex items-center gap-4 rounded-lg border bg-card p-5">
        <span className={`flex size-11 shrink-0 items-center justify-center rounded-full ${waiting.length > 0 ? "bg-warning-surface text-warning-text" : "bg-positive-surface text-positive-text"}`}>
          <span className={scan.isPending ? "flex animate-spin" : "flex"}><Icon name={scan.isPending ? "renew" : "health-cross"} /></span>
        </span>
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span className="text-base font-semibold">
            {scan.isPending ? "Checking this device…" : waiting.length > 0 ? `${waiting.length} ${waiting.length === 1 ? "change waits" : "changes wait"} for you` : "All set up"}
          </span>
          <span className="text-sm text-muted-foreground">
            {u?.last
              ? `Last checked ${when(u.last.at)}: ${u.last.found} found, ${u.last.fixed} fixed on its own.`
              : "Checks the workspace's setup against what's installed here."}
          </span>
        </div>
        <Later why={scanWhy}>
          <Button disabled={scan.isPending || !!scanWhy} onClick={() => scan.mutate()}>
            {scan.isPending ? <Spinner /> : <Icon name="radar" />} Check now
          </Button>
        </Later>
      </div>

      {waiting.length > 0 && (
        <Group title="Waiting for you" description="An agent asked for these. Nothing changes until you look at exactly what will change and approve it.">
          {waiting.map((w) => (
            <Row key={w.id} label={w.why} description={`Asked by ${w.from} · ${w.action === "uninstall" ? "removes" : "sets up"} ${w.installer.replace(/-/g, " ")}`}
              control={<Button variant="outline" onClick={() => document.getElementById("upkeep-details")?.scrollIntoView({ behavior: "smooth" })}>Review</Button>} />
          ))}
        </Group>
      )}

      <Group title="Automatically">
        <Row label="Keep this device set up" description="Checks in the background, with no window open."
          control={<Later why={set.why}><Switch aria-label="Keep this device set up" disabled={!!set.why} checked={u?.automatic ?? false} onCheckedChange={(on: boolean) => set.mutate({ patch: { automatic: on } })} /></Later>} />
        <Row label="How often" htmlFor="upkeep-schedule"
          control={
            <Later why={set.why}>
              <NativeSelect id="upkeep-schedule" disabled={!u?.automatic || !!set.why} value={u?.schedule ?? "daily"}
                onChange={(e) => set.mutate({ patch: { schedule: e.target.value as Upkeep["schedule"] } })}>
                {Object.entries(SCHEDULES).map(([k, v]) => <NativeSelectOption key={k} value={k}>{v}</NativeSelectOption>)}
              </NativeSelect>
            </Later>
          } />
        <Row label="Fix what's safe without asking"
          description="Only fixes the workspace marks as backed up, which can be undone. Anything touching identities, credentials, hooks or agent permissions always waits for you."
          control={<Later why={set.why}><Switch aria-label="Fix what's safe without asking" disabled={!!set.why} checked={u?.fix_safe ?? false} onCheckedChange={(on: boolean) => set.mutate({ patch: { fix_safe: on } })} /></Later>} />
      </Group>

      <div id="upkeep-details">
        <More label="How upkeep works, and every step it can take" defaultOpen={waiting.length > 0}>
          <SetupSection />
        </More>
      </div>
    </SettingsPage>
  );
}
