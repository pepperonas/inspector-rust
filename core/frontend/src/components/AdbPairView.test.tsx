import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import type { PairProgress } from "../lib/adb-pair";

// The progress event is the whole interface between the pairing thread and
// the view; the tests drive it by hand.
let emit: ((p: PairProgress) => void) | null = null;
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (_name: string, cb: (e: { payload: PairProgress }) => void) => {
    emit = (p) => cb({ payload: p });
    return () => {
      emit = null;
    };
  },
}));

const qrStart = vi.fn(async () => ({ name: "ir-abc234", password: "pw", payload: "WIFI:T:ADB;S:ir-abc234;P:pw;;" }));
const pairCode = vi.fn(async (_c: string, _t: string) => undefined);
const cancel = vi.fn(async () => undefined);
vi.mock("../lib/adb-pair", async (orig) => ({
  ...(await orig<typeof import("../lib/adb-pair")>()),
  adbPairQrStart: () => qrStart(),
  adbPairCode: (c: string, t: string) => pairCode(c, t),
  adbPairCancel: () => cancel(),
  adbMdnsOk: async () => true,
}));
vi.mock("../lib/qr", () => ({ drawQr: vi.fn() }));

import { AdbPairView } from "./AdbPairView";
import en from "../locales/en.json";
import { setCatalog } from "../lib/i18n";

beforeEach(() => {
  setCatalog("en", en);
  qrStart.mockClear();
  pairCode.mockClear();
  cancel.mockClear();
});
afterEach(() => cleanup());

describe("AdbPairView", () => {
  it("asks for a QR on open and reports each phase", async () => {
    const onPaired = vi.fn();
    const { getByRole } = render(<AdbPairView onPaired={onPaired} />);
    await waitFor(() => expect(qrStart).toHaveBeenCalled());
    await waitFor(() => expect(emit).not.toBeNull());
    act(() => emit!({ phase: "pairing", error: null, device: null, guid: null }));
    expect(getByRole("status").textContent).toBe(en["adbpair.phase.pairing"]);
    act(() => emit!({ phase: "failed", error: "adb.pair.wrong_code", device: null, guid: null }));
    expect(getByRole("status").textContent).toBe(en["adbpair.err.wrong_code"]);
  });

  it("hands the paired device over and does not cancel afterwards", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const onPaired = vi.fn();
    const { unmount } = render(<AdbPairView onPaired={onPaired} />);
    await waitFor(() => expect(emit).not.toBeNull());
    act(() =>
      emit!({
        phase: "done",
        error: null,
        guid: "adb-SER-x",
        device: { serial: "adb-SER-x._adb-tls-connect._tcp", state: "device", model: "SM S928B", wifi: true },
      }),
    );
    await act(async () => {
      vi.advanceTimersByTime(1000);
    });
    expect(onPaired).toHaveBeenCalledWith("adb-SER-x._adb-tls-connect._tcp");
    cancel.mockClear();
    unmount();
    expect(cancel).not.toHaveBeenCalled();
    vi.useRealTimers();
  });

  it("leaving a waiting pairing cancels it", async () => {
    const { unmount } = render(<AdbPairView onPaired={() => undefined} />);
    await waitFor(() => expect(qrStart).toHaveBeenCalled());
    cancel.mockClear();
    unmount();
    expect(cancel).toHaveBeenCalled();
  });

  it("the code form only sends six digits and a valid target", async () => {
    const { getByText, getByPlaceholderText } = render(<AdbPairView onPaired={() => undefined} />);
    fireEvent.click(getByText(en["adbpair.mode_code"]));
    const pairBtn = getByText(en["adbpair.pair"]) as HTMLButtonElement;
    const code = getByPlaceholderText("250909");
    fireEvent.change(code, { target: { value: "2509" } });
    expect(pairBtn.disabled).toBe(true);
    fireEvent.change(code, { target: { value: "250 909" } });
    const target = getByPlaceholderText(en["adbpair.target_placeholder"]);
    fireEvent.change(target, { target: { value: "nope" } });
    expect(pairBtn.disabled).toBe(true);
    fireEvent.change(target, { target: { value: "37495" } });
    expect(pairBtn.disabled).toBe(false);
    fireEvent.click(pairBtn);
    expect(pairCode).toHaveBeenCalledWith("250909", "37495");
  });
});
