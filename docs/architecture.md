# How zetwerk works

Zetwerk edits a Typst source file from its rendered page. A source view,
a page and an agent can all address the same text. One viewer owns the
current revision, selection, layout and pending actions for a window.

| Crate | Responsibility |
| --- | --- |
| `zetwerk` | CLI, settings, replay and the bridge from MCP requests to a viewer |
| `zetwerk-app` | Editor, viewer, winit events, headless driver, interface rendering and GPU compositor |
| `zetwerk-core` | Text changes, branching history, authorship, journal, disk checks and recovery |
| `zetwerk-vim` | Modal key interpreter, tested against a host and a reference editor |
| `zetwerk-typst` | Project snapshots, compilation, fonts, package access and mapping between source and page |
| `zetwerk-render` | Rasterizing pages and planning visible tiles |
| `zetwerk-predict` | Early layout updates while a full compile is pending |
| `zetwerk-language` | Spelling and grammar |
| `zetwerk-mcp` | MCP protocol, tools and requests |
| `zetwerk-corpus`, `zetwerk-spikes` | Example inputs, measurements and experiments |

## From a key to a frame

The window translates input into key presses, text and pointer events.
The headless driver uses the same viewer. Vim describes changes through
its host. The document validates changes against the old text and records
the edit before accepting it. Compilation and rasterization workers return
results to the window. A revision identifies which text a result describes.

The viewer builds a scene of textured rectangles and missing tiles. The
compositor reuses textures by identity. The paper map limits reading-mode
colour changes to the document. The bar and layer use logical pixels scaled
by the display and UI setting. Page zoom is independent. See
[the rendering decision](adr/0001-rust-desktop.md).

## Boundaries

Keep the rules for changes, history and key interpretation testable with
values alone. The existing core package also contains disk and journal
adapters. Its document coordinates both. Window and headless rendering
share the app crate. This keeps changes to the UI independent of the
journal format and the protocol.

Agent tools reach the same document through the bridge. A live edit
carries an author and a revision. A proposal waits for review. The bridge
and viewer enforce access and save rules. A transport change should never
change what a document permits.

See [file formats](file-format.md) for recovery and
[performance](performance.md) for the release measurements.
