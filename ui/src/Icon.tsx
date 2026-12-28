const PATHS = {
  folder: "M1.75 4.25c0-.8.6-1.5 1.4-1.5h3l1.6 1.75h5.1c.8 0 1.4.6 1.4 1.4v5.9c0 .8-.6 1.45-1.4 1.45H3.15c-.8 0-1.4-.65-1.4-1.45z",
  doc: "M3.5 1.75h6l3 3v9.5h-9zM9.5 1.75v3h3M5.75 8h4.5M5.75 10.75h4.5",
  image: "M2 3h12v10H2zM2 11l3.5-3.5 3 3 2-2L14 12M10.5 6h.01",
  video: "M2 3h12v10H2zM6.5 5.75v4.5L10.25 8z",
  audio: "M6 12.5V3.5l7-1.5v9M6 12.5a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0zM13 11a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0z",
  sheet: "M2.5 2.5h11v11h-11zM2.5 6.25h11M2.5 9.9h11M6.5 2.5v11",
  archive: "M3 2.5h10v11H3zM8 2.5v2M8 6v1.5M8 9v2",
  app: "M2 3h12v10H2zM2 6h12M4 4.5h.01",
  code: "M5.5 4 1.5 8l4 4M10.5 4l4 4-4 4",
  file: "M3.5 1.75h6l3 3v9.5h-9zM9.5 1.75v3h3",
  drive: "M2 9h12v4H2zM2 9l2-6h8l2 6M11.5 11h.01",
  home: "M2 8 8 2.5 14 8M4 6.75V13.5h8V6.75",
  back: "M10 3 5 8l5 5",
  forward: "m6 3 5 5-5 5",
  up: "M8 13V3M4 7l4-4 4 4",
  reload: "M13 8a5 5 0 1 1-1.5-3.55M13 2.5v3h-3",
  eye: "M1.5 8S4 3.75 8 3.75 14.5 8 14.5 8 12 12.25 8 12.25 1.5 8 1.5 8zM8 9.75a1.75 1.75 0 1 0 0-3.5 1.75 1.75 0 0 0 0 3.5z",
  search: "M7 11.5a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9zM10.3 10.3 14 14",
  close: "M4 4l8 8M12 4l-8 8",
  minimize: "M3 8h10",
  maximize: "M3.5 3.5h9v9h-9z",
  restore: "M3 5.5h7.5V13H3zM5.5 5.5V3H13v7.5h-2.5",
  list: "M5.5 4h8M5.5 8h8M5.5 12h8M2.5 4h.01M2.5 8h.01M2.5 12h.01",
  map: "M2 3h12v10H2zM8.5 3v10M8.5 7.5H14M2 9.5h6.5",
  open: "M9 2.5h4.5V7M13.5 2.5 7.5 8.5M11.5 9.5v4h-9v-9h4",
  cut: "M5.8 10.2 12.5 2.5M10.2 10.2 3.5 2.5M4.25 13.5a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM11.75 13.5a2 2 0 1 0 0-4 2 2 0 0 0 0 4z",
  copy: "M5.5 5.5h8v8h-8zM10.5 5.5v-3h-8v8h3",
  paste: "M5.5 3.5h-2v10h9v-10h-2M5.5 2.25h5v2.5h-5z",
  rename: "M10.5 3 13 5.5 5.5 13H3v-2.5z",
  trash: "M2.5 4.25h11M6 4.25V2.5h4v1.75M4 4.25l.6 9.25h6.8l.6-9.25M6.75 7v4M9.25 7v4",
  info: "M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12zM8 7.25v3.5M8 5.1h.01",
  apps: "M2.5 2.5h4v4h-4zM9.5 2.5h4v4h-4zM2.5 9.5h4v4h-4zM9.5 9.5h4v4h-4z",
  check: "M3 8.5 6.5 12 13 4.5",
  right: "m6.5 4 4 4-4 4",
  cloud: "M4.5 12.5h7a3 3 0 0 0 .4-6 4 4 0 0 0-7.7-.9 3.5 3.5 0 0 0 .3 6.9z",
  pin: "M6 2.5h4l-.5 4.5 2 2.5h-7l2-2.5zM8 9.5v4",
  settings: "M2 4.5h7M12 4.5h2M2 11.5h2M7 11.5h7M10.5 6a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM5.5 13a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3z",
};

export type IconName = keyof typeof PATHS;

export function Icon({ name, className = "" }: { name: IconName; className?: string }) {
  return (
    <svg className={`ic ic-${name} ${className}`} viewBox="0 0 16 16" aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  );
}
