// Skills: the views its two addresses show: the list beside a skill (drawn), and a skill's page.
import { lazyRouteComponent } from "@tanstack/react-router";

export * from "./route";
export { SkillsPlace as View } from "./SkillsPlace";
/** A skill's page (item 8). CodeMirror loads with it, as with the Library. */
export const PageView = lazyRouteComponent(() => import("@/components/SkillPage"), "SkillPage");
