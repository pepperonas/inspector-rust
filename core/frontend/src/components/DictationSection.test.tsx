import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";

const saved: unknown[] = [];
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: { cfg: unknown }) => {
    if (cmd === "dictation_config") return { vocabulary: "Tauri", lang: "de" };
    saved.push(args?.cfg);
    return args?.cfg;
  }),
}));

import { DictationSection } from "./DictationSection";

const flush = () => act(async () => { await Promise.resolve(); await Promise.resolve(); });

it("saves the vocabulary when the field is left, and only when it changed", async () => {
  render(<DictationSection />);
  await flush();
  const field = screen.getByTestId("dictation-vocab") as HTMLTextAreaElement;
  expect(field.value).toBe("Tauri");
  fireEvent.blur(field);
  expect(saved).toEqual([]);
  fireEvent.change(field, { target: { value: "Tauri, Kleene Petze" } });
  expect(saved).toEqual([]);
  fireEvent.blur(field);
  await flush();
  expect(saved).toEqual([{ vocabulary: "Tauri, Kleene Petze", lang: "de" }]);
  fireEvent.change(screen.getByTestId("dictation-lang"), { target: { value: "auto" } });
  await flush();
  expect(saved[1]).toEqual({ vocabulary: "Tauri, Kleene Petze", lang: "auto" });
});
