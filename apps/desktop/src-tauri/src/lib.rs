use std::net::TcpListener;
use tauri::{Manager, State};

struct ApiEndpoint {
    base_url: String,
}

#[tauri::command]
fn api_base_url(endpoint: State<'_, ApiEndpoint>) -> String {
    endpoint.base_url.clone()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let state = notes_api::ApiState::new(data_dir.join("index.sqlite3"));
            let router = notes_api::router(state);

            let listener = TcpListener::bind("127.0.0.1:0")?;
            listener.set_nonblocking(true)?;
            let address = listener.local_addr()?;
            tauri::async_runtime::spawn(async move {
                let listener = tokio::net::TcpListener::from_std(listener)
                    .expect("running inside the Tauri async runtime");
                if let Err(error) = axum::serve(listener, router).await {
                    eprintln!("local notes API stopped: {error}");
                }
            });
            app.manage(ApiEndpoint {
                base_url: format!("http://{address}"),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api_base_url])
        .run(tauri::generate_context!())
        .expect("error while running local-first notes");
}
