import { describe, it, expect, afterEach, vi } from "vitest";
import { render, screen, cleanup, act, fireEvent } from "@testing-library/react";
import { Footer } from "./Footer";
import type { SleepStatus } from "../lib/ipc";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

/** A SleepStatus with sane defaults, overridable per test. */
function sleep(over: Partial<SleepStatus>): SleepStatus {
  return {
    supported: true,
    sleep_disabled: false,
    prevented: false,
    indefinite: false,
    max_timeout_secs: null,
    holders: [],
    ...over,
  };
}

describe("Footer", () => {
  it("has no item counter and no Paste/Close/Navigate hints (v0.203.0)", () => {
    render(<Footer version="1.0.0" />);
    for (const gone of ["Paste", "Close", "Navigate", "⏎", "Esc", "↑↓"]) {
      expect(screen.queryByText(gone)).toBeNull();
    }
    expect(screen.queryByText(/^\d+\/\d+$/)).toBeNull();
    expect(screen.getByText("OCR")).toBeTruthy();
  });

  it("top row: free space on the right; bottom row: folder left, version right", () => {
    render(
      <Footer
        version="0.203.0"
        freeSpace={{ available: 16e9, total: 500e9, name: "Macintosh HD", mount: "/" }}
        finderContext={{ dir: "/Users/m/Downloads", selected: [], selected_count: 0, from_selection: false }}
      />,
    );
    const top = screen.getByTestId("footer-row-top");
    const bottom = screen.getByTestId("footer-row-bottom");
    expect(top.lastElementChild).toBe(screen.getByTestId("free-space"));
    expect(bottom.firstElementChild?.contains(screen.getByTestId("finder-context"))).toBe(true);
    expect(bottom.lastElementChild?.textContent).toBe("v0.203.0");
    expect(top.textContent).not.toContain("v0.203.0");
  });

  it("renders the version chip when version is provided", () => {
    render(<Footer version="0.2.6" />);
    expect(screen.getByText("v0.2.6")).toBeTruthy();
  });

  it("shows the version as the LAST element — bottom right of the footer", () => {
    const { container } = render(<Footer version="0.185.0" />);
    const chip = screen.getByText("v0.185.0");
    // Every text-bearing leaf of the footer, in document order.
    const leaves = [...container.querySelectorAll("span")].filter(
      (el) => el.children.length === 0 && el.textContent?.trim(),
    );
    expect(leaves[leaves.length - 1]).toBe(chip);
  });

  it("omits the version chip when version is undefined", () => {
    render(<Footer />);
    expect(screen.queryByText(/^v\d/)).toBeNull();
  });

  it("does not render the author credit (moved to the inline About)", () => {
    render(<Footer />);
    expect(screen.queryByText(/Martin Pfeffer/)).toBeNull();
  });

});

