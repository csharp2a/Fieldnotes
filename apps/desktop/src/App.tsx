import { Fragment, useCallback, useEffect, useMemo, useRef, useState, type FormEvent as ReactFormEvent, type KeyboardEvent as ReactKeyboardEvent, type ReactNode } from "react";
import { classifyExternalNoteChange } from "./external-note-sync.mjs";
import { nextSearchFocusIndex } from "./search-navigation.mjs";
import { isSearchNoResults, isSearchApiError } from "./search-state.mjs";
import { runStartupRefreshOnce } from "./startup-refresh.mjs";
import { loadSavedSearches, makeSavedSearch, removeSavedSearch, savedSearchesStorageKey, upsertSavedSearch, type SavedSearch } from "./saved-searches.mjs";
import { buildNewNotePath, shouldRefreshActiveNote } from "./new-note.mjs";
import { readPalettePreference, readThemePreference, resolveTheme, type PalettePreference, type ThemePreference } from "./theme-preference.mjs";
import { applyAppearancePalette } from "./appearance-palette.mjs";
import { mermaidConfig } from "./mermaid-config.mjs";
import { clampEditorSplit, readEditorSplit } from "./editor-preferences.mjs";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { join } from "@tauri-apps/api/path";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

type NoteRef = { path: string };
type Note = { path: string; content: string; isNew?: boolean };
type SearchHit = { path: string; title: string; snippet: string };
type Library = { open: boolean; root: string | null };
type OcrSetting = { enabled: boolean; available: boolean };
type FolderNode = { path: string; name: string; folders: FolderNode[]; notes: NoteRef[] };

function buildFolderTree(notes: NoteRef[]): FolderNode {
  const root: FolderNode = { path: "", name: "", folders: [], notes: [] };
  for (const note of notes) {
    const parts = note.path.split("/").filter(Boolean);
    let parent = root;
    for (const name of parts.slice(0, -1)) {
      const path = parent.path ? `${parent.path}/${name}` : name;
      let folder = parent.folders.find((item) => item.path === path);
      if (!folder) {
        folder = { path, name, folders: [], notes: [] };
        parent.folders.push(folder);
      }
      parent = folder;
    }
    parent.notes.push(note);
  }
  const sort = (folder: FolderNode) => {
    folder.folders.sort((a, b) => a.name.localeCompare(b.name));
    folder.notes.sort((a, b) => a.path.localeCompare(b.path));
    folder.folders.forEach(sort);
  };
  sort(root);
  return root;
}

function countNotes(folder: FolderNode): number {
  return folder.notes.length + folder.folders.reduce((total, child) => total + countNotes(child), 0);
}

function NoteRow({ note, activePath, depth = 0, onOpen }: { note: NoteRef; activePath: string | undefined; depth?: number; onOpen: (path: string) => void }) {
  const name = note.path.split("/").pop()?.replace(/\.md$/i, "");
  const parent = note.path.includes("/") ? note.path.split("/").slice(0, -1).join(" / ") : "Markdown note";
  return <button className={`note-row tree-note ${activePath === note.path ? "active" : ""}`} style={{ paddingLeft: 11 + depth * 14 }} onClick={() => onOpen(note.path)}>
    <span className="note-icon">▤</span><span className="note-row-copy"><strong>{name}</strong><small>{parent}</small></span>
  </button>;
}

function HighlightedSnippet({ snippet }: { snippet: string }) {
  const parts: ReactNode[] = [];
  const marker = /<mark>([\s\S]*?)<\/mark>/g;
  let offset = 0;
  for (const match of snippet.matchAll(marker)) {
    const index = match.index ?? 0;
    if (index > offset) parts.push(snippet.slice(offset, index));
    parts.push(<mark key={index}>{match[1]}</mark>);
    offset = index + match[0].length;
  }
  if (offset < snippet.length) parts.push(snippet.slice(offset));
  return <span className="search-snippet">{parts}</span>;
}

function SearchResultRow({ hit, activePath, index, buttonRef, onKeyDown, onOpen }: { hit: SearchHit; activePath: string | undefined; index: number; buttonRef: (node: HTMLButtonElement | null) => void; onKeyDown: (event: ReactKeyboardEvent<HTMLButtonElement>, index: number) => void; onOpen: (hit: SearchHit) => void }) {
  return <button ref={buttonRef} className={`search-result ${activePath === hit.path ? "active" : ""}`} onKeyDown={(event) => onKeyDown(event, index)} onClick={() => onOpen(hit)}>
    <span className="search-result-title">{hit.title}</span>
    <small className="search-result-path">{hit.path}</small>
    <HighlightedSnippet snippet={hit.snippet} />
  </button>;
}

function FolderBranch({ folder, depth, expanded, activePath, toggle, onOpen }: { folder: FolderNode; depth: number; expanded: Set<string>; activePath: string | undefined; toggle: (path: string) => void; onOpen: (path: string) => void }) {
  const isExpanded = expanded.has(folder.path);
  return <div className="folder-branch">
    <button className="folder-row" style={{ paddingLeft: 10 + depth * 14 }} aria-expanded={isExpanded} onClick={() => toggle(folder.path)}>
      <span className="folder-caret">{isExpanded ? "▾" : "▸"}</span><span className="folder-icon">▰</span><span className="folder-name">{folder.name}</span><small className="folder-count">{countNotes(folder)}</small>
    </button>
    {isExpanded && <div className="folder-children">
      {folder.folders.map((child) => <FolderBranch key={child.path} folder={child} depth={depth + 1} expanded={expanded} activePath={activePath} toggle={toggle} onOpen={onOpen} />)}
      {folder.notes.map((note) => <NoteRow key={note.path} note={note} activePath={activePath} depth={depth + 1} onOpen={onOpen} />)}
    </div>}
  </div>;
}

