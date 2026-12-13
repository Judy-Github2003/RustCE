# Building RustCE

Use current stable Rust with the 2024 edition. Keep Cargo.lock. The default build produces the library and the CLI with stdio MCP support. The Windows desktop feature embeds static HTML, JavaScript and CSS and uses Windows WebView2 for presentation.

## Windows x64

Install a native x64 Rust toolchain with a compatible linker and resource compiler, the [Microsoft WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) and Node 20 or later for protocol tests. Use PowerShell in the repository root with the native target and no Cargo target override.

```powershell
./scripts/build-windows.ps1
```

The script runs the Rust tests, builds a temporary desktop program with the test driver, verifies WebView2 interaction in a hidden window, rebuilds the release with only the desktop feature and runs two MCP checks. The final directory contains `rustce-studio.exe`, `rustce.exe` and `WebView2Loader.dll`. Keep the loader beside Studio. The helper accepts only the x64 loader matching the locked [Microsoft SDK 1.0.3800.47](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47). Recheck its digest and associated notices whenever upgrading the SDK.

`-SkipTests` builds the release alone. Do not distribute an all-features build. The `desktop-test` feature embeds test input and the UI driver. The published binaries omit it. Include all required third-party notices when redistributing binaries.

## Other builds

```sh
cargo test --locked --release
cargo build --locked --release
node tests/mcp.mjs ./target/release/rustce
node tests/selection.mjs ./target/release/rustce
```

The first release was checked on x86_64-pc-windows-gnullvm. Other targets are unverified. There is no Linux or macOS desktop build in this release.
