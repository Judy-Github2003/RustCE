# Feature scope and references

RustCE independently implements numerical comparisons and local file inspection. Its inputs are data the user supplies. The project uses **Cheat Engine 7.7 as a reference for documented features**. The public sources reviewed on 13 December 2026 do not identify the exact source revision of the Windows 7.7 release.

## What the version evidence establishes

| Source | Finding |
| --- | --- |
| [Cheat Engine release notes](https://www.cheatengine.org/) | The 29 May 2026 announcement covers 7.7 for Windows, Mac and Linux. It mentions later patches, per-table settings, text previews, Markdown viewing, binary fields and AI extensions. The 7.6 notes from January and February 2025 describe linked hex and structure views, sortable columns and display improvements. |
| [Official downloads](https://www.cheatengine.org/downloads.php) | The page lists Windows and Mac as 7.7 and Linux as 7.7.3.1. It links to the repository without identifying a Windows build commit. |
| [Public master snapshot](https://github.com/cheat-engine/cheat-engine/commit/ec45d5f47f92a239ba0bf51ec5d04a7509c3fd37) | The commit dates to 19 April 2025. The [main unit](https://github.com/cheat-engine/cheat-engine/blob/ec45d5f47f92a239ba0bf51ec5d04a7509c3fd37/Cheat%20Engine/MainUnit2.pas#L23-L24) contains 7.51 and 7.5.1. The [project metadata](https://github.com/cheat-engine/cheat-engine/blob/ec45d5f47f92a239ba0bf51ec5d04a7509c3fd37/Cheat%20Engine/cheatengine.lpi#L12-L33) reports 7.5 and build 7712. These fields alone cannot identify a shipped build. |
| [Tags](https://github.com/cheat-engine/cheat-engine/tags) and [releases](https://github.com/cheat-engine/cheat-engine/releases) | Neither list contained 7.7 at review time. [Release 7.5](https://github.com/cheat-engine/cheat-engine/releases/tag/7.5) serves only as a historical reference. |

A separate read-only check of three Windows application executables found the same product version, **7.7**, and file version, **7.7.0.10621**, in all three. These values identify the files examined. They do not establish a source commit or the version of every package distributed under the 7.7 label.

## What RustCE supports

| Interaction studied | RustCE implementation and limits |
| --- | --- |
| [Successive comparisons and previous values](https://github.com/cheat-engine/cheat-engine/blob/ec45d5f47f92a239ba0bf51ec5d04a7509c3fd37/Cheat%20Engine/MainUnit.lfm#L1659-L1791) | [Numeric comparison](scan.md) filters columns across supplied frames. Users can revisit a round, choose an earlier reference and pin columns. RustCE has no live process access. |
| Linked views and binary fields in the 7.6 and 7.7 notes | Users define [record layouts](contracts.md) and can open a decoded field in the byte inspector. RustCE does not infer layouts from symbols or provide a Markdown table viewer. |
| [ImHex hex editor](https://docs.werwolv.net/imhex/views/hex-editor), [data inspector](https://docs.werwolv.net/imhex/views/data-inspector) and [bookmarks](https://docs.werwolv.net/imhex/views/bookmarks) | The [desktop inspector](../ui/inspect.js) links a selected offset to typed readings. Selecting an available type highlights its byte width. Bookmarks last for the current input. The inspector cannot edit the original file. |
| [ImHex difference view](https://docs.werwolv.net/imhex/views/diffing) | [Byte comparison](bytes.md) compares equal offsets and counts unmatched trailing bytes. It returns the first 256 changed ranges and totals for the entire input. It cannot realign data after a middle insertion. |
| Table interchange | [Label import and export](contracts.md#flat-labels) support flat group labels in a restricted CT v45 XML format. Full tables, active entries and scripts are outside the supported format. |

The ImHex review covered the [documentation snapshot](https://github.com/WerWolv/Documentation/tree/c86275e60ad926ced06cc4e06ccff4c68f09ade3/content/docs/imhex/views), [type selection](https://github.com/WerWolv/ImHex/blob/752e4f2afbd77b019120d05e22bd779083f6d848/plugins/builtin/source/content/views/view_data_inspector.cpp#L599-L620) and [navigation between differences](https://github.com/WerWolv/ImHex/blob/752e4f2afbd77b019120d05e22bd779083f6d848/plugins/diffing/source/content/views/view_diff.cpp#L287-L359). These observations describe interaction patterns. They establish no compatibility with ImHex projects or plugins.

## AITools and the model boundary

The [AITools snapshot](https://github.com/cheat-engine/AITools/tree/0df078d4c37fc58170ccb5c11c10265f5982ac85) dates to 3 December 2026, after the 7.7 announcement. Its [tool definitions](https://github.com/cheat-engine/AITools/blob/0df078d4c37fc58170ccb5c11c10265f5982ac85/aibase.lua#L510-L558) and [extension manifest](https://github.com/cheat-engine/AITools/blob/0df078d4c37fc58170ccb5c11c10265f5982ac85/loadorder.txt) document that revision only. The review could not establish which revision shipped with 7.7.

The Windows package examined included an AITools manifest listing `aibase.lua` followed by `tools`. The public revision also lists `skills.lua` and `mcpserver.lua`. The packaged extension included an MIT notice crediting Dark Byte in 2026. The two copies of `aibase.lua` differ at the byte level. The hashes alone cannot establish which behaviors differ.

| Origin | SHA-256 of `aibase.lua` |
| --- | --- |
| Windows package examined | `6611E4A8D669F10EAE98E37D1018C3F9F90D601192A56238FDC239E8E3FE6C26` |
| Public AITools commit `0df078d4c37f` | `A83679A8629BEC83ED534265AC1731F5ABD0F5C88C8B26A554E741E5DC05ACD2` |

RustCE exposes compiled, read-only tools over standard input and output. Its [MCP server](../src/mcp.rs) applies the same enabled list to discovery and calls. It does not host a model, load extensions or send data to a provider. The connecting client controls what it forwards.

## Licensing and attribution

The [Cheat Engine FAQ](https://www.cheatengine.org/faq.php) states that the author grants no general source-use license and restricts online publication of modified versions. The separate [AITools MIT license](https://github.com/cheat-engine/AITools/blob/0df078d4c37fc58170ccb5c11c10265f5982ac85/LICENSE) applies to that repository. It does not grant rights to the Cheat Engine host. RustCE's [license](../LICENSE) covers this project's own work. The review used public documents, static source inspection and read-only package checks. RustCE ships independently of upstream code and assets.
