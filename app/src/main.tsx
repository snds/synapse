import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import "./index.css";
import { router } from "./router";
import { followEngine } from "./lib/engine";

// The window title comes from the brand file, never from code (D37).
document.title = brand.name;

// The engine is local, so a failed read is a real error to show, not a network blip to retry.
const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } });
// The service pushes changes; the screens refresh on them.
followEngine(queries);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <QueryClientProvider client={queries}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>,
);
