import { useEffect, useRef, useState } from "react";
import { Icon, type IconName } from "../Icon";
import { SearchBox, type SearchBoxProps } from "../search/SearchBox";
import { crumbs, parentOf } from "./path";

/** Kiểu xem của thư mục đang mở. */
export type Mode = "list" | "map";

const MODES: [Mode, IconName, string][] = [
  ["list", "list", "Danh sách"],
  ["map", "map", "Bản đồ"],
];

export interface TopBarProps {
  path: string;
  canBack: boolean;
  canForward: boolean;
  filter: string;
  showHidden: boolean;
  /** Không có khi đang tìm. */
  mode?: Mode;
  /** Mỗi lần đổi thì mở ô gõ đường dẫn hoặc đưa con trỏ vào ô lọc (phím tắt). */
  editRequest: number;
  filterRequest: number;
  /** Đang tìm: ô tìm thay chỗ ô lọc. */
  search?: Omit<SearchBoxProps, "folder">;
  onBack(): void;
  onForward(): void;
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
  const [draft, setDraft] = useState<string>();
  const filterBox = useRef<HTMLInputElement>(null);
  const edit = () => setDraft(p.path);
  useEffect(() => void (p.editRequest && edit()), [p.editRequest]);
  useEffect(() => void (p.filterRequest && filterBox.current?.select()), [p.filterRequest]);
  useEffect(() => setDraft(undefined), [p.path]);

  const parts = crumbs(p.path);
  return (
    <div className="bar">
      <Tool icon="back" label="Quay lại" disabled={!p.canBack} onClick={p.onBack} />
      <Tool icon="forward" label="Tiến tới" disabled={!p.canForward} onClick={p.onForward} />
      <Tool icon="up" label="Lên thư mục cha" disabled={!parentOf(p.path)} onClick={p.onUp} />
      {draft === undefined ? (
        <nav className="address" aria-label="Đường dẫn hiện tại">
          {parts.map((part, i) => (
            <span key={part.path} className="crumb">
              {i > 0 && <span aria-hidden="true">›</span>}
              <button
                type="button"
                aria-current={i === parts.length - 1 ? "page" : undefined}
                onClick={() => p.onGo(part.path)}
                onMouseDown={(e) => e.button === 1 && e.preventDefault()}
                onAuxClick={(e) => e.button === 1 && p.onNewTab(part.path)}
              >
                {part.label}
              </button>
            </span>
          ))}
          <button type="button" className="rest" aria-label="Gõ đường dẫn" title="Gõ đường dẫn (Ctrl L)" onClick={edit} />
        </nav>
      ) : (
        <form
          className="address editing"
          onSubmit={(e) => {
            e.preventDefault();
            setDraft(undefined);
            if (draft.trim()) p.onGo(draft.trim());
          }}
        >
          <input
            aria-label="Đường dẫn"
            autoFocus
            onFocus={(e) => e.target.select()}
            value={draft}
            spellCheck={false}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={() => setDraft(undefined)}
            onKeyDown={(e) => e.key === "Escape" && setDraft(undefined)}
          />
        </form>
      )}
      <div className="modes" role="group" aria-label="Kiểu xem">
        {MODES.map(([mode, icon, label]) => (
          <button key={mode} type="button" aria-label={label} title={label} aria-pressed={p.mode === mode} onClick={() => p.onMode(mode)}>
            <Icon name={icon} />
            <span>{label}</span>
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
              aria-label={p.mode === "map" ? "Lọc bản đồ" : "Lọc theo tên"}
              placeholder={p.mode === "map" ? "*.jpg;>1mb;<3months" : "Lọc theo tên (Ctrl F)"}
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
          <button type="button" className="secondary" title="Tìm cả trong các thư mục con (Ctrl K)" onClick={p.onSearch}>
            Tìm
          </button>
        </>
      )}
      {/* File ẩn vẫn chiếm chỗ nên Bản đồ luôn tính. */}
      <Tool icon="eye" label="Hiện file ẩn" aria-pressed={p.showHidden} disabled={p.mode === "map"} onClick={p.onToggleHidden} />
      <Tool icon="reload" label="Đọc lại (F5)" onClick={p.onReload} />
      <Tool icon="settings" label="Cài đặt" onClick={p.onSettings} />
    </div>
  );
}
