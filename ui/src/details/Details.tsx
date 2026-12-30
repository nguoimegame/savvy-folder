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

// Clicking text in the pane must move focus there so Ctrl A and arrow keys do not go to the list.
const pane = { "aria-label": t("Chi tiết"), tabIndex: -1 } as const;

interface Props {
  /** Width dragged by the user. */
  width?: number;
  onResize?(width: number): void;
  ipc: Ipc;
  theme?: Theme;
  /** The single selected row. */
  one?: { session: number; row: Row };
  count: number;
  /** Selected tile on the space map; no preview pane. */
  space?: SpaceRow;
  /** In space map view: the selected row in List view does not apply. */
  map?: boolean;
  /** Filtered space map: tiles count only matches; this shows totals for the whole folder. */
  filtered?: boolean;
  /** Color label of the selected row. */
  label?: string;
  onLabel?(color: string | null): void;
}

/** Left edge of the pane; drag to resize. */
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
      {/* Changing the key remounts this block and fades it in. */}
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
