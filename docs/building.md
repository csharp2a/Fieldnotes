# Build and installer delivery

The project is alpha software. Release installers are built on GitHub Actions; do not run release builds on a developer workstation. The workflows run on pushes to `main` when app/core files change, and can also be started manually with `workflow_dispatch`.

| Workflow | Runner | Outputs | Artifact name | Retention |
|---|---|---|---|---|
| [Build Linux packages](../.github/workflows/linux-packages.yml) | Ubuntu 24.04 x64 | `.deb`, `.AppImage`, `notes-mcp` | `markdown-notes-linux-x64` | 14 days |
| [Build Windows MSI](../.github/workflows/windows-msi.yml) | Windows x64 | `.msi`, `notes-mcp.exe` | `markdown-notes-windows-x64-msi` | 14 days |

To download an installer, open the successful workflow run in the repository’s **Actions** tab and download its artifact. Artifacts are temporary CI outputs, not permanent releases. Public-repository standard GitHub-hosted runners are free; the repository stays public to use that allowance.

The workflows stage Tesseract runtimes and a pinned PDFium release/English OCR model before testing and packaging. The Windows Tesseract installer is pinned by version and SHA-256; Linux Tesseract comes from the Ubuntu 24.04 package repository. The MCP artifacts include a sibling `resources/` directory; keep it beside `notes-mcp`/`notes-mcp.exe`. The desktop installers embed the same resources through Tauri’s resource bundle. PDFium’s upstream binary archive has a `LICENSE` and a `licenses/` directory; the workflows verify archive hashes and copy those notices into the packaged resources. See [third-party license notes](third-party-licenses.md) for direct component licenses and the remaining transitive-license scope.

The Linux workflow runs `cargo test --workspace --locked` before packaging. The OCR integration test uses an injected extractor to verify that derived attachment text is searchable and source bytes are unchanged. The workflow also checks the Tesseract version and that the pinned English model is present; packaged runtime behavior still needs final artifact validation on supported Linux/Windows machines.

## Versioning

The app uses Semantic Versioning with prerelease identifiers. Keep the same app version in these files:

- `apps/desktop/package.json`
- `apps/desktop/src-tauri/tauri.conf.json`
- `apps/desktop/src-tauri/Cargo.toml`
- Production crates in `crates/*/Cargo.toml`
- Matching local-package entries in the root `Cargo.lock`

Use versions such as `0.1.0-alpha.11` while alpha behavior is changing. Windows MSI requires a numeric four-part ProductVersion, so `bundle.windows.wix.version` maps this alpha to `0.1.0.11`; increase its final field for each subsequent alpha build. Keep spike snapshots independent. When cutting a version, update `CHANGELOG.md`, commit the version change, verify both platform workflows, and then tag the same commit as `v<version>`. Do not mark an alpha as stable.

## Local development

Local development remains supported (`pnpm tauri dev` from `apps/desktop`), but local release packaging is intentionally not the project’s distribution path. GitHub Actions is the release-build source of truth.

## Known alpha risks

- Craig reports the installed `0.1.0-alpha.10` Windows MSI and Phase 0 tests are validated. CI packaging alone does not establish runtime behavior; validate future MSI builds on Windows.
- OneDrive synchronization behavior needs multi-device testing; the app does not provide sync.
- OCR indexing is implemented on `main`; installed-package OCR runtime validation remains outstanding. Web clipping, the LAN/phone service, and broader MCP note operations are not implemented yet.
