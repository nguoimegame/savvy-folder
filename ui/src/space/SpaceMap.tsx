import { useEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import { Art } from "../decor/Art";
import { t, tm } from "../i18n";
import type { Growth, Ipc, MenuOutcome, SfeError, SpaceRow, Theme, Tile } from "../ipc";
import { useWindowEvent } from "../lib/hooks";
import { taken } from "../listing/FileTable";
import { formatCount, formatSize } from "../listing/format";
import { ItemMenu } from "../menu/ItemMenu";
import type { MenuCommand } from "../menu/commands";
import type { Point } from "../menu/Menu";
import { draw } from "./draw";
import { GrowthDialog } from "./GrowthDialog";
import { hit, isItem, keyOf, neighbour, type Arrow } from "./tiles";
import { useSpace, type Opening } from "./useSpace";

export interface SpaceMapProps {
  ipc: Ipc;
  path: string;
  filter: string;
  /** Đổi thì vẽ lại theo màu mới; màu được đọc từ các biến mà `applyTheme` đặt. */
  theme?: Theme;
  /** Tăng lên là quét lại từ đầu (F5). */
  reload: number;
  /** Con trỏ vào canvas lúc gắn vào và mỗi lần số này đổi. */
  focus?: number;
  /** Lệnh người dùng đã ẩn khỏi menu. */
  menuHidden?: readonly MenuCommand[];
  onGo(path: string): void;
  /** Ô đang chọn, hoặc không có gì; ô gộp và ô còn trống cũng là không có gì. */
  onSelect(row?: SpaceRow, session?: number): void;
  /** Lệnh chọn trong menu mà app phải tự chạy. */
  onCommand?(outcome: MenuOutcome | "cut" | "copy", at: { session: number; id: number }): void;
  /** Lỗi cần báo; chuỗi rỗng nghĩa là lỗi trước đã hết. */
  onProblem(message: string): void;
}

const [MIN_DEPTH, MAX_DEPTH] = [1, 8];
const FLASH_MS = 600;
const DARK: ReadonlySet<string> = new Set();

const clock = new Intl.DateTimeFormat("vi-VN", { hour: "2-digit", minute: "2-digit" });
const tileName = (tile: Tile) => (isItem(tile) ? tile.name : tm(tile.name));
const describe = (tile: Tile) =>
  tile.unreadable
    ? t("{0}, {1}, không đọc được", tileName(tile), formatSize(tile.size))
    : `${tileName(tile)}, ${formatSize(tile.size)}`;

function status(at: Opening): string {
  const missing = at.unreadable ? t(", {0} thư mục không đọc được", formatCount(at.unreadable)) : "";
  if (at.phase === "scanning") return t("Đang quét… {0}, {1} file", formatSize(at.bytes), formatCount(at.files));
  if (at.phase === "stopped") return `${t("Đã dừng ở {0}", formatSize(at.bytes))}${missing}`;
  // Cây có thể rộng hơn thư mục đang xem, nên lấy số của chính thư mục ấy.
  const [size, files] = at.map ? [at.map.focus.size, at.map.focus.files] : [at.bytes, at.files];
  return `${t("{0}, {1} file", formatSize(size), formatCount(files))}${missing}`;
}

/** Vì sao bản đồ có thể không còn đúng. */
function age({ gap, scannedMs, stale }: Opening): string {
  const scanned = gap && scannedMs !== null ? t("Quét lúc {0}", clock.format(scannedMs)) : "";
  if (stale) return scanned ? t("{0}. Có thể đã cũ, F5 để quét lại", scanned) : t("Có thể đã cũ, F5 để quét lại");
  return scanned ? t("{0}, F5 để quét lại", scanned) : "";
}

/** Lời thay cho bản đồ không có ô nào. */
function emptiness({ map, phase, version }: Opening): string {
  if (!map || phase === "scanning" || map.version < version || map.tiles.length || map.focus.size) return "";
  // File chỉ có trên đám mây tính là 0: vẫn khớp bộ lọc, chỉ là không chiếm chỗ.
  if (map.asked.filter && !map.focus.files) return t("Không có file nào khớp “{0}”", map.asked.filter);
  if (map.focus.unreadable) return t("Không đọc được thư mục này");
  return phase === "done" ? t("Thư mục này không chiếm dung lượng") : "";
}

export function SpaceMap({ ipc, path, filter, theme, reload, focus, menuHidden, onGo, onSelect, onProblem, onCommand }: SpaceMapProps) {
  const [depth, setDepth] = useState(3);
  const [frame, setFrame] = useState({ width: 0, height: 0, scale: 1 });
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const { at, isCurrent, retry, clearProblem } = useSpace(ipc, path, reload, { width: frame.width, height: frame.height, depth, filter }, onProblem);
  const { map, session } = at;

  // Con trỏ ở nút chuyển kiểu xem thì Enter sẽ bấm nút đó thay vì mở ô.
  useEffect(() => canvas.current!.focus(), [focus]);

  useEffect(() => {
    const el = box.current!;
    const measure = () =>
      setFrame((old) => {
        const next = { width: el.clientWidth, height: el.clientHeight, scale: window.devicePixelRatio || 1 };
        return old.width === next.width && old.height === next.height && old.scale === next.scale ? old : next;
      });
    measure();
    const watcher = new ResizeObserver(measure);
    // Đo theo điểm ảnh thật, để kéo cửa sổ sang màn hình có tỉ lệ khác cũng được báo.
    watcher.observe(el, { box: "device-pixel-content-box" });
    return () => watcher.disconnect();
  }, []);

  const [picked, setPicked] = useState<string>();
  const tile = useMemo(() => (picked === undefined ? undefined : map?.tiles.find((t) => keyOf(t) === picked)), [map, picked]);
  /** Lần chọn mới nhất; chi tiết của lần chọn cũ về muộn thì bỏ. */
  const asked = useRef(0);
  const read = (t: Tile) => {
    const turn = ++asked.current;
    const mine = () => asked.current === turn && isCurrent(at);
    ipc.spaceRow(session!, t.id).then(
      (row) => mine() && onSelect(row, row.id === map?.focus.id ? undefined : session),
      () => mine() && onSelect(undefined),
    );
  };
  const pick = (t: Tile | undefined) => {
    setPicked(t && keyOf(t));
    if (t && isItem(t)) return read(t);
    asked.current++;
    onSelect(undefined);
  };

  // id chỉ có nghĩa trong một lần mở, và ô có thể biến mất hay đổi cỡ sau mỗi lần chia.
  const held = useRef<{ at: Opening; tile?: Tile }>({ at });
  useEffect(() => {
    const before = held.current;
    held.current = { at, tile };
    if (picked === undefined) return;
    if (before.at !== at || !tile) return pick(undefined);
    const old = before.tile;
    if (!old || old === tile || keyOf(old) !== keyOf(tile) || !isItem(tile)) return;
    if (old.size !== tile.size || old.files !== tile.files || old.unreadable !== tile.unreadable) read(tile);
  }, [at, tile, picked]);

  const [lit, setLit] = useState(DARK);
  useEffect(() => {
    if (!map?.lit.size || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return setLit(DARK);
    setLit(map.lit);
    const timer = setTimeout(() => setLit(DARK), FLASH_MS);
    return () => clearTimeout(timer);
  }, [map]);

  useEffect(() => {
    if (frame.width && frame.height) draw(canvas.current!, { tiles: map?.tiles ?? [], picked, lit, ...frame });
  }, [map, picked, lit, frame, theme]);

  const shown = !!map?.tiles.length;
  useEffect(() => {
    // Mốc đo của scripts/gate-space.mjs.
    if (shown) requestAnimationFrame(() => performance.mark("sfe:first-tile"));
  }, [at, shown]);

  const failed = (e: SfeError) => isCurrent(at) && onProblem(e.message);
  /** Lần mở mới nhất; đường dẫn của lần bấm trước về muộn thì bỏ. */
  const going = useRef(0);
  const open = (t: Tile | undefined) => {
    if (!t || !isItem(t) || session === undefined) return;
    clearProblem();
    const turn = ++going.current;
    if (t.kind === "folder") ipc.spacePath(session, t.id).then((next) => going.current === turn && isCurrent(at) && onGo(next), failed);
    else ipc.spaceOpenItem(session, t.id).catch(failed);
  };
  const [opened, setOpened] = useState<{ from: Opening; session: number; tile: Tile; at: Point }>();
  const menu = (t: Tile | undefined, where: Point) => {
    if (!t || !isItem(t) || session === undefined) return;
    clearProblem();
    setOpened({ from: at, session, tile: t, at: where });
  };
  const menuOf = ({ session, tile: target, at: where }: NonNullable<typeof opened>) => {
    const command = (outcome: MenuOutcome | "cut" | "copy") => isCurrent(at) && onCommand?.(outcome, { session, id: target.id });
    const wait = (outcome: Promise<MenuOutcome>) => {
      clearProblem();
      outcome.then(command, failed);
    };
    // Thư mục đang xem thì không cắt, chép, xóa: ô của nó là cả bản đồ.
    const disabled = target.id === map?.focus.id;
    return (
      <ItemMenu
        key={`${target.id} ${where.x} ${where.y}`}
        at={where}
        hidden={menuHidden}
        commands={[
          { id: "open", label: t("Mở"), icon: "open", keys: "Enter", disabled: disabled && target.kind === "folder", run: () => open(target) },
          "-",
          { id: "cut", label: t("Cắt"), icon: "cut", keys: "Ctrl X", disabled, run: () => command("cut") },
          { id: "copy", label: t("Sao chép"), icon: "copy", keys: "Ctrl C", disabled, run: () => command("copy") },
          "-",
          { id: "delete", label: t("Xóa"), icon: "trash", keys: "Delete", disabled, run: () => command("delete") },
        ]}
        shell={{
          load: () => ipc.spaceMenuLoad(session, target.id),
          release: (token) => ipc.menuRelease(token),
          run: (token, item) => wait(ipc.spaceMenuRun(session, target.id, token, item)),
          properties: () => {
            clearProblem();
            ipc.spaceProperties(session, target.id).catch(failed);
          },
          full: () => wait(ipc.spaceMenu(session, target.id)),
        }}
        onClose={() => setOpened(undefined)}
      />
    );
  };

  const point = (e: MouseEvent) => {
    const { left, top } = canvas.current!.getBoundingClientRect();
    return { x: e.clientX - left, y: e.clientY - top };
  };
  const under = (e: MouseEvent) => {
    const { x, y } = point(e);
    return hit(map?.tiles ?? [], x, y);
  };
  const [mouse, setMouse] = useState<{ x: number; y: number }>();
  const hovered = mouse && hit(map?.tiles ?? [], mouse.x, mouse.y);

  const deeper = (by: number) => setDepth((d) => Math.min(MAX_DEPTH, Math.max(MIN_DEPTH, d + by)));
  const keys = (e: KeyboardEvent) => {
    if (taken(e)) return;
    // Không chặn thì Ctrl A bôi đen chữ của cả trang.
    if (e.ctrlKey && e.key.toLowerCase() === "a") e.preventDefault();
    if (e.ctrlKey) return;
    if (e.key.startsWith("Arrow")) {
      e.preventDefault();
      const next = neighbour(map?.tiles ?? [], tile, e.key as Arrow);
      if (next && next !== tile) pick(next);
    } else if (e.key === "+") deeper(1);
    else if (e.key === "-") deeper(-1);
    else if (e.key === "Escape" && picked !== undefined) pick(undefined);
    else if (e.key === "Enter" && !e.repeat) open(tile);
  };
  useWindowEvent("keydown", keys);

  const [growth, setGrowth] = useState<{ session: number; found: Growth }>();
  const [listing, setListing] = useState(false);
  // Quét xong thì so với lần trước và nhớ lần này. Cây quét lại có phiên mới.
  useEffect(() => {
    setListing(false);
    if (at.phase !== "done" || session === undefined) return;
    let stale = false;
    ipc.spaceGrowth(session).then(
      (found) => !stale && setGrowth(found?.items.length ? { session, found } : undefined),
      // Không so được thì chỉ là không hiện nút.
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [ipc, session, at.phase]);
  const grown = growth?.session === session ? growth?.found : undefined;

  const empty = emptiness(at);
  const old = age(at);
  return (
    <section className="space">
      <div className="space-bar">
        {!at.error && (
          <>
            <p>{status(at)}</p>
            {at.phase === "scanning" && (
              <button type="button" className="secondary" disabled={session === undefined} onClick={() => ipc.spaceStop(session!).catch(failed)}>
                {t("Dừng")}
              </button>
            )}
            {old && <p className="mute">{old}</p>}
          </>
        )}
        {grown && (
          <button type="button" className="secondary" onClick={() => setListing(true)}>
            {t("{0} chỗ phình ra", grown.items.length)}
          </button>
        )}
        <p className="space-picked" aria-live="polite">
          {tile && describe(tile)}
        </p>
        <div className="space-depth" role="group" aria-label={t("Số cấp")}>
          <span>{t("Số cấp")}</span>
          <button type="button" className="tool" aria-label={t("Bớt cấp")} disabled={depth === MIN_DEPTH} onClick={() => deeper(-1)}>
            −
          </button>
          <output>{depth}</output>
          <button type="button" className="tool" aria-label={t("Thêm cấp")} disabled={depth === MAX_DEPTH} onClick={() => deeper(1)}>
            +
          </button>
        </div>
      </div>
      <div className="space-frame" ref={box}>
        <canvas
          ref={canvas}
          tabIndex={0}
          role="application"
          aria-label={t("Bản đồ dung lượng")}
          // Cú bấm thứ hai của bấm đúp không chọn lại: khi đang quét, ô khác có thể vừa trôi tới dưới chuột.
          onClick={(e) => e.detail < 2 && pick(under(e))}
          onDoubleClick={() => open(tile)}
          onContextMenu={(e) => {
            e.preventDefault();
            // Phím Menu và Shift+F10 bắn sự kiện không kèm nút phải: dùng ô đang chọn.
            const touch = (e.nativeEvent as PointerEvent).pointerType === "touch";
            if (e.button !== 2 && !touch) {
              const { left, top } = canvas.current!.getBoundingClientRect();
              return menu(tile, { x: left + (tile?.x ?? 0) + 16, y: top + (tile?.y ?? 0) + 16 });
            }
            const target = under(e);
            pick(target);
            menu(target, { x: e.clientX, y: e.clientY });
          }}
          onMouseMove={(e) => setMouse(point(e))}
          onMouseLeave={() => setMouse(undefined)}
        />
        {hovered && mouse && (
          <div
            className="space-tip"
            role="tooltip"
            style={{
              ...(mouse.x > frame.width / 2 ? { right: frame.width - mouse.x + 12 } : { left: mouse.x + 12 }),
              ...(mouse.y > frame.height / 2 ? { bottom: frame.height - mouse.y + 12 } : { top: mouse.y + 16 }),
            }}
          >
            {describe(hovered)}
          </div>
        )}
        {at.error ? (
          <div className="state">
            <Art name="error" />
            <p>{tm(at.error.message)}</p>
            <button type="button" className="primary" onClick={retry}>
              {t("Thử lại")}
            </button>
          </div>
        ) : (
          empty && (
            <div className="state">
              <Art name={map?.asked.filter ? "nomatch" : "empty"} />
              <p>{empty}</p>
            </div>
          )
        )}
      </div>
      {opened && isCurrent(opened.from) && menuOf(opened)}
      {listing && grown && <GrowthDialog growth={grown} onClose={() => setListing(false)} onGo={onGo} />}
    </section>
  );
}
