# Files zetwerk keeps

## The project

A document is UTF-8 Typst source in the directory the writer chose.
Imports, images, bibliographies and styles follow Typst conventions.
Changes to document styles are ordinary Typst rules. Existing documents
keep their font choices. New templates use Source Sans 3.

Saving writes a file beside its destination and replaces it as a unit.
External changes are checked against the saved state. If both versions
changed, resolve the conflict before overwriting either. Use `:w` to
write the source. Journaling and saving are separate operations.

## Settings and private state

`$XDG_CONFIG_HOME/zetwerk/config.toml` defaults to
`~/.config/zetwerk/config.toml`. Settings are TOML, including the
`view`, `ai` and `packages` tables. See the [README](../README.md).

The state root is `$XDG_STATE_HOME/zetwerk`, normally
`~/.local/state/zetwerk`. It can contain private text and unsaved work.
Include it in backups when recovery history or review notes matter.

| Path under the state root | Contents |
| --- | --- |
| `journals/*.journal` | Snapshots, edits, authorship and the undo tree for a source path |
| `places/*.place` | A `zetwerk place 1` header and tagged text records for the view, files, cursor context, marks and search |
| `places/registers` | Shared Vim registers under a `zetwerk registers 1` header |
| `notes/*.notes` | A `zetwerk notes 1` header, source path and review threads |

Notes are tab-separated records. Each thread starts with `note` and
ends with `end`. Fields include byte range, quote, text, author,
question, resolved and unseen flags, and repeated answers. Backslash,
tabs and line breaks are escaped. Notes stay outside the exported page.

## Recovery journal

The filename uses the first 32 hex characters of the BLAKE3 hash of the
path bytes. The file starts with the eight bytes `ZWJOURN1`. Each record
has a little-endian 32-bit payload length and CRC-32 of the payload,
followed by the payload. A one-byte tag selects the record type. State
identifiers, counts, offsets and byte string lengths are little-endian
64-bit integers. Each change includes a byte offset and the old and new
text. The [codec](../crates/zetwerk-core/src/journal.rs) defines the
record order and references the authorship codec.

Replay starts with a snapshot. Push and extend records build history.
Goto and prefer select branches. Saved records identify disk contents.
Credit, marks and map records retain attribution. Recovery stops at an
incomplete or corrupt record. Preserve a copy before investigating a
damaged journal. A journal can be the only copy of the latest edits.

Rendered tiles, previews and downloaded package caches can be rebuilt
from sources and available packages. Keep local packages with the
project or in the Typst data directory.
