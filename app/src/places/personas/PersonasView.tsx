import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { Badge, Button, Icon } from "@unicron/ui";
import { useEffect, useState } from "react";
import { Page, SampleTag } from "@/components/Page";
import { PersonaDot, Row } from "@/components/settings/Controls";
import { Later } from "@/components/settings/Later";
import { laterWhy, useAccounts, usePersonas } from "@/components/settings/store";
import { PERSONA_KINDS, PROVIDERS, type Persona } from "@/lib/connections";
import { SOURCE } from "@/lib/engine";
import { PersonaDialog } from "@/places/personas/PersonaDialog";

/**
 * Personas: each side of your work, editable here (D150), with the accounts it uses. A section of
 * Settings until 2026-11; a place of its own now, with the persona being edited in the address.
 */
export function PersonasView() {
  const { persona } = useSearch({ from: "/personas" });
  const navigate = useNavigate({ from: "/personas" });
  const personas = usePersonas();
  const accounts = useAccounts();
  const [adding, setAdding] = useState(false);
  const chosen = personas.data?.find((p) => p.id === persona) ?? null;
  // The dialog keeps showing the persona it had while it closes.
  const [shown, setShown] = useState<Persona | null>(null);
  useEffect(() => {
    if (chosen) setShown(chosen);
  }, [chosen]);
  const edit = (id?: string) => void navigate({ search: (prev) => ({ ...prev, persona: id }), replace: true });
  const addWhy = laterWhy("Adding a persona");
  return (
    <Page
      place="personas"
      actions={<Later why={addWhy}><Button disabled={!!addWhy} onClick={() => setAdding(true)}><Icon name="add" /> Add persona</Button></Later>}
    >
      <div className="mx-auto flex w-full max-w-4xl flex-col gap-7 p-6 pb-16">
        <div className="flex items-start gap-4">
          <p className="max-w-prose flex-1 text-sm text-muted-foreground">
            The sides of your work: personal, an employer, a client. Each commits under its own name and uses its own accounts, and work never crosses from one to another.
          </p>
          {SOURCE === "sample" && <SampleTag />}
        </div>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {personas.data?.map((p) => {
            const mine = accounts.data?.filter((a) => a.persona === p.id) ?? [];
            return (
              <button key={p.id} type="button" onClick={() => edit(p.id)}
                className="flex flex-col gap-3 rounded-lg border bg-card p-4 text-left text-sm outline-none hover:bg-state-hover focus-visible:ring-2 focus-visible:ring-ring">
                <div className="flex items-center gap-2">
                  <PersonaDot color={p.color} />
                  <span className="flex-1 font-semibold">{p.label}</span>
                  <Badge variant="outline"><Icon name={PERSONA_KINDS[p.kind].icon} data-icon="inline-start" /> {PERSONA_KINDS[p.kind].label}</Badge>
                </div>
                <span className="text-muted-foreground">{p.name || "No name set"} · {p.email || "no email set"}</span>
                <span className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
                  <Icon name={p.conduct === "reviewed" ? "review" : "flash"} />
                  {p.conduct === "reviewed" ? "On a branch, for review" : "Straight to the main branch"}
                  <span aria-hidden>·</span>
                  {mine.length === 0 ? "No accounts yet" : mine.map((a) => `${PROVIDERS[a.provider].label} ${a.login}`).join(", ")}
                </span>
              </button>
            );
          })}
        </div>
        {/* Settings' group, with its title one level up: here it sits right under the page's heading. */}
        <section className="flex flex-col gap-2">
          <div className="flex min-w-0 flex-col gap-0.5">
            <h2 className="type-group-title">Accounts</h2>
            <p className="text-xs text-muted-foreground">Each account belongs to one persona. Add and assign them in Accounts and repos.</p>
          </div>
          <div className="flex flex-col divide-y rounded-lg border bg-card text-sm">
            <Row label={`${accounts.data?.length ?? 0} accounts`} description={accounts.data?.some((a) => !a.persona) ? "Some accounts belong to no persona yet." : "Every account belongs to a persona."}
              control={<Button variant="outline" nativeButton={false} render={<Link to="/settings" search={{ section: "accounts" }} />}>Open Accounts and repos</Button>} />
          </div>
        </section>
      </div>
      <PersonaDialog
        persona={adding ? null : (chosen ?? shown)}
        open={adding || !!chosen}
        onOpenChange={(open) => {
          if (open) return;
          setAdding(false);
          if (chosen) edit(undefined);
        }}
      />
    </Page>
  );
}
