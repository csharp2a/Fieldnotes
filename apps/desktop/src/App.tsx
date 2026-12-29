import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

type NoteRef = { path: string };
type Note = { path: string; content: string };
type SearchHit = { path: string; title: string; snippet: string };
type Library = { open: boolean; root: string | null };

const api = async <T,>(url: string, init?: RequestInit): Promise<T> => {
  const response = await fetch(`${window.__NOTES_API__}${url}`, {
    ...init,
    headers: { "Content-Type": "application/json", ...init?.headers },
  });
  if (!response.ok) {
    const body = await response.json().catch(() => ({}));
    const conflict = body.conflict_file ? ` Preserved as ${body.conflict_file}.` : "";
    throw new Error(`${body.error ?? `Request failed (${response.status})`}${conflict}`);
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

function App() {
  const [library, setLibrary] = useState<Library>({ open: false, root: null });
  const [notes, setNotes] = useState<NoteRef[]>([]);
  const [active, setActive] = useState<Note | null>(null);
  const [draft, setDraft] = useState("");
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [recentPaths, setRecentPaths] = useState<string[]>([]);
  const [preview, setPreview] = useState(true);
  const dirty = active !== null && draft !== active.content;

  const refreshLibrary = useCallback(async () => {
    try {
      const status = await api<Library>("/api/library");
      setLibrary(status);
      if (status.open) {
        setNotes(await api<NoteRef[]>("/api/notes"));
        setRecentPaths(readRecents(status.root));
      } else {
        setNotes([]); setRecentPaths([]);
      }
    } catch (error) { setMessage(String(error)); }
  }, []);
  useEffect(() => { void refreshLibrary(); }, [refreshLibrary]);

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

  const openLibrary = async () => {
    if (!discardIfDirty()) return;
    const selected = await open({ directory: true, multiple: false });
    if (!selected || Array.isArray(selected)) return;
    setBusy(true);
    try {
      const status = await api<Library>("/api/library/open", { method: "POST", body: JSON.stringify({ path: selected }) });
      setLibrary(status);
      setNotes(await api<NoteRef[]>("/api/notes"));
      setRecentPaths(readRecents(status.root));
      setActive(null); setDraft(""); setHits(null); setMessage("");
    } catch (error) { setMessage(String(error)); }
    finally { setBusy(false); }
  };

  const openNote = async (path: string) => {
    if (!discardIfDirty()) return;
    try {
      const note = await api<Note>(`/api/notes/${encodeURIComponent(path).replace(/%2F/gi, "/")}`);
      setActive(note); setDraft(note.content); setMessage("");
      recordRecent(path);
    } catch (error) { setMessage(String(error)); }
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
      setMessage(String(error));
      try { setNotes(await api<NoteRef[]>("/api/notes")); } catch { /* retain the current list */ }
    }
    finally { setBusy(false); }
  };

  const search = async (value: string) => {
    setQuery(value);
    if (!value.trim()) { setHits(null); return; }
    try { setHits(await api<SearchHit[]>(`/api/search?q=${encodeURIComponent(value)}`)); }
    catch (error) { setMessage(String(error)); }
  };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") { event.preventDefault(); void save(); }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") { event.preventDefault(); document.querySelector<HTMLInputElement>(".search-input")?.focus(); }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const title = useMemo(() => active?.path.split(/[\\/]/).pop()?.replace(/\.md$/i, "") ?? "Your workspace", [active]);
  const visibleNotes = hits?.map(({ path }) => ({ path })) ?? notes;
  const recentNotes = recentPaths.map((path) => notes.find((note) => note.path === path)).filter((note): note is NoteRef => !!note);
  const dashboardNotes = recentNotes.length ? recentNotes : notes.slice(0, 4);

  return <main className="app-shell">
    <aside className="rail">
      <div className="brand-mark" aria-label="Fieldnotes">F<span>.</span></div>
      <button className="rail-button selected" title="Library" aria-label="Library">▤</button>
      <button className="rail-button" title="Recent notes" aria-label="Recent notes" onClick={() => { setHits(null); setQuery(""); }}>◷</button>
      <div className="rail-spacer" />
      <div className="avatar">C</div>
    </aside>
    <section className="sidebar">
      <header className="sidebar-header">
        <div><span className="eyebrow">PERSONAL LIBRARY</span><h1>Fieldnotes</h1></div>
        <button className="icon-button" title="Open a library" onClick={openLibrary}>＋</button>
      </header>
      <label className="search-box"><span>⌕</span><input className="search-input" value={query} onChange={(e) => void search(e.target.value)} placeholder="Search your notes"/><kbd>Ctrl K</kbd></label>
      <div className="section-heading"><span>{hits ? "SEARCH RESULTS" : "YOUR NOTES"}</span><span>{visibleNotes.length}</span></div>
      <nav className="note-list" aria-label="Notes">
        {visibleNotes.map((note) => <button key={note.path} className={`note-row ${active?.path === note.path ? "active" : ""}`} onClick={() => void openNote(note.path)}>
          <span className="note-icon">▤</span><span className="note-row-copy"><strong>{note.path.split(/[\\/]/).pop()?.replace(/\.md$/i, "")}</strong><small>{note.path.includes("/") ? note.path.split(/[\\/]/).slice(0, -1).join(" / ") : "Markdown note"}</small></span>
        </button>)}
        {library.open && visibleNotes.length === 0 && <div className="empty-list">{hits ? "No matching notes." : "No Markdown notes yet."}</div>}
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
      </section> : <section className="home-view"><div className="home-heading"><div><span className="eyebrow">YOUR DESK</span><h2>Good to have you back.</h2><p>Pick up where you left off, or make a little room for a new thought.</p></div><button className="primary-button" onClick={startNewNote}>＋ New note</button></div><div className="home-grid"><div className="home-feature"><div className="feature-top"><span>RECENTLY IN THE STACK</span><span>✦</span></div><div className="feature-content"><div className="feature-symbol">◌</div><h3>{notes.length ? "Your ideas, in one place." : "A fresh page."}</h3><p>{notes.length ? `${notes.length} Markdown ${notes.length === 1 ? "note" : "notes"} in this library. Open one to continue.` : "Start with a note, and let the useful things gather here."}</p><button onClick={() => recentNotes[0] ? void openNote(recentNotes[0].path) : notes[0] ? void openNote(notes[0].path) : startNewNote()}>{recentNotes.length ? "Continue reading" : notes.length ? "Open a note" : "Create a note"} <span>↗</span></button></div></div><div className="home-side"><div className="stat-card"><span>IN THIS LIBRARY</span><strong>{notes.length.toString().padStart(2, "0")}</strong><small>Markdown notes</small></div><div className="tip-card"><span className="tip-icon">⌘</span><div><strong>Make it yours</strong><p>Keep your files on disk, exactly where you want them.</p></div></div></div></div><div className="recent-heading"><span>{recentNotes.length ? "RECENT NOTES" : "A FEW NOTES"}</span><button onClick={() => setHits(null)}>See all</button></div><div className="recent-grid">{dashboardNotes.map((note) => <button className="recent-card" key={note.path} onClick={() => void openNote(note.path)}><span className="recent-note-icon">▤</span><strong>{note.path.split(/[\\/]/).pop()?.replace(/\.md$/i, "")}</strong><small>{note.path}</small><span className="recent-arrow">↗</span></button>)}</div></section>}
      {message && <div className="toast" role="status">{message}<button onClick={() => setMessage("")}>×</button></div>}
    </section>
  </main>;
}

export default App;
