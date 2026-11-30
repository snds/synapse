// SY-26, the adopt gate (Stage L item L2.4, plan 18 §4.3; LS3, LS4). It opens over whatever it was
// started from (a source's tree, the listener's inbox, the chat), so the person never loses their
// place. In order: every file it will write, the checks (hidden text, the skill scan, the licence,
// where it lands, the pin), then what comes with it. Each hook, MCP server and script is off until
// the person ticks it; linking in place instead of copying is the second choice (D246). One
// primary action, Review changes, saves one proposal for review. Hidden text stops the gate: Adopt stays off
// and the gate shows where each hidden character is.
//
// The shell draws it once; `openAdoptGate({source, item})` opens it.
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AdaptiveDialog, Banner, Button, Checkbox, CodeBlock, Label, SectionHeader,
  Table, TableBody, TableCell, TableHead, TableHeader, TableRow, toast,
} from "@unicron/ui";
import { api } from "@/lib/engine";
import { errorText } from "@/lib/approvals";
import {
  adoptBlocked, adoptLabel, checkRows, fileWhat, gateOverline, gatePromise, gateTitle, noServersLine, openAdoptGate, toolLabel,
  useAdoptAsk, type AdoptAsk, type Adopted, type Gate,
} from "@/lib/adopt";

export function AdoptGate() {
  const ask = useAdoptAsk();
  const queries = useQueryClient();
  const [link, setLink] = useState(false);
  const [yes, setYes] = useState<ReadonlySet<string>>(new Set());
  const [shown, setShown] = useState<string | null>(null);

  // A new item starts with nothing ticked: every tool is refused by default.
  useEffect(() => {
    setLink(!!ask?.link);
    setYes(new Set());
    setShown(null);
  }, [ask?.source, ask?.item, ask?.link]);

  const asked: AdoptAsk | null = ask ? { ...ask, link } : null;
  const gate = useQuery({
    queryKey: ["adopt_preview", asked],
    queryFn: () => api<{ gate: Gate }>("adopt_preview", asked).then((r) => r.gate),
    enabled: !!asked,
    staleTime: 0,
    retry: false,
  });

  const adopt = useMutation({
    mutationFn: (g: Gate) => api<Adopted>("adopt_propose", { ...asked, hash: g.hash, consent: [...yes] }),
    onSuccess: (a) => {
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      toast(`Saved for review: ${a.proposal.title}.`);
      openAdoptGate(null);
    },
  });

  if (!ask) return null;
  const g = gate.data;
  const blocked = g ? adoptBlocked(g, yes) : null;
  const tick = (id: string, on: boolean) =>
    setYes((s) => {
      const next = new Set(s);
      if (on) next.add(id);
      else next.delete(id);
      return next;
    });
  const preview = g?.files.find((f) => f.path === shown);

  return (
    <AdaptiveDialog
      open
      onOpenChange={(next) => {
        if (!next) openAdoptGate(null);
      }}
      // 720, as SY-26 is drawn: long paths beside what each file is.
      size="compose"
      overline={g ? gateOverline(g) : `Adopt // ${ask.source}`}
      title={g ? gateTitle(g) : `Adopt ${ask.item.split("/").pop() ?? ask.item}`}
      description={g ? gatePromise(g) : undefined}
      footer={
        <>
          <Button variant="secondary" onClick={() => openAdoptGate(null)}>Cancel</Button>
          <Button
            loading={adopt.isPending}
            disabled={!g || !!blocked}
            disabledReason={blocked ?? undefined}
            onClick={() => g && adopt.mutate(g)}
          >
            {g ? adoptLabel(g) : "Review changes"}
          </Button>
        </>
      }
    >
      {gate.isPending && <p className="type-caption text-text-secondary">Reading the item and scanning every file…</p>}
      {gate.isError && <Banner tone="critical" title="Couldn't open the gate" body={errorText(gate.error)} />}
      {g && (
        <div className="flex flex-col gap-4">
          {adopt.isError && <Banner tone="critical" title="Not saved" body={errorText(adopt.error)} />}

          <SectionHeader title={g.mode === "link" ? "Files it reads in place" : "Files it will write"} count={g.files.length} level={3} />
          <Table label="Files" selectable>
            <TableHeader>
              <TableRow>
                <TableHead>File</TableHead>
                <TableHead>What</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {g.files.map((f) => (
                <TableRow key={f.path} selected={shown === f.path} onClick={() => setShown(shown === f.path ? null : f.path)}>
                  <TableCell><span className="[overflow-wrap:anywhere]">{f.path}</span></TableCell>
                  <TableCell>{fileWhat(f, g.tools)}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {preview?.text != null && (
            <div className="max-h-80 overflow-auto">
              <CodeBlock code={preview.text} label={preview.path} wrap />
            </div>
          )}

          {g.hidden.length > 0 && (
            <>
              <SectionHeader title="Hidden text" count={g.hidden.length} level={3} />
              <Table label="Hidden text">
                <TableHeader>
                  <TableRow>
                    <TableHead>Where</TableHead>
                    <TableHead>What</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {g.hidden.map((h) => (
                    <TableRow key={`${h.file}:${h.line}:${h.column}`}>
                      <TableCell>
                        <span className="flex flex-col gap-0.5">
                          <span>{h.file} · line {h.line}</span>
                          <span className="type-meta text-text-secondary [overflow-wrap:anywhere]">{h.excerpt}</span>
                        </span>
                      </TableCell>
                      <TableCell>{h.name} · {h.code}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </>
          )}

          <SectionHeader title="Checks" count={checkRows(g).length} level={3} />
          <Table label="Checks">
            <TableHeader>
              <TableRow>
                <TableHead>Check</TableHead>
                <TableHead>Result</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {checkRows(g).map((r) => (
                <TableRow key={r.check}>
                  <TableCell>{r.check}</TableCell>
                  <TableCell><span className="[overflow-wrap:anywhere]">{r.result}</span></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {g.licence.warning && <p className="type-caption text-text-secondary">{g.licence.warning}</p>}

          {g.comments.length > 0 && (
            <>
              <SectionHeader title="Comments in the text" count={g.comments.length} level={3} />
              {g.comments.map((c) => (
                <CodeBlock key={`${c.file}:${c.line}`} code={c.text} label={`${c.file} · line ${c.line}`} wrap />
              ))}
            </>
          )}

          {g.blocked.filter((b) => !b.startsWith("Hidden text")).map((b) => (
            <Banner key={b} tone="critical" title="Stopped" body={b} />
          ))}

          <SectionHeader title="Comes with it" level={3} />
          <div className="flex flex-col gap-3">
            {g.tools.map((t) => (
              <div key={t.id} className="flex items-start gap-2.5">
                <Checkbox id={`adopt-${t.id}`} checked={yes.has(t.id)} onCheckedChange={(on: boolean) => tick(t.id, on)} />
                <Label htmlFor={`adopt-${t.id}`}><span className="[overflow-wrap:anywhere]">{toolLabel(t)}</span></Label>
              </div>
            ))}
            {!g.update && (
              <div className="flex items-start gap-2.5">
                <Checkbox id="adopt-link" checked={link} onCheckedChange={(on: boolean) => setLink(on)} />
                <Label htmlFor="adopt-link">Link in place instead of copying (it then follows the source).</Label>
              </div>
            )}
            {noServersLine(g) && <p className="type-caption text-text-secondary">{noServersLine(g)}</p>}
          </div>
        </div>
      )}
    </AdaptiveDialog>
  );
}