class ApiRequestError extends Error {
  constructor(message: string, readonly conflictFile?: string) {
    super(message);
    this.name = "ApiRequestError";
  }
}

const api = async <T,>(url: string, init?: RequestInit): Promise<T> => {
  const response = await fetch(`${window.__NOTES_API__}${url}`, {
    ...init,
    headers: { "Content-Type": "application/json", ...init?.headers },
  });
  if (!response.ok) {
    const body = await response.json().catch(() => ({}));
    const conflict = body.conflict_file ? ` Preserved as ${body.conflict_file}.` : "";
    throw new ApiRequestError(
      `${body.error ?? `Request failed (${response.status})`}${conflict}`,
      typeof body.conflict_file === "string" ? body.conflict_file : undefined,
    );
  }
  if (response.status === 204) return undefined as T;
  return response.json() as Promise<T>;
};

function withoutYamlFrontmatter(markdown: string): string {
  return markdown.replace(/^---[ \t]*\r?\n[\s\S]*?\r?\n---[ \t]*(?:\r?\n|$)/, "");
}

declare global {
  interface Window { __NOTES_API__: string }
}

function Mermaid({ source, theme }: { source: string; theme: "light" | "dark" }) {
  const host = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let cancelled = false;
    import("mermaid").then(({ default: mermaid }) => {
      mermaid.initialize(mermaidConfig(theme));
      return mermaid.render(`diagram-${crypto.randomUUID()}`, source);
    }).then(({ svg }) => {
      if (host.current && !cancelled) host.current.innerHTML = svg;
    }).catch(() => {
      if (host.current && !cancelled) host.current.textContent = "Could not render this Mermaid diagram.";
    });
    return () => { cancelled = true; };
  }, [source, theme]);
  return <div className="mermaid-preview" ref={host} />;
}

function readRecents(root: string | null): string[] {
  if (!root) return [];
  try { return JSON.parse(localStorage.getItem(`recent-notes:${root}`) ?? "[]") as string[]; }
  catch { return []; }
}

type HomeViewProps = {
  notes: NoteRef[];
  recentNotes: NoteRef[];
  dashboardNotes: NoteRef[];
  libraryRoot: string | null;
  onNewNote: () => void;
  onOpenLibrary: () => void;
  onOpenNote: (path: string) => void;
  onSearch: () => void;
};

function HomeView({ notes, recentNotes, dashboardNotes, libraryRoot, onNewNote, onOpenLibrary, onOpenNote, onSearch }: HomeViewProps) {
  const featured = recentNotes[0] ?? notes[0];
  const libraryName = libraryRoot?.split(/[\\/]/).filter(Boolean).pop() ?? "Your library";
  const titleOf = (path: string) => path.split(/[\\/]/).pop()?.replace(/\.md$/i, "") ?? path;
  const featuredTitle = featured ? titleOf(featured.path) : "";
  const folderOf = (path: string) => {
    const parts = path.split(/[\\/]/);
    return parts.length > 1 ? parts.slice(0, -1).join(" / ") : "Library root";
  };
  const visibleNotes = dashboardNotes.slice(0, 4);

  return <section className="home-view landing-view">
    <header className="landing-heading">
      <div>
        <span className="eyebrow">YOUR LIBRARY</span>
        <h2>Good to have you back.</h2>
        <p>Your notes are right where you left them.</p>
      </div>
      <div className="landing-actions">
        <button className="landing-search-button" onClick={onSearch}>Search notes <kbd>Ctrl K</kbd></button>
        <button className="primary-button" onClick={onNewNote}>＋ New note</button>
      </div>
    </header>

    <section className="landing-hero" aria-label="Library overview">
      <div className="landing-hero-copy">
        <span className="landing-eyebrow"><span className="landing-live-dot" /> LOCAL LIBRARY</span>
        <h3>{recentNotes.length ? "Pick up where you left off." : notes.length ? "A few notes to get started." : "A clean page awaits."}</h3>
        <p>{recentNotes.length ? `Continue with ${featuredTitle} or choose another note below.` : notes.length ? "Here are the notes in your library. Open one to build your recent list." : "Create your first note. It will be saved as a plain Markdown file in this library."}</p>
        <button className="landing-continue" onClick={() => featured ? onOpenNote(featured.path) : onNewNote()}>
          {recentNotes.length ? `Continue: ${featuredTitle}` : featured ? `Open: ${titleOf(featured.path)}` : "Create your first note"}<span aria-hidden="true">↗</span>
        </button>
      </div>
      <div className="landing-library-panel">
        <div className="landing-dial" aria-hidden="true"><span>{notes.length.toString().padStart(2, "0")}</span></div>
        <div className="landing-library-meta">
          <span className="landing-eyebrow">NOTES IN LIBRARY</span>
          <strong>{notes.length} <small>{notes.length === 1 ? "note" : "notes"}</small></strong>
          <span className="landing-library-name" title={libraryRoot ?? undefined}>{libraryName}</span>
        </div>
        <button className="landing-library-change" onClick={onOpenLibrary}>Choose another folder <span aria-hidden="true">↗</span></button>
      </div>
    </section>

    <div className="landing-section-heading">
      <div><h3>{recentNotes.length ? "Recently opened" : "Your notes"}</h3><p>{recentNotes.length ? "The notes you’ve been working in." : "Open a note to start building your recent list."}</p></div>
      <span>{visibleNotes.length} shown</span>
    </div>
    {visibleNotes.length ? <div className="landing-note-list">
      {visibleNotes.map((note, index) => <button className="landing-note" key={note.path} onClick={() => onOpenNote(note.path)}>
        <span className="landing-note-index">{String(index + 1).padStart(2, "0")}</span>
        <span className="landing-note-copy"><strong>{titleOf(note.path)}</strong><small>{folderOf(note.path)}</small></span>
        <span className="landing-note-open">Open <i aria-hidden="true">↗</i></span>
      </button>)}
    </div> : <div className="landing-empty"><span aria-hidden="true">✳</span><div><strong>This library is empty—for now.</strong><p>Your first note will be an ordinary Markdown file you can open anywhere.</p></div><button className="landing-continue" onClick={onNewNote}>Create a note <span aria-hidden="true">↗</span></button></div>}
  </section>;
}