describe("Footer — sleep control (three states + menu)", () => {
  const ctl = () => screen.getByTestId("sleep-control");
  const label = () => screen.getByTestId("sleep-label").textContent;
  const menu = () => screen.findByTestId("sleep-menu");

  it("is absent while nothing is known and present as soon as something is", () => {
    render(<Footer />);
    expect(screen.queryByTestId("sleep-control")).toBeNull();
    cleanup();
    render(<Footer sleepStatus={sleep({ supported: false })} />);
    expect(screen.queryByTestId("sleep-control")).toBeNull();
    cleanup();
    // An unsupported status must not swallow the user's own wakelock.
    render(<Footer wakelockActive sleepStatus={sleep({ supported: false })} />);
    expect(ctl().dataset.kind).toBe("display");
  });

  it("names the three states in words, with a short tooltip", () => {
    render(<Footer sleepStatus={sleep({})} />);
    expect(label()).toBe("Normal");
    cleanup();
    render(<Footer darkWake sleepStatus={sleep({})} />);
    expect(label()).toBe("Mac stays awake");
    expect(ctl().getAttribute("title")).toBe("Now: Mac stays awake. Click to change.");
    cleanup();
    render(<Footer wakelockActive sleepStatus={sleep({})} />);
    expect(label()).toBe("Screen stays on");
    cleanup();
    render(<Footer sleepStatus={sleep({ display_on: true, display_holders: ["VLC"] })} />);
    expect(ctl().dataset.kind).toBe("display");
  });

  it("counts down only when a timer is the sole cause", () => {
    vi.useFakeTimers();
    render(<Footer sleepStatus={sleep({ prevented: true, max_timeout_secs: 252, holders: ["caffeinate ×4"] })} />);
    expect(label()).toBe("Mac stays awake4:12");
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(label()).toBe("Mac stays awake4:10");
    act(() => {
      vi.advanceTimersByTime(600_000);
    });
    expect(label()).toBe("Mac stays awake0:00");
    cleanup();
    render(<Footer sleepStatus={sleep({ prevented: true, indefinite: true, max_timeout_secs: 252 })} />);
    expect(label()).toBe("Mac stays awake");
  });

  it("opens a menu on click instead of switching; ticked is the app's own mode", async () => {
    const on = vi.fn();
    // Claude Code holds the Mac: the button says "awake", the tick says Normal.
    render(<Footer sleepStatus={sleep({ prevented: true, indefinite: true, holders: ["caffeinate"] })} onWakeMode={on} />);
    expect(ctl().dataset.kind).toBe("awake");
    fireEvent.click(ctl());
    const m = await menu();
    expect(on).not.toHaveBeenCalled();
    expect(ctl().getAttribute("aria-expanded")).toBe("true");
    const checked = [...m.querySelectorAll('[aria-checked="true"]')].map((el) => (el as HTMLElement).dataset.mode);
    expect(checked).toEqual(["off"]);
    // … and says why the Mac is awake anyway.
    const causes = screen.getByTestId("sleep-causes");
    expect(causes.textContent).toContain("Also kept awake by:");
    expect(causes.textContent).toContain("Mac kept awake by caffeinate");
    expect(causes.textContent).toContain("do not switch these off");
  });

  it("selects by click: calls onWakeMode once and closes", async () => {
    const on = vi.fn();
    render(<Footer sleepStatus={sleep({})} onWakeMode={on} />);
    fireEvent.click(ctl());
    const m = await menu();
    expect(screen.queryByTestId("sleep-causes")).toBeNull();
    fireEvent.click(m.querySelector('[data-mode="full"]')!);
    expect(on).toHaveBeenCalledTimes(1);
    expect(on).toHaveBeenCalledWith("full");
    expect(screen.queryByTestId("sleep-menu")).toBeNull();
  });

  it("works from the keyboard: ↓ moves, Enter selects, nothing reaches the window", async () => {
    const on = vi.fn();
    const win = vi.fn();
    window.addEventListener("keydown", win);
    try {
      render(<Footer darkWake sleepStatus={sleep({})} onWakeMode={on} />);
      ctl().focus();
      fireEvent.keyDown(ctl(), { key: "Enter" });
      fireEvent.click(ctl()); // the native click Enter causes on a button
      const m = await menu();
      // The ticked row (Mac stays awake) has focus.
      expect((document.activeElement as HTMLElement).dataset.mode).toBe("dark");
      fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
      expect((document.activeElement as HTMLElement).dataset.mode).toBe("full");
      fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
      expect((document.activeElement as HTMLElement).dataset.mode).toBe("off");
      fireEvent.keyDown(document.activeElement!, { key: "Enter" });
      fireEvent.click(document.activeElement!);
      expect(on).toHaveBeenCalledTimes(1);
      expect(on).toHaveBeenCalledWith("off");
      expect(m.isConnected).toBe(false);
      expect(win).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener("keydown", win);
    }
  });

  it("Esc closes only the menu: not passed on, focus back on the button", async () => {
    const on = vi.fn();
    const win = vi.fn();
    window.addEventListener("keydown", win);
    try {
      render(<Footer sleepStatus={sleep({})} onWakeMode={on} />);
      fireEvent.click(ctl());
      await menu();
      fireEvent.keyDown(document.activeElement!, { key: "Escape" });
      expect(screen.queryByTestId("sleep-menu")).toBeNull();
      expect(win).not.toHaveBeenCalled();
      expect(document.activeElement).toBe(ctl());
      expect(on).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener("keydown", win);
    }
  });

  it("a click outside closes it", async () => {
    render(<Footer sleepStatus={sleep({})} onWakeMode={() => {}} version="1.0.0" />);
    fireEvent.click(ctl());
    await menu();
    fireEvent.mouseDown(screen.getByText("v1.0.0"));
    expect(screen.queryByTestId("sleep-menu")).toBeNull();
  });

  it("names the power profile and its way out", async () => {
    render(<Footer sleepStatus={sleep({ sleep_disabled: true })} onWakeMode={() => {}} />);
    fireEvent.click(ctl());
    await menu();
    expect(screen.getByTestId("sleep-causes").textContent).toContain("nosleep off");
  });

  it("is the first item of the status row", () => {
    render(<Footer sleepStatus={sleep({})} onWakeMode={() => {}} />);
    const row = screen.getByTestId("footer-row-top");
    expect(row.querySelector("button")).toBe(ctl());
  });
});

describe("Footer free space (v0.195.0)", () => {
  const T = 494_384_795_648;
  it("always shows the free space with System Settings' tooltip", () => {
    render(<Footer freeSpace={{ name: "Macintosh HD", mount: "/", available: 186_000_000_000, total: T }} />);
    const el = screen.getByTestId("free-space");
    expect(el.textContent).toContain("186 GB free");
    expect(el.getAttribute("title")).toBe("Macintosh HD — 186.00 GB available of 494.38 GB");
    expect(el.dataset.level).toBe("ok");
  });
  it("turns red when the disk is nearly full", () => {
    render(<Footer freeSpace={{ name: "Macintosh HD", mount: "/", available: 3_900_000_000, total: T }} />);
    const el = screen.getByTestId("free-space");
    expect(el.textContent).toContain("3.9 GB free");
    expect(el.dataset.level).toBe("crit");
    expect(el.className).toContain("text-red-500");
  });
  it("renders nothing until the first reading arrives", () => {
    render(<Footer freeSpace={null} />);
    expect(screen.queryByTestId("free-space")).toBeNull();
  });

  describe("finder working folder", () => {
    const ctx = {
      dir: "/Users/martin/claude/inspector-rust/docs",
      selected: ["/Users/martin/claude/inspector-rust/docs/notiz.md"],
      selected_count: 1,
      from_selection: true,
    };

    it("shows the short folder and the selected file; click reveals the folder", () => {
      const onReveal = vi.fn();
      render(<Footer finderContext={ctx} onRevealFolder={onReveal} />);
      const chip = screen.getByTestId("finder-context");
      expect(chip.textContent).toContain("…/inspector-rust/docs");
      expect(chip.textContent).toContain("notiz.md");
      expect(chip.getAttribute("title")).toContain("~/claude/inspector-rust/docs");
      fireEvent.click(chip);
      expect(onReveal).toHaveBeenCalledWith(ctx.dir);
    });

    it("is hidden without a context", () => {
      render(<Footer />);
      expect(screen.queryByTestId("finder-context")).toBeNull();
    });
  });
});
