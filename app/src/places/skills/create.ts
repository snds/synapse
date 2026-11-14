// Whether a new skill can be made from the app, and how the shell starts one (the app spec's
// gap 6). The sidebar's "New skill" button, the phone's create button and quick create all read
// this file, so they appear together on the day creating a skill is real.
//
// Today it is not: the service has no call that writes a new SKILL.md. So `canCreateSkill` is
// false, no "New skill" control is drawn anywhere, and nothing here is ever called.
import { useCallback } from "react";
import { useNavigate } from "@tanstack/react-router";

/** True once the service can create a skill. */
export const canCreateSkill: boolean = false;

/** Starts a new skill. Until creating is real it only opens Skills, where the new one would appear. */
export function useNewSkill(): () => void {
  const navigate = useNavigate();
  return useCallback(() => void navigate({ to: "/skills" }), [navigate]);
}
