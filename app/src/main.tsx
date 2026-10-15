import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import brand from "@brand/brand.json";
import "./index.css";
import App from "./App";

// The window title comes from the brand file, never from code (D37).
document.title = brand.name;
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
