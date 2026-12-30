import { useEffect, useState } from "react";
import type { GitStatus, Ipc } from "../ipc";
import type { Explorer } from "./useExplorer";

/** Git status of the current folder; absent when disabled or outside any repository. */
export function useGitStatus(ipc: Ipc, { path, atHome, searching, listing }: Explorer, on: boolean): GitStatus | undefined {
  const [git, setGit] = useState<{ path: string; status: GitStatus }>();
  useEffect(() => {
    if (!on || atHome) return setGit(undefined);
    let stale = false;
    // If folders change rapidly, wait until settled before running git.
    const wait = setTimeout(() => {
      ipc.gitStatus(path).then(
        (status) => !stale && setGit(status ? { path, status } : undefined),
        () => !stale && setGit(undefined),
      );
    }, 400);
    return () => {
      stale = true;
      clearTimeout(wait);
    };
  }, [ipc, path, on, listing.version]);
  return git && git.path === path && !searching ? git.status : undefined;
}
