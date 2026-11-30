// "Ask about this" (tray design G9, approved 2026-11-28): Synapse keeps no chats, so Ask hands
// the question to a chat app. With Warpcore on this computer (its address known), one button opens
// a new Warpcore chat in the project, the item quoted. Without it, a menu: Claude Code starts in
// the workspace with the question, or the question is copied for any other agent.
import { useMutation, useQuery } from "@tanstack/react-query";
import { useRouterState } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import type { ComponentProps, ReactNode } from "react";
import { Button, DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger, Icon, toast } from "@unicron/ui";
import { askText, warpcoreAskUrl } from "@/lib/ask";
import { scopeFor, type ChatScope } from "@/lib/chat";
import type { ConnectedApps } from "@/lib/connected-apps";
import { api, openUrl, overviewQuery } from "@/lib/engine";

type Props = {
  /** What it's about. Left out: the item the address shows, or the whole workspace. Null: nothing to ask about. */
  scope?: ChatScope | null;
  /** The question, when the screen has one (a finding's words). */
  question?: string;
  children?: ReactNode;
  variant?: ComponentProps<typeof Button>["variant"];
  block?: boolean;
  disabledReason?: string;
};

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function AskAbout({ scope, question, children = "Ask about this", variant = "secondary", block, disabledReason }: Props) {
  const location = useRouterState({ select: (s) => s.location });
  const here = scopeFor(location.pathname, location.search as Record<string, unknown>);
  const subject = scope === undefined ? here : scope;
  const apps = useQuery({ queryKey: ["connected_apps"], queryFn: () => api<ConnectedApps>("connected_apps"), staleTime: 60_000 });
  const overview = useQuery(overviewQuery);
  const url = apps.data?.warpcore.url ?? null;
  const why = subject ? undefined : (disabledReason ?? "There's nothing here to ask about.");

  const claude = useMutation({
    mutationFn: (prompt: string) => api<string>("resume_launch", { mode: "local", cwd: overview.data?.workspace ?? "", prompt }),
    onSuccess: () => toast.success("Claude Code is starting in a terminal window"),
    onError: (e) => toast.error(errorText(e)),
  });

  if (url) {
    return (
      <Button
        variant={variant}
        block={block}
        disabled={!subject}
        disabledReason={why}
        onClick={() => subject && void openUrl(warpcoreAskUrl(url, { scope: subject, question }, brand.name)).catch((e) => toast.error(errorText(e)))}
      >
        <Icon name="launch" /> {children}
      </Button>
    );
  }

  const text = subject ? askText({ scope: subject, question }) : "";
  const copy = () =>
    void navigator.clipboard.writeText(text).then(
      () => toast("Question copied. Paste it into any agent."),
      () => toast.error("Couldn't copy the question."),
    );
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button variant={variant} block={block} disabled={!subject} disabledReason={why} loading={claude.isPending} />}>
        {children} <Icon name="chevron--down" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" width="auto">
        <DropdownMenuItem disabled={!overview.data?.workspace} onClick={() => claude.mutate(text)}>
          <Icon name="terminal" /> Ask in Claude Code
        </DropdownMenuItem>
        <DropdownMenuItem onClick={copy}>
          <Icon name="copy" /> Copy the question
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
