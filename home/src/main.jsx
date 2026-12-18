import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App.jsx";

/* The shell's reveal-fallback timer is only a safety net; this bundle owns reveals. */
document.documentElement.classList.add("reveal-ready");

createRoot(document.getElementById("root")).render(
  <StrictMode>
    <App />
  </StrictMode>
);
