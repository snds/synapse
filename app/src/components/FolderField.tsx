// Where a new workspace goes (X16 fixes): the first free folder in this device's home folder is
// filled in at once, so the write can go ahead; a click on the field opens the system's folder
// picker in the home folder, where a new folder can be made too. In a plain browser there is no
// picker, so the path is typed.
import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import { Button, TextField } from "@unicron/ui";
import { IN_APP } from "@/lib/engine";
import { createDestQuery, pickFolder } from "@/lib/new-workspace";

export function FolderField({ value, onChange, label = "Where it goes" }: { value: string; onChange: (path: string) => void; label?: string }) {
  const dest = useQuery(createDestQuery);
  const fallback = dest.data?.dest;
  useEffect(() => {
    if (!value && fallback) onChange(fallback);
  }, [value, fallback, onChange]);
  const choose = () =>
    void pickFolder(dest.data?.home).then((p) => {
      if (p) onChange(p);
    });
  return (
    <TextField
      label={label}
      helper="A new or empty folder."
      value={value}
      readOnly={IN_APP}
      onClick={IN_APP ? choose : undefined}
      onChange={(e) => onChange(e.target.value)}
      placeholder={fallback ?? `/Users/you/${brand.name}`}
      trailing={IN_APP ? <Button variant="ghost" size="sm" onClick={choose}>Choose a folder</Button> : undefined}
    />
  );
}
