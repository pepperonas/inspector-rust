import { describe, it, expect, afterEach } from "vitest";
import { render, cleanup, screen } from "@testing-library/react";
import { AutomationCommandPreview, renderedSteps } from "./AutomationCommandPreview";
import { emptyAutomation, type Automation } from "../lib/automation";

function wa(text = "Hi {text}!"): Automation {
  const a = emptyAutomation();
  a.id = "a1";
  a.name = "WhatsApp senden";
  a.keyword = "wa";
  a.steps = [{ type: "paste", text }, { type: "key", keys: "Enter" }];
  return a;
}

afterEach(cleanup);

describe("AutomationCommandPreview", () => {
  it("shows the typed text and the steps with it filled in", () => {
    render(<AutomationCommandPreview automation={wa()} text="hallo Welt" />);
    expect(screen.getByTestId("automation-text").textContent).toBe("hallo Welt");
    expect(screen.getByTestId("automation-steps").textContent).toContain("Hi hallo Welt!");
  });

  it("asks for a text when the automation needs one", () => {
    render(<AutomationCommandPreview automation={wa()} text="" />);
    expect(screen.getByTestId("automation-needs-text").textContent).toContain("wa");
  });

  it("says a fixed text stays fixed", () => {
    render(<AutomationCommandPreview automation={wa("Gruß")} text="ignored" />);
    expect(screen.queryByTestId("automation-text")).toBeNull();
    expect(screen.getByTestId("automation-steps").textContent).toContain("Gruß");
  });

  it("renders a copy and never touches the automation", () => {
    const a = wa();
    const before = JSON.stringify(a);
    const steps = renderedSteps(a, "x");
    expect(steps[0]).toEqual({ type: "paste", text: "Hi x!" });
    expect(JSON.stringify(a)).toBe(before);
  });
});
