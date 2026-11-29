import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import "./index.css";
import "./app-icons";
import { router } from "./router";
import { followEngine, followLinks } from "./lib/engine";
import { arrive } from "./lib/arrive";
import { followUpdates } from "./lib/updates";
import { approvals, followApprovals, openApprovals } from "./lib/approvals";
import { followGuard } from "./lib/guard";
import { installSyDev } from "./mock/cases";
import { isTrayWindow } from "./places/tray/model";
import { TrayView } from "./places/tray/TrayView";
import { followTrayOpen } from "./lib/tray";
import { followService } from "./lib/service";

// The window title comes from the brand file, never from code (D37).
document.title = brand.name;

// The engine is local, so a failed read is a real error to show, not a network blip to retry.
const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } });
// In a plain browser: `window.syDev`, for trying the sample's other states (mock/cases.ts).
installSyDev(queries);
// The service pushes changes; the screens refresh on them.
followEngine(queries);

// "Ask first" (D199): what's waiting for your answer, live. A new call shows in the needs-you
// block (the strip on a phone), never in a toast: it isn't finished. The tray lists it too.
followApprovals(queries);
// The destructive-tool guard (L1.6, SY-05): an agent's retire or move waits for your yes.
followGuard(queries);
// Whether the service is running, stopped, or keeps stopping (G7): the tray and the window both say.
followService(queries);

// The tray's popover (G1, D1) is this same page in a small window of its own: it reads what the
// window reads, and draws only the popover.
const tray = isTrayWindow(window.location.search);
if (!tray) startWindow();

/** What only the main window follows: updates, opening asks, links, and the tray's "open at". */
function startWindow() {
  // The shell says when an update moves on (checking, ready, failed).
  followUpdates(queries);
  // A click on an ask's notification opens the layer.
  void approvals.onOpen(openApprovals);
  // A link to an item opens it (D107). A screen with an `item` marks it itself; otherwise the
  // selected row is what the link pointed at.
  followLinks(async (t) => {
    await router.navigate({ to: t.to as never, search: t.search as never });
    if (typeof t.search.item !== "string") arrive();
  });
  // A row in the tray opens the window at its place.
  followTrayOpen((to, search) => void router.navigate({ to: to as never, search: search as never }));
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <QueryClientProvider client={queries}>
      {tray ? <TrayView /> : <RouterProvider router={router} />}
    </QueryClientProvider>
  </StrictMode>,
);
