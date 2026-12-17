# Contributing to VeloDM

Thank you for your interest in contributing to **VeloDM**! Whether it's a bug report, a new feature, a translation, or a pull request, all contributions are welcome.

## Development Setup

### Prerequisites
- **Node.js** 20+ and `npm`
- **Rust** (stable toolchain via [rustup](https://rustup.rs/))
- **Windows WebView2** (pre-installed on Windows 10/11)

### Running Locally
```powershell
# 1. Install frontend dependencies
npm install

# 2. (Optional) Download yt-dlp & ffmpeg sidecars for the Media Downloader
.\scripts\setup-sidecars.ps1

# 3. Start the Tauri app in development mode
npm run tauri dev
```

### Verification Before Submitting a PR
1. Run `npm run build` (`tsc && vite build`) and ensure zero TypeScript or Vite errors.
2. Run `cargo check --manifest-path src-tauri/Cargo.toml` and `cargo test --manifest-path src-tauri/Cargo.toml`.
3. Test both **English (`EN`)** and **Turkish (`TR`)** UI strings if you modify frontend components (`src/lib/i18n.tsx`).

## Pull Request Guidelines
- Keep PRs focused on a single feature or bug fix.
- Write clear commit messages (e.g., `feat(engine): add adaptive segment stealing`, `fix(ui): preserve scroll position on progress tick`).
- Never commit hardcoded local file paths, credentials, tokens, or binary sidecars (`yt-dlp.exe`, `ffmpeg.exe`).

## Reporting Bugs & Requesting Features
Please use the provided GitHub issue templates for [Bug Reports](.github/ISSUE_TEMPLATE/bug_report.md) and [Feature Requests](.github/ISSUE_TEMPLATE/feature_request.md).
