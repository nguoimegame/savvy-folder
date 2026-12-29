import type { ReactNode } from "react";
import { Art } from "../decor/Art";
import { rtl, t } from "../i18n";
import { Icon } from "../Icon";
import type { Ipc, Row, SpaceRow, Theme } from "../ipc";
import { formatCount, formatDate, formatSize } from "../listing/format";
import { iconOf, typeName } from "../listing/kinds";
import { ViewerHost } from "../viewer/ViewerHost";
import { EditProps } from "./EditProps";
import { Insight } from "./Insight";
import { Source } from "./Source";
import { Hashes } from "./Hashes";
import { LABELS } from "../ops/labels";
import { builtIn, Media } from "./Media";

// Bấm vào chữ trong khung phải đưa con trỏ vào đó, để Ctrl A và phím mũi tên không chạy sang danh sách.
const pane = { "aria-label": t("Chi tiết"), tabIndex: -1 } as const;

interface Props {
  /** Bề rộng người dùng đã kéo. */
  width?: number;
  onResize?(width: number): void;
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
  /** Nhãn màu của dòng đang chọn. */
  label?: string;
  onLabel?(color: string | null): void;
}

/** Mép trái của khung, kéo để đổi bề rộng. */
function Grip({ width, onResize }: { width: number; onResize?(width: number): void }) {
  return (
    <div
      className="grip-pane"
      role="separator"
      aria-label={t("Kéo để đổi bề rộng khung chi tiết")}
      aria-orientation="vertical"
      onPointerDown={(e) => {
        const from = e.clientX;
        const move = (to: PointerEvent) => onResize?.(Math.round(Math.min(720, Math.max(220, width + (from - to.clientX) * (rtl ? -1 : 1)))));
        const done = () => (removeEventListener("pointermove", move), removeEventListener("pointerup", done));
        addEventListener("pointermove", move);
        addEventListener("pointerup", done);
        e.preventDefault();
      }}
    />
  );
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
        <p className="mute">{t("Sửa {0}", formatDate(row.modifiedMs))}</p>
      </div>
    </header>
  );
}

export function Details({ width, onResize, ipc, theme, one, count, space, map, filtered, label, onLabel }: Props) {
  if (space)
    return (
      <aside {...pane} style={{ width }}>
        <Grip width={width ?? 300} onResize={onResize} />
        <About key={space.id} row={space}>
          {space.kind === "folder" && (
            <>
              <p className="mute">{t("{0} file", formatCount(space.files))}</p>
              {filtered && <p className="mute">{t("Tổng, không lọc")}</p>}
            </>
          )}
        </About>
      </aside>
    );
  if (map)
    return (
      <aside {...pane} style={{ width }}>
        <Grip width={width ?? 300} onResize={onResize} />
        <div className="hint">
          <Art name="pick" />
          <p className="mute">{t("Chọn một ô để xem chi tiết")}</p>
        </div>
      </aside>
    );
  if (!one)
    return (
      <aside {...pane} style={{ width }}>
        <Grip width={width ?? 300} onResize={onResize} />
        <div className="hint">
          <Art name="pick" />
          <p className="mute">{count ? t("Đang chọn {0} mục", count) : t("Chọn một file để xem")}</p>
        </div>
      </aside>
    );
  const { row, session } = one;
  return (
    <aside {...pane} style={{ width }}>
        <Grip width={width ?? 300} onResize={onResize} />
      {/* Khóa đổi thì khối này gắn lại và hiện dần. */}
      <About key={`${session}:${row.id}`} row={row} />
      {row.kind === "file" && <EditProps key={`p:${session}:${row.id}`} ipc={ipc} session={session} id={row.id} />}
      {onLabel && (
        <div className="swatches" role="group" aria-label={t("Nhãn màu")}>
          {LABELS.map(([color, name]) => (
            <button key={color} type="button" data-label={color} title={t(name)} aria-label={t("Nhãn {0}", t(name))} aria-pressed={label === color} onClick={() => onLabel(label === color ? null : color)} />
          ))}
        </div>
      )}
      {row.kind === "file" && !row.cloudOnly && <Hashes key={`h:${session}:${row.id}`} ipc={ipc} session={session} id={row.id} />}
      {row.kind === "file" && !row.cloudOnly && <Source key={`s:${session}:${row.id}`} ipc={ipc} session={session} id={row.id} />}
      {row.kind === "file" && !row.cloudOnly && <Insight key={`i:${session}:${row.id}`} ipc={ipc} session={session} id={row.id} ext={row.ext} />}
      {row.kind === "file" &&
        (builtIn(row.ext) ? (
          <Media key={`m:${session}:${row.id}`} ipc={ipc} session={session} row={row} />
        ) : (
          <ViewerHost ipc={ipc} session={session} row={row} theme={theme} />
        ))}
    </aside>
  );
}