function SettingsView({ theme, onThemeChange, palette, onPaletteChange, libraryRoot, savedSearchCount, onOpenLibrary, ocrEnabled, ocrAvailable, ocrBusy, onOcrChange }: { theme: ThemePreference; onThemeChange: (theme: ThemePreference) => void; palette: PalettePreference; onPaletteChange: (palette: PalettePreference) => void; libraryRoot: string | null; savedSearchCount: number; onOpenLibrary: () => void; ocrEnabled: boolean; ocrAvailable: boolean; ocrBusy: boolean; onOcrChange: (enabled: boolean) => void }) {
  return <section className="settings-view">
    <header className="settings-heading"><span className="eyebrow">PREFERENCES</span><h2>Settings</h2><p>Review what the app currently uses and adjust the available preferences.</p></header>
    <section className="settings-group" aria-labelledby="settings-appearance-title">
      <div><h3 id="settings-appearance-title">Appearance</h3><p>Choose how Fieldnotes looks on this device.</p></div>
      <div className="settings-appearance-controls">
        <label className="settings-control"><span>Theme</span><select aria-label="Appearance theme" value={theme} onChange={(event) => onThemeChange(event.target.value as ThemePreference)}><option value="system">Use system setting</option><option value="light">Light</option><option value="dark">Dark</option></select></label>
        <label className="settings-control"><span>Color palette</span><select aria-label="Color palette" value={palette} onChange={(event) => onPaletteChange(event.target.value as PalettePreference)}><option value="fieldnotes">Fieldnotes</option><option value="forest">Forest</option><option value="signal">Signal</option><option value="violet">Violet</option></select></label>
      </div>
    </section>
    <section className="settings-group" aria-labelledby="settings-library-title">
      <div><h3 id="settings-library-title">Library</h3><p>Notes are ordinary Markdown files in the selected folder.</p></div>
      <div className="settings-value"><code title={libraryRoot ?? undefined}>{libraryRoot ?? "No library selected"}</code><button className="settings-action" onClick={onOpenLibrary}>Change library</button></div>
    </section>
    <section className="settings-group" aria-labelledby="settings-search-title">
      <div><h3 id="settings-search-title">Search</h3><p>Saved searches are stored on this device and scoped to the active library.</p></div>
      <div className="settings-value"><strong>{savedSearchCount}</strong><span>saved {savedSearchCount === 1 ? "search" : "searches"}</span></div>
    </section>
    <section className="settings-group" aria-labelledby="settings-ocr-title">
      <div><h3 id="settings-ocr-title">Attachment text extraction</h3><p>Extract searchable text from PDFs and images. Scanned pages use OCR and can take significant time; extracted text is cached locally.</p></div>
      <label className="settings-control"><span>Enable OCR and attachment indexing</span><input aria-label="Enable OCR and attachment indexing" type="checkbox" checked={ocrEnabled} disabled={!ocrAvailable || ocrBusy} onChange={(event) => onOcrChange(event.target.checked)} /></label>
      {!ocrAvailable && <p className="settings-note">OCR resources are unavailable in this installation. Markdown search remains available.</p>}
    </section>
    <p className="settings-note">Theme, library location, and attachment text extraction are configurable now. Additional preferences will appear here as they are added.</p>
  </section>;
}

