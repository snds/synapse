// Devices (Stage L): pairing a phone (SY-73, item L5.13) and the recovery kit (SY-74, L5.15). The device list (SY-70) and sync (SY-71)
// join with L5.18. In the sample a phone answers a few seconds after the code shows.

export default [
  { name: "Devices: pair a phone", route: "/devices?view=pair", sean: { area: "devices", screen: "pair", drawn: ["desktop"], only: ["desktop"] } },
  { name: "Devices: recovery kit", route: "/devices?view=recovery", sean: { area: "devices", screen: "recovery", drawn: ["desktop"], only: ["desktop"] } },
  // L5.19: the device list (SY-70), sync and transport (SY-71) and the home server (SY-72).
  { name: "Devices: the list", route: "/devices", sean: { area: "devices", screen: "list", drawn: ["desktop"], only: ["desktop"] } },
  { name: "Devices: sync and transport", route: "/devices?view=sync", sean: { area: "devices", screen: "sync", drawn: ["desktop"], only: ["desktop"] } },
  { name: "Devices: home server", route: "/devices?view=server", sean: { area: "devices", screen: "server", drawn: ["desktop"], only: ["desktop"] } },
];
