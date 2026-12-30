import { useEffect, useRef, useState } from "react";
import { msg, rtl, t } from "../i18n";
import { Icon, type IconName } from "../Icon";
import type { Named } from "../ipc";
import { type Entry, Menu, type Point } from "../menu/Menu";
import { SearchBox, type SearchBoxProps } from "../search/SearchBox";
import { AddressInput } from "./AddressInput";
import { crumbs, HOME, HOME_LABEL, parentOf, samePath } from "./path";
import type { Place } from "./useHistory";

/** Number of entries in the Back and Forward history menus. */
const LISTED = 15;

/** View mode of the open folder. */
export type Mode = "list" | "map";

const MODES: [Mode, IconName, string][] = [
  ["list", "list", msg("Danh sách")],
  ["map", "map", msg("Bản đồ")],
];

interface TopBarProps {
  path: string;
  /** Past and upcoming locations, nearest first. */
  backList: Place[];
  forwardList: Place[];
  filter: string;
  showHidden: boolean;
  /** Omitted while searching. */
  mode?: Mode;
  /** Opens the address input or focuses the filter box on each change (shortcut). */
  editRequest: number;
  filterRequest: number;
  /** While searching, the search box replaces the filter box. */
  search?: Omit<SearchBoxProps, "folder">;
  onBack(): void;
  onForward(): void;
  /** Jump multiple steps in history; negative values go back. */
  onJump(by: number): void;
  suggest(text: string): Promise<Named[]>;
  subfolders(path: string): Promise<Named[]>;
  /** Raw text typed in the address bar, before resolving to a path. */
  onTyped(text: string): void;
  onUp(): void;
  onGo(path: string): void;
  onNewTab(path: string): void;
  onFilter(filter: string): void;
  onSearch(): void;
  onToggleHidden(): void;
  onReload(): void;
  onSettings(): void;
  onMode(mode: Mode): void;
}

function Tool({ icon, label, ...rest }: { icon: IconName; label: string } & React.ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" className="tool" aria-label={label} title={label} {...rest}>
      <Icon name={icon} />
    </button>
  );
}

