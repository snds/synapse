// Devices (Stage L): pairing a phone (SY-73, item L5.13). The device list (SY-70) and sync (SY-71)
// join with L5.18. In the sample a phone answers a few seconds after the code shows.

export default [
  { name: "Devices: pair a phone", route: "/devices?view=pair", sean: { area: "devices", screen: "pair", drawn: ["desktop"], only: ["desktop"] } },
];
