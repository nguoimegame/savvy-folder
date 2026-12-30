import { t } from "../i18n";
import { Icon } from "../Icon";
import type { Ipc, Row, Theme } from "../ipc";
import { formatSize } from "../listing/format";
import { iconOf, typeName } from "../listing/kinds";
import { ViewerHost } from "../viewer/ViewerHost";
import { builtIn, Media } from "./Media";

/**
 * Large preview overlay over the window. Not a dialog: focus stays in the list so arrow keys
 * switch items and this overlay follows.
 */
export function QuickLook({ ipc, theme, one, onClose }: { ipc: Ipc; theme?: Theme; one: { session: number; row: Row }; onClose(): void }) {
  const { session, row } = one;
  const key = `${session}:${row.id}`;
  return (
    <div className="peek" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <section role="region" aria-label={t("Xem nhanh")}>
        <header>
          <Icon name={iconOf(row)} />
          <h2>{row.name}</h2>
          <span className="mute">
            {typeName(row)}
            {row.size !== null && ` · ${formatSize(row.size)}`}
          </span>
          <button type="button" className="secondary" onClick={onClose}>
            {t("Đóng (Esc)")}
          </button>
        </header>
        {row.kind === "file" &&
          (builtIn(row.ext) ? (
            <Media key={key} ipc={ipc} session={session} row={row} />
          ) : (
            <ViewerHost key={key} ipc={ipc} session={session} row={row} theme={theme} />
          ))}
      </section>
    </div>
  );
}
