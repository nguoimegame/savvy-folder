import type { ReactNode } from "react";
import { Art } from "../decor/Art";
import { Icon } from "../Icon";
import type { Ipc, Row, SpaceRow, Theme } from "../ipc";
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
  /** Ô đang chọn trên Bản đồ; không có khung xem trước. */
  space?: SpaceRow;
  /** Đang ở Bản đồ: dòng đang chọn của Danh sách không tính. */
  map?: boolean;
  /** Bản đồ đang lọc: ô chỉ tính phần khớp, còn ở đây là số của cả thư mục. */
  filtered?: boolean;
}

function About({ row, children }: { row: Pick<Row, "name" | "kind" | "ext" | "size" | "modifiedMs">; children?: ReactNode }) {
  return (
    <header className="about">
      <Icon name={iconOf(row)} />
      <div>
        <h2>{row.name}</h2>
        <p className="mute">
          {typeName(row)}
          {row.size !== null && ` · ${formatSize(row.size)}`}
        </p>
        {children}
        <p className="mute">Sửa {formatDate(row.modifiedMs)}</p>
      </div>
    </header>
  );
}

export function Details({ ipc, theme, one, count, space, map, filtered }: Props) {
  if (space)
    return (
      <aside {...pane}>
        <About key={space.id} row={space}>
          {space.kind === "folder" && (
            <>
              <p className="mute">{space.files.toLocaleString("vi-VN")} file</p>
              {filtered && <p className="mute">Tổng, không lọc</p>}
            </>
          )}
        </About>
      </aside>
    );
  if (map)
    return (
      <aside {...pane}>
        <div className="hint">
          <Art name="pick" />
          <p className="mute">Chọn một ô để xem chi tiết</p>
        </div>
      </aside>
    );
  if (!one)
    return (
      <aside {...pane}>
        <div className="hint">
          <Art name="pick" />
          <p className="mute">{count ? `Đang chọn ${count} mục` : "Chọn một file để xem"}</p>
        </div>
      </aside>
    );
  const { row, session } = one;
  return (
    <aside {...pane}>
      {/* Khóa đổi thì khối này gắn lại và hiện dần. */}
      <About key={`${session}:${row.id}`} row={row} />
      {row.kind === "file" && <ViewerHost ipc={ipc} session={session} row={row} theme={theme} />}
    </aside>
  );
}
