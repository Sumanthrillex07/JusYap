import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "../App";

describe("JusYap Phase 1 Settings Shell", () => {
  it("renders all settings navigation sections and honest browser preview state", () => {
    render(<App />);
    for (const label of [
      "General",
      "Voice",
      "Shortcuts",
      "Transcription",
      "AI Models",
      "Writing",
      "Applications",
      "Appearance",
      "Privacy",
      "About",
    ]) {
      expect(screen.getByRole("button", { name: new RegExp(`^${label}`) })).toBeInTheDocument();
    }
    expect(screen.getAllByText(/Browser Preview/i).length).toBeGreaterThan(0);
  });

  it("keeps a single unified default writing mode picker in Writing and mirrors it in General", () => {
    render(<App />);
    // General shows a compact summary + link instead of a duplicate 5-card picker.
    expect(screen.queryByRole("button", { name: /Developer/i })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Change in Writing/i }));

    const devBtn = screen.getByRole("button", { name: /Developer/i });
    fireEvent.click(devBtn);
    expect(devBtn).toHaveAttribute("aria-pressed", "true");

    // Switching back to General reflects the exact same single setting.
    fireEvent.click(screen.getByRole("button", { name: "General" }));
    expect(screen.getByText("Developer")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Developer/i })).not.toBeInTheDocument();
  });

  it("switches themes inside the Appearance section", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Appearance" }));
    const darkBtn = screen.getByRole("button", { name: "Dark" });
    fireEvent.click(darkBtn);
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    expect(darkBtn).toHaveAttribute("aria-pressed", "true");
  });

  it("shows Voice and Shortcuts controls without fake audio or dead buttons", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Voice" }));
    expect(screen.getByLabelText(/Input device/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Clipboard only" }));
    expect(screen.getByRole("button", { name: "Clipboard only" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );

    fireEvent.click(screen.getByRole("button", { name: "Shortcuts" }));
    const holdBtn = screen.getByRole("button", { name: "Hold-to-speak" });
    fireEvent.click(holdBtn);
    expect(holdBtn).toHaveAttribute("aria-pressed", "true");
  });

  it("supports separate spoken/output languages and explicit provider selection", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Transcription" }));
    fireEvent.change(screen.getByLabelText(/Spoken language/i), { target: { value: "hi" } });
    fireEvent.change(screen.getByLabelText(/Output language/i), { target: { value: "en" } });
    expect(screen.getByLabelText(/Spoken language/i)).toHaveValue("hi");
    expect(screen.getByLabelText(/Output language/i)).toHaveValue("en");

    const groqBtn = screen.getByRole("button", { name: /Groq Whisper/i });
    fireEvent.click(groqBtn);
    expect(groqBtn).toHaveAttribute("aria-pressed", "true");
    // Option A: hide Faster-Whisper unless the runtime reports it as installed.
    expect(screen.queryByRole("button", { name: /Faster-Whisper/i })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /TinyASR/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /whisper\.cpp/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /OpenAI Transcription/i })).toBeInTheDocument();
    expect(screen.getByText("TinyASR Packs")).toBeInTheDocument();
  });

  it("displays AI enhancement providers in exact spec order and writing toggle", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "AI Models" }));
    const select = screen.getByLabelText(/Primary provider/i);
    const options = Array.from((select as HTMLSelectElement).options).map((o) => o.value);
    expect(options).toEqual([
      "groq",
      "openai",
      "gemini",
      "anthropic",
      "ollama",
      "openai_compatible",
    ]);

    fireEvent.click(screen.getByRole("button", { name: "Writing" }));
    expect(screen.getByText(/Enable AI Text Enhancement/i)).toBeInTheDocument();
  });

  it("allows editing application context mappings", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Applications" }));
    expect(screen.getByLabelText("Writing mode for VS Code")).toHaveValue("developer");
    fireEvent.change(screen.getByPlaceholderText(/App name or window title/i), {
      target: { value: "Obsidian" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add Mapping" }));
    expect(screen.getByLabelText("Writing mode for Obsidian")).toBeInTheDocument();
  });

  it("defaults history and analytics to off in Privacy settings", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Privacy" }));
    expect(screen.getByLabelText("History mode")).toHaveValue("off");
    expect(screen.getByLabelText("Opt-in analytics")).not.toBeChecked();
  });

  it("opens the 10-step guided onboarding flow from General settings", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Open Guide" }));
    expect(screen.getByText("Welcome to jusyap")).toBeInTheDocument();
    expect(screen.getByText("Step 1 of 10")).toBeInTheDocument();
  });

  it("renders Recent Transcripts tab and Paste Last Transcript shortcut", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Recent" }));
    expect(screen.getByText("Recent Transcripts (Last 10)")).toBeInTheDocument();
    expect(screen.getByText(/Control\+Alt\+V/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Shortcuts" }));
    expect(screen.getByText("Paste Last Transcript Shortcut")).toBeInTheDocument();
    expect(screen.getByLabelText("Paste-last accelerator")).toHaveValue("Control+Alt+V");
    expect(screen.getByText("Transform Selected Text Shortcut")).toBeInTheDocument();
    expect(screen.getByLabelText("Transform accelerator")).toHaveValue("Control+Alt+T");
  });

  it("renders Check for Updates control and release channel selector in About", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "About" }));
    expect(screen.getByLabelText("Release channel")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Check for Updates" }));
    expect(screen.getByText(/Update checks run inside the JusYap desktop app/i)).toBeInTheDocument();
  });
});
