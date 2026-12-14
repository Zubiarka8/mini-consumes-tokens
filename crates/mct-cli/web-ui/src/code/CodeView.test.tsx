import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import { CodeView } from "./CodeView";

const view = (words: string[]) =>
  render(
    <CodeView
      lines={["let total = 10;"]}
      start={1}
      language="rust"
      label="code"
      marks={new Map([[1, { glyph: "≠", label: "differs", words }]])}
    />,
  );

test("a difference with an empty value boxes nothing and does not split the line per character", () => {
  const { container } = view([""]);
  expect(container.querySelectorAll("mark")).toHaveLength(0);
  // Tokens only: `let`, `total = `, `10`, `;` style runs, not one span per character.
  expect(
    container.querySelectorAll("[data-line] span span").length,
  ).toBeLessThan(10);
});

test("a differing value is boxed", () => {
  const { container } = view(["", "total"]);
  expect(
    [...container.querySelectorAll("mark")].map((m) => m.textContent),
  ).toEqual(["total"]);
});