function App() {
  const [library, setLibrary] = useState<Library>({ open: false, root: null });
  const [notes, setNotes] = useState<NoteRef[]>([]);
  const [active, setActive] = useState<Note | null>(null);
  const [draft, setDraft] = useState("");
  const [query, setQuery] = useState("");
  const [folderFilter, setFolderFilter] = useState("");
  const [tagFilter, setTagFilter] = useState("");
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [searchError, setSearchError] = useState("");
  const [savedSearches, setSavedSearches] = useState<SavedSearch[]>([]);
  const [selectedSavedSearchId, setSelectedSavedSearchId] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [loadingLibrary, setLoadingLibrary] = useState(true);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [themePreference, setThemePreference] = useState(() => readThemePreference(window.localStorage));
  const [resolvedTheme, setResolvedTheme] = useState<"light" | "dark">(() => resolveTheme(readThemePreference(window.localStorage), window.matchMedia("(prefers-color-scheme: dark)").matches));
  const [palettePreference, setPalettePreference] = useState(() => readPalettePreference(window.localStorage));
  const [editorSplit, setEditorSplit] = useState(() => readEditorSplit(window.localStorage));
  const [previewFullscreen, setPreviewFullscreen] = useState(false);
  const [ocrEnabled, setOcrEnabled] = useState(() => window.localStorage.getItem("fieldnotes-ocr-enabled") === "true");
  const [ocrAvailable, setOcrAvailable] = useState(true);
  const [ocrBusy, setOcrBusy] = useState(false);
  const [newNoteDialogOpen, setNewNoteDialogOpen] = useState(false);
  const [newNoteName, setNewNoteName] = useState("Untitled");
  const [newNoteFolder, setNewNoteFolder] = useState("");
  const [newNoteError, setNewNoteError] = useState("");
  const [recentPaths, setRecentPaths] = useState<string[]>([]);
  const [expandedFolders, setExpandedFolders] = useState<Set<string>>(() => new Set());
  const [preview, setPreview] = useState(true);
  const dirty = active !== null && draft !== active.content;
  const activeRef = useRef(active);
  const draftRef = useRef(draft);
  const queryRef = useRef(query);
  const folderFilterRef = useRef(folderFilter);
  const tagFilterRef = useRef(tagFilter);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const editorLayoutRef = useRef<HTMLElement>(null);
  const searchResultRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const startupRefreshRef = useRef<Promise<void> | null>(null);

  useEffect(() => { activeRef.current = active; }, [active]);
  useEffect(() => { draftRef.current = draft; }, [draft]);
  useEffect(() => { queryRef.current = query; }, [query]);
  useEffect(() => { folderFilterRef.current = folderFilter; }, [folderFilter]);
  useEffect(() => { tagFilterRef.current = tagFilter; }, [tagFilter]);
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.palette = palettePreference;
    applyAppearancePalette(root, palettePreference, resolvedTheme);
  }, [palettePreference, resolvedTheme]);
  useEffect(() => {
    const systemTheme = window.matchMedia("(prefers-color-scheme: dark)");
    const applyTheme = () => {
      const resolved = resolveTheme(themePreference, systemTheme.matches);
      document.documentElement.dataset.theme = resolved;
      setResolvedTheme(resolved);
    };
    applyTheme();
    if (themePreference !== "system") return;
    systemTheme.addEventListener("change", applyTheme);
    return () => systemTheme.removeEventListener("change", applyTheme);
  }, [themePreference]);

  const refreshLibrary = useCallback(async () => {
    setLoadingLibrary(true);
    try {
      const ocrSetting = await api<OcrSetting>("/api/settings/ocr", {
        method: "POST", body: JSON.stringify({ enabled: ocrEnabled }),
      });
      setOcrAvailable(ocrSetting.available);
      if (ocrSetting.enabled !== ocrEnabled) {
        window.localStorage.setItem("fieldnotes-ocr-enabled", String(ocrSetting.enabled));
        setOcrEnabled(ocrSetting.enabled);
      }
      const status = await api<Library>("/api/library");
      setLibrary(status);
      if (status.open) {
        setNotes(await api<NoteRef[]>("/api/notes"));
        setRecentPaths(readRecents(status.root));
      } else if (status.root) {
        const restored = await api<Library>("/api/library/open", {
          method: "POST", body: JSON.stringify({ path: status.root }),
        });
        setLibrary(restored);
        setNotes(await api<NoteRef[]>("/api/notes"));
        setRecentPaths(readRecents(restored.root));
      } else {
        setNotes([]); setRecentPaths([]);
      }
    } catch (error) { setMessage(String(error)); }
    finally { setLoadingLibrary(false); }
  }, [ocrEnabled]);
  useEffect(() => { void runStartupRefreshOnce(startupRefreshRef, refreshLibrary); }, [refreshLibrary]);
  useEffect(() => {
    setSavedSearches(loadSavedSearches(window.localStorage, library.root));
    setSelectedSavedSearchId("");
  }, [library.root]);

  useEffect(() => {
    if (!library.open) return;
    let refreshing = false;
    const timer = window.setInterval(async () => {
      if (refreshing) return;
      refreshing = true;
      const current = activeRef.current;
      try {
        const refreshedNotes = await api<NoteRef[]>("/api/notes");
        setNotes(refreshedNotes);
        if (shouldRefreshActiveNote(current, refreshedNotes.map((note) => note.path))) {
          const path = encodeURIComponent(current!.path).replace(/%2F/gi, "/");
          const diskNote = await api<Note>(`/api/notes/${path}`);
          const latest = activeRef.current;
          if (latest?.path === current!.path) {
            const change = classifyExternalNoteChange(latest.content, draftRef.current, diskNote.content);
            if (change === "reload") {
              activeRef.current = diskNote;
              draftRef.current = diskNote.content;
              setActive(diskNote);
              setDraft(diskNote.content);
              setMessage("Reloaded changes made outside the app.");
            } else if (change === "preserve-local") {
              setMessage("This note changed on disk. Your unsaved edits are preserved; saving will create a conflict copy.");
            }
          }
        }

        const search = queryRef.current.trim();
        if (search) {
          const params = new URLSearchParams({ q: search });
          if (folderFilterRef.current) params.set("folder", folderFilterRef.current);
          if (tagFilterRef.current.trim()) params.set("tag", tagFilterRef.current.trim());
          try {
            setHits(await api<SearchHit[]>(`/api/search?${params}`));
          } catch (error) {
            if (isSearchApiError(error)) {
              setHits([]);
              setSearchError(String(error));
            } else {
              setMessage(`Could not refresh library changes: ${String(error)}`);
            }
          }
        }
      } catch (error) {
        setMessage(`Could not refresh library changes: ${String(error)}`);
      } finally {
        refreshing = false;
      }
    }, 5000);
    return () => window.clearInterval(timer);
  }, [library.open]);

  const discardIfDirty = () => !dirty || window.confirm("Discard unsaved changes?");
  const recordRecent = (path: string) => {
    const updated = [path, ...recentPaths.filter((item) => item !== path)].slice(0, 12);
    setRecentPaths(updated);
    if (library.root) localStorage.setItem(`recent-notes:${library.root}`, JSON.stringify(updated));
  };
  const startNewNote = () => {
    if (!discardIfDirty()) return;
    setNewNoteName("Untitled");
    setNewNoteFolder("");
    setNewNoteError("");
    setMessage("");
    setSettingsOpen(false);
    setNewNoteDialogOpen(true);
  };

  const createNewNote = (event: ReactFormEvent<HTMLFormElement>) => {
    event.preventDefault();
    try {
      const path = buildNewNotePath(newNoteName, newNoteFolder);
      if (notes.some((note) => note.path.toLocaleLowerCase() === path.toLocaleLowerCase())) {
        setNewNoteError(`A note already exists at ${path}. Choose another name or folder.`);
        return;
      }
      const title = path.split("/").pop()?.replace(/\.md$/i, "") ?? newNoteName.trim();
      setActive({ path, content: "", isNew: true });
      setDraft(`# ${title}\n\n`);
      setMessage("");
      setNewNoteDialogOpen(false);
    } catch (error) {
      setNewNoteError(error instanceof Error ? error.message : String(error));
    }
  };

  const showHome = () => {
    if (!discardIfDirty()) return;
    setSettingsOpen(false);
    setActive(null); setDraft(""); setHits(null); setQuery(""); setFolderFilter(""); setTagFilter(""); setMessage("");
  };
  const openSettings = () => {
    if (!discardIfDirty()) return;
    setActive(null); setDraft(""); setSettingsOpen(true); setMessage("");
  };
  const changeTheme = (theme: string) => {
    if (theme !== "system" && theme !== "light" && theme !== "dark") return;
    window.localStorage.setItem("fieldnotes-theme", theme);
    setThemePreference(theme);
  };
  const changePalette = (palette: PalettePreference) => {
    window.localStorage.setItem("fieldnotes-palette", palette);
    setPalettePreference(palette);
  };
  const updateEditorSplit = (value: number) => {
    const next = clampEditorSplit(value);
    setEditorSplit(next);
    window.localStorage.setItem("fieldnotes-editor-split", String(next));
  };
  const changeOcrEnabled = async (enabled: boolean) => {
    setOcrBusy(true);
    try {
      const setting = await api<OcrSetting>("/api/settings/ocr", {
        method: "POST", body: JSON.stringify({ enabled }),
      });
      setOcrAvailable(setting.available);
      setOcrEnabled(setting.enabled);
      window.localStorage.setItem("fieldnotes-ocr-enabled", String(setting.enabled));
      setMessage(setting.enabled ? "Attachment indexing enabled." : enabled ? "OCR resources are unavailable." : "Attachment indexing disabled.");
    } catch (error) {
      setMessage(`Could not update OCR setting: ${String(error)}`);
    } finally {
      setOcrBusy(false);
    }
  };

  const openLibrary = async () => {
    if (!discardIfDirty()) return;
    const selected = await open({ directory: true, multiple: false });
    if (!selected || Array.isArray(selected)) return;
    setBusy(true);
    setLoadingLibrary(true);
    try {
      const status = await api<Library>("/api/library/open", { method: "POST", body: JSON.stringify({ path: selected }) });
      setLibrary(status);
      setNotes(await api<NoteRef[]>("/api/notes"));
      setRecentPaths(readRecents(status.root));
      setSettingsOpen(false);
      setActive(null); setDraft(""); setHits(null); setQuery(""); setFolderFilter(""); setTagFilter(""); setMessage("");
    } catch (error) { setMessage(String(error)); }
    finally { setBusy(false); setLoadingLibrary(false); }
  };

  const openNote = async (path: string) => {
    if (!discardIfDirty()) return;
    try {
      const note = await api<Note>(`/api/notes/${encodeURIComponent(path).replace(/%2F/gi, "/")}`);
      setActive(note); setDraft(note.content); setMessage(""); setSettingsOpen(false);
      recordRecent(path);
    } catch (error) { setMessage(String(error)); }
  };

  const openSearchHit = async (hit: SearchHit) => {
    if (hit.path.toLowerCase().endsWith(".md")) {
      await openNote(hit.path);
      return;
    }
    if (!library.root) return;
    try {
      await openPath(await join(library.root, hit.path));
      setMessage("");
    } catch (error) {
      setMessage(`Could not open attachment: ${String(error)}`);
    }
  };

  const save = async () => {
    if (!active) return;
    setBusy(true);
    try {
      await api<void>(`/api/notes/${encodeURIComponent(active.path).replace(/%2F/gi, "/")}`, {
        method: "PUT", body: JSON.stringify({ expected_content: active.content, content: draft }),
      });
      setActive({ ...active, content: draft, isNew: false });
      recordRecent(active.path);
      setNotes(await api<NoteRef[]>("/api/notes"));
      setMessage("Saved");
    } catch (error) {
      if (error instanceof ApiRequestError && error.conflictFile) {
        const conflictNote = { path: error.conflictFile, content: draft, isNew: false };
        setActive(conflictNote);
        setDraft(draft);
        recordRecent(error.conflictFile);
        setMessage(`Your edits were saved as ${error.conflictFile}; the disk version remains in the original note.`);
      } else {
        setMessage(String(error));
      }
      try { setNotes(await api<NoteRef[]>("/api/notes")); } catch { /* retain the current list */ }
    }
    finally { setBusy(false); }
  };

  useEffect(() => {
    const value = query.trim();
    if (!library.open || !value) {
      setHits(null);
      setSearching(false);
      setSearchError("");
      return;
    }
    const controller = new AbortController();
    setSearching(true);
    setSearchError("");
    const timer = window.setTimeout(async () => {
      const params = new URLSearchParams({ q: value });
      if (folderFilter) params.set("folder", folderFilter);
      if (tagFilter.trim()) params.set("tag", tagFilter.trim());
      setMessage("");
      try {
        setHits(await api<SearchHit[]>(`/api/search?${params}`, { signal: controller.signal }));
      } catch (error) {
        if (!controller.signal.aborted) {
          const searchMessage = String(error);
          setHits([]);
          setSearchError(searchMessage);
          setMessage(searchMessage);
        }
      } finally {
        if (!controller.signal.aborted) setSearching(false);
      }
    }, 500);
    return () => { window.clearTimeout(timer); controller.abort(); };
  }, [query, folderFilter, tagFilter, library.open]);

  const focusSearch = () => searchInputRef.current?.focus();
  const clearSearch = () => {
    setQuery("");
    setFolderFilter("");
    setTagFilter("");
    setHits(null);
    setSearchError("");
    setSelectedSavedSearchId("");
    setMessage("");
  };
  const saveCurrentSearch = () => {
    if (!library.root || !query.trim()) return;
    const search = makeSavedSearch(query, folderFilter, tagFilter);
    const next = upsertSavedSearch(savedSearches, search);
    try {
      window.localStorage.setItem(savedSearchesStorageKey(library.root), JSON.stringify(next));
      setSavedSearches(next);
      setSelectedSavedSearchId(search.id);
      setMessage("Search saved on this device.");
    } catch (error) {
      setMessage(`Could not save search locally: ${String(error)}`);
    }
  };
  const applySavedSearch = (id: string) => {
    setSelectedSavedSearchId(id);
    const search = savedSearches.find((saved) => saved.id === id);
    if (!search) return;
    setQuery(search.query);
    setFolderFilter(search.folder);
    setTagFilter(search.tag);
  };
  const deleteSavedSearch = () => {
    if (!library.root || !selectedSavedSearchId) return;
    const next = removeSavedSearch(savedSearches, selectedSavedSearchId);
    try {
      window.localStorage.setItem(savedSearchesStorageKey(library.root), JSON.stringify(next));
      setSavedSearches(next);
      setSelectedSavedSearchId("");
      setMessage("Saved search removed.");
    } catch (error) {
      setMessage(`Could not update saved searches: ${String(error)}`);
    }
  };
  const handleSearchInputKeyDown = (event: ReactKeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Escape" && (query || folderFilter || tagFilter)) {
      event.preventDefault();
      clearSearch();
      return;
    }
    if ((event.key === "ArrowDown" || event.key === "ArrowUp") && hits?.length) {
      event.preventDefault();
      const index = nextSearchFocusIndex(event.key, -1, hits.length);
      searchResultRefs.current[index]?.focus();
    }
  };
  const handleSearchResultKeyDown = (event: ReactKeyboardEvent<HTMLButtonElement>, currentIndex: number) => {
    if (event.key === "Escape") {
      event.preventDefault();
      focusSearch();
      return;
    }
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const nextIndex = nextSearchFocusIndex(event.key, currentIndex, hits?.length ?? 0);
    if (nextIndex < 0) focusSearch();
    else searchResultRefs.current[nextIndex]?.focus();
  };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && previewFullscreen) { setPreviewFullscreen(false); return; }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") { event.preventDefault(); void save(); }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") { event.preventDefault(); focusSearch(); }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const title = useMemo(() => active?.path.split(/[\\/]/).pop()?.replace(/\.md$/i, "") ?? "Your workspace", [active]);
  const toggleFolder = (path: string) => setExpandedFolders((current) => {
    const next = new Set(current);
    if (next.has(path)) next.delete(path); else next.add(path);
    return next;
  });
  const folderTree = useMemo(() => buildFolderTree(notes), [notes]);
  const searchFolders = useMemo(() => {
    const folders = new Set<string>();
    for (const note of notes) {
      const parts = note.path.split("/").slice(0, -1);
      for (let index = 1; index <= parts.length; index += 1) folders.add(parts.slice(0, index).join("/"));
    }
    return [...folders].sort((a, b) => a.localeCompare(b));
  }, [notes]);
  const recentNotes = recentPaths.map((path) => notes.find((note) => note.path === path)).filter((note): note is NoteRef => !!note);
  const dashboardNotes = recentNotes.length ? recentNotes : notes.slice(0, 4);

  return <main className={`app-shell ${previewFullscreen ? "preview-fullscreen" : ""}`}>
    <aside className="rail">
      <div className="brand-mark" aria-label="Fieldnotes">F<span>.</span></div>
      <button className={`rail-button ${!active && !settingsOpen ? "selected" : ""}`} title="Home" aria-label="Home" onClick={showHome}>▤</button>
      <button className="rail-button" title="Search notes" aria-label="Search notes" onClick={() => { setSettingsOpen(false); focusSearch(); }}>⌕</button>
      <div className="rail-spacer" />
      <button className={`rail-button ${settingsOpen ? "selected" : ""}`} title="Settings" aria-label="Settings" onClick={openSettings}>⚙</button>
      <div className="avatar">C</div>
    </aside>
    <section className="sidebar">
      <header className="sidebar-header">
        <div><span className="eyebrow">PERSONAL LIBRARY</span><h1>Fieldnotes</h1></div>
        <button className="icon-button" title="Open a library" onClick={openLibrary}>＋</button>
      </header>
      <label className="search-box"><span aria-hidden="true">⌕</span><input ref={searchInputRef} className="search-input" value={query} onChange={(event) => { setQuery(event.target.value); setSelectedSavedSearchId(""); }} onKeyDown={handleSearchInputKeyDown} placeholder="Search your notes" aria-label="Search your notes" aria-keyshortcuts="Control+K Meta+K" aria-describedby="search-status"/><kbd>Ctrl K</kbd></label>
      {query.trim() && <div className="search-filters" aria-label="Search filters">
        <select aria-label="Filter by folder" value={folderFilter} onChange={(event) => { setFolderFilter(event.target.value); setSelectedSavedSearchId(""); }}>
          <option value="">All folders</option>
          {searchFolders.map((folder) => <option key={folder} value={folder}>{folder}</option>)}
        </select>
        <input aria-label="Filter by tag" value={tagFilter} onChange={(event) => { setTagFilter(event.target.value); setSelectedSavedSearchId(""); }} placeholder="Tag (optional)" />
      </div>}
      {query.trim() && <details className="search-help">
        <summary>Query syntax</summary>
        <p>Words combine with AND. Use OR, binary NOT, quotes for phrases, parentheses for grouping, and a trailing * for a prefix. Example: <code>(antenna OR dipole) AND analyzer</code>. Punctuation is treated as a word separator, so queries such as <code>C++</code> may match broadly.</p>
      </details>}
      {library.open && (query.trim() || savedSearches.length > 0) && <div className="saved-search-tools" aria-label="Saved searches">
        {savedSearches.length > 0 && <select aria-label="Saved searches" value={selectedSavedSearchId} onChange={(event) => applySavedSearch(event.target.value)}>
          <option value="">Saved searches…</option>
          {savedSearches.map((saved) => <option key={saved.id} value={saved.id}>{saved.query}{saved.folder ? ` · folder:${saved.folder}` : ""}{saved.tag ? ` · tag:${saved.tag}` : ""}</option>)}
        </select>}
        {query.trim() && <button type="button" onClick={saveCurrentSearch} title="Save this query and its filters on this device">Save search</button>}
        {savedSearches.length > 0 && <button type="button" onClick={deleteSavedSearch} disabled={!selectedSavedSearchId} title="Remove the selected saved search">Remove</button>}
      </div>}
      <div className="section-heading"><span>{query.trim() ? "SEARCH RESULTS" : "YOUR NOTES"}</span><span id="search-status" role="status" aria-live="polite" aria-atomic="true">{!library.open && query.trim() ? "Open a library to search" : searching ? "Searching…" : query.trim() ? searchError ? "Search failed" : `${hits?.length ?? 0} ${hits?.length === 1 ? "result" : "results"}` : notes.length}</span></div>
      <nav className="note-list" aria-label={query.trim() ? "Search results" : "Notes"}>
        {hits !== null ? hits.map((hit, index) => <SearchResultRow key={hit.path} hit={hit} activePath={active?.path} index={index} buttonRef={(node) => { searchResultRefs.current[index] = node; }} onKeyDown={handleSearchResultKeyDown} onOpen={(result) => void openSearchHit(result)} />) : <>
          {folderTree.notes.map((note) => <NoteRow key={note.path} note={note} activePath={active?.path} onOpen={(notePath) => void openNote(notePath)} />)}
          {folderTree.folders.map((folder) => <FolderBranch key={folder.path} folder={folder} depth={0} expanded={expandedFolders} activePath={active?.path} toggle={toggleFolder} onOpen={(notePath) => void openNote(notePath)} />)}
        </>}
        {library.open && notes.length === 0 && <div className="empty-list" role="status">No Markdown notes yet.</div>}
        {!library.open && query.trim() && <div className="empty-list" role="status">Open a library before searching.</div>}
        {hits !== null && searchError && !searching && <div className="empty-list" role="alert">Search failed: {searchError}</div>}
        {hits !== null && isSearchNoResults({ noteCount: notes.length, searching, hasError: Boolean(searchError), resultCount: hits.length }) && <div className="empty-list" role="status" aria-live="polite">No results for “{query.trim()}”. Try a shorter query or clear a filter.</div>}
      </nav>
      <footer className="library-footer"><span className="status-dot" />{library.root ? <span className="library-root" title={library.root}>{library.root.split(/[\\/]/).pop()}</span> : <span>No library open</span>}<button onClick={openLibrary}>Change</button></footer>
    </section>
    <section className="main-panel">
      <header className="topbar">
        <div className="breadcrumbs">{settingsOpen ? <strong>Settings</strong> : <><span>Library</span>{active?.path.split(/[\\/]/).slice(0, -1).filter(Boolean).map((folder) => <Fragment key={folder}><span>/</span><strong>{folder}</strong></Fragment>)}<span>/</span><strong>{title}</strong>{dirty && <i>Unsaved</i>}</>}</div>
        <div className="top-actions"><span className="save-status">{message}</span>{!settingsOpen && active && preview && <button className="view-toggle" onClick={() => setPreviewFullscreen(true)}>Full-screen preview</button>}{!settingsOpen && active && <button className="view-toggle" onClick={() => setPreview(!preview)}>{preview ? "Preview on" : "Preview off"}</button>}{!settingsOpen && <button className="save-button" disabled={!dirty || busy} onClick={() => void save()}>{busy ? "Working…" : "Save note"}<kbd>⌘S</kbd></button>}</div>
      </header>
      {settingsOpen ? <SettingsView theme={themePreference} onThemeChange={changeTheme} palette={palettePreference} onPaletteChange={changePalette} libraryRoot={library.root} savedSearchCount={savedSearches.length} onOpenLibrary={() => void openLibrary()} ocrEnabled={ocrEnabled} ocrAvailable={ocrAvailable} ocrBusy={ocrBusy} onOcrChange={(enabled) => void changeOcrEnabled(enabled)} /> : !library.open ? <section className="welcome">
        <div className="welcome-art"><div className="sun"/><div className="horizon horizon-back"/><div className="horizon horizon-front"/><div className="signal">✳</div></div>
        <div className="welcome-copy"><span className="eyebrow">A QUIETER PLACE FOR YOUR IDEAS</span><h2>Welcome to<br/><em>your workspace.</em></h2><p>Your notes stay in a folder you control. Choose a Markdown library to begin, or create one just for this project.</p><button className="primary-button" onClick={openLibrary}>Open a library <span>↗</span></button><div className="welcome-foot"><span>LOCAL BY DESIGN</span><span>GFM + MERMAID</span></div></div>
      </section> : active ? <section ref={editorLayoutRef} className={`editor-layout ${preview ? "with-preview" : ""} ${previewFullscreen ? "only-preview" : ""}`} style={preview && !previewFullscreen ? { gridTemplateColumns: `${editorSplit}% 8px minmax(0, ${100 - editorSplit}%)` } : undefined}>
        <div className="editor-column"><div className="editor-meta"><span>MARKDOWN EDITOR</span><span>{draft.length.toLocaleString()} characters</span></div><textarea aria-label="Markdown editor" spellCheck={false} value={draft} onChange={(e) => setDraft(e.target.value)} /></div>
        {preview && !previewFullscreen && <div className="editor-divider" role="separator" aria-label="Resize Markdown editor and preview" aria-orientation="vertical" aria-valuemin={25} aria-valuemax={75} aria-valuenow={editorSplit} tabIndex={0}
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft" || event.key === "ArrowRight") { event.preventDefault(); updateEditorSplit(editorSplit + (event.key === "ArrowRight" ? 5 : -5)); }
            else if (event.key === "Home") { event.preventDefault(); updateEditorSplit(25); }
            else if (event.key === "End") { event.preventDefault(); updateEditorSplit(75); }
          }}
          onPointerDown={(event) => { event.currentTarget.setPointerCapture(event.pointerId); }}
          onPointerMove={(event) => {
            if (!event.currentTarget.hasPointerCapture(event.pointerId) || !editorLayoutRef.current) return;
            const bounds = editorLayoutRef.current.getBoundingClientRect();
            updateEditorSplit(((event.clientX - bounds.left) / bounds.width) * 100);
          }}
          onPointerUp={(event) => { if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId); }} />}
        {preview && <article className="preview-column"><div className="editor-meta"><span>LIVE PREVIEW</span><span>{previewFullscreen ? <button className="view-toggle" onClick={() => setPreviewFullscreen(false)}>Exit full-screen preview <kbd>Esc</kbd></button> : "GFM"}</span></div><div className="markdown-body"><ReactMarkdown remarkPlugins={[remarkGfm]} components={{ code({ className, children, ...props }) { const language = /language-(\w+)/.exec(className ?? "")?.[1]; if (language === "mermaid") return <Mermaid source={String(children).replace(/\n$/, "")} theme={resolvedTheme} />; return <code className={className} {...props}>{children}</code>; } }}>{withoutYamlFrontmatter(draft)}</ReactMarkdown></div></article>}
      </section> : <HomeView notes={notes} recentNotes={recentNotes} dashboardNotes={dashboardNotes} libraryRoot={library.root} onNewNote={startNewNote} onOpenLibrary={() => void openLibrary()} onOpenNote={(path) => void openNote(path)} onSearch={() => focusSearch()} />}
      {message && <div className="toast" role="status">{message}<button onClick={() => setMessage("")}>×</button></div>}
      <footer className="status-bar"><span>Fieldnotes</span><span>v{__APP_VERSION__}</span></footer>
    </section>
    {newNoteDialogOpen && <div className="dialog-backdrop">
      <form className="new-note-dialog" role="dialog" aria-modal="true" aria-labelledby="new-note-dialog-title" onSubmit={createNewNote} onKeyDown={(event) => {
        if (event.key === "Escape") { event.preventDefault(); setNewNoteDialogOpen(false); }
      }}>
        <span className="eyebrow">NEW MARKDOWN NOTE</span>
        <h2 id="new-note-dialog-title">Choose a title and location</h2>
        <label htmlFor="new-note-name">Note name</label>
        <input id="new-note-name" autoFocus value={newNoteName} onChange={(event) => setNewNoteName(event.target.value)} placeholder="Meeting notes" />
        <label htmlFor="new-note-folder">Folder in this library</label>
        <input id="new-note-folder" list="new-note-folder-options" value={newNoteFolder} onChange={(event) => setNewNoteFolder(event.target.value)} placeholder="Leave blank for library root" aria-describedby="new-note-folder-help" />
        <datalist id="new-note-folder-options">{searchFolders.map((folder) => <option key={folder} value={folder} />)}</datalist>
        <p id="new-note-folder-help">Choose an existing folder or enter a relative path such as <code>Research/Radio</code>. New folders are created when you save. Paths stay inside the active library.</p>
        {newNoteError && <p className="new-note-error" role="alert">{newNoteError}</p>}
        <div className="new-note-dialog-actions">
          <button type="button" className="new-note-cancel" onClick={() => setNewNoteDialogOpen(false)}>Cancel</button>
          <button type="submit" className="primary-button">Create note</button>
        </div>
      </form>
    </div>}
    {loadingLibrary && <div className="loading-overlay" role="status" aria-live="polite">
      <span className="loading-spinner" aria-hidden="true" />
      <div><strong>Loading your library…</strong><p>This may take several minutes depending on your storage.</p></div>
    </div>}
  </main>;
}

export default App;
