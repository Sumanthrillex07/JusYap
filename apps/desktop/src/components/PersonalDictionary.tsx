import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  desktopApi,
  isTauriRuntime,
  type DictionaryEntry,
  type DictionaryEntryInput,
} from "../lib/tauriBridge";

export const DICTIONARY_CATEGORY_PRESETS = [
  "Names & People",
  "Technology",
  "Programming",
  "Companies",
  "Products",
  "Acronyms",
] as const;

const CUSTOM_OPTION = "__custom__";

function parseVariations(raw: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const part of raw.split(/[\n,]+/)) {
    const trimmed = part.trim();
    if (!trimmed) continue;
    const key = trimmed.toLowerCase();
    if (!seen.has(key)) {
      seen.add(key);
      out.push(trimmed);
    }
  }
  return out;
}

export function PersonalDictionary() {
  const inTauri = isTauriRuntime();
  const [entries, setEntries] = useState<DictionaryEntry[]>([]);
  const [search, setSearch] = useState("");
  const [categoryFilter, setCategoryFilter] = useState("");
  const [editingId, setEditingId] = useState<number | null>(null);
  const [showForm, setShowForm] = useState(false);

  const [preferredTerm, setPreferredTerm] = useState("");
  const [variationsText, setVariationsText] = useState("");
  const [categoryChoice, setCategoryChoice] = useState("");
  const [customCategory, setCustomCategory] = useState("");
  const [notes, setNotes] = useState("");
  const [enabled, setEnabled] = useState(true);

  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const nextLocalIdRef = useRef(1);

  const loadEntries = useCallback(async () => {
    if (!inTauri) return;
    try {
      setEntries(await desktopApi.listDictionaryEntries());
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  }, [inTauri]);

  useEffect(() => {
    void loadEntries();
  }, [loadEntries]);

  const allCategories = useMemo(() => {
    const set = new Set<string>(DICTIONARY_CATEGORY_PRESETS);
    for (const e of entries) {
      if (e.category) set.add(e.category);
    }
    return Array.from(set);
  }, [entries]);

  const filteredEntries = useMemo(() => {
    const q = search.trim().toLowerCase();
    return entries.filter((entry) => {
      if (categoryFilter && (entry.category ?? "") !== categoryFilter) {
        return false;
      }
      if (!q) return true;
      return (
        entry.preferred_term.toLowerCase().includes(q) ||
        entry.spoken_variations.some((v) => v.toLowerCase().includes(q)) ||
        (entry.notes ?? "").toLowerCase().includes(q)
      );
    });
  }, [entries, search, categoryFilter]);

  const activeCount = useMemo(
    () => entries.filter((e) => e.enabled).length,
    [entries],
  );

  const previewVariations = useMemo(
    () => parseVariations(variationsText),
    [variationsText],
  );

  const resetForm = () => {
    setEditingId(null);
    setPreferredTerm("");
    setVariationsText("");
    setCategoryChoice("");
    setCustomCategory("");
    setNotes("");
    setEnabled(true);
    setErrorMessage(null);
  };

  const openNewForm = () => {
    resetForm();
    setStatusMessage(null);
    setShowForm(true);
  };

  const openEditForm = (entry: DictionaryEntry) => {
    setEditingId(entry.id);
    setPreferredTerm(entry.preferred_term);
    setVariationsText(entry.spoken_variations.join(", "));
    if (!entry.category) {
      setCategoryChoice("");
      setCustomCategory("");
    } else if ((DICTIONARY_CATEGORY_PRESETS as readonly string[]).includes(entry.category)) {
      setCategoryChoice(entry.category);
      setCustomCategory("");
    } else {
      setCategoryChoice(CUSTOM_OPTION);
      setCustomCategory(entry.category);
    }
    setNotes(entry.notes ?? "");
    setEnabled(entry.enabled);
    setErrorMessage(null);
    setStatusMessage(null);
    setShowForm(true);
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMessage(null);
    setStatusMessage(null);

    const trimmedTerm = preferredTerm.trim();
    if (!trimmedTerm) {
      setErrorMessage("Preferred term is required.");
      return;
    }

    const resolvedCategory =
      categoryChoice === CUSTOM_OPTION
        ? customCategory.trim() || null
        : categoryChoice || null;

    const payload: DictionaryEntryInput = {
      preferred_term: trimmedTerm,
      spoken_variations: parseVariations(variationsText),
      category: resolvedCategory,
      notes: notes.trim() || null,
      enabled,
    };

    if (!inTauri) {
      const duplicate = entries.some(
        (item) =>
          item.id !== editingId &&
          item.preferred_term.toLowerCase() === trimmedTerm.toLowerCase(),
      );
      if (duplicate) {
        setErrorMessage(`An entry for '${trimmedTerm}' already exists.`);
        return;
      }
      const now = Date.now();
      if (editingId !== null) {
        setEntries((prev) =>
          prev.map((item) =>
            item.id === editingId
              ? { ...item, ...payload, updated_at_ms: now }
              : item,
          ),
        );
        setStatusMessage(`Updated '${trimmedTerm}'.`);
      } else {
        setEntries((prev) => [
          {
            id: nextLocalIdRef.current++,
            ...payload,
            created_at_ms: now,
            updated_at_ms: now,
          },
          ...prev,
        ]);
        setStatusMessage(`Saved '${trimmedTerm}'.`);
      }
      resetForm();
      setShowForm(false);
      return;
    }

    try {
      if (editingId !== null) {
        await desktopApi.updateDictionaryEntry(editingId, payload);
        setStatusMessage(`Updated '${trimmedTerm}'.`);
      } else {
        await desktopApi.addDictionaryEntry(payload);
        setStatusMessage(`Saved '${trimmedTerm}' — ready for your next dictation.`);
      }
      await loadEntries();
      resetForm();
      setShowForm(false);
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleToggle = async (entry: DictionaryEntry) => {
    setErrorMessage(null);
    const nextEnabled = !entry.enabled;
    if (!inTauri) {
      setEntries((prev) =>
        prev.map((item) =>
          item.id === entry.id
            ? { ...item, enabled: nextEnabled, updated_at_ms: Date.now() }
            : item,
        ),
      );
      return;
    }
    try {
      await desktopApi.setDictionaryEntryEnabled(entry.id, nextEnabled);
      await loadEntries();
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDelete = async (entry: DictionaryEntry) => {
    setErrorMessage(null);
    setStatusMessage(null);
    if (!inTauri) {
      setEntries((prev) => prev.filter((item) => item.id !== entry.id));
      setStatusMessage(`Deleted '${entry.preferred_term}'.`);
      return;
    }
    try {
      await desktopApi.deleteDictionaryEntry(entry.id);
      if (editingId === entry.id) {
        resetForm();
        setShowForm(false);
      }
      await loadEntries();
      setStatusMessage(`Deleted '${entry.preferred_term}'.`);
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleExport = async () => {
    setErrorMessage(null);
    setStatusMessage(null);
    try {
      const json = inTauri
        ? await desktopApi.exportDictionaryEntries()
        : JSON.stringify(
            entries.map((e) => ({
              preferred_term: e.preferred_term,
              spoken_variations: e.spoken_variations,
              category: e.category,
              notes: e.notes,
              enabled: e.enabled,
            })),
            null,
            2,
          );
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "jusyap-dictionary.json";
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
      setStatusMessage("Exported dictionary to jusyap-dictionary.json.");
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleImportFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    setErrorMessage(null);
    setStatusMessage(null);
    try {
      const text = await file.text();
      const parsed: unknown = JSON.parse(text);
      if (!Array.isArray(parsed)) {
        setErrorMessage("Import file must contain a JSON array of dictionary entries.");
        return;
      }
      const normalized: DictionaryEntryInput[] = parsed.map((raw) => {
        const obj = (raw ?? {}) as Record<string, unknown>;
        return {
          preferred_term: String(obj.preferred_term ?? ""),
          spoken_variations: Array.isArray(obj.spoken_variations)
            ? obj.spoken_variations.map((v) => String(v))
            : [],
          category: typeof obj.category === "string" ? obj.category : null,
          notes: typeof obj.notes === "string" ? obj.notes : null,
          enabled: typeof obj.enabled === "boolean" ? obj.enabled : true,
        };
      });

      if (!inTauri) {
        let imported = 0;
        let skipped = 0;
        const existing = new Set(entries.map((item) => item.preferred_term.toLowerCase()));
        const additions: DictionaryEntry[] = [];
        const now = Date.now();
        for (const item of normalized) {
          const term = item.preferred_term.trim();
          if (!term) continue;
          if (existing.has(term.toLowerCase())) {
            skipped += 1;
            continue;
          }
          existing.add(term.toLowerCase());
          additions.push({
            id: nextLocalIdRef.current++,
            ...item,
            preferred_term: term,
            created_at_ms: now,
            updated_at_ms: now,
          });
          imported += 1;
        }
        setEntries((prev) => [...additions, ...prev]);
        setStatusMessage(`Imported ${imported} entries (${skipped} duplicates skipped).`);
        return;
      }

      const result = await desktopApi.importDictionaryEntries(normalized);
      await loadEntries();
      const errSuffix =
        result.errors.length > 0 ? ` · ${result.errors.length} invalid` : "";
      setStatusMessage(
        `Imported ${result.imported} entries (${result.skipped} skipped${errSuffix}).`,
      );
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : "Could not parse import JSON file.");
    }
  };

  return (
    <div className="space-y-5">
      <section className="jy-card p-5 space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold">Personal Dictionary</h2>
            <p className="text-xs text-[var(--jy-text-secondary)]">
              Teach JusYap the words, names, and terminology you use.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <input
              ref={fileInputRef}
              type="file"
              accept="application/json,.json"
              onChange={(e) => void handleImportFile(e)}
              className="hidden"
              aria-label="Import dictionary JSON file"
            />
            <button
              type="button"
              onClick={() => fileInputRef.current?.click()}
              className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--jy-secondary)]/55 cursor-pointer"
            >
              Import
            </button>
            <button
              type="button"
              disabled={entries.length === 0}
              onClick={() => void handleExport()}
              className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--jy-secondary)]/55 disabled:opacity-45 cursor-pointer"
            >
              Export
            </button>
            <button
              type="button"
              onClick={openNewForm}
              className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3.5 py-1.5 text-xs font-medium hover:opacity-90 cursor-pointer"
            >
              Add Entry
            </button>
          </div>
        </div>

        <dl className="grid grid-cols-2 gap-3 text-xs sm:max-w-xs">
          <div className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-3 py-2">
            <dt className="text-[var(--jy-text-muted)]">Total entries</dt>
            <dd className="text-sm font-semibold mt-0.5">{entries.length}</dd>
          </div>
          <div className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-3 py-2">
            <dt className="text-[var(--jy-text-muted)]">Active</dt>
            <dd className="text-sm font-semibold mt-0.5">{activeCount}</dd>
          </div>
        </dl>

        <p className="text-[11px] text-[var(--jy-text-muted)]">
          Stored locally on your device. Relevant enabled entries may be included in requests to your
          chosen cloud transcription or AI enhancement provider.
        </p>

        {statusMessage ? (
          <p className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-success)]/35 bg-[var(--jy-status-success)]/10 px-3 py-2 text-xs text-[var(--jy-status-success)]">
            {statusMessage}
          </p>
        ) : null}

        {errorMessage ? (
          <p
            role="alert"
            className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/35 bg-[var(--jy-status-error)]/10 px-3 py-2 text-xs text-[var(--jy-status-error)]"
          >
            {errorMessage}
          </p>
        ) : null}

        {showForm ? (
          <form
            onSubmit={(e) => void handleSave(e)}
            className="rounded-[var(--jy-radius-md)] border border-[var(--jy-border)] bg-[var(--jy-bg)]/70 p-4 space-y-3 text-xs"
          >
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-semibold">
                {editingId !== null ? "Edit dictionary entry" : "Add dictionary entry"}
              </h3>
              <button
                type="button"
                onClick={() => {
                  resetForm();
                  setShowForm(false);
                }}
                className="text-[11px] text-[var(--jy-text-muted)] hover:text-[var(--jy-text-primary)] cursor-pointer"
              >
                Cancel
              </button>
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <label className="block space-y-1">
                <span className="font-medium text-[var(--jy-text-secondary)]">
                  Preferred term
                </span>
                <input
                  type="text"
                  value={preferredTerm}
                  onChange={(e) => setPreferredTerm(e.target.value)}
                  placeholder="e.g. LangGraph"
                  className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-surface)] px-3 py-2 text-xs"
                />
              </label>

              <label className="block space-y-1">
                <span className="font-medium text-[var(--jy-text-secondary)]">
                  Category (optional)
                </span>
                <select
                  value={categoryChoice}
                  onChange={(e) => setCategoryChoice(e.target.value)}
                  className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-surface)] px-3 py-2 text-xs"
                >
                  <option value="">No category</option>
                  {DICTIONARY_CATEGORY_PRESETS.map((cat) => (
                    <option key={cat} value={cat}>
                      {cat}
                    </option>
                  ))}
                  <option value={CUSTOM_OPTION}>Custom…</option>
                </select>
              </label>
            </div>

            {categoryChoice === CUSTOM_OPTION ? (
              <label className="block space-y-1">
                <span className="font-medium text-[var(--jy-text-secondary)]">
                  Custom category name
                </span>
                <input
                  type="text"
                  value={customCategory}
                  onChange={(e) => setCustomCategory(e.target.value)}
                  placeholder="e.g. Internal Projects"
                  className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-surface)] px-3 py-2 text-xs"
                />
              </label>
            ) : null}

            <label className="block space-y-1">
              <span className="font-medium text-[var(--jy-text-secondary)]">
                Spoken variations (comma-separated)
              </span>
              <input
                type="text"
                value={variationsText}
                onChange={(e) => setVariationsText(e.target.value)}
                placeholder="e.g. lang graph, lang graphs, lang graph framework"
                className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-surface)] px-3 py-2 text-xs"
              />
              {previewVariations.length > 0 ? (
                <div className="flex flex-wrap gap-1.5 pt-1">
                  {previewVariations.map((v) => (
                    <span
                      key={v}
                      className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border-subtle)] bg-[var(--jy-surface)] px-2 py-0.5 text-[11px] text-[var(--jy-text-secondary)]"
                    >
                      {v}
                    </span>
                  ))}
                </div>
              ) : null}
            </label>

            <label className="block space-y-1">
              <span className="font-medium text-[var(--jy-text-secondary)]">
                Notes (optional)
              </span>
              <input
                type="text"
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
                placeholder="Short context hint for AI enhancement"
                className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-surface)] px-3 py-2 text-xs"
              />
            </label>

            <div className="flex items-center justify-between pt-1">
              <label className="inline-flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={enabled}
                  onChange={(e) => setEnabled(e.target.checked)}
                  className="h-4 w-4 accent-[var(--jy-accent-dark)]"
                />
                <span className="text-xs text-[var(--jy-text-secondary)]">
                  Enabled for transcription & enhancement
                </span>
              </label>

              <button
                type="submit"
                className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-4 py-1.5 text-xs font-medium hover:opacity-90 cursor-pointer"
              >
                {editingId !== null ? "Update Entry" : "Save Entry"}
              </button>
            </div>
          </form>
        ) : null}

        {entries.length > 0 ? (
          <div className="space-y-3 pt-1">
            <div className="flex flex-wrap gap-2">
              <input
                type="search"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search preferred terms or spoken variations…"
                className="flex-1 min-w-[200px] rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-1.5 text-xs"
              />
              <select
                aria-label="Filter dictionary by category"
                value={categoryFilter}
                onChange={(e) => setCategoryFilter(e.target.value)}
                className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-1.5 text-xs"
              >
                <option value="">All categories</option>
                {allCategories.map((cat) => (
                  <option key={cat} value={cat}>
                    {cat}
                  </option>
                ))}
              </select>
            </div>

            {filteredEntries.length > 0 ? (
              <ul className="divide-y divide-[var(--jy-border-subtle)]">
                {filteredEntries.map((entry) => (
                  <li key={entry.id} className="py-3 flex items-start justify-between gap-4">
                    <div className="min-w-0 space-y-1.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <span
                          className={`text-xs font-semibold ${
                            entry.enabled
                              ? "text-[var(--jy-text-primary)]"
                              : "text-[var(--jy-text-muted)] line-through"
                          }`}
                        >
                          {entry.preferred_term}
                        </span>
                        {entry.category ? (
                          <span className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-accent-soft)] border border-[var(--jy-border)] px-2 py-0.5 text-[10px] font-medium text-[var(--jy-accent-dark)]">
                            {entry.category}
                          </span>
                        ) : null}
                      </div>

                      {entry.spoken_variations.length > 0 ? (
                        <div className="flex flex-wrap gap-1.5">
                          {entry.spoken_variations.map((v) => (
                            <span
                              key={v}
                              className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-2 py-0.5 text-[11px] text-[var(--jy-text-secondary)]"
                            >
                              {v}
                            </span>
                          ))}
                        </div>
                      ) : null}

                      {entry.notes ? (
                        <p className="text-[11px] text-[var(--jy-text-muted)]">{entry.notes}</p>
                      ) : null}

                      <p className="text-[10px] text-[var(--jy-text-muted)]">
                        Updated {new Date(entry.updated_at_ms).toLocaleDateString()}
                      </p>
                    </div>

                    <div className="flex items-center gap-3 shrink-0 text-[11px]">
                      <label className="inline-flex items-center gap-1.5 cursor-pointer">
                        <input
                          type="checkbox"
                          checked={entry.enabled}
                          aria-label={`Enable ${entry.preferred_term}`}
                          onChange={() => void handleToggle(entry)}
                          className="h-3.5 w-3.5 accent-[var(--jy-accent-dark)]"
                        />
                        <span className="text-[var(--jy-text-secondary)]">
                          {entry.enabled ? "On" : "Off"}
                        </span>
                      </label>
                      <button
                        type="button"
                        onClick={() => openEditForm(entry)}
                        className="text-[var(--jy-text-secondary)] hover:underline cursor-pointer"
                      >
                        Edit
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleDelete(entry)}
                        className="text-[var(--jy-status-error)] hover:underline cursor-pointer"
                      >
                        Delete
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-xs text-[var(--jy-text-muted)] py-2">
                No entries match your search or category filter.
              </p>
            )}
          </div>
        ) : !showForm ? (
          <div className="rounded-[var(--jy-radius-md)] border border-dashed border-[var(--jy-border)] bg-[var(--jy-bg)]/50 px-5 py-7 text-center space-y-2.5">
            <p className="text-sm font-medium text-[var(--jy-text-primary)]">
              JusYap can learn the words you use every day.
            </p>
            <p className="text-xs text-[var(--jy-text-secondary)] max-w-md mx-auto">
              Add names, technical terms, acronyms, and phrases — for example{" "}
              <span className="font-code">lang graph → LangGraph</span> or{" "}
              <span className="font-code">pg vector → pgvector</span> — so they appear correctly
              when you speak.
            </p>
            <div className="pt-1">
              <button
                type="button"
                onClick={openNewForm}
                className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-4 py-1.5 text-xs font-medium hover:opacity-90 cursor-pointer"
              >
                Add Your First Word
              </button>
            </div>
          </div>
        ) : null}
      </section>
    </div>
  );
}
