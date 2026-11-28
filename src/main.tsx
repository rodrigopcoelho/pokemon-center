import React from "react";
import ReactDOM from "react-dom/client";
import { HashRouter } from "react-router-dom";
import App from "./App";
import { StoreProvider } from "./lib/store";
import "./styles/index.css";

async function boot() {
  // Dev-only browser preview (no Tauri shell): answer IPC from fixtures.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    const mods = import.meta.glob<{ install: () => Promise<void> }>("./dev/mockIpc.ts");
    await mods["./dev/mockIpc.ts"]?.().then((m) => m.install());
  }
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <HashRouter>
        <StoreProvider>
          <App />
        </StoreProvider>
      </HashRouter>
    </React.StrictMode>,
  );
}
boot();
