# Foldown v1.4.0

This release rolls up everything since v1.2.3, including the 1.3.0 work that was never published.

## Highlights

- **PDF export.** A new **Export PDF** toolbar action writes the open document straight to a PDF. Rendering goes through the same preview pipeline the editor uses, via a hidden WebView2 window and its native `PrintToPdf` API, so there is no print dialog, no external tool, and no extra runtime dependency. Unsaved edits are included; frontmatter is not.
- **Single-file mode.** Opening a `.md` file from Windows Explorer now starts an isolated single-file session showing only that file. It does not index the parent folder or add it to recent workspaces. Opening a workspace explicitly still gives you the full tree.
- **Workspace Insights.** Wiki links and backlinks, YAML frontmatter tags, and a workspace health scan that reports broken links and missing assets.
- **Document outline.** A live, clickable outline of the current document's headings for jumping around long files.
- **Selection AI actions.** Select text and run an AI action on just that selection, then review the proposal before it is applied.
- **Local version history.** Automatic local snapshots of your documents with diffing and restore.
- **Image assets.** Drag images into the editor to copy them into the workspace `assets/` folder and insert a Markdown image reference, rendered live in Preview.

## Security

- Fixed an arbitrary local file disclosure reachable through a crafted Markdown image reference. Protocol-relative image `src` values are now neutralized, local image paths are resolved before sanitization, and the asset protocol is scoped to the active workspace instead of the whole filesystem.

## Fixes

- History restore compared against unsaved editor content instead of the last-saved content.
- Insights panel navigation used a workspace-relative path where an absolute path was required.
- Images dropped from Explorer used the wrong relative path for documents outside the workspace root.
- Outline heading offsets were wrong on CRLF documents.
- The workspace health scan did not URL-decode reference targets.
- The AI assistant no longer errors when the active document has been deleted.
- Workspace tags now refresh after file changes.
- The health scan no longer flags non-Markdown parentheses as links.

## Performance

- The hidden PDF export window is reused across exports instead of being recreated each time, and is closed when the export finishes.
- Document outline extraction is memoized, and history snapshot and save writes run in parallel on autosave.

## Downloads

Download the Windows installer (`Foldown_1.4.0_x64-setup.exe`) or the standalone executable (`Foldown_1.4.0_x64.exe`) from this release.
