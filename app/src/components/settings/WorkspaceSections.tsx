import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import {
  Button, ConfirmDialog, DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup,
  DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuTrigger, FieldRow, FieldRowAction, FieldRowValue, Icon, Input, ListRow, NativeSelect,
  NativeSelectOption, SectionHeader, Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle, Skeleton, Spinner, Switch, useAppFrame,
} from "@unicron/ui";
import { lazy, Suspense, useState } from "react";
import { toast } from "@unicron/ui";
import { Group, More, Row, ScopeMenu, SettingsPage } from "@/components/settings/Controls";
import { Later } from "@/components/settings/Later";
import { useAccounts, usePref, useUpkeep, useWorkspaces, useWrite } from "@/components/settings/store";
import { Preview, SetupSection } from "@/components/SetupSection";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { commitsAs, CONDUCT_WORDS, heldLine, ruleFiles, UPKEEP_NETWORK, type Conduct, type WorkspaceInfo } from "@/lib/connections";
import { api, filesQuery, importsQuery } from "@/lib/engine";
import type { AccessOverview } from "@/lib/access";
import { CLASSES, classLabel } from "@/lib/workspace-class";
import { useWorkspaceSwitch } from "@/shell/workspaces";
import { reach, useEditorAnswers, useEditors, type AllowScope } from "@/lib/editors";
import { ANY_SCOPE } from "@/lib/prefs";
import { counted } from "@/lib/remedy";
import { count3 } from "@/places/checks/model";
import { hrefTo } from "@/shell/nav";
import type { Upkeep } from "@/generated/Upkeep";
import type { UpkeepAdded } from "@/generated/UpkeepAdded";
import type { UpkeepNetwork } from "@/generated/UpkeepNetwork";
import type { SetupStatus, SetupTarget } from "@/lib/setup";
import { ClockTime } from "@/shared/ClockTime";

/** A moment in this device's own words. */
const when = (iso: string) => new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" }).format(new Date(iso));

const RuleEditor = lazy(() => import("@/components/settings/RuleEditor"));

/** Copies `text`, and says "Copied" on the action for two seconds (decisions §1: no toast). */
function useCopied(): [boolean, (text: string) => void] {
  const [copied, setCopied] = useState(false);
  const copy = (text: string) =>
    void navigator.clipboard?.writeText(text).then(
      () => {
        setCopied(true);
        window.setTimeout(() => setCopied(false), 2000);
      },
      () => toast.error("Couldn't copy it. Your system blocked the clipboard."),
    );
  return [copied, copy];
}

/** The imports not yet written into a workspace: scanned or still being read. */
function useOpenImports(): number | undefined {
  const imports = useQuery(importsQuery);
  return imports.data?.filter((i) => i.state !== "written" && i.state !== "failed").length;
}

/**
 * The drawn Settings rows in their honest form (Y-29, phone): Sources, the folder and the repo
 * of the open workspace. On a phone they stand above the full section list.
 */
export function SourcesRows({ size = "default" }: { size?: "default" | "stacked" }) {
  const list = useWorkspaces();
  const here = list.data?.find((w) => w.open);
  const [copied, copy] = useCopied();
  if (!here) return null;
  return (
    <>
      <FieldRow size={size} label="Folder" action={<FieldRowAction onClick={() => copy(here.path)}>{copied ? "Copied" : "Copy"}</FieldRowAction>}>
        <FieldRowValue><span className="font-mono">{here.path}</span></FieldRowValue>
      </FieldRow>
      {here.remote && (
        <FieldRow size={size} label="Git">
          <FieldRowValue><span className="font-mono">{here.remote}</span></FieldRowValue>
        </FieldRow>
      )}
    </>
  );
}

type Change = (w: WorkspaceInfo, to: { class?: string; conduct?: Conduct }) => void;

