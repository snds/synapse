// The places and the ways to them live in src/shell since 2026-11 (plan 17, slice F3): nav.ts has
// the places and their rules, go.ts the router's side, Sidebar.tsx the sidebar and its rail. This
// file keeps the names other screens import from here.
export { PLACES, isPlace, placeLabel, placeOf, type Place } from "@/shell/nav";
export { useGoTo, usePlace } from "@/shell/go";
