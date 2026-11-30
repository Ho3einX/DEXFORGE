import { useState } from "react";

import { errorMessage } from "../services/backend";
import { useBackend } from "../services/BackendContext";
import { isJobActive, useAppStore } from "../stores/appStore";
import type { ToolId } from "../types/backend";

export const TOOLCHAIN_JOB_KIND = "toolchain.detect";

export function useToolchainActions() {
  const backend = useBackend();
  const detecting = useAppStore((state) =>
    Object.values(state.jobs).some((job) => job.kind === TOOLCHAIN_JOB_KIND && isJobActive(job)),
  );
  const [error, setError] = useState<string | null>(null);

  const detect = async () => {
    try {
      setError(null);
      await backend.detectToolchain();
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const setToolPath = async (tool: ToolId, path: string | null): Promise<string | null> => {
    try {
      setError(null);
      await backend.setToolPath(tool, path);
      await backend.detectToolchain();
      return null;
    } catch (failure) {
      const message = errorMessage(failure);
      setError(message);
      return message;
    }
  };

  return { detect, setToolPath, detecting, error, available: backend.available };
}
