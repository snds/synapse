import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useMemo, useState } from "react";
import { toast } from "@unicron/ui";
import { api, overviewQuery, profileQuery, sampleOnly, SOURCE } from "@/lib/engine";
import type { AccessOverview } from "@/lib/access";
import { accountsFrom, personasFrom, type GitAccount, type Persona, type Upkeep, type WorkspaceInfo } from "@/lib/connections";
import { entryAt, putEntry, resolve, sameScope, type PrefContext, type PrefEntry, type Scope, type ScopeKinds } from "@/lib/prefs";

type PrefList = { entries: PrefEntry[]; device: string };

export const prefsQuery = { queryKey: ["prefs"], queryFn: () => api<PrefList>("prefs") };

/** The persona this device is focused on, read without a persona (it decides the persona). */
function focusOf(list: PrefList | undefined, device: string): string | null {
  if (!list) return null;
  return resolve<string | null>(list.entries, "persona.focus", { device, surface: "desktop", persona: null }, null).value;
}

/** Every preference, the context this window reads them in, and one way to change them. */
export function usePrefs() {
  const queries = useQueryClient();
  const list = useQuery(prefsQuery);
  const profile = useQuery(profileQuery);
  const device = list.data?.device ?? profile.data?.device ?? "this-device";
  const ctx: PrefContext = useMemo(() => ({ device, surface: "desktop", persona: focusOf(list.data, device) }), [device, list.data]);
  const set = useMutation({
    mutationFn: (v: { key: string; scope: Scope; value: unknown }) => api<PrefList>("set_pref", { key: v.key, scope: v.scope, value: v.value ?? null }),
    // Show the change at once; the service's answer replaces it.
    onMutate: (v) => {
      const old = queries.getQueryData<PrefList>(["prefs"]);
      if (old) queries.setQueryData<PrefList>(["prefs"], { ...old, entries: putEntry(old.entries, v.key, v.scope, v.value, device) });
      return { old };
    },
    onSuccess: (fresh) => queries.setQueryData(["prefs"], fresh),
    onError: (e, _v, c) => {
      if (c?.old) queries.setQueryData(["prefs"], c.old);
      toast.error(`Couldn't save that: ${String(e)}`);
    },
  });
  return { entries: list.data?.entries ?? [], ready: !!list.data, ctx, setPref: set.mutate };
}

/**
 * One preference as a row uses it: its value here, where that value comes from, the other places
 * it's set, and the changes. A change goes to the scope the value already comes from (so changing
 * a device's own choice stays on the device); a first change goes to the widest scope allowed.
 */
export function usePref<T>(key: string, fallback: T, kinds: ScopeKinds) {
  const { entries, ctx, setPref, ready } = usePrefs();
  const r = resolve<T>(entries, key, ctx, fallback);
  const widest = widestScope(kinds, ctx);
  // Where the next change goes when nothing is set yet: picked in the scope menu, else the widest.
  const [picked, setPicked] = useState<Scope | null>(null);
  const target: Scope = r.from && kinds.includes(r.from.kind) ? r.from : (picked ?? widest);
  const set = useCallback((value: T | undefined) => setPref({ key, scope: target, value }), [key, setPref, target]);
  /** Moves this context's value to another scope, clearing it from where it was. */
  const moveTo = useCallback(
    (scope: Scope) => {
      if (r.from && sameScope(r.from, scope)) return;
      // A default has nothing to move: the choice only says where the next change goes.
      if (!r.from || r.value === null || r.value === undefined) {
        setPicked(scope);
        return;
      }
      setPref({ key, scope, value: r.value });
      if (r.from) setPref({ key, scope: r.from, value: undefined });
    },
    [key, r.from, r.value, setPref],
  );
  const clear = useCallback((scope: Scope) => setPref({ key, scope, value: undefined }), [key, setPref]);
  // What this context would see without its own value: what Reset brings back.
  const beneath = r.from ? resolve<T>(r.overrides, key, ctx, fallback) : null;
  return { ...r, beneath, ready, ctx, kinds, target, set, moveTo, clear, at: (s: Scope) => entryAt(entries, key, s) };
}

/** Everywhere if allowed, else the narrowest that names this context. */
export function widestScope(kinds: ScopeKinds, ctx: PrefContext): Scope {
  if (kinds.includes("everywhere")) return { kind: "everywhere" };
  if (kinds.includes("persona") && ctx.persona) return { kind: "persona", id: ctx.persona };
  if (kinds.includes("surface")) return { kind: "surface", id: ctx.surface };
  return { kind: "device", id: ctx.device };
}

/**
 * A write the engine doesn't take yet (Stage 4's access process). A plain browser takes every
 * write, from sample data. In the app the control is disabled up front and says why (`Later`),
 * rather than failing after the click (mercury-flows rec 17).
 */
export const WRITES_HERE = SOURCE === "sample";
export function laterWhy(what: string): string | undefined {
  return WRITES_HERE ? undefined : `${what} from the app comes with Stage 4.`;
}

export function usePersonas() {
  return useQuery({
    queryKey: ["personas"],
    queryFn: async () => (SOURCE === "sample" ? sampleOnly<Persona[]>("personas") : personasFrom(await api<AccessOverview>("access"))),
  });
}

export function useAccounts() {
  return useQuery({
    queryKey: ["accounts"],
    queryFn: async () => (SOURCE === "sample" ? sampleOnly<GitAccount[]>("accounts") : accountsFrom(await api<AccessOverview>("access"))),
  });
}

export function useWorkspaces() {
  const overview = useQuery(overviewQuery);
  return useQuery({
    queryKey: ["workspaces", overview.data?.workspace],
    enabled: SOURCE === "sample" || !!overview.data,
    // The open workspace and the others this device knows: every one Create wrote is listed (X16 fixes).
    queryFn: () => api<WorkspaceInfo[]>("workspaces"),
  });
}

export function useUpkeep() {
  return useQuery({ queryKey: ["upkeep"], queryFn: () => (SOURCE === "sample" ? sampleOnly<Upkeep>("upkeep") : Promise.resolve(null)) });
}

/**
 * A write to one of the lists above, refreshing it after. `why` is set while the engine can't take
 * it: the control shows disabled with it (`Later`).
 */
export function useWrite<T>(list: string, method: string, what: string) {
  const queries = useQueryClient();
  const why = laterWhy(what);
  const mutation = useMutation({
    mutationFn: async (params: Record<string, unknown>) => {
      // A disabled control never calls this; a stray call changes nothing.
      if (why) return null;
      return api<T>(method, params);
    },
    onSuccess: (r) => {
      if (r !== null) queries.setQueryData([list], r);
      void queries.invalidateQueries({ queryKey: [list] });
    },
    onError: (e) => toast.error(`${what} didn't work: ${String(e)}`),
  });
  return { ...mutation, why };
}