export function TopBar(p: TopBarProps) {
  const [editing, setEditing] = useState(false);
  const [menu, setMenu] = useState<{ at: Point; label: string; entries: Entry[] | string }>();
  const filterBox = useRef<HTMLInputElement>(null);
  const edit = () => setEditing(true);
  useEffect(() => void (p.editRequest && edit()), [p.editRequest]);
  useEffect(() => void (p.filterRequest && filterBox.current?.select()), [p.filterRequest]);
  // The menu is only valid for the location active when it was opened.
  useEffect(() => {
    setEditing(false);
    setMenu(undefined);
  }, [p.path]);

  const asked = useRef(0);
  const below = (element: HTMLElement) => {
    const { left, right, bottom } = element.getBoundingClientRect();
    return { x: rtl ? right : left, y: bottom + 2 };
  };
  const closeMenu = () => {
    asked.current++;
    setMenu(undefined);
  };
  const folders = (parent: { label: string; path: string }, child: string | undefined, button: HTMLElement) => {
    const at = below(button);
    const label = t("Thư mục con của {0}", parent.label);
    const turn = ++asked.current;
    setMenu({ at, label, entries: t("Đang đọc...") });
    const show = (entries: Entry[] | string) => turn === asked.current && setMenu({ at, label, entries });
    p.subfolders(parent.path).then(
      (found) =>
        show(
          found.length
            ? found.map((f) => ({ label: f.name, checked: !!child && samePath(f.path, child), run: () => p.onGo(f.path) }))
            : t("Không có thư mục con"),
        ),
      () => show(t("Không đọc được")),
    );
  };
  const history = (e: React.MouseEvent<HTMLElement>, places: Place[], way: 1 | -1) => {
    e.preventDefault();
    if (!places.length) return;
    const name = (place: Place) => {
      const at = crumbs(place.path).at(-1)?.label ?? place.path;
      return place.search?.query ? t("{0} · tìm “{1}”", at, place.search.query) : at;
    };
    asked.current++;
    setMenu({
      at: below(e.currentTarget),
      label: t(way < 0 ? "Quay lại" : "Tiến tới"),
      entries: places.slice(0, LISTED).map((place, i) => ({ label: name(place), run: () => p.onJump(way * (i + 1)) })),
    });
  };

  const parts = crumbs(p.path);
  return (
    <div className="bar">
      <Tool icon="back" label={t("Quay lại")} disabled={!p.backList.length} onClick={p.onBack} onContextMenu={(e) => history(e, p.backList, -1)} />
      <Tool icon="forward" label={t("Tiến tới")} disabled={!p.forwardList.length} onClick={p.onForward} onContextMenu={(e) => history(e, p.forwardList, 1)} />
      <Tool icon="up" label={t("Lên thư mục cha")} disabled={!parentOf(p.path)} onClick={p.onUp} />
      {!editing ? (
        <nav className="address" aria-label={t("Đường dẫn hiện tại")}>
          {parts.map((part, i) => (
            <span key={part.path} className="crumb">
              <button
                type="button"
                className="name"
                data-drop={part.path === HOME ? undefined : part.path}
                aria-current={i === parts.length - 1 ? "page" : undefined}
                onClick={() => p.onGo(part.path)}
                onMouseDown={(e) => e.button === 1 && e.preventDefault()}
                onAuxClick={(e) => e.button === 1 && p.onNewTab(part.path)}
              >
                {part.label}
              </button>
              {part.path !== HOME && (
                <button
                  type="button"
                  className="chevron"
                  aria-label={t("Thư mục con của {0}", part.label)}
                  aria-haspopup="menu"
                  onClick={(e) => folders(part, parts[i + 1]?.path, e.currentTarget)}
                >
                  ›
                </button>
              )}
            </span>
          ))}
          <button type="button" className="rest" aria-label={t("Gõ đường dẫn")} title={t("Gõ đường dẫn (Ctrl L)")} onClick={edit} />
        </nav>
      ) : (
        <AddressInput
          path={p.path === HOME ? HOME_LABEL : p.path}
          suggest={p.suggest}
          onGo={(text, typed) => {
            setEditing(false);
            if (typed) p.onTyped(text);
            else p.onGo(text);
          }}
          onClose={() => setEditing(false)}
        />
      )}
      {menu && <Menu {...menu} onClose={closeMenu} />}
      {/* Home is not a folder: nothing to filter, search, or switch views for. */}
      {p.path !== HOME && (
        <>
          <div className="modes" role="group" aria-label={t("Kiểu xem")}>
            {MODES.map(([mode, icon, label]) => (
              <button key={mode} type="button" aria-label={t(label)} title={t(label)} aria-pressed={p.mode === mode} onClick={() => p.onMode(mode)}>
                <Icon name={icon} />
                <span>{t(label)}</span>
              </button>
            ))}
          </div>
          {p.search ? (
            <SearchBox folder={parts.at(-1)?.label ?? p.path} {...p.search} />
          ) : (
            <>
              <label className="filter">
                <Icon name="search" />
                <input
                  ref={filterBox}
                  type="search"
                  aria-label={t(p.mode === "map" ? "Lọc bản đồ" : "Lọc theo tên")}
                  placeholder={p.mode === "map" ? "*.jpg;>1mb;<3months" : t("Lọc theo tên (Ctrl F)")}
                  value={p.filter}
                  spellCheck={false}
                  onChange={(e) => p.onFilter(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key !== "Escape") return;
                    p.onFilter("");
                    e.currentTarget.blur();
                  }}
                />
              </label>
              <button type="button" className="secondary" title={t("Tìm cả trong các thư mục con (Ctrl K)")} onClick={p.onSearch}>
                {t("Tìm")}
              </button>
            </>
          )}
          {/* Hidden files still take up space, so Space map always includes them. */}
          <Tool icon="eye" label={t("Hiện file ẩn")} aria-pressed={p.showHidden} disabled={p.mode === "map"} onClick={p.onToggleHidden} />
        </>
      )}
      <Tool icon="reload" label={t("Đọc lại (F5)")} onClick={p.onReload} />
      <Tool icon="settings" label={t("Cài đặt")} onClick={p.onSettings} />
    </div>
  );
}
