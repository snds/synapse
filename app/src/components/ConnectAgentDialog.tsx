// Connect an agent app through its own sign-in (D274, L6.13): SY-96 to SY-99 and SY-105, the
// same four steps for every app (sign in, finish in the browser or enter a code, check,
// connected), SY-106 when the app isn't installed and SY-107 when the sign-in didn't finish.
// Opened from Connect on the agents step and from Settings › Connections › Agent sign-ins.
// Synapse never holds the password or token: the app signs in its own way and keeps it.
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Banner,
  Button,
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogOverline,
  DialogTitle,
  FieldRow,
  FieldRowAction,
  Progress,
  Step,
  Steps,
  toast,
} from "@unicron/ui";
import type { BridgeKind } from "@/generated/BridgeKind";
import type { SigninFlow } from "@/generated/SigninFlow";
import { api } from "@/lib/engine";
import { checkLines, overline, titleOf, waiting } from "@/lib/signin";
import { counted } from "@/lib/remedy";

/** How often the dialog asks where the sign-in stands; each ask moves it on. */
const POLL_MS = 1000;

function copy(text: string, what: string) {
  void navigator.clipboard?.writeText(text).then(
    () => toast(`${what} copied`),
    () => toast.error(`Couldn't copy the ${what.toLowerCase()}`),
  );
}

