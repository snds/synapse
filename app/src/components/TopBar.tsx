// The top bar went away with the 2026-11 shell (plan 17, slice F3; the briefs' Y-01). Its parts
// moved: the brand and the workspace switcher to the sidebar (src/shell/Sidebar.tsx), search to
// the sidebar's Search item and the command menu, and the index refresh to the status line's
// "Check again" (src/shell/StatusLine.tsx). Nothing imports this file; it goes when the lanes merge.
export {};
