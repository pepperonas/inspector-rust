import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, waitFor } from "@testing-library/react";
import type { SocialMeta } from "../lib/ipc";

// SoundCloud end to end through the preview, the set download and the link
// grabber. The IPC is stubbed; what matters is HOW it is called: audio only,
// one track at a time, each into the set's folder, Finder raised once.
const SET_URL = "https://soundcloud.com/northwind-records/sets/sampler";
const TRACKS = [
  "https://soundcloud.com/northwind-records/one",
  "https://soundcloud.com/northwind-records/two",
  "https://soundcloud.com/northwind-records/three",
];
const { socialDownload, revealPath } = vi.hoisted(() => ({
  socialDownload:
    vi.fn<(u: string, m: string, r?: boolean, s?: unknown, t?: string, f?: string) => Promise<string>>(),
  revealPath: vi.fn(async () => undefined),
}));
vi.mock("../lib/ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../lib/ipc")>()),
  socialYtdlpAvailable: vi.fn(async () => true),
  socialDownload,
  revealPath,
  setSuppressHide: vi.fn(async () => undefined),
  socialMetadata: vi.fn(async (url: string): Promise<SocialMeta> => {
    const set = url.includes("/sets/");
    if (!url.includes("soundcloud.com")) throw new Error("no metadata for other sites here");
    return {
      url,
      title: set ? "Northwind Sampler" : "Harbour Lights - Night Ferry",
      uploader: "Northwind Records",
      duration_s: set ? 1200 : 412,
      thumbnail: null,
      description: "",
      track_count: set ? TRACKS.length : null,
      entries: set ? TRACKS : [],
    };
  }),
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({ writeText: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => p }));

import { PreviewPanel } from "./PreviewPanel";
import { LinkGrabber } from "./LinkGrabber";
import { detectSocial } from "../lib/social";

beforeEach(() => {
  socialDownload.mockReset();
  revealPath.mockClear();
  socialDownload.mockImplementation(async (u, _m, _r, _s, _t, f) => `/D/${f ? `${f}/` : ""}${u.split("/").pop()}.m4a`);
});
afterEach(cleanup);

describe("SoundCloud in the preview", () => {
  it("offers only audio for a track and downloads it as audio", async () => {
    const url =
      "https://soundcloud.com/northwind-records/night-ferry?si=abc&utm_source=clipboard&utm_medium=text";
    const target = detectSocial(url)!;
    render(<PreviewPanel entry={{ kind: "social", data: target }} />);
    expect(screen.getByText("SoundCloud download")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Download video" })).toBeNull();
    fireEvent.click(await screen.findByRole("button", { name: "Download audio" }));
    await waitFor(() =>
      expect(socialDownload).toHaveBeenCalledWith(
        "https://soundcloud.com/northwind-records/night-ferry",
        "audio",
        true,
        undefined,
      ),
    );
  });

  it("downloads a set track by track into its folder; a failure does not stop it", async () => {
    socialDownload.mockImplementation(async (u, _m, _r, _s, _t, f) => {
      if (u.endsWith("/two")) throw new Error("download failed: gone");
      return `/D/${f}/${u.split("/").pop()}.m4a`;
    });
    render(<PreviewPanel entry={{ kind: "social", data: detectSocial(SET_URL)! }} />);
    fireEvent.click(await screen.findByRole("button", { name: "Download set (3 tracks)" }));
    await waitFor(() => expect(socialDownload).toHaveBeenCalledTimes(3));
    expect(socialDownload.mock.calls).toEqual(
      TRACKS.map((u) => [u, "audio", false, undefined, undefined, "Northwind Sampler"]),
    );
    await waitFor(() => expect(screen.getByText(/2 of 3 tracks saved/)).toBeTruthy());
    expect(revealPath).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: /Retry 1 failed/ })).toBeTruthy();
  });

  it("Enter on a set row starts the whole set (never the set URL as one file)", async () => {
    const target = detectSocial(SET_URL)!;
    const { rerender } = render(
      <PreviewPanel entry={{ kind: "social", data: target }} socialMode="video" socialRunSignal={0} />,
    );
    await screen.findByTestId("social-set");
    rerender(<PreviewPanel entry={{ kind: "social", data: target }} socialMode="video" socialRunSignal={1} />);
    await waitFor(() => expect(socialDownload).toHaveBeenCalledTimes(3));
    expect(socialDownload.mock.calls.every((c) => c[0] !== SET_URL && c[1] === "audio")).toBe(true);
  });
});

describe("SoundCloud in the link grabber", () => {
  it("expands a set into its tracks and keeps SoundCloud audio in a video batch", async () => {
    const x = "https://x.com/u/status/1";
    const track = "https://soundcloud.com/northwind-records/night-ferry";
    render(<LinkGrabber />);
    fireEvent.change(screen.getByRole("textbox"), { target: { value: `${x}\n${SET_URL}\n${track}?si=1` } });
    // X is video-only → no audio switch, but SoundCloud still comes back as audio.
    expect(screen.queryByRole("button", { name: /audio/i })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /Download 3 links/ }));
    await waitFor(() => expect(socialDownload).toHaveBeenCalledTimes(5));
    expect(socialDownload.mock.calls.map((c) => [c[0], c[1], c[5]])).toEqual([
      [x, "video", undefined],
      ...TRACKS.map((u) => [u, "audio", "Northwind Sampler"]),
      [track, "audio", undefined],
    ]);
    await waitFor(() => expect(revealPath).toHaveBeenCalledTimes(1));
  });
});