export function ConnectAgentDialog({ kind, open, onOpenChange, onConnectAnother, leave = "Cancel" }: {
  kind: BridgeKind;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Step 4's second action; without it, the dialog offers Done alone. */
  onConnectAnother?: () => void;
  /** The word that leaves without signing in: "Not now" where sign-in is a step of something bigger. */
  leave?: string;
}) {
  const queries = useQueryClient();
  const [flowId, setFlowId] = useState<string | null>(null);
  const begin = useMutation({
    mutationFn: () => api<SigninFlow>("bridge_signin_begin", { kind }),
    onSuccess: (f) => {
      setFlowId(f.id);
      queries.setQueryData(["bridge_signin_state", f.id], f);
    },
  });
  // A new flow each time the dialog opens for an app.
  useEffect(() => {
    if (open) begin.mutate();
    else setFlowId(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, kind]);

  const state = useQuery({
    queryKey: ["bridge_signin_state", flowId],
    queryFn: () => api<SigninFlow>("bridge_signin_state", { flow: flowId }),
    enabled: open && !!flowId,
    refetchInterval: (q) => (q.state.data && waiting(q.state.data) ? POLL_MS : false),
  });
  const flow = state.data ?? begin.data ?? null;

  const openSignin = useMutation({
    mutationFn: () => api<SigninFlow>("bridge_signin_open", { flow: flowId }),
    onSuccess: (f) => queries.setQueryData(["bridge_signin_state", f.id], f),
    onError: (e) => toast.error(`Couldn't start the sign-in: ${String(e)}`),
  });
  const cancel = () => {
    if (flowId && flow && !["connected", "failed", "cancelled"].includes(flow.step)) void api("bridge_signin_cancel", { flow: flowId }).catch(() => {});
    onOpenChange(false);
  };
  useEffect(() => {
    if (flow?.step === "connected") {
      void queries.invalidateQueries({ queryKey: ["bridge_agents"] });
      void queries.invalidateQueries({ queryKey: ["bridge_signin_apps"] });
      void queries.invalidateQueries({ queryKey: ["bridge_writers"] });
    }
  }, [flow?.step, queries]);

  return (
    <Dialog open={open} onOpenChange={(next) => !next && cancel()} closeOnOutsideClick={false}>
      <DialogContent>
        {!flow ? (
          <DialogHeader>
            <DialogOverline>Connect</DialogOverline>
            <DialogTitle>{begin.isError ? "Couldn't start" : "Getting ready…"}</DialogTitle>
            {begin.isError && <DialogDescription>{String(begin.error)}</DialogDescription>}
          </DialogHeader>
        ) : (
          <>
            <DialogHeader>
              <DialogOverline>{overline(flow)}</DialogOverline>
              <DialogTitle>{titleOf(flow)}</DialogTitle>
            </DialogHeader>
            <DialogBody>
              <Body flow={flow} />
            </DialogBody>
            <DialogFooter>
              <Actions
                flow={flow}
                busy={openSignin.isPending}
                onCancel={cancel}
                onOpen={() => openSignin.mutate()}
                onDone={() => onOpenChange(false)}
                onConnectAnother={onConnectAnother}
                leave={leave}
              />
            </DialogFooter>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}

function Body({ flow }: { flow: SigninFlow }) {
  const f = flow.facts;
  switch (flow.step) {
    case "not-installed":
      return (
        <div className="flex flex-col">
          <p className="type-body pb-4">Install it, then check again.</p>
          <FieldRow size="stacked" label="Install with" action={<FieldRowAction onClick={() => copy(f.install, "Command")}>Copy</FieldRowAction>}>
            {f.install}
          </FieldRow>
          <FieldRow size="stacked" label="Or download">{f.download}</FieldRow>
        </div>
      );
    case "ready":
      return (
        <div className="flex flex-col">
          <p className="type-body pb-4">{`Use your own ${f.label} sign-in. Synapse never sees your password or token.`}</p>
          <FieldRow size="stacked" label="Account">{f.account}</FieldRow>
          <FieldRow size="stacked" label="Signs in at">{f.signs_in_at}</FieldRow>
          <FieldRow size="stacked" label="Runs on this computer">{f.command}</FieldRow>
          <FieldRow size="stacked" label="Answers go to">{f.answers_go_to}</FieldRow>
        </div>
      );
    case "browser":
      // An app with no sign-in command of its own (Gemini CLI): the person runs it once in a terminal.
      if (f.method === "terminal")
        return (
          <div className="flex flex-col gap-4">
            <p className="type-body">Run this in a terminal, choose Sign in with Google, and finish in your browser. This waits until you're signed in.</p>
            <FieldRow size="stacked" label="Run in a terminal" action={<FieldRowAction onClick={() => copy(f.command, "Command")}>Copy</FieldRowAction>}>
              {f.command}
            </FieldRow>
            <Progress value={null} tone="live" aria-label="Waiting for the sign-in" />
          </div>
        );
      return (
        <div className="flex flex-col gap-4">
          <p className="type-body">Waiting for {f.signs_in_at.split(",")[0]}.</p>
          <Progress value={null} tone="live" aria-label="Waiting for the sign-in" />
          {flow.url && (
            <FieldRow size="stacked" label="If the browser didn't open" action={<FieldRowAction onClick={() => copy(flow.url!, "Link")}>Copy</FieldRowAction>}>
              {flow.url}
            </FieldRow>
          )}
        </div>
      );
    case "code":
      return (
        <div className="flex flex-col gap-4">
          <p className="type-body">Enter this code at {flow.url.replace(/^https:\/\//, "")}.</p>
          <div className="flex flex-col">
            <FieldRow size="stacked" label="Your code" action={flow.code ? <FieldRowAction onClick={() => copy(flow.code!, "Code")}>Copy</FieldRowAction> : undefined}>
              {flow.code ?? "Waiting for the code…"}
            </FieldRow>
            {flow.expires_in_s != null && <FieldRow size="stacked" label="Expires">{`In ${counted(Math.round(flow.expires_in_s / 60), "minute")}`}</FieldRow>}
          </div>
          <Progress value={null} tone="live" aria-label="Waiting for the code to be entered" />
        </div>
      );
    case "checking":
      return (
        <div className="flex flex-col gap-4">
          <p className="type-body">Running a short test on this computer.</p>
          <Steps>
            {checkLines(flow).map((l, n) => (
              <Step key={l.title} index={String(n + 1).padStart(2, "0")} title={l.title} status={l.status} live={l.status === "current"} />
            ))}
          </Steps>
        </div>
      );
    case "connected":
      return (
        <div className="flex flex-col">
          <FieldRow size="stacked" label="Signed in as">{flow.signed_in_as ?? `Your ${f.label} sign-in`}</FieldRow>
          <FieldRow size="stacked" label="Writes suggestions with">{f.writes_with}</FieldRow>
          <FieldRow size="stacked" label="Answers go to">{`${f.answers_go_to}, through your sign-in`}</FieldRow>
          <FieldRow size="stacked" label="Change or disconnect">Settings › Connections</FieldRow>
        </div>
      );
    case "failed":
      return (
        <div className="flex flex-col gap-4">
          <Banner tone="critical" title="Sign-in didn't finish">{flow.why}</Banner>
          <FieldRow size="stacked" label="Account">{f.account}</FieldRow>
        </div>
      );
    case "cancelled":
      return <p className="type-body">Cancelled. Nothing was saved.</p>;
  }
}

function Actions({ flow, busy, onCancel, onOpen, onDone, onConnectAnother, leave }: {
  flow: SigninFlow;
  busy: boolean;
  onCancel: () => void;
  onOpen: () => void;
  onDone: () => void;
  onConnectAnother?: () => void;
  leave: string;
}) {
  const cancel = <Button variant="outline" onClick={onCancel}>{leave}</Button>;
  switch (flow.step) {
    case "not-installed":
      return <>{cancel}<Button loading={busy} onClick={onOpen}>Check again</Button></>;
    case "ready":
      return <>{cancel}<Button loading={busy} onClick={onOpen}>Open sign-in</Button></>;
    case "browser":
      return <>{cancel}{flow.url && <Button render={<a href={flow.url} target="_blank" rel="noreferrer" />}>Open again</Button>}</>;
    case "code":
      return <>{cancel}<Button render={<a href={flow.url} target="_blank" rel="noreferrer" />}>Open {flow.url.replace(/^https:\/\//, "").split("/")[0]}</Button></>;
    case "checking":
      return <>{cancel}<Button disabled disabledReason="The test is still running">Continue</Button></>;
    case "connected":
      return <>{onConnectAnother && <Button variant="outline" onClick={onConnectAnother}>Connect another</Button>}<Button onClick={onDone}>Done</Button></>;
    case "failed":
      return <>{cancel}<Button loading={busy} onClick={onOpen}>Try again</Button></>;
    case "cancelled":
      return <Button onClick={onDone}>Close</Button>;
  }
}