/** What a workspace may be used for: its accounts, commit names and what may leave follow it (D278). */
function ClassItems({ w, change }: { w: WorkspaceInfo; change: Change }) {
  return (
    <DropdownMenuRadioGroup value={w.class ?? ""} onValueChange={(v: string) => change(w, { class: v })}>
      {[...new Set([...CLASSES, ...(w.class ? [w.class] : [])])].map((c) => <DropdownMenuRadioItem key={c} value={c}>{classLabel(c)}</DropdownMenuRadioItem>)}
    </DropdownMenuRadioGroup>
  );
}

function ClassMenu({ w, change }: { w: WorkspaceInfo; change: Change }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<FieldRowAction aria-label="Change what this workspace is used for" />}>Change</DropdownMenuTrigger>
      <DropdownMenuContent align="end" width="auto"><ClassItems w={w} change={change} /></DropdownMenuContent>
    </DropdownMenu>
  );
}

function ConductMenu({ w, change }: { w: WorkspaceInfo; change: Change }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<FieldRowAction aria-label="Change how agents' changes land" />}>Change</DropdownMenuTrigger>
      <DropdownMenuContent align="end" width="auto">
        <DropdownMenuRadioGroup value={w.conduct ?? ""} onValueChange={(v: string) => change(w, { conduct: v as Conduct })}>
          {(Object.keys(CONDUCT_WORDS) as Conduct[]).map((c) => <DropdownMenuRadioItem key={c} value={c}>{CONDUCT_WORDS[c]}</DropdownMenuRadioItem>)}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/**
 * Workspace (drawn: Mobile / 16 `42:2440`, Desktop / 12 `43:4083`; Y-30), the section Settings
 * opens on: how this workspace is kept up on this device, where it lives, and the other workspaces
 * here. The drawn "Run checks" row and the "Agents may propose fixes" switch have no setting
 * behind them (the checks run on every change the service sees), so they are left out (Y-30).
 * Upkeep's switches and every step it can take are one press away, under Details.
 */
