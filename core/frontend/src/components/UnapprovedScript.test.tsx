import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";

const ipc = vi.hoisted(() => ({ actionsApprove: vi.fn() }));
vi.mock("../lib/ipc", () => ipc);
const confirm = vi.hoisted(() => ({ confirmDialog: vi.fn() }));
vi.mock("../lib/confirm", () => confirm);

import { UnapprovedScript } from "./UnapprovedScript";

describe("UnapprovedScript", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    ipc.actionsApprove.mockResolvedValue(undefined);
  });

  it("shows the script and approves the stored rule only after a yes", async () => {
    confirm.confirmDialog.mockResolvedValue(true);
    const done = vi.fn();
    render(<UnapprovedScript scope="gesture" id="b7" scripts={["rm -rf ~/x"]} onApproved={done} />);
    fireEvent.click(screen.getByText("Approve…"));
    await waitFor(() => expect(done).toHaveBeenCalled());
    expect(confirm.confirmDialog.mock.calls[0][0]).toContain("rm -rf ~/x");
    // The backend approves what is stored, and only if it is what was shown.
    expect(ipc.actionsApprove).toHaveBeenCalledWith("gesture", "b7", ["rm -rf ~/x"]);
  });

  it("approves nothing on a no", async () => {
    confirm.confirmDialog.mockResolvedValue(false);
    const done = vi.fn();
    render(<UnapprovedScript scope="logi" id="83" scripts={["beep"]} onApproved={done} />);
    fireEvent.click(screen.getByText("Approve…"));
    await waitFor(() => expect(confirm.confirmDialog).toHaveBeenCalled());
    expect(ipc.actionsApprove).not.toHaveBeenCalled();
    expect(done).not.toHaveBeenCalled();
  });
});
