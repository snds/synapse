import {
  Button, DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup,
  DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuTrigger, Icon, cn, AppFrameInset,
} from "@unicron/ui";
import { usePersonas, type usePref } from "@/components/settings/store";
import { scopeLabel, sameScope, SURFACE_LABEL, type Scope } from "@/lib/prefs";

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
          {htmlFor ? (
            <label htmlFor={htmlFor} className="type-label text-text-body">{label}</label>
          ) : (
            <span className="type-label text-text-body">{label}</span>
          )}
          {description && <span className="type-caption text-text-secondary">{description}</span>}
        </div>
        <div className="flex min-w-0 max-w-full flex-col items-start gap-2 @lg:shrink-0 @lg:items-end">
          {control}
          {scope}
        </div>
      </div>
      {children}
    </div>
  );
}

/**
 * Where a setting applies (D149), and the way to change it: everywhere, one persona, this device,
 * or this kind of app. Other places' own values are listed, each with a reset, so nothing is
 * hidden: "Dark on Desk Mac" shows here even on the laptop.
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
  if (options.length < 2 && pref.overrides.length === 0) {
    return <span className="text-xs text-muted-foreground">{scopeLabel(options[0] ?? null, names)}</span>;
  }
  const current = pref.from ?? pref.target;
  const key = (s: Scope) => `${s.kind}:${"id" in s ? s.id : ""}`;
  const short = (s: Scope) =>
    s.kind === "everywhere" ? "Everywhere" : s.kind === "persona" ? `Only for ${personaName(s.id)}` : s.kind === "device" ? "Only on this device" : `Only in ${SURFACE_LABEL[s.id].replace(/^The /, "the ")}`;
  const show = format ?? ((v: unknown) => String(v));
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={<Button variant="ghost" size="sm" />}
        aria-label={`Where ${label ?? "this setting"} applies: ${short(current)}`}
      >
        <Icon name={current.kind === "everywhere" ? "earth" : current.kind === "device" ? "laptop" : current.kind === "persona" ? "user--identification" : "gui"} />
        {short(current)}
        {pref.overrides.length > 0 && <span className="rounded border px-1 type-meta">+{pref.overrides.length}</span>}
        <Icon name="chevron--down" />
      </DropdownMenuTrigger>
      {/* The trigger is a small chip, so the menu fits its items instead of the chip. */}
      <DropdownMenuContent align="end" width="fit">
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
        {pref.from && !sameScope(pref.from, { kind: "everywhere" }) && (
          <>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={() => pref.clear(pref.from!)}>
              <Icon name="undo" /> Use the {pref.overrides.some((e) => e.scope.kind === "everywhere") ? "everywhere" : "default"} value here
            </DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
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
