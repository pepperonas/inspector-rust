import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";

const ipc = vi.hoisted(() => ({ servicesList: vi.fn(), servicesRefresh: vi.fn() }));
vi.mock("../lib/ipc", () => ipc);

import { ServicesSection } from "./ServicesSection";

describe("ServicesSection", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    ipc.servicesList.mockResolvedValue([
      { id: "pdf", title: "IR: Create PDF", description: "Documents → PDF." },
      { id: "lyrics", title: "IR: Get Lyrics", description: "Audio → lyrics." },
    ]);
    ipc.servicesRefresh.mockResolvedValue(undefined);
  });
  afterEach(cleanup);

  it("lists every service with what it does", async () => {
    render(<ServicesSection />);
    expect(await screen.findByText("IR: Create PDF")).toBeTruthy();
    expect(screen.getByText("Audio → lyrics.")).toBeTruthy();
  });

  it("registers again without opening the settings, and says so", async () => {
    render(<ServicesSection />);
    fireEvent.click(await screen.findByText("Register again"));
    await waitFor(() => expect(ipc.servicesRefresh).toHaveBeenCalledWith(false));
    expect(await screen.findByText(/can take a moment/)).toBeTruthy();
  });

  it("opens the keyboard settings on request", async () => {
    render(<ServicesSection />);
    fireEvent.click(await screen.findByText("Open keyboard settings"));
    await waitFor(() => expect(ipc.servicesRefresh).toHaveBeenCalledWith(true));
  });

  it("shows an empty list when the services cannot be read", async () => {
    ipc.servicesList.mockRejectedValue("no");
    render(<ServicesSection />);
    await screen.findByTestId("services-section");
    expect(screen.queryByText("IR: Create PDF")).toBeNull();
  });
});
