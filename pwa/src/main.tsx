import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import brand from "../../brand/brand.json";
import "./index.css";
import { PhoneApp } from "./app/PhoneApp.tsx";
import { Pairing } from "./pages/Pairing.tsx";

// The phone web app: pairing (L5.13) at `/pair`, where a scanned QR lands, and everything else
// (L5.14): home, sessions, approvals, alerts and devices, behind one passkey touch.
// The name comes from the brand file, never from code (D37).
document.title = brand.name;
document.documentElement.classList.toggle("dark", matchMedia("(prefers-color-scheme: dark)").matches);
const pairing = location.pathname.startsWith("/pair") || location.hash.startsWith("#1.");
createRoot(document.getElementById("root")!).render(<StrictMode>{pairing ? <Pairing /> : <PhoneApp />}</StrictMode>);
