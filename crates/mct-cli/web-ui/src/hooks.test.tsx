import { renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useSource } from "./hooks";
import type { Bridge, Source } from "./types";

const source = (path: string) =>
  ({ path, start: 1, end: 2, lines: [path] }) as unknown as Source;

describe("useSource", () => {
  it("never shows the previous fragment for a new request", async () => {
    const bridge = {
      source: (params: { path: string }) =>
        params.path === "a.rs"
          ? Promise.resolve(source("a.rs"))
          : new Promise<Source>(() => {}),
      cancel: () => {},
    } as unknown as Bridge;
    const seen: Array<[string, string]> = [];
    const { rerender } = renderHook(
      ({ path }) => {
        const loaded = useSource(bridge, { path, start: 1, end: 2 }, "k");
        seen.push([path, loaded?.status ?? "none"]);
        return loaded;
      },
      { initialProps: { path: "a.rs" } },
    );
    await waitFor(() => expect(seen).toContainEqual(["a.rs", "ready"]));
    rerender({ path: "b.rs" });
    // A render for b.rs must not carry a.rs's "ready" result.
    expect(seen.filter(([path]) => path === "b.rs")).not.toContainEqual([
      "b.rs",
      "ready",
    ]);
  });
});
