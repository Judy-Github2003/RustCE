# RustCE

RustCE compares numerical readings over time and inspects local files. It includes a Windows desktop application, a Rust library, a command-line interface and a read-only MCP server.

[Download for Windows x64](https://github.com/Judy-Github2003/RustCE/releases/latest) · [中文说明](docs/zh-CN.md) · [Data contracts](docs/contracts.md) · [Scope and references](docs/reference.md)

![RustCE start screen with an empty table input and an Open file button](docs/preview.png)

## Windows desktop

Extract the entire release ZIP and open **rustce-studio.exe**. Keep the WebView2 loader DLL beside the executable. The desktop requires the Microsoft Edge WebView2 Runtime. The interface starts in Chinese. Select **EN** to switch to English.

**Filter values** opens with an empty input area. Type or paste a table and select **Start filtering**, or open or drop a CSV, TSV, TXT or JSON file. Each row represents one reading. Keep columns in the same order and omit headers. Once data is loaded, you can edit rules, add readings, star columns, export the setup or clear the workspace.

**Byte comparison** shows differences at matching offsets. **Byte inspector** displays hex, ASCII and typed readings. **Decode fields** uses a layout you define. Each byte input supports up to 1 MiB.

## Interfaces and data handling

| Interface | Scope |
| --- | --- |
| Desktop | Numerical filtering, byte comparison, inspection and field decoding |
| Rust library and CLI | All [data operations](docs/contracts.md), including record comparison, event timelines and flat label interchange |
| MCP | The same operations over standard input and output. An optional tool list limits discovery and calls. |

The Windows CLI and MCP executable is **rustce.exe**. RustCE analyzes supplied data locally. It does not access live processes, run imported scripts or contact a model provider. An MCP client controls which data it sends outside the machine.

## Build and test

Use a current stable Rust toolchain with edition 2024 support. For a complete Windows build, run [scripts/build-windows.ps1](scripts/build-windows.ps1) in PowerShell. It verifies the x64 WebView2 loader, tests the desktop, and then builds the application without the test driver. See [build requirements](docs/build.md).

| Target | Command |
| --- | --- |
| Library, CLI and MCP server | `cargo build --locked --release` |
| Windows desktop and CLI | `./scripts/build-windows.ps1` |
| Rust tests | `cargo test --locked --release` |
| Formatting | `cargo fmt --all --check` |
| Lints | `cargo clippy --locked --all-targets -- -D warnings` |

The [MCP protocol tests](tests/mcp.mjs) require Node.js 20 or later and the path to the built CLI. Files in `tests/fixtures/` are development inputs. The Windows release ZIP contains the executables, loader DLL, license and manifest. Documentation is available in the [online repository](https://github.com/Judy-Github2003/RustCE).

## License

RustCE's original code is available under the [MIT License](LICENSE). Dependencies retain their own licenses. RustCE is independent of Cheat Engine and ImHex.
