// Devices (Stage L): pairing a phone (SY-73, item L5.13) and the recovery kit (SY-74, L5.15). The device list (SY-70) and sync (SY-71)
// join with L5.18. In the sample a phone answers a few seconds after the code shows.

export default [
  { name: "Devices: pair a phone", route: "/devices?view=pair", sean: { area: "devices", screen: "pair", drawn: ["desktop"], only: ["desktop"] } },
  { name: "Devices: recovery kit", route: "/devices?view=recovery", sean: { area: "devices", screen: "recovery", drawn: ["desktop"], only: ["desktop"] } },
];
