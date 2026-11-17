// Coordination (Stage L item L5.19, SY-60 to SY-64): live sessions, claims and leases, a collision,
// a handoff and the session family tree, on the sample morning the designs draw.

export default [
  { name: "Coordination: live sessions", route: "/coordination", sean: { area: "coordination", screen: "sessions", drawn: ["desktop"], only: ["desktop"] } },
  { name: "Coordination: claims and leases", route: "/coordination?view=claims", sean: { area: "coordination", screen: "claims", drawn: ["desktop"], only: ["desktop"] } },
  { name: "Coordination: collision", route: "/coordination?view=collision&session=cx-1&path=crates%2Fsy-service%2Fsrc%2Fmain.rs", sean: { area: "coordination", screen: "collision", drawn: ["desktop"], only: ["desktop"] } },
  { name: "Coordination: handoff", route: "/coordination?view=handoff&session=cc-1", sean: { area: "coordination", screen: "handoff", drawn: ["desktop"], only: ["desktop"] } },
  { name: "Coordination: family tree", route: "/coordination?view=family&project=26-synapse&session=cc-1", sean: { area: "coordination", screen: "family", drawn: ["desktop"], only: ["desktop"] } },
];
