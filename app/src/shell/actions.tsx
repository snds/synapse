// What the shell can do from anywhere (the briefs' Y-05): the command menu and the keys both call
// these, so a command and its key never drift apart.
import { createContext, useContext } from "react";

export type ShellActions = {
  /** Collapses the sidebar to its rail, or opens it again (⌘\). At medium width it opens and closes the drawer. */
  collapse: () => void;
  /** Opens the keys list (?). */
  openKeys: () => void;
  /** Copies a link to what's on screen (D107, ⌘⇧C). */
  copyLink: () => void;
  /** Re-reads the workspace in place and says what the read did ("Check again"). */
  checkAgain: () => void;
};

export const ShellActionsContext = createContext<ShellActions | null>(null);

export function useShellActions(): ShellActions {
  const actions = useContext(ShellActionsContext);
  if (!actions) throw new Error("useShellActions is only for parts inside the Shell");
  return actions;
}

/** What the shell shares with its own parts: the sidebar's form, and the place's fact. */
export type ShellParts = {
  /** The sidebar is collapsed by choice. */
  collapsed: boolean;
  setCollapsed: (next: boolean) => void;
  /** The medium width's drawer is open. */
  drawer: boolean;
  setDrawer: (open: boolean) => void;
  /** A place's own fact for the end of the status line (Search's `05 results`), in place of `Checked // 15:37`. */
  fact: string | null;
  setFact: (fact: string | null) => void;
};

export const ShellPartsContext = createContext<ShellParts | null>(null);

export function useShellParts(): ShellParts {
  const parts = useContext(ShellPartsContext);
  if (!parts) throw new Error("useShellParts is only for parts inside the Shell");
  return parts;
}
