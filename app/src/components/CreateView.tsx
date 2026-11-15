import { useState } from "react";
import { counted } from "@/lib/remedy";
import { useMutation, useQuery } from "@tanstack/react-query";
import { Button, Checkbox, Icon, Input, Label, NativeSelect, NativeSelectOption, Spinner, Textarea, cn } from "@unicron/ui";
import { toast } from "@unicron/ui";
import { MoreList } from "@/components/DetailSheet";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { api, SOURCE } from "@/lib/engine";
import { APPS, emptyForm, emptySkill, problems, slug, STEPS, toSpec, type Form, type Level, type SkillForm } from "@/lib/create";

type Planned = { files: { path: string; purpose: string | null; bytes: number }[]; errors: { check: string; summary: string; nodes: string[] }[] };

const LEVELS: { id: Level; label: string }[] = [
  { id: "hobbyist", label: "Learning it for fun" },
  { id: "intermediate", label: "Know the basics" },
  { id: "advanced", label: "Fluent" },
  { id: "expert", label: "Expert" },
];

/**
 * Create a workspace (Stage 3 item 9): the profile in six short steps, then the plan with the
 * Create gate's verdict, then the write into a new folder. Skills come out at your level in each
 * domain, as outlines to fill in; an agent can write them for you (item 10).
 */
export function CreateView() {
  const [form, setForm] = useState<Form>(emptyForm);
  const [step, setStep] = useState(0);
  const set = (patch: Partial<Form>) => setForm((f) => ({ ...f, ...patch }));
  const left = problems(form, step);
  const last = step === STEPS.length - 1;
  return (
    <Page place="create">
      <PaneBar className="gap-3 px-6">
        <p className="text-sm">
          Step {step + 1} of {STEPS.length}: <span className="font-medium">{STEPS[step]}</span>
        </p>
        <div className="flex-1" />
        {SOURCE === "sample" && <SampleTag />}
      </PaneBar>
      <div className="grid min-h-0 flex-1 grid-cols-[14rem_minmax(0,1fr)]">
        <ol className="flex flex-col gap-1 border-r px-3 py-4" aria-label="Steps">
          {STEPS.map((s, i) => (
            <li key={s}>
              <button
                type="button"
                disabled={i > step && problems(form, step).length > 0}
                aria-current={i === step ? "step" : undefined}
                onClick={() => setStep(i)}
                className={cn(
                  "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm outline-none focus-visible:bg-accent disabled:opacity-50",
                  i === step ? "bg-primary-soft font-medium text-foreground edge-l" : "hover:bg-state-hover",
                )}
              >
                <span className="w-5 text-right tabular-nums text-muted-foreground">{i + 1}</span>
                {s}
              </button>
            </li>
          ))}
        </ol>
        <div className="flex min-h-0 flex-col">
          <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">
            <div className="flex max-w-2xl flex-col gap-4">
              {step === 0 && <You form={form} set={set} />}
              {step === 1 && <Apps form={form} set={set} />}
              {step === 2 && <Personas form={form} set={set} />}
              {step === 3 && <Skills form={form} set={set} />}
              {step === 4 && <Projects form={form} set={set} />}
              {step === 5 && <Preferences form={form} set={set} />}
              {step === 6 && <Review form={form} />}
            </div>
          </div>
          {!last && (
            <PaneBar className="h-auto min-h-12 flex-wrap gap-3 border-t border-b-0 px-6 py-1.5">
              <p className="min-w-0 flex-1 text-xs text-muted-foreground">{left.length > 0 ? `Still needed: ${left.join("; ")}.` : "Ready for the next step."}</p>
              <Button variant="outline" disabled={step === 0} onClick={() => setStep(step - 1)}>
                Back
              </Button>
              <Button disabled={left.length > 0} onClick={() => setStep(step + 1)}>
                Continue
              </Button>
            </PaneBar>
          )}
        </div>
      </div>
    </Page>
  );
}

type Props = { form: Form; set: (p: Partial<Form>) => void };

function CreateFormField({ id, label, help, children }: { id: string; label: string; help?: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={id}>{label}</Label>
      {children}
      {help && (
        <p id={`${id}-help`} className="text-xs text-muted-foreground">
          {help}
        </p>
      )}
    </div>
  );
}

