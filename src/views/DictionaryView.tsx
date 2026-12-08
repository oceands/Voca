import React, { useMemo, useState } from 'react';
import { ArrowRight, BookOpen, Pencil, Plus, Search, Trash2, X } from 'lucide-react';
import { SectionPanel, ToggleSwitch } from '../components/SettingsPrimitives';
import { useVoca } from '../store/VocaContext';
import type { DictionaryEntry, DictionaryEntryKind } from '../types/voca';

type FilterTab = 'all' | 'word' | 'replacement';

function makeEntryId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return `dict-${crypto.randomUUID()}`;
  }
  return `dict-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export const DictionaryView: React.FC = () => {
  const { settings, updateSettings } = useVoca();
  const entries = settings.dictionary ?? [];

  const [searchQuery, setSearchQuery] = useState('');
  const [filterTab, setFilterTab] = useState<FilterTab>('all');

  const [formOpen, setFormOpen] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [formKind, setFormKind] = useState<DictionaryEntryKind>('word');
  const [wordInput, setWordInput] = useState('');
  const [misspellingInput, setMisspellingInput] = useState('');
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const counts = useMemo(() => {
    let words = 0;
    let replacements = 0;
    for (const item of entries) {
      if (item.kind === 'replacement') replacements += 1;
      else words += 1;
    }
    return { all: entries.length, word: words, replacement: replacements };
  }, [entries]);

  const filteredEntries = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return entries.filter((entry) => {
      if (filterTab !== 'all' && entry.kind !== filterTab) return false;
      if (!q) return true;
      const matchWord = entry.word.toLowerCase().includes(q);
      const matchMisspelling = (entry.misspelling ?? '').toLowerCase().includes(q);
      return matchWord || matchMisspelling;
    });
  }, [entries, filterTab, searchQuery]);

  const openAddForm = (
    kind: DictionaryEntryKind = 'word',
    initialWord = '',
    initialMisspelling = ''
  ) => {
    setEditingId(null);
    setFormKind(kind);
    setWordInput(initialWord);
    setMisspellingInput(initialMisspelling);
    setCaseSensitive(false);
    setFormError(null);
    setFormOpen(true);
  };

  const openEditForm = (entry: DictionaryEntry) => {
    setEditingId(entry.id);
    setFormKind(entry.kind);
    setWordInput(entry.word);
    setMisspellingInput(entry.misspelling ?? '');
    setCaseSensitive(Boolean(entry.caseSensitive));
    setFormError(null);
    setFormOpen(true);
  };

  const closeForm = () => {
    setFormOpen(false);
    setEditingId(null);
    setFormError(null);
  };

  const handleSaveEntry = () => {
    const targetWord = wordInput.trim();
    const heardAs = misspellingInput.trim();

    if (formKind === 'replacement') {
      if (!heardAs) {
        setFormError('Enter the misspelling or phrase Voca tends to hear.');
        return;
      }
      if (!targetWord) {
        setFormError('Enter the correct replacement word or phrase.');
        return;
      }

      const duplicate = entries.some((item) => {
        if (item.id === editingId || item.kind !== 'replacement') return false;
        const existingMis = (item.misspelling ?? '').trim();
        if (!existingMis) return false;
        if (caseSensitive || item.caseSensitive) {
          return existingMis === heardAs;
        }
        return existingMis.toLowerCase() === heardAs.toLowerCase();
      });
      if (duplicate) {
        setFormError(`A correction rule for "${heardAs}" already exists.`);
        return;
      }
    } else {
      if (!targetWord) {
        setFormError('Enter a word or phrase to add to your dictionary.');
        return;
      }
      const duplicate = entries.some(
        (item) =>
          item.id !== editingId &&
          item.kind === 'word' &&
          item.word.trim().toLowerCase() === targetWord.toLowerCase()
      );
      if (duplicate) {
        setFormError(`"${targetWord}" is already in your dictionary.`);
        return;
      }
    }

    const nextEntry: DictionaryEntry =
      formKind === 'replacement'
        ? {
            id: editingId ?? makeEntryId(),
            kind: 'replacement',
            misspelling: heardAs,
            word: targetWord,
            caseSensitive,
          }
        : {
            id: editingId ?? makeEntryId(),
            kind: 'word',
            misspelling: null,
            word: targetWord,
            caseSensitive: false,
          };

    updateSettings((prev) => {
      const current = prev.dictionary ?? [];
      const nextDict = editingId
        ? current.map((item) => (item.id === editingId ? nextEntry : item))
        : [nextEntry, ...current];
      return {
        ...prev,
        general: {
          ...prev.general,
          customWords: [],
        },
        dictionary: nextDict,
      };
    });

    closeForm();
  };

  const handleDeleteEntry = (id: string) => {
    if (editingId === id) {
      closeForm();
    }
    updateSettings((prev) => ({
      ...prev,
      general: {
        ...prev.general,
        customWords: [],
      },
      dictionary: (prev.dictionary ?? []).filter((item) => item.id !== id),
    }));
  };

  const handleFormKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      handleSaveEntry();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      closeForm();
    }
  };

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <div className="flex items-center gap-3">
            <h1
              className="font-display text-4xl leading-tight tracking-[-0.02em]"
              style={{ color: 'var(--voca-text)' }}
            >
              Dictionary
            </h1>
            <span
              className="font-mono-code text-xs px-2.5 py-1 rounded-full"
              style={{
                backgroundColor: 'var(--voca-teal-soft)',
                color: 'var(--voca-teal-text)',
              }}
            >
              {entries.length} {entries.length === 1 ? 'entry' : 'entries'}
            </span>
          </div>
          <p className="text-sm mt-1" style={{ color: 'var(--voca-text-muted)' }}>
            Guide transcription spelling for custom terms and automatically rewrite recurring misspellings.
          </p>
        </div>

        <button
          type="button"
          onClick={() => openAddForm('word')}
          className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl text-xs font-semibold cursor-pointer transition-opacity hover:opacity-90"
          style={{ backgroundColor: 'var(--voca-teal)', color: '#0B0C0F' }}
        >
          <Plus size={15} />
          <span>Add New</span>
        </button>
      </div>

      {/* Add / Edit Inline Card */}
      {formOpen && (
        <SectionPanel
          title={editingId ? 'Edit Dictionary Entry' : 'New Dictionary Entry'}
          description="Choose whether to guide spelling for a custom term or automatically rewrite a consistent misspelling."
          rightSlot={
            <button
              type="button"
              onClick={closeForm}
              aria-label="Close dictionary form"
              className="p-1.5 rounded-lg cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text-muted)',
                border: '1px solid var(--voca-border)',
              }}
            >
              <X size={14} />
            </button>
          }
        >
          <div className="p-5 flex flex-col gap-4" onKeyDown={handleFormKeyDown}>
            {/* Mode Switcher */}
            <div
              className="inline-flex self-start rounded-xl p-1 gap-1"
              style={{ backgroundColor: 'var(--voca-surface-subtle)' }}
            >
              {(
                [
                  { id: 'word', label: 'Add a New Word' },
                  { id: 'replacement', label: 'Correct a Misspelling' },
                ] as const
              ).map((mode) => {
                const active = formKind === mode.id;
                return (
                  <button
                    key={mode.id}
                    type="button"
                    onClick={() => {
                      setFormKind(mode.id);
                      setFormError(null);
                    }}
                    className="px-3.5 py-1.5 rounded-lg text-xs font-medium cursor-pointer transition-colors"
                    style={{
                      backgroundColor: active ? 'var(--voca-surface)' : 'transparent',
                      color: active ? 'var(--voca-text)' : 'var(--voca-text-muted)',
                      border: active
                        ? '1px solid var(--voca-border-strong)'
                        : '1px solid transparent',
                    }}
                  >
                    {mode.label}
                  </button>
                );
              })}
            </div>

            {formKind === 'word' ? (
              <div className="flex flex-col gap-1.5">
                <label className="text-xs font-medium" style={{ color: 'var(--voca-text-muted)' }}>
                  Word or phrase
                </label>
                <input
                  type="text"
                  autoFocus
                  value={wordInput}
                  onChange={(e) => {
                    setWordInput(e.target.value);
                    setFormError(null);
                  }}
                  placeholder="e.g. Silero VAD, Kubernetes, Voca"
                  className="w-full px-3 py-2 rounded-xl text-sm outline-none"
                  style={{
                    backgroundColor: 'var(--voca-surface-subtle)',
                    color: 'var(--voca-text)',
                    border: '1px solid var(--voca-border-strong)',
                  }}
                />
              </div>
            ) : (
              <div className="flex flex-col gap-3">
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                  <div className="flex flex-col gap-1.5">
                    <label
                      className="text-xs font-medium"
                      style={{ color: 'var(--voca-text-muted)' }}
                    >
                      Misspelling / heard as
                    </label>
                    <input
                      type="text"
                      autoFocus
                      value={misspellingInput}
                      onChange={(e) => {
                        setMisspellingInput(e.target.value);
                        setFormError(null);
                      }}
                      placeholder="e.g. voka, inside page"
                      className="w-full px-3 py-2 rounded-xl text-sm outline-none"
                      style={{
                        backgroundColor: 'var(--voca-surface-subtle)',
                        color: 'var(--voca-text)',
                        border: '1px solid var(--voca-border-strong)',
                      }}
                    />
                  </div>

                  <div className="flex flex-col gap-1.5">
                    <label
                      className="text-xs font-medium"
                      style={{ color: 'var(--voca-text-muted)' }}
                    >
                      Correct word
                    </label>
                    <input
                      type="text"
                      value={wordInput}
                      onChange={(e) => {
                        setWordInput(e.target.value);
                        setFormError(null);
                      }}
                      placeholder="e.g. Voca, Insights page"
                      className="w-full px-3 py-2 rounded-xl text-sm outline-none"
                      style={{
                        backgroundColor: 'var(--voca-surface-subtle)',
                        color: 'var(--voca-text)',
                        border: '1px solid var(--voca-border-strong)',
                      }}
                    />
                  </div>
                </div>

                <div className="flex items-center justify-between pt-1">
                  <div>
                    <div className="text-xs font-medium" style={{ color: 'var(--voca-text)' }}>
                      Match exact case
                    </div>
                    <div className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
                      Only rewrite when capitalization matches the misspelling exactly.
                    </div>
                  </div>
                  <ToggleSwitch
                    label="Match exact case"
                    checked={caseSensitive}
                    onChange={setCaseSensitive}
                  />
                </div>
              </div>
            )}

            {formError && (
              <div className="text-xs font-medium" style={{ color: 'var(--voca-rose-text)' }}>
                {formError}
              </div>
            )}

            <div className="flex items-center justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={closeForm}
                className="px-3.5 py-2 rounded-xl text-xs font-medium cursor-pointer"
                style={{
                  backgroundColor: 'var(--voca-surface-subtle)',
                  color: 'var(--voca-text-muted)',
                  border: '1px solid var(--voca-border)',
                }}
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={handleSaveEntry}
                className="px-4 py-2 rounded-xl text-xs font-semibold cursor-pointer"
                style={{ backgroundColor: 'var(--voca-teal)', color: '#0B0C0F' }}
              >
                {editingId ? 'Save Changes' : 'Save Entry'}
              </button>
            </div>
          </div>
        </SectionPanel>
      )}

      {/* Search + Filter Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div
          className="flex-1 min-w-[220px] px-3.5 py-2 rounded-xl flex items-center gap-2.5"
          style={{
            backgroundColor: 'var(--voca-surface)',
            border: '1px solid var(--voca-border)',
          }}
        >
          <Search size={15} style={{ color: 'var(--voca-text-subtle)' }} />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search words or misspellings..."
            className="w-full bg-transparent outline-none text-sm"
            style={{ color: 'var(--voca-text)' }}
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => setSearchQuery('')}
              className="text-xs cursor-pointer"
              style={{ color: 'var(--voca-text-muted)' }}
            >
              Clear
            </button>
          )}
        </div>

        <div
          className="inline-flex rounded-xl p-1 gap-1"
          style={{
            backgroundColor: 'var(--voca-surface)',
            border: '1px solid var(--voca-border)',
          }}
        >
          {(
            [
              { id: 'all', label: `All (${counts.all})` },
              { id: 'word', label: `Words (${counts.word})` },
              { id: 'replacement', label: `Corrections (${counts.replacement})` },
            ] as const
          ).map((tab) => {
            const active = filterTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => setFilterTab(tab.id)}
                className="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer transition-colors"
                style={{
                  backgroundColor: active ? 'var(--voca-surface-subtle)' : 'transparent',
                  color: active ? 'var(--voca-text)' : 'var(--voca-text-muted)',
                  border: active
                    ? '1px solid var(--voca-border-strong)'
                    : '1px solid transparent',
                }}
              >
                {tab.label}
              </button>
            );
          })}
        </div>
      </div>

      {/* Entry List or Onboarding Empty State */}
      {entries.length === 0 ? (
        <div
          className="p-8 rounded-2xl flex flex-col items-center text-center gap-4"
          style={{
            backgroundColor: 'var(--voca-surface)',
            border: '1px solid var(--voca-border)',
          }}
        >
          <div
            className="w-11 h-11 rounded-2xl flex items-center justify-center"
            style={{
              backgroundColor: 'var(--voca-teal-soft)',
              color: 'var(--voca-teal-text)',
            }}
          >
            <BookOpen size={20} />
          </div>
          <div className="max-w-md">
            <h2 className="text-base font-semibold" style={{ color: 'var(--voca-text)' }}>
              Build your personal dictation dictionary
            </h2>
            <p className="text-xs mt-1.5 leading-relaxed" style={{ color: 'var(--voca-text-muted)' }}>
              Add project names, acronyms, and people as Words to guide recognition, or add Misspelling Corrections to rewrite recurring ASR mistakes automatically.
            </p>
          </div>

          <div className="flex flex-wrap items-center justify-center gap-2 pt-1">
            <button
              type="button"
              onClick={() => openAddForm('word', 'Silero VAD')}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-medium cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              <Plus size={12} style={{ color: 'var(--voca-teal-text)' }} />
              <span>Word: Silero VAD</span>
            </button>

            <button
              type="button"
              onClick={() => openAddForm('replacement', 'Voca', 'voka')}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-medium cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              <span>voka</span>
              <ArrowRight size={12} style={{ color: 'var(--voca-teal-text)' }} />
              <span>Voca</span>
            </button>

            <button
              type="button"
              onClick={() => openAddForm('replacement', 'Insights page', 'inside page')}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-medium cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              <span>inside page</span>
              <ArrowRight size={12} style={{ color: 'var(--voca-teal-text)' }} />
              <span>Insights page</span>
            </button>
          </div>

          <button
            type="button"
            onClick={() => openAddForm('word')}
            className="mt-1 inline-flex items-center gap-1.5 px-4 py-2 rounded-xl text-xs font-semibold cursor-pointer"
            style={{ backgroundColor: 'var(--voca-teal)', color: '#0B0C0F' }}
          >
            <Plus size={14} />
            <span>Add New Entry</span>
          </button>
        </div>
      ) : filteredEntries.length === 0 ? (
        <div
          className="p-6 rounded-2xl text-center text-xs"
          style={{
            backgroundColor: 'var(--voca-surface)',
            color: 'var(--voca-text-muted)',
            border: '1px solid var(--voca-border)',
          }}
        >
          No dictionary entries match your current filter.
        </div>
      ) : (
        <SectionPanel title="Saved Entries">
          {filteredEntries.map((entry) => {
            const isReplacement = entry.kind === 'replacement';
            return (
              <div
                key={entry.id}
                className="px-5 py-3.5 flex items-center justify-between gap-4"
              >
                <div className="flex flex-wrap items-center gap-2.5 min-w-0">
                  <span
                    className="font-mono-code text-[11px] font-semibold px-2 py-0.5 rounded-full shrink-0"
                    style={
                      isReplacement
                        ? {
                            backgroundColor: 'var(--voca-teal-soft)',
                            color: 'var(--voca-teal-text)',
                          }
                        : {
                            backgroundColor: 'var(--voca-surface-subtle)',
                            color: 'var(--voca-text-muted)',
                            border: '1px solid var(--voca-border)',
                          }
                    }
                  >
                    {isReplacement ? 'Correction' : 'Word'}
                  </span>

                  {isReplacement ? (
                    <div className="flex flex-wrap items-center gap-2 text-sm min-w-0">
                      <span
                        className="font-mono-code text-xs px-2 py-0.5 rounded-md"
                        style={{
                          backgroundColor: 'var(--voca-surface-subtle)',
                          color: 'var(--voca-text-muted)',
                        }}
                      >
                        {entry.misspelling}
                      </span>
                      <ArrowRight size={13} style={{ color: 'var(--voca-teal-text)' }} />
                      <span className="font-medium" style={{ color: 'var(--voca-text)' }}>
                        {entry.word}
                      </span>
                      {entry.caseSensitive && (
                        <span
                          className="font-mono-code text-[11px] px-1.5 py-0.5 rounded"
                          style={{
                            backgroundColor: 'var(--voca-surface-subtle)',
                            color: 'var(--voca-text-subtle)',
                            border: '1px solid var(--voca-border)',
                          }}
                        >
                          Exact case
                        </span>
                      )}
                    </div>
                  ) : (
                    <span className="text-sm font-medium truncate" style={{ color: 'var(--voca-text)' }}>
                      {entry.word}
                    </span>
                  )}
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  <button
                    type="button"
                    onClick={() => openEditForm(entry)}
                    aria-label={`Edit ${entry.word}`}
                    className="p-1.5 rounded-lg cursor-pointer transition-colors"
                    style={{
                      backgroundColor: 'var(--voca-surface-subtle)',
                      color: 'var(--voca-text-muted)',
                      border: '1px solid var(--voca-border)',
                    }}
                  >
                    <Pencil size={13} />
                  </button>
                  <button
                    type="button"
                    onClick={() => handleDeleteEntry(entry.id)}
                    aria-label={`Delete ${entry.word}`}
                    className="p-1.5 rounded-lg cursor-pointer transition-colors"
                    style={{
                      backgroundColor: 'var(--voca-rose-soft)',
                      color: 'var(--voca-rose-text)',
                    }}
                  >
                    <Trash2 size={13} />
                  </button>
                </div>
              </div>
            );
          })}
        </SectionPanel>
      )}
    </div>
  );
};
