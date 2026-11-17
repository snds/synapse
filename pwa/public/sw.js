// The phone web app's service worker (Stage L item L5.14): it shows the relay's pushes. A push
// carries only a kind word and a count, encrypted for this browser (docs/model/relay.md), so the
// lock screen says only "1 approval waiting". Details open in the app after Face ID. Only when the
// person turned on "Details on the lock screen" (SY-P6) does it add the newest waiting title, which
// the app left in this phone's own storage after the last unlock.
const NAMES = { approval: ["approval", "approvals"], session: ["session update", "session updates"], message: ["message", "messages"] };

function stored(key) {
  return new Promise((ok) => {
    const r = indexedDB.open("synapse", 1);
    r.onupgradeneeded = () => r.result.createObjectStore("kv");
    r.onerror = () => ok(null);
    r.onsuccess = () => {
      try {
        const g = r.result.transaction("kv", "readonly").objectStore("kv").get(key);
        g.onsuccess = () => ok(g.result ?? null);
        g.onerror = () => ok(null);
      } catch {
        ok(null);
      }
    };
  });
}

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

self.addEventListener("push", (e) => {
  e.waitUntil(
    (async () => {
      let note = { kind: "approval", count: 1 };
      try {
        const j = e.data ? e.data.json() : null;
        if (j && typeof j.kind === "string" && Number.isInteger(j.count)) note = j;
      } catch {
        // Not a note: say only that something waits.
      }
      const n = Math.max(1, note.count);
      const [one, many] = NAMES[note.kind] ?? ["thing", "things"];
      let body = `${n} ${n === 1 ? one : many} waiting`;
      if (note.kind === "approval" && (await stored("lock-details"))) {
        const title = await stored("lock-text");
        if (typeof title === "string" && title) body = `${body}: ${title}`;
      }
      // The app's name comes from its manifest, as the brand file sets it (D37).
      const name = await fetch("/manifest.webmanifest").then((r) => r.json()).then((m) => m.name).catch(() => "");
      await self.registration.showNotification(name || "Alerts", { body, tag: note.kind, renotify: true, data: { kind: note.kind } });
      if (navigator.setAppBadge) await navigator.setAppBadge(n).catch(() => {});
    })(),
  );
});

self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  e.waitUntil(
    (async () => {
      const all = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
      for (const c of all) if ("focus" in c) return c.focus();
      return self.clients.openWindow("/");
    })(),
  );
});
