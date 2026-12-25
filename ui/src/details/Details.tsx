import { Icon } from "../Icon";
import type { Ipc, Row, Theme } from "../ipc";
import { formatDate, formatSize } from "../listing/format";
import { iconOf, typeName } from "../listing/kinds";
import { ViewerHost } from "../viewer/ViewerHost";

// Bấm vào chữ trong khung phải đưa con trỏ vào đó, để Ctrl A và phím mũi tên không chạy sang danh sách.
const pane = { "aria-label": "Chi tiết", tabIndex: -1 } as const;

interface Props {
  ipc: Ipc;
  theme?: Theme;
  /** Dòng duy nhất đang chọn. */
  one?: { session: number; row: Row };
  count: number;
}

export function Details({ ipc, theme, one, count }: Props) {
  if (!one)
    return (
      <aside {...pane}>
        <p className="mute hint">{count ? `Đang chọn ${count} mục` : "Chọn một file để xem"}</p>
      </aside>
    );
  const { row, session } = one;
  return (
    <aside {...pane}>
      <header className="about">
        <Icon name={iconOf(row)} />
        <div>
          <h2>{row.name}</h2>
          <p className="mute">
            {typeName(row)}
            {row.size !== null && ` · ${formatSize(row.size)}`}
          </p>
          <p className="mute">Sửa {formatDate(row.modifiedMs)}</p>
        </div>
      </header>
      {row.kind === "file" && <ViewerHost ipc={ipc} session={session} row={row} theme={theme} />}
    </aside>
  );
}
