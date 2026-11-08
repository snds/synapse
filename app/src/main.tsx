import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import "./index.css";
import { router } from "./router";
import { followEngine, followLinks } from "./lib/engine";
import { arrive } from "./lib/arrive";
import { followUpdates } from "./lib/updates";

// The window title comes from the brand file, never from code (D37).
document.title = brand.name;

// The engine is local, so a failed read is a real error to show, not a network blip to retry.
const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } });
// The service pushes changes; the screens refresh on them.
followEngine(queries);
// The shell says when an update moves on (checking, ready, failed).
followUpdates(queries);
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
