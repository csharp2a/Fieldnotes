import React from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import App from "./App";
import "./App.css";

const root = ReactDOM.createRoot(document.getElementById("root") as HTMLElement);

async function start() {
  try {
    window.__NOTES_API__ = await invoke<string>("api_base_url");
    root.render(<React.StrictMode><App /></React.StrictMode>);
  } catch (error) {
    root.render(<section className="startup-error" role="alert"><h1>Could not start Markdown Notes</h1><p>{String(error)}</p></section>);
  }
}

void start();
