import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { configureMonaco } from "./editors/monacoSetup";
import { createBackend } from "./services/backend";
import { BackendProvider } from "./services/BackendContext";
import "./styles/index.css";

configureMonaco();

const root = document.getElementById("root");
if (!root) throw new Error("Root element is missing from index.html");

createRoot(root).render(
  <StrictMode>
    <BackendProvider client={createBackend()}>
      <App />
    </BackendProvider>
  </StrictMode>,
);
