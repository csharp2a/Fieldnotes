use std::{net::TcpListener, path::PathBuf, sync::Arc};
use tauri::{Manager, State};

struct ApiEndpoint {
    base_url: String,
    manifest_path: PathBuf,
    pid: u32,
}

impl Drop for ApiEndpoint {
    fn drop(&mut self) {
        if let Err(error) = notes_api::remove_endpoint_manifest(&self.manifest_path, self.pid) {
            eprintln!("could not remove local API endpoint manifest: {error}");
        }
    }
}

fn bundled_ocr_extractor(resource_dir: PathBuf) -> Option<notes_core::TesseractPdfiumExtractor> {
    let resource_dir = resource_dir.join("resources");

    #[cfg(target_os = "windows")]
    let tesseract = resource_dir.join("ocr/tesseract.exe");
    #[cfg(not(target_os = "windows"))]
    let tesseract = resource_dir.join("ocr/tesseract");

    #[cfg(target_os = "windows")]
    let pdfium = resource_dir.join("pdfium/pdfium.dll");
    #[cfg(target_os = "linux")]
    let pdfium = resource_dir.join("pdfium/libpdfium.so");
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let pdfium = resource_dir.join("pdfium/libpdfium.so");

    let tessdata = resource_dir.join("ocr/tessdata");
    (tesseract.is_file() && pdfium.is_file() && tessdata.join("eng.traineddata").is_file())
        .then(|| notes_core::TesseractPdfiumExtractor::new(tesseract, tessdata, pdfium))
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
            let extractor = bundled_ocr_extractor(app.path().resource_dir()?);
            let state = match extractor {
                Some(extractor) => notes_api::ApiState::with_attachment_extractor(
                    data_dir.join("index.sqlite3"),
                    Arc::new(extractor),
                ),
                None => {
                    eprintln!("OCR resources are unavailable; image/PDF search is disabled");
                    notes_api::ApiState::new(data_dir.join("index.sqlite3"))
                }
            };
            let router = notes_api::router(state);

            let listener = TcpListener::bind("127.0.0.1:0")?;
            listener.set_nonblocking(true)?;
            let address = listener.local_addr()?;
            let pid = std::process::id();
            let base_url = format!("http://{address}");
            let manifest_path = data_dir.join(format!("api-endpoint-{pid}.json"));
            notes_api::write_endpoint_manifest(
                &manifest_path,
                &notes_api::ApiEndpointManifest {
                    schema_version: 1,
                    pid,
                    base_url: base_url.clone(),
                },
            )?;
            tauri::async_runtime::spawn(async move {
                let listener = tokio::net::TcpListener::from_std(listener)
                    .expect("running inside the Tauri async runtime");
                if let Err(error) = axum::serve(listener, router).await {
                    eprintln!("local notes API stopped: {error}");
                }
            });
            app.manage(ApiEndpoint {
                base_url,
                manifest_path,
                pid,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api_base_url])
        .run(tauri::generate_context!())
        .expect("error while running local-first notes");
}

#[cfg(test)]
mod tests {
    use super::bundled_ocr_extractor;
    use std::fs;

    #[test]
    fn finds_ocr_resources_in_the_tauri_resource_subdirectory() {
        let temp = tempfile::tempdir().unwrap();
        let resources = temp.path().join("resources");
        #[cfg(target_os = "windows")]
        let files = [
            "ocr/tesseract.exe",
            "ocr/tessdata/eng.traineddata",
            "pdfium/pdfium.dll",
        ];
        #[cfg(target_os = "linux")]
        let files = [
            "ocr/tesseract",
            "ocr/tessdata/eng.traineddata",
            "pdfium/libpdfium.so",
        ];
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        let files = [
            "ocr/tesseract",
            "ocr/tessdata/eng.traineddata",
            "pdfium/libpdfium.so",
        ];

        for file in files {
            let path = resources.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"fixture").unwrap();
        }

        assert!(bundled_ocr_extractor(temp.path().to_path_buf()).is_some());
    }
}
