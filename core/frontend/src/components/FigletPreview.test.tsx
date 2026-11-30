import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";

const ipc = vi.hoisted(() => ({
  figletRender: vi.fn(),
  figletSavePng: vi.fn(),
}));
vi.mock("../lib/ipc", () => ipc);
const png = vi.hoisted(() => ({
  bannerPngBase64: vi.fn(),
  themePngColors: vi.fn((transparent = false) => ({ fg: "#fff", bg: transparent ? null : "#000" })),
}));
vi.mock("../lib/figlet-png", () => png);

import { FigletPreview } from "./FigletPreview";
import type { FigletOpts } from "../lib/figlet";

const opts: FigletOpts = { align: "left", width: 0, trim: true, comment: "none", boxed: false };

async function open() {
  render(<FigletPreview text="hi" font="standard" opts={opts} onOptsChange={() => {}} />);
  await waitFor(() => expect(screen.getByText(/BANNER/)).toBeTruthy());
}

describe("FigletPreview — save as PNG", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    ipc.figletRender.mockResolvedValue({ text: "BANNER", unsupported: [], wrapped: false });
    ipc.figletSavePng.mockResolvedValue("/Users/x/Downloads/figlet-hi.png");
    png.bannerPngBase64.mockReturnValue("QUJD");
  });

  it("saves the banner on screen in the shown colours", async () => {
    await open();
    fireEvent.click(screen.getByText("Save PNG"));
    await waitFor(() => expect(ipc.figletSavePng).toHaveBeenCalledWith("QUJD", "hi"));
    expect(png.bannerPngBase64).toHaveBeenCalledWith("BANNER", { fg: "#fff", bg: "#000" });
  });

  it("saves only the characters for the transparent picture", async () => {
    await open();
    fireEvent.click(screen.getByText("Save transparent PNG"));
    await waitFor(() => expect(ipc.figletSavePng).toHaveBeenCalledTimes(1));
    expect(png.bannerPngBase64).toHaveBeenCalledWith("BANNER", { fg: "#fff", bg: null });
  });

  it("says so when the picture could not be written", async () => {
    ipc.figletSavePng.mockRejectedValue(new Error("disk full"));
    await open();
    fireEvent.click(screen.getByText("Save PNG"));
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("disk full"));
  });

  it("writes nothing when there is no picture", async () => {
    png.bannerPngBase64.mockReturnValue(null);
    await open();
    fireEvent.click(screen.getByText("Save PNG"));
    await waitFor(() => expect(screen.getByRole("alert")).toBeTruthy());
    expect(ipc.figletSavePng).not.toHaveBeenCalled();
  });
});
