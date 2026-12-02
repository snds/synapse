import {
  DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup,
  DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuTrigger, Icon, IconButton, cn, AppFrameInset,
} from "@unicron/ui";
import { usePersonas, type usePref } from "@/components/settings/store";
import { scopeLabel, SURFACE_LABEL, type Scope } from "@/lib/prefs";

/**
 * Settings' building blocks (D150): a page with a title and one sentence on what it's for, groups
 * of rows, and in each row a label, what it does, the control, and where the value applies.
 */
/**
 * A section's content in Unicron's SettingsFrame, which draws the section's head (its name) itself:
 * here only its one line and its actions. `title` names the section's region for a screen reader.
 */
export function SettingsPage({ title, description, actions, children }: {
  title: string;
  description?: React.ReactNode;
  actions?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section aria-label={title} className="flex flex-col gap-7">
      {(description || actions) && (
        <AppFrameInset>
          <header className="flex flex-wrap items-start gap-4">
            {description && <p className="type-body min-w-0 flex-1 text-text-secondary">{description}</p>}
            {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
          </header>
        </AppFrameInset>
      )}
      {/* The sections' rows aren't full-bleed rows yet: on a phone they keep the 16 from the edges. */}
      <AppFrameInset><div className="flex flex-col gap-7">{children}</div></AppFrameInset>
    </section>
  );
}

export function Group({ title, description, actions, children, className }: {
  title?: string;
  description?: React.ReactNode;
  actions?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <section className="flex flex-col gap-2">
      {(title || actions) && (
        <div className="flex items-end gap-3">
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            {title && <h3 className="type-group-title">{title}</h3>}
            {description && <p className="type-caption text-text-secondary">{description}</p>}
          </div>
          {actions}
        </div>
      )}
      {/* Canvas v66: setting rows stand on the page, a hairline between them, not in a card. Rows
          written for the card kept their 16 at the sides; here they line up with the labels. */}
      <div className={cn("flex flex-col divide-y divide-line-rule [&>*]:px-0", className)}>{children}</div>
    </section>
  );
}

/**
 * One setting: label and help on the left, its control on the right, where it applies under the
 * control. In a narrow column (a phone's pushed section) the row stacks, as FieldRow's stacked
 * size does: label and help above, the control full width under them. The row measures its own
 * width (a container query), so it stacks wherever its column is narrow, not only on a phone.
 */
export function Row({ label, description, htmlFor, control, scope, children }: {
  label: React.ReactNode;
  description?: React.ReactNode;
  htmlFor?: string;
  control?: React.ReactNode;
  scope?: React.ReactNode;
  /** More below the row, such as a disclosed set of choices. */
  children?: React.ReactNode;
}) {
  return (
    <div className="@container flex flex-col gap-3 py-4">
      <div className="flex flex-col gap-3 @lg:flex-row @lg:items-start @lg:gap-4">
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <div className="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
            {htmlFor ? (
              <label htmlFor={htmlFor} className="type-label text-text-body">{label}</label>
            ) : (
              <span className="type-label text-text-body">{label}</span>
            )}
            {scope}
          </div>
          {description && <span className="type-caption text-text-secondary">{description}</span>}
        </div>
        <div className="flex min-w-0 max-w-full flex-col items-start gap-2 @lg:shrink-0 @lg:items-end">
          {control}
        </div>
      </div>
      {children}
    </div>
  );
}

/**
 * Where a setting's value comes from (D149, canvas v66): a small mark beside the label, and only
 * when this place has its own value, one line saying so, what it would be otherwise, and Reset.
 * The mark opens the menu that moves the value (everywhere, one persona, this device, or this
 * kind of app) and lists other places' own values, each with a reset, so nothing is hidden.
 */
export function ScopeMenu({ pref, format, label }: { pref: ReturnType<typeof usePref<unknown>>; format?: (v: unknown) => string; label?: string }) {
  const personas = usePersonas();
  const personaName = (id: string) => personas.data?.find((p) => p.id === id)?.label ?? id;
  const names = { persona: personaName, device: (id: string) => (id === pref.ctx.device ? `This device (${id})` : id) };
  const options: Scope[] = [];
  if (pref.kinds.includes("everywhere")) options.push({ kind: "everywhere" });
  if (pref.kinds.includes("persona") && pref.ctx.persona) options.push({ kind: "persona", id: pref.ctx.persona });
  if (pref.kinds.includes("device")) options.push({ kind: "device", id: pref.ctx.device });
  if (pref.kinds.includes("surface")) options.push({ kind: "surface", id: pref.ctx.surface });
  const current = pref.from ?? pref.target;
  const key = (s: Scope) => `${s.kind}:${"id" in s ? s.id : ""}`;
  const short = (s: Scope) =>
    s.kind === "everywhere" ? "Everywhere" : s.kind === "persona" ? `Only for ${personaName(s.id)}` : s.kind === "device" ? "Only on this device" : `Only in ${SURFACE_LABEL[s.id].replace(/^The /, "the ")}`;
  const show = format ?? ((v: unknown) => String(v));
  const what = label ?? "this setting";
  const icon = current.kind === "everywhere" ? "earth" : current.kind === "device" ? "laptop" : current.kind === "persona" ? "user--identification" : "gui";

  // This place's own value: say so in words, with what Reset brings back.
  const own = pref.from && pref.from.kind !== "everywhere" ? pref.from : null;
  const changed = own && (own.kind === "device" ? "Changed on this device"
    : own.kind === "persona" ? `Changed for ${personaName(own.id)}`
    : `Changed in ${SURFACE_LABEL[own.id].replace(/^The /, "the ")}`);
  const beneath = own && pref.beneath ? `${pref.beneath.from?.kind === "everywhere" ? "everywhere" : "default"} is ${show(pref.beneath.value)}` : null;
  const note = own && (
    // One line of text with Reset as a link at its end; on touch its hit area grows to 44.
    <span className="type-caption text-text-secondary">
      {[changed, beneath].filter(Boolean).join(" · ")}{" "}
      <button type="button" onClick={() => pref.clear(own)} aria-label={`Reset ${what}`}
        className="hit-area inline rounded-sm text-primary-text underline decoration-primary-text/40 decoration-1 underline-offset-[3px] outline-none focus-visible:ring-2 focus-visible:ring-ring">Reset</button>
    </span>
  );

  if (options.length < 2 && pref.overrides.length === 0) {
    const where = scopeLabel(options[0] ?? null, names);
    return (
      <span className="inline-flex items-center gap-1.5">
        <span title={`Applies: ${where}`} className="inline-flex text-text-secondary">
          <Icon name={icon} size={16} label={`Applies: ${where}`} />
        </span>
        {note}
      </span>
    );
  }
  return (
    <span className="inline-flex flex-wrap items-center gap-1.5">
      <DropdownMenu>
        <DropdownMenuTrigger
          render={<IconButton size="icon-xs" label={`Where ${what} applies: ${short(current)}${pref.overrides.length > 0 ? ", set differently elsewhere" : ""}`} />}
        >
          <span className="inline-flex text-text-secondary"><Icon name={icon} size={16} /></span>
        </DropdownMenuTrigger>
        {/* The trigger is a small mark, so the menu fits its items instead of the mark. */}
        <DropdownMenuContent align="start" width="fit">
          <DropdownMenuGroup>
            <DropdownMenuLabel>Where this applies</DropdownMenuLabel>
            <DropdownMenuRadioGroup value={key(current)} onValueChange={(v) => {
              const s = options.find((o) => key(o) === v);
              if (s) pref.moveTo(s);
            }}>
              {options.map((s) => (
                <DropdownMenuRadioItem key={key(s)} value={key(s)}><span className="whitespace-nowrap">{short(s)}</span></DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
          </DropdownMenuGroup>
          {pref.overrides.length > 0 && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuGroup>
                <DropdownMenuLabel>Set differently elsewhere</DropdownMenuLabel>
                {pref.overrides.map((e) => (
                  <DropdownMenuItem key={key(e.scope)} onClick={() => pref.clear(e.scope)}>
                    <span className="min-w-0 flex-1 whitespace-nowrap">
                      {show(e.value)} · {scopeLabel(e.scope, names)}
                    </span>
                    <span className="text-xs text-muted-foreground">Reset</span>
                  </DropdownMenuItem>
                ))}
              </DropdownMenuGroup>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
      {note}
    </span>
  );
}

/** A disclosure for detail most people never need (progressive disclosure, D150). */
export function More({ label, children, defaultOpen }: { label: string; children: React.ReactNode; defaultOpen?: boolean }) {
  return (
    <details className="group flex flex-col gap-3 rounded-lg border bg-card" open={defaultOpen}>
      <summary className="flex cursor-pointer list-none items-center gap-2 p-4 text-sm font-medium outline-none select-none focus-visible:ring-2 focus-visible:ring-ring [&::-webkit-details-marker]:hidden">
        <span className="flex transition-transform group-open:rotate-90"><Icon name="chevron--right" /></span>
        {label}
      </summary>
      <div className="flex flex-col gap-6 border-t p-4">{children}</div>
    </details>
  );
}

/** A colour dot for a persona, so the same colour marks it everywhere. */
export const PERSONA_DOT: Record<string, string> = {
  blue: "bg-persona-blue",
  green: "bg-persona-green",
  amber: "bg-persona-amber",
  violet: "bg-persona-violet",
  rose: "bg-persona-rose",
};
export function PersonaDot({ color, className }: { color: string; className?: string }) {
  return <span aria-hidden className={cn("inline-block size-2.5 shrink-0 rounded-full", PERSONA_DOT[color] ?? PERSONA_DOT.blue, className)} />;
}
