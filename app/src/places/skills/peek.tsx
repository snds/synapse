// Skills' kind of peek (the briefs' Y-03): a skill, as its sheet shows it today.
import { useQuery } from "@tanstack/react-query";
import { SkillDetails } from "@/components/SkillsView";
import { skillsQuery } from "@/lib/engine";
import { definePeeks, PeekPending, useOpenPeek, usePeekFrame } from "@/shared/peek";

function SkillPeek({ id: path }: { id: string }) {
  const skills = useQuery(skillsQuery);
  const peek = usePeekFrame();
  const open = useOpenPeek();
  if (!skills.data) return <PeekPending />;
  const byName = new Map(skills.data.map((s) => [s.name, s]));
  // A skill it names opens as the next peek, with the way back to this one.
  return <SkillDetails skill={skills.data.find((s) => s.path === path)} byName={byName} onPick={(s) => open("skill", s.path)} onClose={() => peek?.close()} />;
}

export default definePeeks([{ kind: "skill", label: "Skill", section: "Skills", to: (id) => ({ to: "/skills", search: { skill: id } }), Body: SkillPeek }]);
