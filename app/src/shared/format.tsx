// Small ways of writing a value that more than one place uses: a date a baton changed, and a
// workspace file as a link. They lived in the Inspector until 2026-11.
import { Link } from "@tanstack/react-router";

/** When a baton last changed, as a date in the device's locale. */
export function changedOn(seconds: number): string {
  return new Date(seconds * 1000).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

/** A workspace file, opened in Knowledge. Paths can be long with no spaces, so they break anywhere. */
export function FileLink({ path }: { path: string }) {
  return (
    <Link to="/library" search={{ file: path }} className="block font-mono text-xs break-all text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none">
      {path}
    </Link>
  );
}
