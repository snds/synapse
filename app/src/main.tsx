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

// The window title comes from the brand file, never from code (D37).
document.title = brand.name;

// The engine is local, so a failed read is a real error to show, not a network blip to retry.
const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } });
// In a plain browser: `window.syDev`, for trying the sample's other states (mock/cases.ts).
installSyDev(queries);
// The service pushes changes; the screens refresh on them.
followEngine(queries);
// The shell says when an update moves on (checking, ready, failed).
followUpdates(queries);
// "Ask first" (D199): what's waiting for your answer, live. A new call shows in the needs-you
// block (the strip on a phone), never in a toast: it isn't finished. A click on its notification
// opens the layer.
followApprovals(queries);
void approvals.onOpen(openApprovals);
// The destructive-tool guard (L1.6, SY-05): an agent's retire or move waits for your yes.
followGuard(queries);
// A link to an item opens it (D107). A screen with an `item` marks it itself; otherwise the
// selected row is what the link pointed at.
followLinks(async (t) => {
  await router.navigate({ to: t.to as never, search: t.search as never });
  if (typeof t.search.item !== "string") arrive();
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <QueryClientProvider client={queries}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>,
);
