// Personas (drawn: Mobile / 12 `42:1888`, Desktop / 08 `43:3137`; the brief's Y-27). The list of
// personas beside the one chosen (pushed on a phone and at medium width): what it commits as, how
// agents publish for it, its accounts, its colour, and the way to work as it on this device.
// Honest values only: the drawn "no device" banner and "Link a device" are left out, as devices
// can't link yet (app spec), and nothing is chosen until a press.
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameInset, Button, FieldRow, FieldRowAction, ListRow, SectionHeader, toast, useAppFrame } from "@unicron/ui";
import { useEffect, useState } from "react";
import { usePref } from "@/components/settings/store";
import { laterWhy, useAccounts, usePersonas } from "@/components/settings/store";
import { PERSONA_KINDS, PROVIDERS, type GitAccount, type Persona } from "@/lib/connections";
import { count3 } from "@/places/checks/model";
import { PersonaDialog } from "@/places/personas/PersonaDialog";
import { DetailColumn, ListDetail, NothingChosen, useBlockInHead } from "@/shared/list-detail";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";

/** The letter a persona's row leads with, as drawn (A, B, C), by its place in the list. */
const letter = (n: number) => String.fromCharCode(65 + (n % 26));

const PUBLISH: Record<Persona["conduct"], string> = { reviewed: "On a branch, for review", direct: "Straight to the main branch" };
const COLOUR: Record<Persona["color"], string> = { blue: "Blue", green: "Green", amber: "Amber", violet: "Violet", rose: "Rose" };

export function PersonasView() {
  const { persona } = useSearch({ from: "/personas" });
  const navigate = useNavigate({ from: "/personas" });
  const frame = useAppFrame();
  const personas = usePersonas();
  const accounts = useAccounts();
  const focus = usePref<string | null>("persona.focus", null, ["device", "surface"]);
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<Persona | null>(null);
  const list = personas.data ?? [];
  const chosen = list.find((p) => p.id === persona);
  const blockHere = useBlockInHead();
  const accountsOf = (p: Persona) => accounts.data?.filter((a) => a.persona === p.id) ?? [];
  const focused = list.find((p) => p.id === focus.value);
  const pick = (p: Persona) => void navigate({ search: (prev) => ({ ...prev, persona: p.id }), replace: frame.split });
  const addWhy = laterWhy("Adding a persona");
  const accountCount = accounts.data?.length;

  const listPart = (
    <>
      <PlaceHead
        overline={["Personas", personas.data && count3(list.length), accountCount !== undefined && `${count3(accountCount)} accounts`].filter(Boolean).join(" // ")}
        title="Personas"
        count={personas.data ? list.length : undefined}
        meta={personas.data ? (focused ? `Focus // ${focused.label}` : "No focus") : undefined}
        actions={<Button variant="secondary" disabled={!!addWhy} onClick={() => setAdding(true)}>New persona</Button>}
        waiting={blockHere}
      />
      <ListRead
        name="Personas"
        loadingLabel="Reading the personas"
        read={personas}
        empty={list.length === 0}
        emptyWords={{ title: "No personas yet.", body: "This workspace declares no identities yet." }}
        failedTitle="Couldn't read the personas"
      >
        <ul aria-label="Personas" className="flex flex-col pb-8">
          {list.map((p, n) => {
            const mine = accountsOf(p);
            return (
              <ListRow
                key={p.id}
                render={<li />}
                index={letter(n)}
                title={p.label}
                meta={`${count3(mine.length)} accounts // ${PUBLISH[p.conduct]}`}
                metaStyle="label"
                status={p.id === focus.value ? "Active" : undefined}
                selected={frame.split && chosen?.id === p.id}
                onClick={() => pick(p)}
              />
            );
          })}
        </ul>
        {/* Accounts are added and assigned in one place; this list only says where. */}
        <AppFrameInset>
          <div className="pb-8">
            <FieldRow label="Accounts" action={<FieldRowAction render={<Link to="/settings" search={{ section: "accounts" }} />}>Open</FieldRowAction>}>
              {accountCount === undefined ? "—" : accounts.data?.some((a) => !a.persona) ? `${count3(accountCount)} // some belong to no persona` : count3(accountCount)}
            </FieldRow>
          </div>
        </AppFrameInset>
      </ListRead>
    </>
  );

  return (
    <>
      <ListDetail
        label="Personas"
        thing="a persona"
        list={listPart}
        detail={chosen
          ? <PersonaDetail key={chosen.id} persona={chosen} index={list.indexOf(chosen)} accounts={accountsOf(chosen)} focused={chosen.id === focus.value}
              onFocus={(on) => {
                focus.set(on ? chosen.id : undefined);
                toast.success(on ? `This device now works as ${chosen.label}` : `This device no longer works as ${chosen.label}`);
              }}
              onEdit={() => setEditing(chosen)} />
          : <AppFrameInset><NothingChosen section="Personas" thing="a persona" /></AppFrameInset>}
        open={!!chosen}
        onBack={() => void navigate({ search: (prev) => ({ ...prev, persona: undefined }) })}
      />
      <PersonaEditor adding={adding} editing={editing} onClose={() => { setAdding(false); setEditing(null); }} />
    </>
  );
}

