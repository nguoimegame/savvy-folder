import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { expect, it } from "vitest";
import type { Ipc } from "../ipc";
import { FileTable } from "./FileTable";
import { fakeIpc, view } from "./fakeIpc";
import { useListing } from "./useListing";

function Harness({ ipc }: { ipc: Ipc }) {
  const [v, setV] = useState(view());
  const [selected, setSelected] = useState(new Set<number>());
  const listing = useListing(ipc, "C:\\x", v);
  return (
    <FileTable listing={listing} selected={selected} onSelect={setSelected} onOpen={() => {}} sort={v} onSort={() => setV(view({ desc: !v.desc }))} />
  );
}

const files = (n: number) => Array.from({ length: n }, (_, i) => `f${i}`);
const selectedRows = () => screen.getAllByRole("row").filter((r) => r.getAttribute("aria-selected") === "true");

it("giữ mục đang chọn khi đổi thứ tự", async () => {
  render(<Harness ipc={fakeIpc(files(10))} />);
  fireEvent.click(await screen.findByText("f7"));
  fireEvent.click(screen.getByRole("button", { name: /^Tên/ }));
  await waitFor(() => expect(screen.getAllByRole("row")[1].textContent).toContain("f9"));
  expect(selectedRows().map((r) => r.textContent)).toEqual([expect.stringContaining("f7")]);
});

it("chỉ vẽ dòng nhìn thấy", async () => {
  render(<Harness ipc={fakeIpc(files(100_000))} />);
  await screen.findByText("f0");
  const drawn = screen.getAllByRole("row").length;
  expect(drawn).toBeGreaterThan(5);
  expect(drawn).toBeLessThanOrEqual(50);
});
