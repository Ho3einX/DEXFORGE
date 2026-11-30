import { createContext, useContext, type ReactNode } from "react";

import type { BackendClient } from "./backend";

const BackendContext = createContext<BackendClient | null>(null);

export function BackendProvider({ client, children }: { client: BackendClient; children: ReactNode }) {
  return <BackendContext.Provider value={client}>{children}</BackendContext.Provider>;
}

export function useBackend(): BackendClient {
  const client = useContext(BackendContext);
  if (!client) throw new Error("useBackend must be used inside BackendProvider");
  return client;
}
