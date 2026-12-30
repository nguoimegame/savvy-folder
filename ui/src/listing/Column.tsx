import { useEffect } from "react";
import { Icon } from "../Icon";
import type { Ipc, View } from "../ipc";
import { joinPath } from "../nav/path";
import { iconOf } from "./kinds";
import { useListing } from "./useListing";

/** Beyond this limit, open the folder directly instead. */
const SHOWN = 500;

/** A column in column view: navigation only; all file operations happen in the center column. */
export function Column({ ipc, path, pane, view, current, label, onGo, onOpen }: {
  ipc: Ipc;
  path: string;
  /** Dedicated listing session; does not close other columns' sessions. */
  pane: number;
  view: View;
  /** Name of the item leading to the column on the right. */
  current?: string;
  label: string;
  onGo(path: string): void;
  onOpen(session: number, id: number): void;
}) {
  const listing = useListing(ipc, path, view, pane);
  const count = Math.min(listing.total, SHOWN);
  useEffect(() => {
    if (count) listing.ensure(0, count - 1);
  }, [listing.session, listing.version, count]);
  return (
    <ul className="column" aria-label={label}>
      {Array.from({ length: count }, (_, i) => listing.row(i)).map(
        (row) =>
          row && (
            <li key={row.id}>
              <button
                type="button"
                aria-current={row.name === current || undefined}
                title={row.name}
                onClick={() => {
                  if (row.kind === "folder") onGo(joinPath(path, row.name));
                  else if (listing.session !== undefined) onOpen(listing.session, row.id);
                }}
              >
                <Icon name={iconOf(row)} />
                <span>{row.name}</span>
              </button>
            </li>
          ),
      )}
    </ul>
  );
}
