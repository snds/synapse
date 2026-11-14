// Skills: the views its two addresses show. Today those are Domains & skills, and a skill's page.
import { lazyRouteComponent } from "@tanstack/react-router";

export * from "./route";
export { SkillsView as View } from "@/components/SkillsView";
/** A skill's page (item 8). CodeMirror loads with it, as with the Library. */
export const PageView = lazyRouteComponent(() => import("@/components/SkillPage"), "SkillPage");
