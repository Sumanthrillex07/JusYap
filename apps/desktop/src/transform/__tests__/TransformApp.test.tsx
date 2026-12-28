import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { TransformApp } from "../TransformApp";
import type { TransformSession } from "../../lib/tauriBridge";

const previewSession: TransformSession = {
  phase: "preview_ready",
  operation_id: "op-t1",
  target_hwnd: 12345,
  target_app_name: "Gmail",
  selected_text: "Send me the report today. I need it.",
  instruction: "Make this sound more polite.",
  transformed_text: "Could you please send me the report today? I would appreciate it.",
  message: null,
  error: null,
  can_replace: true,
};

describe("TransformApp", () => {
  it("renders preview with Result/Original toggle, instruction chip, and Replace/Copy/Try again", () => {
    render(<TransformApp initialSession={previewSession} />);

    expect(screen.getByText("Review transformation")).toBeInTheDocument();
    expect(screen.getByText("Gmail")).toBeInTheDocument();
    expect(screen.getByText(/Make this sound more polite\./i)).toBeInTheDocument();
    expect(
      screen.getByText("Could you please send me the report today? I would appreciate it."),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Original" }));
    expect(screen.getByText("Send me the report today. I need it.")).toBeInTheDocument();

    expect(screen.getByRole("button", { name: "Replace" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
  });

  it("supports manual text fallback and typed instruction input when selection is empty", () => {
    render(
      <TransformApp
        initialSession={{
          ...previewSession,
          phase: "selection_captured",
          selected_text: "",
          instruction: "",
          transformed_text: "",
          can_replace: false,
          message: "No text selected. Paste or type the text below.",
        }}
      />,
    );

    expect(screen.getByText(/No text selected/i)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Replace" })).not.toBeInTheDocument();
    const box = screen.getByPlaceholderText(/Paste or type the text/i);
    fireEvent.change(box, { target: { value: "Added retry logic." } });
    fireEvent.change(screen.getByPlaceholderText(/Type an instruction/i), {
      target: { value: "Rewrite as git commit" },
    });
    expect(screen.getByRole("button", { name: "Apply" })).not.toBeDisabled();
  });

  it("preserves original text and shows waveform during recording", () => {
    render(
      <TransformApp
        initialSession={{
          ...previewSession,
          phase: "recording_instruction",
          transformed_text: "",
        }}
      />,
    );
    expect(screen.getByText("Listening for instruction…")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /microphone input waveform/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Stop" })).toBeInTheDocument();
  });

  it("shows an explicit deletion warning and Delete selection action when AI flags is_deletion", () => {
    render(
      <TransformApp
        initialSession={{
          ...previewSession,
          instruction: "Scratch this whole sentence.",
          transformed_text: "",
          is_deletion: true,
        }}
      />,
    );

    expect(screen.getByText("Confirm deletion")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(/delete your selected text/i);
    expect(screen.getByText("Send me the report today. I need it.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy original" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Delete selection" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Replace" })).not.toBeInTheDocument();
  });
});
