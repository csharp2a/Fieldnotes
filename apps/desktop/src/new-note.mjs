export function buildNewNotePath(title, folder = "") {
  const name = String(title ?? "").trim();
  if (!name || name === "." || name === "..") {
    throw new Error("Enter a note name.");
  }
  if (name.includes("/") || name.includes("\\")) {
    throw new Error("Enter the folder separately from the note name.");
  }

  const normalizedFolder = String(folder ?? "").trim().replaceAll("\\", "/");
  if (normalizedFolder.startsWith("/") || /^[A-Za-z]:/.test(normalizedFolder)) {
    throw new Error("Folder must be a relative path inside the library.");
  }
  const folders = normalizedFolder.split("/").filter(Boolean);
  if (folders.some((part) => part === "." || part === "..")) {
    throw new Error("Folder must stay inside the library.");
  }

  const filename = /\.md$/i.test(name) ? name : `${name}.md`;
  return [...folders, filename].join("/");
}

export function shouldRefreshActiveNote(active, notePaths) {
  return Boolean(active && !active.isNew && notePaths.includes(active.path));
}