function You({ form, set }: Props) {
  return (
    <>
      <h2 className="text-base font-semibold">A workspace for you</h2>
      <p className="text-sm text-muted-foreground">
        Six short steps, then you see every file before anything is written. It goes into a new folder you pick; nothing else on this computer changes.
      </p>
      <CreateFormField id="create-name" label="Your name">
        <Input id="create-name" value={form.name} onChange={(e) => set({ name: e.target.value })} />
      </CreateFormField>
      <CreateFormField id="create-handle" label="A short handle" help={`Optional. Without one: ${slug(form.name.split(/\s+/)[0] ?? "") || "me"}.`}>
        <Input id="create-handle" value={form.handle} onChange={(e) => set({ handle: e.target.value })} aria-describedby="create-handle-help" />
      </CreateFormField>
    </>
  );
}

function Apps({ form, set }: Props) {
  const toggle = (id: string, on: boolean) => set({ agents: on ? [...new Set([...form.agents, id])] : form.agents.filter((a) => a !== id) });
  return (
    <>
      <h2 className="text-base font-semibold">The AI apps you use</h2>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">Apps</legend>
        {APPS.map((a) => (
          <label key={a.id} className="flex items-center gap-2 text-sm">
            <Checkbox checked={form.agents.includes(a.id)} onCheckedChange={(on) => toggle(a.id, on === true)} />
            {a.label}
          </label>
        ))}
      </fieldset>
      <CreateFormField id="create-primary" label="The one you use most">
        <NativeSelect id="create-primary" value={form.primary} onChange={(e) => set({ primary: e.target.value })}>
          {APPS.filter((a) => form.agents.includes(a.id)).map((a) => (
            <NativeSelectOption key={a.id} value={a.id}>
              {a.label}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </CreateFormField>
      <CreateFormField id="create-machines" label="Your devices" help="Comma-separated, such as laptop, phone.">
        <Input id="create-machines" value={form.machines} onChange={(e) => set({ machines: e.target.value })} aria-describedby="create-machines-help" />
      </CreateFormField>
    </>
  );
}

function Personas({ form, set }: Props) {
  return (
    <>
      <h2 className="text-base font-semibold">Work and personal</h2>
      <CreateFormField id="create-context" label="Whose workspace is it?">
        <NativeSelect id="create-context" value={form.context} onChange={(e) => set({ context: e.target.value === "work" ? "work" : "personal-solo" })}>
          <NativeSelectOption value="personal-solo">Mine (personal, maybe some work)</NativeSelectOption>
          <NativeSelectOption value="work">For work only</NativeSelectOption>
        </NativeSelect>
      </CreateFormField>
      {form.context !== "work" && (
        <CreateFormField id="create-separation" label="Work and personal" help="Walled keeps the personal file on this computer only.">
          <NativeSelect id="create-separation" value={form.separation} onChange={(e) => set({ separation: e.target.value === "blended" ? "blended" : "walled" })} aria-describedby="create-separation-help">
            <NativeSelectOption value="walled">Walled apart</NativeSelectOption>
            <NativeSelectOption value="blended">Shared</NativeSelectOption>
          </NativeSelect>
        </CreateFormField>
      )}
      <CreateFormField id="create-role" label="Your work, in a line" help="Optional, such as Senior backend engineer on a payments team.">
        <Input id="create-role" value={form.role} onChange={(e) => set({ role: e.target.value })} aria-describedby="create-role-help" />
      </CreateFormField>
      <CreateFormField id="create-summary" label="What the work involves" help="Optional.">
        <Textarea id="create-summary" rows={2} value={form.summary} onChange={(e) => set({ summary: e.target.value })} aria-describedby="create-summary-help" />
      </CreateFormField>
      {form.context !== "work" && (
        <CreateFormField id="create-interests" label="Personal interests" help="Optional, comma-separated.">
          <Input id="create-interests" value={form.interests} onChange={(e) => set({ interests: e.target.value })} aria-describedby="create-interests-help" />
        </CreateFormField>
      )}
      <p className="text-xs text-muted-foreground">Accounts and integrations for each side come with personas and access (Stage 4).</p>
    </>
  );
}

function SkillEditor({ s, i, hubs, onChange, onRemove }: { s: SkillForm; i: number; hubs: string[]; onChange: (s: SkillForm) => void; onRemove: () => void }) {
  const id = `skill-${i}`;
  const ch = (p: Partial<SkillForm>) => onChange({ ...s, ...p });
  return (
    <fieldset className="flex flex-col gap-3 rounded-md border px-4 py-3">
      <legend className="px-1 text-sm font-medium">{s.title || `Skill ${i + 1}`}</legend>
      <div className="grid gap-3 sm:grid-cols-2">
        <CreateFormField id={`${id}-title`} label="Name">
          <Input id={`${id}-title`} value={s.title} onChange={(e) => ch({ title: e.target.value, name: slug(e.target.value) })} />
        </CreateFormField>
        <CreateFormField id={`${id}-level`} label="Your level in it">
          <NativeSelect id={`${id}-level`} value={s.level} onChange={(e) => ch({ level: e.target.value as Level })}>
            {LEVELS.map((l) => (
              <NativeSelectOption key={l.id} value={l.id}>
                {l.label}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </CreateFormField>
        <CreateFormField id={`${id}-kind`} label="Kind">
          <NativeSelect id={`${id}-kind`} value={s.kind} onChange={(e) => ch({ kind: e.target.value === "spoke" ? "spoke" : "hub", hub: e.target.value === "spoke" ? (hubs[0] ?? "") : "" })}>
            <NativeSelectOption value="hub">A domain (a hub)</NativeSelectOption>
            <NativeSelectOption value="spoke" disabled={hubs.length === 0}>
              One job within a domain
            </NativeSelectOption>
          </NativeSelect>
        </CreateFormField>
        {s.kind === "spoke" && (
          <CreateFormField id={`${id}-hub`} label="Its domain">
            <NativeSelect id={`${id}-hub`} value={s.hub} onChange={(e) => ch({ hub: e.target.value })}>
              {hubs.map((h) => (
                <NativeSelectOption key={h} value={h}>
                  {h}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </CreateFormField>
        )}
      </div>
      <CreateFormField id={`${id}-desc`} label="What it does, and when to use it">
        <Textarea id={`${id}-desc`} rows={2} value={s.desc} onChange={(e) => ch({ desc: e.target.value })} />
      </CreateFormField>
      <CreateFormField id={`${id}-triggers`} label="Phrases that should load it" help="Comma-separated, as you'd type them.">
        <Input id={`${id}-triggers`} value={s.triggers} onChange={(e) => ch({ triggers: e.target.value })} aria-describedby={`${id}-triggers-help`} />
      </CreateFormField>
      {s.level === "expert" && (
        <CreateFormField id={`${id}-seniority`} label="Seniority" help="Optional, such as staff or principal. It adds how you set the bar for others.">
          <Input id={`${id}-seniority`} value={s.seniority} onChange={(e) => ch({ seniority: e.target.value })} aria-describedby={`${id}-seniority-help`} />
        </CreateFormField>
      )}
      <div>
        <Button variant="ghost" onClick={onRemove}>
          <Icon name="trash-can" /> Remove
        </Button>
      </div>
    </fieldset>
  );
}

function Skills({ form, set }: Props) {
  const hubs = form.skills.filter((s) => s.kind === "hub").map((s) => s.name).filter(Boolean);
  const update = (i: number, s: SkillForm) => set({ skills: form.skills.map((x, n) => (n === i ? s : x)) });
  return (
    <>
      <h2 className="text-base font-semibold">What you work on</h2>
      <p className="text-sm text-muted-foreground">
        Each domain becomes a skill written at your level: one you're learning for fun teaches the basics; one you're expert in captures your own judgment. They start as
        outlines to fill in. Every workspace also gets session start and end, close-out and plan-ahead.
      </p>
      {form.skills.map((s, i) => (
        <SkillEditor key={i} s={s} i={i} hubs={hubs.filter((h) => h !== s.name)} onChange={(x) => update(i, x)} onRemove={() => set({ skills: form.skills.filter((_, n) => n !== i) })} />
      ))}
      <div className="flex gap-2">
        <Button variant="outline" onClick={() => set({ skills: [...form.skills, emptySkill()] })}>
          <Icon name="add" /> Add a domain
        </Button>
        <Button variant="outline" disabled={hubs.length === 0} onClick={() => set({ skills: [...form.skills, emptySkill(hubs[0])] })}>
          <Icon name="add" /> Add a job within one
        </Button>
      </div>
    </>
  );
}

function Projects({ form, set }: Props) {
  return (
    <>
      <h2 className="text-base font-semibold">Projects</h2>
      <CreateFormField id="create-projects" label="Your projects" help="One per line, or none for now. Each gets a folder and a baton, the note that says where work stopped and what's next.">
        <Textarea id="create-projects" rows={4} value={form.projects} onChange={(e) => set({ projects: e.target.value })} aria-describedby="create-projects-help" />
      </CreateFormField>
    </>
  );
}

function Preferences({ form, set }: Props) {
  return (
    <>
      <h2 className="text-base font-semibold">How you like to work</h2>
      <CreateFormField id="create-tone" label="How replies should sound" help="Optional, such as warm and plain, or terse.">
        <Input id="create-tone" value={form.tone} onChange={(e) => set({ tone: e.target.value })} aria-describedby="create-tone-help" />
      </CreateFormField>
      <CreateFormField id="create-audience" label="Who they're written for" help="Optional, such as a designer, not an engineer.">
        <Input id="create-audience" value={form.audience} onChange={(e) => set({ audience: e.target.value })} aria-describedby="create-audience-help" />
      </CreateFormField>
      <CreateFormField id="create-banned" label="Never do these" help="Optional, one per line.">
        <Textarea id="create-banned" rows={3} value={form.banned} onChange={(e) => set({ banned: e.target.value })} aria-describedby="create-banned-help" />
      </CreateFormField>
    </>
  );
}

function Review({ form }: { form: Form }) {
  const spec = toSpec(form);
  const plan = useQuery({ queryKey: ["create_plan", JSON.stringify(spec)], queryFn: () => api<Planned>("create_plan", { spec }), staleTime: Infinity });
  const [dest, setDest] = useState("");
  const [git, setGit] = useState(true);
  const write = useMutation({
    mutationFn: () => api<{ dest: string; files: number; errors: unknown[]; git: { commit?: string; error?: string } | null }>("create_write", { spec, dest: dest.trim(), git }),
    onSuccess: (r) => toast(r.errors.length === 0 ? `Written: ${counted(r.files, "file")} in ${r.dest}. The Create gate passes.` : `Written, but the Create gate finds ${counted(r.errors.length, "issue")}.`),
    onError: (e) => toast.error(`Nothing written: ${String(e)}`),
  });
  const p = plan.data;
  return (
    <>
      <h2 className="text-base font-semibold">Your workspace</h2>
      {plan.isPending ? (
        <p className="flex items-center gap-2 text-sm">
          <Spinner /> Making the plan…
        </p>
      ) : plan.isError ? (
        <p className="text-sm text-danger-text" role="alert">
          {String(plan.error)}
        </p>
      ) : p ? (
        <>
          <p className="text-sm">
            {counted(p.files.length, "file")}, {counted(spec.skills.length + 4, "skill")} and {spec.projects.length} {spec.projects.length === 1 ? "project" : "projects"}.{" "}
            {p.errors.length === 0 ? "The Create gate passes: every check finds nothing critical or high." : `The Create gate finds ${counted(p.errors.length, "issue")}.`}
          </p>
          <MoreList
            items={p.files}
            render={(f) => (
              <span className="flex min-w-0 items-baseline gap-2">
                <span className="truncate font-mono text-xs">{f.path}</span>
                <span className="shrink-0 text-xs text-muted-foreground">{f.purpose}</span>
              </span>
            )}
          />
        </>
      ) : null}
      <CreateFormField id="create-dest" label="Where it goes" help="A full path to a new or empty folder.">
        <div className="flex flex-wrap items-center gap-2">
          <div className="min-w-0 flex-1">
            <Input id="create-dest" value={dest} onChange={(e) => setDest(e.target.value)} placeholder={`/Users/you/Projects/${spec.id}-workspace`} aria-describedby="create-dest-help" />
          </div>
          <Button disabled={!dest.trim() || !p || write.isPending} onClick={() => write.mutate()}>
            {write.isPending ? <Spinner /> : <Icon name="folder--add" />} Create it
          </Button>
        </div>
      </CreateFormField>
      <label className="flex items-center gap-2 text-sm">
        <Checkbox checked={git} onCheckedChange={(on) => setGit(on === true)} />
        Make it a git repository with a first commit (recommended: every change can be seen and undone)
      </label>
      {write.data && (
        <p className="text-sm" role="status">
          Created in <span className="selectable font-mono text-xs">{write.data.dest}</span>
          {write.data.git?.commit ? `, with its first commit (${write.data.git.commit.slice(0, 7)}).` : write.data.git?.error ? `. ${write.data.git.error}` : "."}
        </p>
      )}
    </>
  );
}
