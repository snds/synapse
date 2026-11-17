import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import brand from "../../brand/brand.json";
import "./index.css";
import { Pairing } from "./pages/Pairing.tsx";

// For now the phone web app is its pairing pages (L5.13). L5.14 adds home, sessions, approvals,
// notifications and devices, with routes.
// The name comes from the brand file, never from code (D37).
document.title = brand.name;
document.documentElement.classList.toggle("dark", matchMedia("(prefers-color-scheme: dark)").matches);
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Pairing />
  </StrictMode>,
);
