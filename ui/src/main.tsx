import { createRoot } from "react-dom/client";
import { App } from "./App";
import { tauriIpc } from "./ipc";

void tauriIpc.initialPath().then((initialPath) => {
  createRoot(document.getElementById("root")!).render(<App ipc={tauriIpc} initialPath={initialPath} />);
});
