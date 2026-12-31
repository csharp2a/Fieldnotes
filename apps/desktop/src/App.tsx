import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { classifyExternalNoteChange } from "./external-note-sync.mjs";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { join } from "@tauri-apps/api/path";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

type NoteRef = { path: string };
type Note = { path: string; content: string };
type SearchHit = { path: string; title: string; snippet: string };
type Library = { open: boolean; root: string | null };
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

function SearchResultRow({ hit, activePath, onOpen }: { hit: SearchHit; activePath: string | undefined; onOpen: (hit: SearchHit) => void }) {
  return <button className={`search-result ${activePath === hit.path ? "active" : ""}`} onClick={() => onOpen(hit)}>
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

function Mermaid({ source }: { source: string }) {
  const host = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let cancelled = false;
    import("mermaid").then(({ default: mermaid }) => {
      mermaid.initialize({ startOnLoad: false, theme: "dark", securityLevel: "strict" });
      return mermaid.render(`diagram-${crypto.randomUUID()}`, source);
    }).then(({ svg }) => {
      if (host.current && !cancelled) host.current.innerHTML = svg;
    }).catch(() => {
      if (host.current && !cancelled) host.current.textContent = "Could not render this Mermaid diagram.";
    });
    return () => { cancelled = true; };
  }, [source]);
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
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [loadingLibrary, setLoadingLibrary] = useState(true);
  const [recentPaths, setRecentPaths] = useState<string[]>([]);
  const [expandedFolders, setExpandedFolders] = useState<Set<string>>(() => new Set());
  const [preview, setPreview] = useState(true);
  const dirty = active !== null && draft !== active.content;
  const activeRef = useRef(active);
  const draftRef = useRef(draft);
  const queryRef = useRef(query);
  const folderFilterRef = useRef(folderFilter);
  const tagFilterRef = useRef(tagFilter);

  useEffect(() => { activeRef.current = active; }, [active]);
  useEffect(() => { draftRef.current = draft; }, [draft]);
  useEffect(() => { queryRef.current = query; }, [query]);
  useEffect(() => { folderFilterRef.current = folderFilter; }, [folderFilter]);
  useEffect(() => { tagFilterRef.current = tagFilter; }, [tagFilter]);

  const refreshLibrary = useCallback(async () => {
    setLoadingLibrary(true);
    try {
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
  }, []);
  useEffect(() => { void refreshLibrary(); }, [refreshLibrary]);

  useEffect(() => {
    if (!library.open) return;
    let refreshing = false;
    const timer = window.setInterval(async () => {
      if (refreshing) return;
      refreshing = true;
      const current = activeRef.current;
      try {
        setNotes(await api<NoteRef[]>("/api/notes"));
        if (current) {
          const path = encodeURIComponent(current.path).replace(/%2F/gi, "/");
          const diskNote = await api<Note>(`/api/notes/${path}`);
          const latest = activeRef.current;
          if (latest?.path === current.path) {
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
          setHits(await api<SearchHit[]>(`/api/search?${params}`));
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
    setActive({ path: "Untitled.md", content: "" });
    setDraft("# Untitled\n\n");
    setMessage("");
  };

  const showHome = () => {
    if (!discardIfDirty()) return;
    setActive(null); setDraft(""); setHits(null); setQuery(""); setFolderFilter(""); setTagFilter(""); setMessage("");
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
      setActive(null); setDraft(""); setHits(null); setQuery(""); setFolderFilter(""); setTagFilter(""); setMessage("");
    } catch (error) { setMessage(String(error)); }
    finally { setBusy(false); setLoadingLibrary(false); }
  };

  const openNote = async (path: string) => {
    if (!discardIfDirty()) return;
    try {
      const note = await api<Note>(`/api/notes/${encodeURIComponent(path).replace(/%2F/gi, "/")}`);
      setActive(note); setDraft(note.content); setMessage("");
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
      setActive({ ...active, content: draft });
      recordRecent(active.path);
      setNotes(await api<NoteRef[]>("/api/notes"));
      setMessage("Saved");
    } catch (error) {
      if (error instanceof ApiRequestError && error.conflictFile) {
        const conflictNote = { path: error.conflictFile, content: draft };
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
      return;
    }
    const controller = new AbortController();
    setSearching(true);
    const timer = window.setTimeout(async () => {
      const params = new URLSearchParams({ q: value });
      if (folderFilter) params.set("folder", folderFilter);
      if (tagFilter.trim()) params.set("tag", tagFilter.trim());
      setMessage("");
      try {
        setHits(await api<SearchHit[]>(`/api/search?${params}`, { signal: controller.signal }));
      } catch (error) {
        if (!controller.signal.aborted) {
          setHits([]);
          setMessage(String(error));
        }
      } finally {
        if (!controller.signal.aborted) setSearching(false);
      }
    }, 500);
    return () => { window.clearTimeout(timer); controller.abort(); };
  }, [query, folderFilter, tagFilter, library.open]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") { event.preventDefault(); void save(); }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") { event.preventDefault(); document.querySelector<HTMLInputElement>(".search-input")?.focus(); }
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

  return <main className="app-shell">
    <aside className="rail">
      <div className="brand-mark" aria-label="Fieldnotes">F<span>.</span></div>
      <button className={`rail-button ${active ? "" : "selected"}`} title="Home" aria-label="Home" onClick={showHome}>▤</button>
      <button className="rail-button" title="Search notes" aria-label="Search notes" onClick={() => document.querySelector<HTMLInputElement>(".search-input")?.focus()}>⌕</button>
      <div className="rail-spacer" />
      <div className="avatar">C</div>
    </aside>
    <section className="sidebar">
      <header className="sidebar-header">
        <div><span className="eyebrow">PERSONAL LIBRARY</span><h1>Fieldnotes</h1></div>
        <button className="icon-button" title="Open a library" onClick={openLibrary}>＋</button>
      </header>
      <label className="search-box"><span>⌕</span><input className="search-input" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Search your notes" aria-label="Search your notes"/><kbd>Ctrl K</kbd></label>
      {query.trim() && <div className="search-filters" aria-label="Search filters">
        <select aria-label="Filter by folder" value={folderFilter} onChange={(event) => setFolderFilter(event.target.value)}>
          <option value="">All folders</option>
          {searchFolders.map((folder) => <option key={folder} value={folder}>{folder}</option>)}
        </select>
        <input aria-label="Filter by tag" value={tagFilter} onChange={(event) => setTagFilter(event.target.value)} placeholder="Tag (optional)" />
      </div>}
      <div className="section-heading"><span>{query.trim() ? "SEARCH RESULTS" : "YOUR NOTES"}</span><span>{searching ? "…" : hits?.length ?? notes.length}</span></div>
      <nav className="note-list" aria-label="Notes">
        {hits !== null ? hits.map((hit) => <SearchResultRow key={hit.path} hit={hit} activePath={active?.path} onOpen={(result) => void openSearchHit(result)} />) : <>
          {folderTree.notes.map((note) => <NoteRow key={note.path} note={note} activePath={active?.path} onOpen={(notePath) => void openNote(notePath)} />)}
          {folderTree.folders.map((folder) => <FolderBranch key={folder.path} folder={folder} depth={0} expanded={expandedFolders} activePath={active?.path} toggle={toggleFolder} onOpen={(notePath) => void openNote(notePath)} />)}
        </>}
        {library.open && notes.length === 0 && <div className="empty-list">No Markdown notes yet.</div>}
        {hits !== null && hits.length === 0 && !searching && <div className="empty-list">No matching notes. Try a shorter query or clear a filter.</div>}
      </nav>
      <footer className="library-footer"><span className="status-dot" />{library.root ? <span className="library-root" title={library.root}>{library.root.split(/[\\/]/).pop()}</span> : <span>No library open</span>}<button onClick={openLibrary}>Change</button></footer>
    </section>
    <section className="main-panel">
      <header className="topbar">
        <div className="breadcrumbs">Library <span>/</span> <strong>{title}</strong>{dirty && <i>Unsaved</i>}</div>
        <div className="top-actions"><span className="save-status">{message}</span>{active && <button className="view-toggle" onClick={() => setPreview(!preview)}>{preview ? "Preview on" : "Preview off"}</button>}<button className="save-button" disabled={!dirty || busy} onClick={() => void save()}>{busy ? "Working…" : "Save note"}<kbd>⌘S</kbd></button></div>
      </header>
      {!library.open ? <section className="welcome">
        <div className="welcome-art"><div className="sun"/><div className="horizon horizon-back"/><div className="horizon horizon-front"/><div className="signal">✳</div></div>
        <div className="welcome-copy"><span className="eyebrow">A QUIETER PLACE FOR YOUR IDEAS</span><h2>Welcome to<br/><em>your workspace.</em></h2><p>Your notes stay in a folder you control. Choose a Markdown library to begin, or create one just for this project.</p><button className="primary-button" onClick={openLibrary}>Open a library <span>↗</span></button><div className="welcome-foot"><span>LOCAL BY DESIGN</span><span>GFM + MERMAID</span></div></div>
      </section> : active ? <section className={`editor-layout ${preview ? "with-preview" : ""}`}>
        <div className="editor-column"><div className="editor-meta"><span>MARKDOWN EDITOR</span><span>{draft.length.toLocaleString()} characters</span></div><textarea aria-label="Markdown editor" spellCheck={false} value={draft} onChange={(e) => setDraft(e.target.value)} /></div>
        {preview && <article className="preview-column"><div className="editor-meta"><span>LIVE PREVIEW</span><span>GFM</span></div><div className="markdown-body"><ReactMarkdown remarkPlugins={[remarkGfm]} components={{ code({ className, children, ...props }) { const language = /language-(\w+)/.exec(className ?? "")?.[1]; if (language === "mermaid") return <Mermaid source={String(children).replace(/\n$/, "")} />; return <code className={className} {...props}>{children}</code>; } }}>{withoutYamlFrontmatter(draft)}</ReactMarkdown></div></article>}
      </section> : <HomeView notes={notes} recentNotes={recentNotes} dashboardNotes={dashboardNotes} libraryRoot={library.root} onNewNote={startNewNote} onOpenLibrary={() => void openLibrary()} onOpenNote={(path) => void openNote(path)} onSearch={() => document.querySelector<HTMLInputElement>(".search-input")?.focus()} />}
      {message && <div className="toast" role="status">{message}<button onClick={() => setMessage("")}>×</button></div>}
    </section>
    {loadingLibrary && <div className="loading-overlay" role="status" aria-live="polite">
      <span className="loading-spinner" aria-hidden="true" />
      <div><strong>Loading your library…</strong><p>This may take several minutes depending on your storage.</p></div>
    </div>}
  </main>;
}

export default App;