export function WorkspacesSection() {
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const list = useWorkspaces();
  const accounts = useAccounts();
  const access = useQuery({ queryKey: ["access"], queryFn: () => api<AccessOverview>("access"), staleTime: 30_000 });
  const upkeep = useUpkeep();
  const setup = useQuery({ queryKey: ["setup"], queryFn: () => api<SetupStatus>("setup") });
  const imports = useOpenImports();
  const navigate = useNavigate();
  const switcher = useWorkspaceSwitch();
  const update = useWrite<WorkspaceInfo[]>("workspaces", "workspace_update", "Changing a workspace", true);
  const forget = useWrite<WorkspaceInfo[]>("workspaces", "workspace_forget", "Forgetting a workspace", true);
  const [forgetting, setForgetting] = useState<WorkspaceInfo | null>(null);
  const [copied, copy] = useCopied();
  const here = list.data?.find((w) => w.open);
  const others = list.data?.filter((w) => !w.open) ?? [];
  const waiting = (setup.data?.requests.filter((r) => r.state === "waiting").length ?? 0) + (upkeep.data?.held.length ?? 0);
  const last = upkeep.data?.last;
  const change = (w: WorkspaceInfo, to: { class?: string; conduct?: Conduct }) => update.mutate({ path: w.path, ...to });
  const names = here?.class && access.data ? commitsAs(access.data, here.class) : [];
  const logins = accounts.data?.filter((a) => a.class === here?.class) ?? [];
  const details = () => void navigate({ to: "/settings", search: { section: "upkeep" } });

  return (
    <SettingsPage title="Workspace">
      <section aria-labelledby="ws-upkeep" className="flex flex-col">
        <SectionHeader id="ws-upkeep" title="Upkeep" />
        <FieldRow
          size={size}
          label="Status"
          action={<FieldRowAction onClick={details}>Details</FieldRowAction>}
        >
          <FieldRowValue truncate="wrap">
            {waiting ? `${counted(waiting, "change")} ${waiting === 1 ? "waits" : "wait"} for you` : "All set up"}
            {last && <>. <ClockTime at={last.at * 1000} prefix="Last run" />{last.notices.length > 0 && ` · found ${count3(last.notices.length)}`}</>}
          </FieldRowValue>
        </FieldRow>
        <FieldRow size={size} label="Runs">
          {upkeep.data?.automatic ? `Every night at ${upkeep.data.at}` : "Only when you ask"}
        </FieldRow>
      </section>

      {here && (
        <section aria-labelledby="ws-use" className="flex flex-col">
          <SectionHeader id="ws-use" title="Accounts and commits" />
          <FieldRow size={size} label="Used for" action={<ClassMenu w={here} change={change} />}>
            {here.class ? classLabel(here.class) : "Not set"}
          </FieldRow>
          <FieldRow size={size} label="Agents' changes" action={<ConductMenu w={here} change={change} />}>
            {here.conduct ? CONDUCT_WORDS[here.conduct] : "Not set"}
          </FieldRow>
          <FieldRow size={size} label="Commits as">{names.length ? <FieldRowValue truncate="wrap">{names.join(", ")}</FieldRowValue> : "Not set"}</FieldRow>
          <FieldRow size={size} label="Accounts" action={<FieldRowAction href={hrefTo("/settings", { section: "accounts" })}>Open</FieldRowAction>}>
            {logins.length ? <FieldRowValue truncate="wrap">{logins.map((a) => `${a.login} on ${a.host}`).join(", ")}</FieldRowValue> : "None"}
          </FieldRow>
        </section>
      )}

      <section aria-labelledby="ws-sources" className="flex flex-col">
        <SectionHeader id="ws-sources" title="Sources" />
        {list.isPending ? (
          <Skeleton variant="row" />
        ) : here ? (
          <>
            <FieldRow size={size} label="Folder" action={<FieldRowAction onClick={() => copy(here.path)}>{copied ? "Copied" : "Copy"}</FieldRowAction>}>
              <FieldRowValue><span className="font-mono">{here.path}</span></FieldRowValue>
            </FieldRow>
            <FieldRow size={size} label="Git">{here.remote ? <FieldRowValue><span className="font-mono">{here.remote}</span></FieldRowValue> : "No remote"}</FieldRow>
            {here.files !== null && <FieldRow size={size} label="Files">{here.files.toLocaleString("en-US")}</FieldRow>}
            <FieldRow size={size} label="Imports" action={<FieldRowAction href={hrefTo("/import", {})}>Open</FieldRowAction>}>
              {imports ? `${count3(imports)} not yet written` : "None"}
            </FieldRow>
          </>
        ) : (
          <p className="type-body pt-3 text-text-label">No workspace is open.</p>
        )}
      </section>

      <section aria-labelledby="ws-device" className="flex flex-col">
        <SectionHeader
          id="ws-device"
          title="On this device"
          count={others.length}
          action={
            <DropdownMenu>
              <DropdownMenuTrigger render={<Button variant="ghost" size="sm" />}><Icon name="add" /> Add</DropdownMenuTrigger>
              <DropdownMenuContent align="end" width="auto">
                <DropdownMenuItem render={<Link to="/import" search={{ new: true }} />}><Icon name="folder" /> Import a folder</DropdownMenuItem>
                <DropdownMenuItem render={<Link to="/create" />}><Icon name="add" /> New workspace</DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          }
        />
        {others.length === 0 ? (
          <p className="type-body pt-3 text-text-label">No other workspace on this device.</p>
        ) : (
          <ul className="flex flex-col">
            {others.map((w) => (
              <ListRow
                key={w.path}
                render={<li />}
                title={w.name}
                meta={[w.class && classLabel(w.class), w.path].filter(Boolean).join(" · ")}
                metaStyle="label"
                action={
                  <Button variant="ghost" size="sm" disabled={!!switcher.opening} onClick={() => void switcher.open(w).then((ok) => (ok ? toast(`${w.name} is open`) : toast.error(`Couldn't open ${w.name}`)))}>
                    Open
                  </Button>
                }
                menuLabel={`More for ${w.name}`}
                menu={
                  <>
                    <DropdownMenuGroup>
                      <DropdownMenuLabel>Used for</DropdownMenuLabel>
                      <ClassItems w={w} change={change} />
                    </DropdownMenuGroup>
                    <DropdownMenuSeparator />
                    <DropdownMenuItem onClick={() => void navigator.clipboard.writeText(w.path).then(() => toast("Path copied"))}><Icon name="copy" /> Copy path</DropdownMenuItem>
                    <DropdownMenuItem onClick={() => setForgetting(w)}><Icon name="subtract--alt" /> Forget</DropdownMenuItem>
                  </>
                }
              />
            ))}
          </ul>
        )}
        {here && (
          <div className="pt-6">
            <Button variant="secondary" nativeButton={false} render={<Link to="/merge" />}><Icon name="workspace--import" /> Import into this workspace</Button>
          </div>
        )}
      </section>
      <ConfirmDialog
        open={!!forgetting}
        onOpenChange={(o) => !o && setForgetting(null)}
        title={forgetting ? `Forget ${forgetting.name}?` : "Forget?"}
        description="Its files are untouched."
        confirmLabel="Forget"
        onConfirm={() => {
          const w = forgetting;
          setForgetting(null);
          if (w) forget.mutate({ path: w.path }, { onSuccess: (r) => r && toast(`${w.name} forgotten`) });
        }}
      />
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
          other file of the workspace, open the <Link to="/library" className="underline">Knowledge</Link>.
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

/** The editor guard's settings: how far "Always allow" reaches, and who is allowed now. */
function EditorsGroup() {
  const editors = useEditors();
  const { end, busy } = useEditorAnswers();
  const scope = usePref<AllowScope>("editors.scope", "folder", ANY_SCOPE);
  const only = usePref<boolean>("editors.scope_only", false, ANY_SCOPE);
  return (
    <Group title="Editors" description="An editor that changes the workspace on its own is flagged in Checks.">
      <Row label="Always allow covers" htmlFor="editors-scope"
        scope={<ScopeMenu label="always allow" pref={scope as never} format={(v) => (v === "workspace" ? "Whole workspace" : "One folder")} />}
        control={
          <NativeSelect id="editors-scope" value={scope.value} onChange={(e) => scope.set(e.target.value as AllowScope)}>
            <NativeSelectOption value="folder">One folder</NativeSelectOption>
            <NativeSelectOption value="workspace">Whole workspace</NativeSelectOption>
          </NativeSelect>
        } />
      <Row label="Don't offer the other choice"
        scope={<ScopeMenu label="only this choice" pref={only as never} format={(v) => (v ? "On" : "Off")} />}
        control={<Switch aria-label="Don't offer the other choice" checked={only.value} onCheckedChange={(on: boolean) => only.set(on || undefined)} />} />
      {editors.data?.allow.map((a) => (
        <Row key={`${a.editor} ${a.paths.join()}`} label={a.editor} description={`${reach(a.paths)} · ${a.until ? `until ${when(a.until)}` : "always"}`}
          control={<Button variant="outline" disabled={busy} aria-label={`Stop allowing ${a.editor}`} onClick={() => end.mutate(a)}>Stop allowing</Button>} />
      ))}
    </Group>
  );
}

/**
 * Upkeep (D151): the nightly steps that keep the workspace in shape, run by the service. A step
 * that's new or changed waits here until you approve this device's tools (the `pin` installer).
 * Installers, pins and the doctor stay one disclosure away.
 */
export function UpkeepSection() {
  const queries = useQueryClient();
  const upkeep = useUpkeep();
  const setup = useQuery({ queryKey: ["setup"], queryFn: () => api<SetupStatus>("setup") });
  const set = useWrite<Upkeep>("upkeep", "upkeep_set", "Changing upkeep", true);
  const run = useWrite<Upkeep>("upkeep", "upkeep_run", "Running upkeep", true);
  const undo = useWrite<Upkeep>("upkeep", "upkeep_undo", "Undo", true);
  const start = useMutation({
    mutationFn: () => api<boolean>("autostart", { on: true }),
    onSuccess: () => { for (const k of ["upkeep", "settings"]) void queries.invalidateQueries({ queryKey: [k] }); },
    onError: (e) => toast.error(String(e)),
  });
  const [target, setTarget] = useState<SetupTarget>();
  const u = upkeep.data;
  const helper = u?.helper;
  const helperWhy = helper?.refused ?? (u?.automatic ? undefined : "Turn on Every night first.");
  const asked = setup.data?.requests.filter((r) => r.state === "waiting") ?? [];
  const held = u?.held ?? [];
  const waiting = asked.length + held.length;
  const found = u?.last?.notices ?? [];
  const running = !!u?.running || run.isPending;
  const off = u?.refused ?? undefined;
  const toolsWhy = u && u.tools !== "ready" ? "Review the waiting steps first." : undefined;
  const ends = !!u?.automatic && !u.starts && !off;
  const calm = !waiting && !found.length && !off && !u?.stopped && !ends;
  const headline = running ? "Running…"
    : off ? "Nightly upkeep can't run here"
    : waiting ? `${counted(waiting, "change")} ${waiting === 1 ? "waits" : "wait"} for you`
    : u?.stopped ? "The last run stopped early"
    : ends ? "A restart will stop nightly upkeep"
    : found.length ? `${counted(found.length, "thing")} to look at`
    : u?.last ? "All set up" : "Not run yet";
  const change = (patch: Record<string, unknown>) => set.mutate({ patch });
  const addedRow = (a: UpkeepAdded) => {
    const name = a.skill.replace(/-/g, " ");
    return (
      <Row key={a.skill} label={name} description={a.phrases.join(", ")}
        control={<Button variant="outline" aria-label={`Undo ${name}`} disabled={running || undo.isPending} onClick={() => undo.mutate({ skill: a.skill })}>Undo</Button>} />
    );
  };
  return (
    <SettingsPage title="Upkeep">
      <Preview target={target} permissions={setup.data?.permissions ?? []} fingerprint={setup.data?.fingerprint ?? null}
        onClose={() => {
          setTarget(undefined);
          void queries.invalidateQueries({ queryKey: ["upkeep"] });
        }} />
      {!u ? (
        upkeep.isError ? <p className="text-sm text-destructive">{String(upkeep.error)}</p> : <Skeleton variant="row" />
      ) : (
        <div className="flex items-center gap-4 rounded-lg border bg-card p-5">
          <span className={`flex size-11 shrink-0 items-center justify-center rounded-full ${calm ? "bg-positive-surface text-positive-text" : waiting && !off ? "bg-message-needs-you text-message-needs-you-ink" : "bg-message-warning text-message-warning-ink"}`}>
            {running ? <Spinner /> : <Icon name="health-cross" />}
          </span>
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="text-base font-semibold">{headline}</span>
            {(off ?? u.stopped) ? (
              <span className="text-sm text-muted-foreground">{off ?? u.stopped}</span>
            ) : u.last && (
              <span className="text-sm text-muted-foreground"><ClockTime at={u.last.at * 1000} prefix="Last run" /></span>
            )}
          </div>
          <Later why={off ?? toolsWhy}>
            <Button disabled={running || !!off || !!toolsWhy} onClick={() => run.mutate({})}>Run now</Button>
          </Later>
        </div>
      )}

      {held.length > 0 && (
        <Group title="New nightly steps" actions={<Button variant="outline" disabled={!setup.data?.approvals} onClick={() => setTarget({ name: "pin" })}>Review</Button>}>
          {held.map((h) => (
            <Row key={h.id} label={h.does ?? h.id} description={heldLine(h)}>
              {h.runs.map((r) => <p key={r} className="font-mono text-xs break-all text-muted-foreground">{r}</p>)}
            </Row>
          ))}
        </Group>
      )}

      {asked.length > 0 && (
        <Group title="Asked by agents">
          {asked.map((w) => (
            <Row key={w.id} label={w.why} description={`Asked by ${w.from} · ${w.action === "uninstall" ? "removes" : "sets up"} ${w.installer.replace(/-/g, " ")}`}
              control={<Button variant="outline" disabled={!setup.data?.approvals} onClick={() => setTarget({ name: w.installer, arg: w.arg ?? undefined, action: w.action, request: w.id })}>Review</Button>} />
          ))}
        </Group>
      )}

      {found.length > 0 && (
        <Group title="Found in the last run">
          {found.map((n) => <Row key={n} label={n} />)}
        </Group>
      )}

      <Group title="Automatically">
        <Row label="Every night"
          control={<Later why={off}><Switch aria-label="Every night" disabled={!u || (!!off && !u.automatic)} checked={u?.automatic ?? false} onCheckedChange={(on: boolean) => change({ automatic: on })} /></Later>}>
          {ends && (
            <div className="flex flex-col items-start gap-2">
              <p className="text-sm text-message-warning-ink">This stops after a restart, until you open the app.</p>
              <Button variant="outline" disabled={start.isPending} onClick={() => start.mutate()}>Start when I sign in</Button>
            </div>
          )}
        </Row>
        <Row label="Time" htmlFor="upkeep-at"
          control={
            <Input id="upkeep-at" type="time" disabled={!u?.automatic} value={u?.at ?? "03:30"}
              onChange={(e) => { if (e.target.value) change({ at: e.target.value }); }} />
          } />
        {u && u.fix_safe !== null && (
          <Row label="Fix what's safe without asking"
            description="Only fixes the workspace marks as backed up, which can be undone. Anything touching identities, credentials, hooks or agent permissions always waits for you."
            control={<Switch aria-label="Fix what's safe without asking" checked={u.fix_safe} onCheckedChange={(on: boolean) => change({ fix_safe: on })} />} />
        )}
      </Group>

      {helper && (
        <Group title="Help agents find skills">
          <Row label="Add missing search phrases"
            description="After each run, Claude suggests them from skill names and summaries. It can't open files or change anything itself."
            control={<Later why={helper.on ? undefined : helperWhy}><Switch aria-label="Add missing search phrases" disabled={!helper.on && !!helperWhy} checked={helper.on} onCheckedChange={(on: boolean) => change({ helper: on })} /></Later>}>
            {helper.outdated && <div><Button variant="outline" disabled={!setup.data?.approvals} onClick={() => setTarget({ name: "pin" })}>Review the update</Button></div>}
            {(helper.problem ?? (helper.on && helper.refused)) && <p className="text-sm text-message-warning-ink">{helper.problem ?? helper.refused}</p>}
          </Row>
          {helper.added.slice(0, 3).map(addedRow)}
          {helper.added.length > 3 && <More label={`${helper.added.length - 3} more`}>{helper.added.slice(3).map(addedRow)}</More>}
        </Group>
      )}

      <Group title="Upkeep may use">
        {(Object.keys(UPKEEP_NETWORK) as (keyof UpkeepNetwork)[]).map((n) => (
          <Row key={n} label={UPKEEP_NETWORK[n]}
            control={
              <Switch aria-label={`Upkeep may use ${UPKEEP_NETWORK[n]}`} disabled={!u} checked={u?.network[n] ?? false}
                onCheckedChange={(on: boolean) => u && change({ network: { ...u.network, [n]: on } })} />
            } />
        ))}
      </Group>

      <EditorsGroup />

      <More label="How upkeep works, and every step it can take">
        <SetupSection />
      </More>
    </SettingsPage>
  );
}
