// The phone's workspace switch sheet (Mobile / 14; the briefs' Y-02; cross-app decisions 7). A
// tab root's page head is the button that opens it. One row per workspace, the open one current,
// its files as the count; then Imports and Manage workspaces; last "Add a workspace…", which
// opens a second sheet with the two ways to add one. The drawn last row, "Import a folder", is
// in that second sheet.
import { NavItem, Separator, Sheet, SheetBody, SheetContent, SheetHeader, SheetOverline, SheetTitle, formatNavCount } from "@unicron/ui";
import { hrefTo, spaced } from "../nav";
import { useWorkspaceList, useWorkspaceSwitch } from "../workspaces";

const IMPORTS = hrefTo("/import");
const MANAGE = hrefTo("/settings", { section: "workspace" });
const IMPORT_A_FOLDER = hrefTo("/import", { new: "1" });
const NEW_WORKSPACE = hrefTo("/create");

/** Which of the two sheets is open. One at a time: the second takes the first's place. */
export type Switching = "switch" | "add" | null;

export function SwitchSheet({ show, onShow }: { show: Switching; onShow: (next: Switching) => void }) {
  const { all, imports } = useWorkspaceList();
  const sw = useWorkspaceSwitch();
  const close = () => onShow(null);
  return (
    <>
      <Sheet open={show === "switch"} onOpenChange={(open) => !open && show === "switch" && close()}>
        <SheetContent side="bottom">
          <SheetHeader>
            <SheetOverline>Workspaces // {formatNavCount(all.length)}</SheetOverline>
            <SheetTitle>Switch workspace</SheetTitle>
          </SheetHeader>
          <SheetBody>
            <nav aria-label="Workspaces" className="flex flex-col gap-1 pb-4">
              {all.map((w) => {
                // Where switching isn't served yet, the others are off and each row says why (#37).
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
                    // A failed switch keeps the sheet open, with the service's words under the row.
                    onClick={w.open ? close : () => void sw.open(w).then((ok) => ok && close())}
                  />
                );
              })}
              <Separator />
              <NavItem label={imports ? spaced("Imports") : "Imports"} icon="document--import" href={IMPORTS} onClick={close}
                // The name says the count as it is written (`02`), so what is read out holds what is shown.
                mark={imports ? { count: imports, label: `${formatNavCount(imports)} not yet written` } : undefined} />
              <NavItem label="Manage workspaces" icon="settings" href={MANAGE} onClick={close} />
              <NavItem label="Add a workspace…" icon="add" aria-haspopup="dialog" onClick={() => onShow("add")} />
            </nav>
          </SheetBody>
        </SheetContent>
      </Sheet>
      <Sheet open={show === "add"} onOpenChange={(open) => !open && show === "add" && close()}>
        <SheetContent side="bottom">
          <SheetHeader>
            <SheetOverline>Workspaces</SheetOverline>
            <SheetTitle>Add a workspace</SheetTitle>
          </SheetHeader>
          <SheetBody>
            <nav aria-label="Ways to add a workspace" className="flex flex-col gap-1 pb-4">
              <NavItem label="Import a folder" icon="folder" href={IMPORT_A_FOLDER} onClick={close} />
              <NavItem label="New workspace" icon="add" href={NEW_WORKSPACE} onClick={close} />
            </nav>
          </SheetBody>
        </SheetContent>
      </Sheet>
    </>
  );
}
