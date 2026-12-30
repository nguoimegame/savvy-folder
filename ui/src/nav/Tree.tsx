import { type ButtonHTMLAttributes, type ReactNode, useEffect, useState } from "react";
import { t } from "../i18n";
import { Icon } from "../Icon";
import type { Ipc, Named } from "../ipc";

interface Props {
  ipc: Ipc;
  path: string;
  name: string;
  showHidden: boolean;
  /** Shared props for a sidebar item: open, middle-click, context menu. */
  item(path: string): ButtonHTMLAttributes<HTMLButtonElement>;
  children: ReactNode;
}

/** An item with an arrow to expand its subfolders. Collapsing and reopening reloads them. */
export function Tree({ ipc, path, name, showHidden, item, children }: Props) {
  const [open, setOpen] = useState(false);
  const [found, setFound] = useState<Named[]>();

  useEffect(() => {
    if (!open) return setFound(undefined);
    let closed = false;
    const show = (next: Named[]) => !closed && setFound(next);
    ipc.subfolders(path, showHidden).then(show, () => show([]));
    return () => void (closed = true);
  }, [ipc, path, showHidden, open]);

  return (
    <>
      <div className="node">
        <button type="button" className="twist" aria-expanded={open} aria-label={t(open ? "Thu gọn {0}" : "Mở rộng {0}", name)} onClick={() => setOpen(!open)}>
          <Icon name="right" />
        </button>
        {children}
      </div>
      {open && found && (
        <div className="kids">
          {found.length === 0 && <p>{t("Không có thư mục con")}</p>}
          {found.map((f) => (
            <Tree key={f.path} ipc={ipc} path={f.path} name={f.name} showHidden={showHidden} item={item}>
              <button {...item(f.path)} data-drop={f.path} className="place">
                <Icon name="folder" />
                <span>{f.name}</span>
              </button>
            </Tree>
          ))}
        </div>
      )}
    </>
  );
}