/** The add and edit dialog. It keeps showing the persona it had while it closes. */
function PersonaEditor({ adding, editing, onClose }: { adding: boolean; editing: Persona | null; onClose: () => void }) {
  const [shown, setShown] = useState<Persona | null>(null);
  useEffect(() => {
    if (editing) setShown(editing);
  }, [editing]);
  return (
    <PersonaDialog
      persona={adding ? null : (editing ?? shown)}
      open={adding || !!editing}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    />
  );
}

function PersonaDetail({ persona: p, index, accounts, focused, onFocus, onEdit }: {
  persona: Persona;
  index: number;
  accounts: GitAccount[];
  focused: boolean;
  onFocus: (on: boolean) => void;
  onEdit: () => void;
}) {
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const [showAccounts, setShowAccounts] = useState(false);
  const editWhy = laterWhy("Changing a persona");
  return (
    <DetailColumn
      overline={`Persona // ${letter(index)} // ${PERSONA_KINDS[p.kind].label}`}
      title={p.label}
      status={focused ? "Active" : undefined}
      link={{ to: "/personas", search: { persona: p.id } }}
      primary={focused ? undefined : { label: `Work as ${p.label} here`, short: "Work as", icon: "user--identification", onSelect: () => onFocus(true) }}
      secondary={[
        ...(focused ? [{ label: "Stop focusing", icon: "close" as const, onSelect: () => onFocus(false) }] : []),
        { label: "Edit", icon: "edit" as const, onSelect: onEdit, disabled: !!editWhy },
      ]}
      caption={editWhy}
    >
      <div className="flex flex-col gap-8">
        <div className="flex flex-col">
          <FieldRow size={size} label="Commits as">
            {p.name || p.email ? [p.name || "No name set", p.email || "no email set"].join(" // ") : "No name set"}
          </FieldRow>
          <FieldRow size={size} label="Agents publish">{PUBLISH[p.conduct]}</FieldRow>
          <FieldRow size={size} label="Accounts" action={accounts.length ? <FieldRowAction onClick={() => setShowAccounts((v) => !v)}>{showAccounts ? "Hide" : "Show"}</FieldRowAction> : undefined}>
            {count3(accounts.length)}
          </FieldRow>
          <FieldRow size={size} label="Colour">{COLOUR[p.color]}</FieldRow>
        </div>
        {showAccounts && accounts.length > 0 && (
          <section aria-labelledby="persona-accounts" className="flex flex-col">
            <SectionHeader id="persona-accounts" title="Accounts" count={accounts.length} />
            <ul className="flex flex-col">
              {accounts.map((a) => (
                <ListRow
                  key={a.id}
                  render={<li />}
                  title={a.login}
                  meta={PROVIDERS[a.provider].label}
                  metaStyle="label"
                  mainRender={<Link to="/settings" search={{ section: "accounts" }} />}
                />
              ))}
            </ul>
          </section>
        )}
      </div>
    </DetailColumn>
  );
}
