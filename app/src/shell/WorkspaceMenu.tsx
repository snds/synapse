// The workspace menu (the briefs' Y-01): the workspaces on this device, then Imports and Manage
// workspaces, and last "Add a workspace…" with its two ways in. Two forms of the same rows: a
// dropdown menu from the sidebar's switcher, and a popover of nav items from the page head while
// the sidebar is its rail (cross-app decisions 7).
import { useState } from "react";
import {
  DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuSub,
  DropdownMenuSubContent, DropdownMenuSubTrigger, Icon, NavItem, NavSection, formatNavCount,
} from "@unicron/ui";
import { hrefTo, spaced } from "./nav";
import { useWorkspaceList, useWorkspaceSwitch } from "./workspaces";

const IMPORTS = hrefTo("/import");
const MANAGE = hrefTo("/settings", { section: "workspace" });
const IMPORT_A_FOLDER = hrefTo("/import", { new: "1" });
const NEW_WORKSPACE = hrefTo("/create");

/** Goes to an address inside the app, for a row that is a menu item and so can't be a link. */
const go = (href: string) => () => void (window.location.hash = href.slice(1));

/** The menu the sidebar's switcher opens: pass it as the switcher's `menu`. */
export function WorkspaceMenuRows() {
  const { all, imports } = useWorkspaceList();
  const sw = useWorkspaceSwitch();
  return (
    <DropdownMenuContent side="bottom" align="start" width="fit">
      <DropdownMenuGroup>
        <DropdownMenuLabel>Workspaces // {formatNavCount(all.length)}</DropdownMenuLabel>
        {all.map((w) => {
          // Where switching isn't served yet, the others are off and each row says why (#37).
          const off = !w.open && !!sw.why;
          const failed = sw.failed?.path === w.path ? sw.failed.words : undefined;
          return (
            <DropdownMenuItem key={w.path} current={w.open} disabled={off} onClick={() => void sw.open(w)}>
              <Icon name={w.open ? "folder--open" : "folder"} />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate">{w.name}</span>
                {off && <span className="type-caption text-text-secondary">{sw.why}</span>}
                {failed && <span className="type-caption text-critical-text">Couldn't open it: {failed}</span>}
              </span>
              {w.files !== null && (
                <span className="type-folio text-text-label">
                  <span aria-hidden>{formatNavCount(w.files)}</span>
                  <span className="sr-only">, {w.files.toLocaleString()} {w.files === 1 ? "file" : "files"}</span>
                </span>
              )}
            </DropdownMenuItem>
          );
        })}
      </DropdownMenuGroup>
      <DropdownMenuSeparator />
      <DropdownMenuItem onClick={go(IMPORTS)}>
        <Icon name="document--import" />
        <span className="flex-1">Imports</span>
        {!!imports && (
          <span className="type-folio text-text-label">
            <span aria-hidden>{formatNavCount(imports)}</span>
            <span className="sr-only">, {imports} not yet written</span>
          </span>
        )}
      </DropdownMenuItem>
      <DropdownMenuItem onClick={go(MANAGE)}>
        <Icon name="settings" /> Manage workspaces
      </DropdownMenuItem>
      <DropdownMenuSub>
        <DropdownMenuSubTrigger>
          <Icon name="add" /> Add a workspace…
        </DropdownMenuSubTrigger>
        <DropdownMenuSubContent width="fit">
          <DropdownMenuItem onClick={go(IMPORT_A_FOLDER)}>
            <Icon name="document--import" /> Import a folder
          </DropdownMenuItem>
          <DropdownMenuItem onClick={go(NEW_WORKSPACE)}>
            <Icon name="add" /> New workspace
          </DropdownMenuItem>
        </DropdownMenuSubContent>
      </DropdownMenuSub>
    </DropdownMenuContent>
  );
}

/** The same rows as nav items, for the page head's popover. `onDone` closes it once a row has done its job. */
export function WorkspaceNavRows({ onDone }: { onDone: () => void }) {
  const { all, imports } = useWorkspaceList();
  const sw = useWorkspaceSwitch();
  const [adding, setAdding] = useState(false);
  return (
    <div className="flex flex-col gap-4">
      <NavSection title="Workspaces" count={all.length}>
        {all.map((w) => {
          const off = !w.open && !!sw.why;
          const failed = sw.failed?.path === w.path ? `Couldn't open it: ${sw.failed.words}` : undefined;
          return (
            <NavItem
              key={w.path}
              label={w.files === null ? w.name : spaced(w.name)}
              icon={w.open ? "folder--open" : "folder"}
              mark={w.files === null ? undefined : { count: w.files, label: `${w.files.toLocaleString()} ${w.files === 1 ? "file" : "files"}` }}
              current={w.open}
              disabled={off}
              tone={failed ? "critical" : undefined}
              toneLabel="couldn't open"
              description={off ? sw.why : failed}
              // A failed switch keeps the popover open, with the service's words under the row.
              onClick={w.open ? onDone : () => void sw.open(w).then((ok) => ok && onDone())}
            />
          );
        })}
      </NavSection>
      <div className="flex flex-col gap-1 pt-4 rule-t">
        <NavItem label={imports ? spaced("Imports") : "Imports"} icon="document--import" href={IMPORTS} onClick={onDone}
          mark={imports ? { count: imports, label: `${imports} not yet written` } : undefined} />
        <NavItem label="Manage workspaces" icon="settings" href={MANAGE} onClick={onDone} />
        <NavItem label="Add a workspace…" icon="add" expanded={adding} onExpandedChange={setAdding} />
        {adding && (
          <>
            <NavItem level={1} label="Import a folder" icon="document--import" href={IMPORT_A_FOLDER} onClick={onDone} />
            <NavItem level={1} label="New workspace" icon="add" href={NEW_WORKSPACE} onClick={onDone} />
          </>
        )}
      </div>
    </div>
  );
}
