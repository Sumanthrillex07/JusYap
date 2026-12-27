import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { PersonalDictionary } from "../PersonalDictionary";

describe("PersonalDictionary", () => {
  it("shows educational empty state and supports full CRUD, search, duplicate guard, and toggle", () => {
    render(<PersonalDictionary />);

    expect(screen.getByText(/JusYap can learn the words you use every day/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Add Your First Word" }));

    // Empty preferred term validation.
    fireEvent.click(screen.getByRole("button", { name: "Save Entry" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/Preferred term is required/i);

    // Add LangGraph entry with variations & category.
    fireEvent.change(screen.getByLabelText("Preferred term"), { target: { value: "LangGraph" } });
    fireEvent.change(screen.getByLabelText(/Spoken variations/i), {
      target: { value: "lang graph, lang graphs" },
    });
    fireEvent.change(screen.getByLabelText(/Category/i), { target: { value: "Technology" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Entry" }));

    expect(screen.getByText("LangGraph")).toBeInTheDocument();
    expect(screen.getByText("lang graph")).toBeInTheDocument();
    expect(screen.getByText("lang graphs")).toBeInTheDocument();

    // Duplicate preferred term rejected (case-insensitive).
    fireEvent.click(screen.getByRole("button", { name: "Add Entry" }));
    fireEvent.change(screen.getByLabelText("Preferred term"), { target: { value: "langgraph" } });
    fireEvent.click(screen.getByRole("button", { name: "Save Entry" }));
    expect(screen.getByRole("alert")).toHaveTextContent(/already exists/i);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    // Search matches spoken variation.
    fireEvent.change(screen.getByPlaceholderText(/Search preferred terms/i), {
      target: { value: "lang graphs" },
    });
    expect(screen.getByText("LangGraph")).toBeInTheDocument();
    fireEvent.change(screen.getByPlaceholderText(/Search preferred terms/i), {
      target: { value: "zzzz" },
    });
    expect(screen.getByText(/No entries match/i)).toBeInTheDocument();
    fireEvent.change(screen.getByPlaceholderText(/Search preferred terms/i), {
      target: { value: "" },
    });

    // Disable toggle & delete.
    const toggle = screen.getByLabelText("Enable LangGraph");
    expect(toggle).toBeChecked();
    fireEvent.click(toggle);
    expect(toggle).not.toBeChecked();

    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(screen.queryByText("LangGraph")).not.toBeInTheDocument();
  });
});
