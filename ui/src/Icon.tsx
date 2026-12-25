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
  list: "M5.5 4h8M5.5 8h8M5.5 12h8M2.5 4h.01M2.5 8h.01M2.5 12h.01",
  map: "M2 3h12v10H2zM8.5 3v10M8.5 7.5H14M2 9.5h6.5",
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
