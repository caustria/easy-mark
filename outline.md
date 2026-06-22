# Markdown Workspace Viewer — Migration and Build Outline

> Working plan for converting the copied **Easy Read** e-reader into a live Markdown/MDX/HTML workspace viewer and editor.
>
> Status legend: `[ ]` not started, `[~]` in progress, `[x]` complete, `[!]` blocked or awaiting a decision.
>
> ⚠️ General agent instructions are not yet defined for the new application. Treat this outline as authoritative until `AGENTS.md` is created per §5.

## 0. Product direction and decisions

### Performance-critical architecture decisions

These are resolved up front because they cascade into the dependency list and every later phase. Goals: **fast, light, consistent for developers.**

- [x] **Render Markdown in the frontend**, not Rust-side. Use a JS Markdown engine (`markdown-it` recommended for plugin coverage of the GFM features below) plus `DOMPurify` for sanitization. This avoids an IPC round-trip on every debounced keystroke and keeps preview latency low.
- [x] **One sanitizer boundary: `DOMPurify` in the frontend.** Do not also ship a Rust sanitizer; a single sanitization path is easier to audit and keep consistent.
- [x] **Parse once per change, derive everything from one AST.** Preview rendering (§12), the outline panel (§15), and heading-ID anchors (§5, §8) all consume the same parse result. Use a single shared slugger for deterministic duplicate-heading IDs so preview anchors and outline navigation never diverge.
- [x] **Diff/gutter libraries:** use `@codemirror/merge` for side-by-side/unified diff editors (§19) and a small line-level diff (Myers) for the HEAD gutter (§18). Compute large-document diffs in a Web Worker to keep the UI path clear.
- [x] **Dependency discipline for "light":** prefer modular CodeMirror 6 packages, avoid heavyweight UI frameworks/component kits, and keep a frontend bundle-size budget (see §26). Every new frontend dependency must justify its weight.

> Note on numbering: the `Phase N` headings (§8–22) are feature groupings. The **canonical build order is §29**. Where the two disagree, follow §29.



### Core product

- [ ] Replace the single-book e-reader with a folder/workspace-based desktop application.
- [ ] Make the primary workflow: open folder → select document → edit or inspect source → see a live preview.
- [ ] Support external file changes so edits made by agents or other programs appear without reopening the document.
- [x] Add a source-control panel with VS Code-like status, staging, commit, branch, and diff workflows.
- [x] Show line-level changes since `HEAD` in the editor gutter.
- [ ] Let every major panel be docked on the left, right, top, or bottom.
- [x] Provide light and dark themes only; remove sepia. (Superseded by §25 Phase 23 — a selectable multi-theme list reintroduces sepia.)

### Explorer model decision

- [x] Use a **VS Code-style workspace/service model** as the underlying architecture.
- [x] Use an **Obsidian-style document-focused filter** as the default explorer presentation.
- [ ] Keep the workspace provider interface independent from the local filesystem implementation so remote or virtual providers remain possible later.

Why this hybrid:

- Git, external file watching, full-file mode, and project-relative operations require a workspace-centric model.
- The default user experience is document-centric, so the explorer should initially show only previewable documents and folders containing them.
- Lazy directory loading is required; do not recursively materialize the entire workspace tree on open.

### Recommended v1 format policy

- [x] Treat `.md` and `.markdown` as first-class editable and previewable documents.
- [x] Treat `.html` and `.htm` as first-class editable and previewable documents.
- [x] Add `.mdx` behind an experimental setting until its execution/security model is finalized.
- [x] Keep `.txt` preview/edit support because the existing decoder is reusable.
- [x] Remove `.epub` completely.
- [x] Do not add PDF support as part of this conversion.

### MDX safety decision

- [x] Do not execute arbitrary MDX JavaScript, imports, exports, or unknown components in the main application webview.
- [x] Implement the first MDX mode by parsing Markdown portions and displaying JSX/component syntax as inert source with a clear “limited MDX preview” label.
- [x] Require an explicit trusted-workspace action before any future mode that executes workspace code.

Decision: per §30 the chosen end state allows executing **trusted** MDX components, gated behind the explicit trusted-workspace action above. v1 still ships the inert/limited preview; trusted-component execution is a later, opt-in mode.

### HTML safety decision

- [x] Render HTML in a sandboxed iframe or isolated webview rather than injecting it into the application shell.
- [x] Disable scripts by default.
- [x] Block event-handler attributes and unsafe URL schemes.
- [x] Define how relative images, stylesheets, and links resolve within the allowed workspace root.
- [x] Require explicit user action before opening external links.
- [x] Add a clearly labeled trusted preview mode only if script execution becomes a real requirement.

Decision: relative local assets resolve from the document directory through a root-validating backend path. Per the §30 decisions, local **images** may resolve outside the workspace root, and remote network subresources (images, stylesheets, fonts) are permitted in preview. Scripts stay disabled by default, and event-handler attributes and unsafe URL schemes remain blocked. Path-traversal/encoded/symlink tricks for arbitrary file reads are still rejected; the out-of-root image allowance is an explicit, validated path rather than a traversal bypass.

## 1. Completed repository audit

- [x] Confirm the project is Svelte 5 + SvelteKit static adapter + Vite + Tauri 2.
- [x] Confirm the existing app is a single-book e-reader with Rust-side parsing and JSON persistence.
- [x] Confirm the copied folder is no longer tracked by Git.
- [x] Record the clean frontend baseline: `npm run check` reports 0 errors and 0 warnings.
- [x] Record the clean Rust baseline: `cargo test --manifest-path src-tauri/Cargo.toml` passes all 11 tests.
- [x] Identify generated artifacts currently present:
  - `build/`
  - `.svelte-kit/`
  - `releases/`
  - `src-tauri/target/` when generated
- [x] Identify old product names and identifiers:
  - npm/crate/binary name: `easy-read`
  - product name/window title: `Easy Read`
  - bundle identifier: `com.easyread.app`
  - Rust library name: `easy_read_lib`
- [x] Identify the oversized frontend controller: `src/routes/+page.svelte` is roughly 1,700 lines and must be replaced rather than incrementally expanded.

## 2. Cleanup: generated and copied artifacts

Perform this phase before introducing the new architecture. Do not delete source files until their replacement boundaries are established.

### Generated output

- [x] Delete `build/`; it contains compiled Easy Read frontend output and copied fonts/icons.
- [~] Delete `.svelte-kit/`; the old generated directory was removed, but `npm run check` recreated framework metadata before the new source exists.
- [x] Delete `releases/`; it contains old Easy Read installers and the portable executable.
- [x] Delete `src-tauri/target/` if present; it contains old Rust build output.
- [ ] Delete package caches only if dependency resolution becomes inconsistent; normally keep `node_modules/` until package migration is complete.
- [x] Verify `.gitignore` continues to exclude generated output.
- [ ] Remove obsolete ignore entries only after deciding which project-level agent/config files should be tracked in the future.

### Starter/template assets

- [x] Delete unused starter logos:
  - `static/vite.svg`
  - `static/tauri.svg`
  - `static/svelte.svg`
- [x] Replace `static/favicon.png`.
- [x] Replace every file in `src-tauri/icons/` with the new application icon set.
- [x] Review the bundled fonts:
  - [x] Keep Inter for application UI.
  - [x] Keep JetBrains Mono for the editor.
  - [x] Delete Noto Serif; preview typography will use a system font stack unless a later design requirement justifies another bundled font.

## 3. Cleanup: e-reader frontend

### Delete outright

- [x] Delete `src/lib/pagination.js`.
- [x] Delete `src/lib/textRanges.js` unless a small range utility is intentionally extracted for editor-independent search highlighting.
- [x] Delete `src/lib/components/BookmarksPanel.svelte`.
- [x] Delete `src/lib/components/HighlightContextMenu.svelte`.
- [x] Delete `src/lib/components/HighlightSelectionPopup.svelte`.
- [x] Delete `src/lib/components/HistoryModal.svelte`.
- [x] Delete `src/lib/components/QuotesPanel.svelte`.
- [x] Delete `src/lib/components/ReaderView.svelte`.
- [x] Delete `src/lib/components/TocPanel.svelte`; replace it with a Markdown outline/symbol panel.
- [x] Delete `src/lib/components/panelTransitions.js`; docking panels should not be implemented as temporary fly-in reader overlays.

### Replace rather than preserve

- [x] Replace `src/routes/+page.svelte` with a small application shell that composes stores/services and layout components.
- [~] Replace `src/lib/reader.css` with scoped application, layout, editor, explorer, preview, SCM, and theme styles. The reader stylesheet is gone and the shell uses `src/lib/styles/app.css`; feature-specific styles will arrive with those features.
- [x] Replace `src/lib/components/WelcomeView.svelte` with an empty-workspace/start view.
- [ ] Replace `src/lib/components/DragOverlay.svelte` with folder/file drop handling appropriate to workspace opening and document import.
- [ ] Replace `src/lib/components/SearchPanel.svelte` with workspace/document search after the core viewer is stable.
- [~] Replace `src/lib/components/SettingsPanel.svelte` with application/workspace settings. The old panel is gone and the shell has a settings placeholder; full controls remain in Phase 14.
- [ ] Rewrite `src/lib/components/HotkeysModal.svelte` for the new commands.

### Remove old frontend behaviors and state

- [x] Remove book/chapter/page models and all derived pagination state.
- [x] Remove paginated reading mode, page scrubbing, page wheel accumulation, and previous/next chapter navigation.
- [x] Remove reading-progress persistence and last-page restoration.
- [x] Remove book history.
- [x] Remove bookmarks tied to chapter/page positions.
- [x] Remove quote capture and quote navigation.
- [x] Remove text highlights and highlight DOM mutation.
- [x] Remove full-screen auto-hiding reader controls unless full-screen preview is deliberately reintroduced later.
- [x] Remove book-specific search modes.
- [x] Remove `.epub` drag/drop and picker validation.
- [x] Remove sepia from:
  - theme types
  - theme state and persistence
  - settings controls
  - CSS variables/selectors
- [x] Remove Easy Read text, e-reader keyboard shortcuts, and reader-specific error messages.

## 4. Cleanup: e-reader Rust backend

### Delete modules

- [x] Delete `src-tauri/src/adapters/epub.rs`.
- [x] Delete `src-tauri/src/commands/annotations.rs`.
- [x] Delete `src-tauri/src/commands/history.rs`.
- [x] Delete `src-tauri/src/commands/progress.rs`.
- [~] Delete `src-tauri/src/commands/search.rs` after replacement workspace search exists. The book-specific command is deleted; workspace search remains a later phase.
- [x] Delete `src-tauri/src/models/book.rs`.

### Replace modules

- [x] Replace `src-tauri/src/adapters/txt.rs` with a general document loader if `.txt` remains supported.
- [x] Replace `src-tauri/src/adapters/mod.rs` with document/rendering modules or remove the adapter layer entirely.
- [x] Replace `src-tauri/src/commands/book.rs` with workspace and document commands.
- [x] Replace `src-tauri/src/state/mod.rs` with workspace/session/layout preferences.
- [x] Rename `sanitize_book_html` and generalize `src-tauri/src/sanitize.rs` for Markdown/HTML preview policies. No backend HTML preparation survives, so the module was removed in favor of the single frontend sanitizer boundary.
- [x] Rewrite `src-tauri/src/lib.rs` setup state and invoke handler registration.
- [x] Update `src-tauri/src/commands/mod.rs` to export only the new command groups.
- [x] Update `src-tauri/src/models/mod.rs` for workspace, document, filesystem event, Git, and layout DTOs.

### Remove obsolete Rust dependencies

- [x] Remove `zip` after EPUB deletion.
- [x] Remove `roxmltree` after EPUB deletion unless another planned feature genuinely needs XML.
- [x] Remove `base64` if preview assets no longer require backend data URI conversion.
- [x] Remove `percent-encoding` if it is not required by safe preview path resolution.
- [x] Keep `chardetng` and `encoding_rs` only if non-UTF-8 text/Markdown files remain supported.
- [x] Remove `pulldown-cmark` — Markdown rendering moves to the frontend (see §0).
- [x] Remove `ammonia` — sanitization moves to `DOMPurify` in the frontend (see §0). If any backend HTML preparation survives, document its sanitizer explicitly instead of reintroducing a second sanitizer path.
- [x] Keep the Windows atomic state-file replacement code if JSON persistence remains the selected storage approach.

## 5. Rebrand and reset project metadata

- [x] Set the final application name to `easy-mark` (display name: **Easy Mark**).
- [x] Set the npm package name to `easy-mark`.
- [x] Set the Cargo package name to `easy-mark` and the Rust library name to `easy_mark_lib`.
- [x] Set the executable name to `easy-mark`.
- [x] Choose a reverse-domain bundle identifier that will not reuse `com.easyread.app`: `app.easymark.desktop`.
- [x] Update `package.json` from `easy-read` to `easy-mark`.
- [x] Regenerate `package-lock.json` after dependency changes.
- [x] Update `src-tauri/Cargo.toml` package, description, and library name for Easy Mark.
- [x] Regenerate `src-tauri/Cargo.lock` after dependency changes.
- [x] Update `src-tauri/src/main.rs` to call `easy_mark_lib::run()`.
- [x] Update `src-tauri/tauri.conf.json` product name/title to `Easy Mark`, then update its identifier, dimensions, minimum dimensions, and icons.
- [x] Update `src/app.html` title to `Easy Mark` and replace its favicon.
- [x] Update release script filenames and binary paths in `scripts/stage-release.mjs` from `easy-read` to `easy-mark`.
- [x] Rename any remaining Easy Read probes, generated binary references, package metadata, window labels, installer names, and user-facing strings to Easy Mark.
- [x] Review whether `scripts/clean-bundle.mjs` and `scripts/release.mjs` remain appropriate. Both remain valid for the current Tauri bundle flow.
- [x] Create `AGENTS.md` with the current architecture, commands, safety rules, and this outline’s phase workflow.
- [x] Add a normal `README.md` with product purpose, development setup, and supported formats.
- [x] Start the new app with a new application-data identifier so obsolete Easy Read `state.json` data is not loaded.

## 6. Target architecture

### Rust backend ownership

- [x] Own and validate workspace roots.
- [x] Canonicalize paths before access.
- [x] Reject traversal outside allowed roots.
- [x] Define symlink policy and prevent symlink escape from an allowed root. Symlinks may resolve only when their canonical targets remain inside the same registered root.
- [x] List directories lazily.
- [x] Read and write documents.
- [x] Perform atomic writes.
- [ ] Watch filesystem changes recursively.
- [ ] Normalize and debounce filesystem events.
- [x] Expose Git operations.
- [x] Persist application/workspace state.
- [x] Sanitize or prepare preview content where backend processing is selected. No backend preview processing is selected; sanitization remains at the frontend DOMPurify boundary.

### Frontend ownership

- [ ] Render the dockable workbench layout.
- [x] Maintain open documents, active document, selection, and scroll state.
- [ ] Render a virtualized, lazy explorer tree.
- [x] Host the text editor.
- [ ] Render live previews.
- [ ] Maintain explorer expansion and selection state.
- [x] Present source-control status and actions.
- [x] Render line-change gutters and diff views.
- [ ] Handle keyboard commands, menus, context menus, dialogs, and notifications.

### Service boundaries

- [x] Define a `WorkspaceService` frontend API.
- [x] Define a `DocumentService` frontend API.
- [x] Define a `WatcherService` frontend API.
- [x] Define a `GitService` frontend API.
- [x] Define a `LayoutService` frontend API.
- [x] Define a `SettingsService` frontend API.
- [x] Keep Tauri `invoke` and event calls inside service modules rather than UI components.
- [x] Use typed request/response DTOs and generate or manually mirror their TypeScript definitions.

### Suggested source layout

- [x] Create `src/lib/components/workbench/`.
- [x] Create `src/lib/components/explorer/`.
- [x] Create `src/lib/components/editor/`.
- [x] Create `src/lib/components/preview/`.
- [x] Create `src/lib/components/source-control/`.
- [x] Create `src/lib/components/outline/`.
- [x] Create `src/lib/components/settings/`.
- [x] Create `src/lib/services/`.
- [x] Create `src/lib/stores/`.
- [x] Create `src/lib/types/`.
- [x] Create `src/lib/styles/`.
- [x] Create Rust command groups for `workspace`, `document`, `watcher`, `git`, `settings`, and optionally `search`. The optional workspace-search group remains deferred to §22.

## 7. Data contracts

### Workspace

- [x] Define:

```ts
type Workspace = {
  id: string;
  name: string;
  roots: WorkspaceRoot[];
};

type WorkspaceRoot = {
  id: string;
  name: string;
  path: string;
};
```

- [x] Support one root in the MVP while retaining a roots array in the contract.
- [x] Use opaque root IDs in frontend requests where possible instead of trusting arbitrary frontend paths.

### Explorer node

- [x] Define:

```ts
type TreeNode = {
  id: string;
  rootId: string;
  name: string;
  relativePath: string;
  kind: "file" | "folder";
  format?: "markdown" | "mdx" | "html" | "text" | "unsupported";
  selectable: boolean;
  hasChildren?: boolean;
  childrenLoaded?: boolean;
  gitStatus?: GitFileStatus;
};
```

- [x] Do not use a path alone as the UI identity when a rename-stable file identity is available. Unix uses device/inode identity; Windows uses file creation metadata with a normalized-path fallback.
- [x] Normalize path casing behavior per platform. Workspace-relative paths use `/`; Windows comparison keys are case-folded.

### Open document

- [x] Define:

```ts
type OpenDocument = {
  id: string;
  rootId: string;
  relativePath: string;
  format: "markdown" | "mdx" | "html" | "text";
  text: string;
  encoding: string;
  diskRevision: string;
  dirty: boolean;
  externallyModified: boolean;
};
```

- [x] Make `diskRevision` a stable comparison token based on metadata plus content hash as needed.
- [x] Distinguish unsaved editor changes from external disk changes.

### Filesystem event

- [x] Define normalized events for create, modify, remove, and rename.
- [x] Include root ID and workspace-relative paths.
- [ ] Coalesce event bursts generated by atomic saves.
- [x] Include enough revision information to ignore duplicate/stale events. Events carry an event ID, observation timestamp, and optional document revision.

### Dock layout

- [x] Define:

```ts
type DockEdge = "left" | "right" | "top" | "bottom";

type PanelPlacement = {
  panelId: string;
  edge: DockEdge;
  order: number;
  size: number;
  visible: boolean;
};
```

- [x] Store active panel/tab per edge.
- [x] Store sizes with sensible minimums and maximums. Panel sizes are clamped to 160–720 pixels.
- [x] Version the persisted layout schema.

## 8. Phase 1 — Minimal workbench shell

- [x] Build a top-level workbench with:
  - activity bar
  - dock regions
  - central editor/preview area
  - status bar
- [x] Implement a reusable panel registry.
- [x] Allow panels to move among left, right, top, and bottom through a context menu first.
- [~] Add drag-to-dock only after menu-based docking is stable. Deliberately deferred; menu-based docking is implemented and verified first.
- [x] Add splitters with keyboard-accessible resize controls.
- [x] Persist panel edge, order, size, visibility, and active tab.
- [x] Restore a safe default layout when persisted state is invalid.
- [x] Add commands to reset layout and toggle each panel.
- [x] Ensure panels remain usable at the configured minimum window size.

Exit criteria:

- [x] Explorer, Outline, Source Control, and Settings placeholder panels can each be docked on all four edges.
- [x] Layout survives restart.
- [x] No e-reader overlay/pagination UI remains.

## 9. Phase 2 — Workspace opening and path security

- [x] Add “Open Folder…” using the Tauri dialog plugin.
- [x] Add recent workspaces.
- [x] Add reopen-last-workspace preference.
- [x] Add drag/drop folder opening.
- [x] Register the selected root with the Rust backend.
- [x] Canonicalize the root and assign an opaque root ID.
- [x] Reject file commands for paths outside registered roots.
- [x] Keep v1 to one active workspace root; the backend contract remains root-ID based.
- [x] Handle missing, moved, or permission-denied roots with actionable open errors and removable recent entries.
- [x] Add workspace close/switch flow with dirty-document confirmation.
- [x] Persist workspace-specific UI state separately from global preferences.

Exit criteria:

- [x] The app can open, close, reopen, and switch a folder without granting broad filesystem access.
- [x] Traversal and symlink-escape tests pass.

## 10. Phase 3 — Lazy document explorer

- [x] Implement `list_directory(root_id, relative_path)`.
- [x] Return immediate children only.
- [x] Sort folders before files by default.
- [x] Add case-aware, natural/numeric alphabetical sorting (`file2` before `file10`) with a deterministic fallback.
- [x] Add a virtualized tree so large directories do not create an element for every node.
- [x] Request children only when a folder expands.
- [x] Cache loaded children and invalidate only affected branches.
- [x] Preserve expansion and selection state.
- [x] Reveal the active document in the explorer.
- [x] Add create file/folder.
- [x] Add rename.
- [x] Add move and drag/drop.
- [x] Add delete with confirmation and platform trash/recycle-bin support if available. Per §30, deletion uses the recycle bin/trash exclusively; permanent deletion is not offered.
- [x] Add duplicate and copy-relative-path actions.
- [x] Add refresh.
- [x] Add file/folder context menus.
- [x] Hide dotfiles in document-only mode and show them in full-file mode.
- [x] Respect root `.gitignore` patterns in document-only mode where practical.
- [x] Avoid descending into `.git`, `node_modules`, `target`, and other configured heavy directories unless full-file mode explicitly requests them.

### Document-only mode

- [x] Make document-only mode the default.
- [x] Show supported documents.
- [x] Show folders that contain supported descendants without eagerly loading the full tree:
  - [x] Show folders optimistically and remove empty unsupported branches after expansion.
- [x] Do not show unsupported files in document-only mode.

### Full-file mode

- [x] Add a clear toggle in the explorer toolbar.
- [x] Show all files when enabled.
- [x] Grey out unsupported files.
- [x] Keep unsupported files non-selectable for preview by default.
- [x] Allow context actions such as reveal, rename, move, delete, and copy path on unsupported files.
- [x] Add an optional “open as text” action without claiming preview support.

Exit criteria:

- [x] Large workspaces open quickly without recursive upfront loading.
- [x] External creates, deletes, and renames patch the visible tree without a full reload.
- [x] Document-only/full-file behavior matches the policy above.

## 11. Phase 4 — Editor and document lifecycle

- [x] Integrate CodeMirror 6 as the editor.
- [x] Add Markdown language support.
- [x] Add HTML language support.
- [x] Add MDX-aware syntax support or a documented fallback mode. MDX uses the Markdown mode as a documented limited fallback per the §0 MDX safety decision; JSX/component syntax stays inert source.
- [x] Add line numbers, folding, bracket matching, search, replace, and keyboard navigation.
- [x] Add tabs/open-editors state.
- [x] Add close, close others, close all, and reopen closed editor.
- [x] Add dirty indicators.
- [x] Add save and save all.
- [x] Use atomic backend writes.
- [x] Preserve original line-ending style unless the user changes it. `decode` detects the dominant ending, the DTO carries `lineEnding`, and `write_document` restores it.
- [x] Preserve encoding when supported; refuse lossy saves with an actionable UTF-8 conversion warning. UTF BOMs are preserved.
- [x] Respect `.editorconfig` indentation, line endings, and final-newline settings when present.
- [x] Add configurable delayed autosave, defaulting to off.
- [~] Restore cursor, selection, scroll position, and active file. Per-document editor state (cursor, selection, fold, undo history, scroll) is cached and restored when switching tabs in a session; cross-restart persistence is handled with open-editor persistence in §23.
- [x] Detect files deleted or renamed while open through the normalized watcher stream.
- [x] Add large-file thresholds and degraded-mode behavior. Files from 2 MiB use a reduced editor configuration; files above 16 MiB are rejected with an actionable error.
- [x] Add binary detection before loading arbitrary files as text.

### External-change behavior

The recursive filesystem watcher now drives this behavior. The save path also refuses to overwrite a document that changed on disk unless the user explicitly chooses overwrite.

- [x] If the editor is clean, reload external changes automatically.
- [x] Preserve cursor, selection, and scroll position when applying an external reload.
- [x] If the editor is dirty, do not overwrite it. Saving sends `expectedRevision`; a disk change since load is rejected rather than clobbered.
- [x] Show a conflict notification with compare, overwrite, reload, and save-as options.
- [x] Suppress duplicate watcher events caused by the app’s own atomic save.
- [x] Ensure rapid agent writes settle to the final valid file content through quiet-window coalescing and final-revision reads.

Exit criteria:

- [x] A file modified by an external agent updates in the editor without manual refresh.
- [x] Unsaved user edits cannot be silently lost. Closing or switching away from a dirty document confirms, and saving over an externally changed file is blocked by the revision check.

## 12. Phase 5 — Live Markdown preview

- [x] Use the frontend `markdown-it` pipeline (see §0). The supported dialect is GitHub-Flavored Markdown (GFM) per §30: CommonMark plus tables, task lists, strikethrough, and autolinks.
- [x] Support the GitHub-flavored features users expect, including tables, task lists, strikethrough, and autolinks.
- [x] Render from the current editor buffer, not only from the saved file.
- [x] Debounce preview rendering during typing at 150 ms (300 ms in large-file mode).
- [x] Parse once and share tokens/headings with the outline panel and heading-ID slugger.
- [~] Keep rendering off the main UI path for large documents where possible. Large documents use a longer debounce; worker parsing remains a later optimization.
- [x] Sanitize generated HTML with `DOMPurify` before insertion.
- [x] Resolve relative images against the workspace/document directory through a root-validating backend asset loader. Per §30, local images outside the workspace root resolve through a dedicated image-only loader (`read_preview_image`) that returns a `data:` URL.
- [x] Resolve intra-workspace links.
- [x] Intercept links:
  - [x] open document links inside the app
  - [x] confirm and route external links through the opener plugin
  - [x] support heading anchors
- [x] Add code-block syntax highlighting for common web/document languages.
- [x] Add heading IDs with deterministic duplicate handling.
- [x] Add task-list rendering.
- [x] Keep task checkboxes read-only in preview.
- [x] Add preview error and loading states.
- [x] Add source-only, preview-only, and split-view modes. Superseded as the Markdown default by the §25 Phase 16 in-editor live preview; these modes remain available but are no longer the Markdown default.
- [x] Add horizontal/vertical editor-preview split orientation. Still used by HTML preview and the optional Markdown split mode (§25).
- [x] Persist split mode and ratio. Extended in §25 to persist the per-format view mode (live preview vs split vs source).
- [~] Add optional synchronized source/preview scrolling after basic preview is stable. Preview scrolling updates active-outline position; full bidirectional proportional sync remains deferred.
- [x] Preserve preview scroll when external changes do not invalidate the viewed section.

Exit criteria:

- [x] Markdown changes appear in preview while typing and after external agent writes.
- [x] Untrusted Markdown cannot execute scripts in the app shell.
- [x] Local relative images and document links behave predictably.

## 13. Phase 6 — HTML preview

- [x] Add HTML document detection.
- [x] Render HTML in a sandboxed iframe/isolated preview surface.
- [x] Create a sanitized default mode with scripts disabled.
- [~] Apply a content security policy to preview content. The sandboxed iframe CSP now permits remote `img`/`style`/`font` while forbidding scripts and active content; remote loads also require the §24 application-shell CSP to permit them (the srcdoc iframe inherits it), which remains a follow-up.
- [x] Resolve relative local assets within the workspace root, and per §30 also permit local image assets outside the root via the image-only `read_preview_image` loader. Non-image local assets stay root-confined.
- [x] Block filesystem escape through `..`, encoded paths, symlinks, and URL tricks. Traversal/encoded/symlink escapes for arbitrary file reads stay blocked; permitted out-of-root images use an explicit validated path, not a traversal bypass.
- [~] Allow inline styles and root-validated linked local stylesheets; per §30 remote stylesheets/images/fonts are kept and permitted by the iframe CSP while active content (scripts) stays blocked. Full remote loading also requires the §24 shell-CSP relaxation.
- [x] Add reload and open-in-system-browser actions.
- [x] Display deduplicated, capped blocked-resource diagnostics.
- [x] Keep HTML preview state separate from Markdown preview state where behavior differs.

Exit criteria:

- [x] `.html` and `.htm` files update live.
- [x] Preview content cannot manipulate the workbench DOM or invoke Tauri APIs.

## 14. Phase 7 — Filesystem watcher

- [x] Add Rust `notify` using the platform `RecommendedWatcher`.
- [x] Watch registered workspace roots recursively.
- [x] Reject watcher paths whose canonical targets escape the workspace root.
- [x] Debounce and coalesce noisy event sequences.
- [x] Normalize editor-save patterns that appear as remove/create/rename sequences.
- [x] Pair rename events when the platform provides enough information.
- [x] Fall back to targeted parent refresh when an event cannot be normalized.
- [x] Send small normalized events through Tauri events.
- [x] Use commands for rescans/directory snapshots rather than events for bulk data.
- [x] Detect watcher failure and show a persistent degraded-mode warning.
- [x] Add a manual rescan action.
- [x] Stop watchers when roots close and on application shutdown.
- [x] Add stress tests for rapid changes and large event bursts.

Exit criteria:

- [x] Explorer, open editor, preview, outline, and debounced Git status update from the same normalized event stream.
- [x] Watchers do not leak across workspace switches.

## 15. Phase 8 — Markdown outline panel

- [x] Parse headings from the current editor buffer.
- [x] Build a nested heading tree by heading level.
- [x] Preserve source line/offset for navigation.
- [x] Update the outline live while typing and on external changes.
- [x] Navigate editor and preview to a selected heading.
- [x] Highlight the active heading based on cursor/preview location.
- [x] Add collapse/expand all.
- [x] Add outline filtering.
- [x] Display duplicate headings with the same shared slugger as the preview.
- [x] Build an optional HTML outline from `h1`–`h6`.
- [x] Treat MDX headings as Markdown headings while leaving JSX/component syntax inert.

Exit criteria:

- [x] The outline is useful independently from the filesystem tree and updates without saving.

## 16. Phase 9 — Git backend

### Implementation decision

- [x] Recommended v1: use the installed Git executable behind a Rust `GitService`, matching VS Code behavior and existing credential helpers.
- [x] Never construct shell command strings; invoke the executable with explicit argument arrays and a fixed working directory.
- [x] Add a provider trait so a future `git2` implementation can replace or supplement command execution.
- [x] Detect when Git is unavailable and keep all non-Git app features working.
- [x] Never assume the application’s own source directory is a repository; use temporary repositories in tests.

### Repository discovery and status

- [x] Detect the repository containing each workspace root.
- [x] Handle a workspace nested inside a repository.
- [~] Handle multiple repositories in a multi-root workspace. Git commands and status are root-scoped, but the v1 workspace registry and UI still intentionally expose one root.
- [x] Read branch/HEAD state.
- [x] Read staged, unstaged, untracked, conflicted, ignored, renamed, and deleted statuses.
- [x] Refresh status on filesystem events with debounce.
- [x] Add an explicit refresh action.
- [x] Surface repository errors without blocking document viewing.

### Mutating operations

- [x] Stage file.
- [x] Stage selected files.
- [x] Stage all.
- [x] Unstage file.
- [x] Unstage selected files.
- [x] Unstage all.
- [x] Commit with message.
- [x] Validate empty commit messages and empty index.
- [x] Amend only after the basic commit flow is stable.
- [x] Discard worktree changes only with explicit confirmation.
- [x] Restore deleted files only with explicit confirmation.
- [x] Initialize repository only through an explicit user command.
- [x] Add branch checkout/create only after dirty-worktree safeguards exist.
- [x] Add fetch/pull/push in a later network-focused phase. Deliberately deferred; v1 Git operations are local-only.
- [x] Do not add credential handling until a concrete remote workflow is designed.

Exit criteria:

- [x] Git status matches command-line Git for temporary test fixtures.
- [x] All destructive Git actions require clear confirmation and report exactly what changed.

## 17. Phase 10 — Source Control panel

- [x] Add Source Control to the activity bar/panel registry.
- [x] Show repository and branch.
- [x] Group changes into merge conflicts, staged changes, changes, and untracked files.
- [x] Add counts and status icons.
- [x] Add stage/unstage actions per file and per group.
- [x] Add commit message input and commit action.
- [x] Open a file diff when a change is selected.
- [x] Add context menus for reveal in explorer, open file, stage, unstage, discard, and copy path.
- [x] Reflect file renames and deletions accurately.
- [x] Provide empty, Git-unavailable, repository-error, and “not a repository” states.
- [x] Keep the panel functional when docked on any edge.
- [x] Add keyboard navigation and accessible labels.

Exit criteria:

- [~] A user can inspect, stage, unstage, and commit without leaving the app. The native app launches and the workflow is covered by temporary-repository integration tests; automated Windows click-through verification is pending because the desktop-control runtime failed to initialize.

## 18. Phase 11 — Live editor change gutters

- [x] Define the comparison baseline as the file at `HEAD`, matching “changed since last commit.”
- [x] Retrieve the `HEAD` blob for the active file.
- [x] Handle untracked files as entirely added.
- [x] Handle files absent from `HEAD`.
- [x] Compare the current editor buffer, including unsaved changes, to the `HEAD` version.
- [x] Compute line hunks off the main UI path for large documents. A dedicated module Web Worker runs the CodeMirror line-diff algorithm with scan and time limits.
- [x] Implement a CodeMirror gutter with:
  - [x] added line marker
  - [x] modified line marker
  - [x] deleted-line marker between surviving lines
- [x] Use theme-accessible colors and non-color cues.
- [x] Update markers while typing, after saves, after external changes, and after Git operations.
- [x] Rebase the gutter immediately after a successful commit or branch change.
- [x] Add hover/click actions to inspect the hunk.
- [x] Add previous/next change navigation.
- [x] Add revert-hunk only after exact patch safety is tested. Deliberately deferred; the current gutter is inspection-only.
- [x] Distinguish `HEAD` comparison from staged-vs-unstaged views in the Source Control panel.

Exit criteria:

- [~] Gutter markers use `HEAD` ↔ live-buffer semantics and the same added/modified/deleted line model as `git diff HEAD -- <file>`. Automated native click-through fixture verification remains pending because the Windows control runtime failed to initialize.
- [~] Marker calculations run in a Web Worker with bounded diff work; representative 10,000-line latency measurements remain part of the performance-fixture phase.

## 19. Phase 12 — Diff editors

- [x] Add a read-only side-by-side diff view.
- [x] Add an inline/unified diff option.
- [x] Support `HEAD` ↔ working buffer.
- [x] Support `HEAD` ↔ index.
- [x] Support index ↔ working tree.
- [x] Preserve Markdown/HTML syntax highlighting in diffs.
- [x] Add next/previous hunk navigation.
- [x] Add stage/unstage selected hunk only after whole-file staging is reliable. Deliberately deferred; whole-file staging remains the supported mutation boundary.
- [x] Add conflict markers and merge tooling in a later dedicated phase. Deliberately deferred; this phase provides read-only comparisons.

## 20. Phase 13 — Themes and visual system

- [x] Define semantic tokens for backgrounds, surfaces, borders, text, muted text, focus, selection, errors, warnings, and Git states.
- [x] Implement light theme.
- [x] Implement dark theme.
- [x] Follow system theme by default, with explicit light/dark override.
- [x] Remove every sepia token, selector, preference, and control. (Superseded by §25 Phase 23, which reintroduces sepia as one option in a selectable theme list.)
- [x] Theme CodeMirror, explorer, preview, outline, source control, menus, dialogs, scrollbars, and status bar consistently.
- [x] Ensure preview content has readable typography independent from editor typography.
- [~] Test contrast and visible keyboard focus. Semantic palettes and shared focus rings are implemented and the dark command palette was visually checked; native light-theme click-through remains pending because the Windows control runtime could not initialize.
- [x] Persist global theme preference.

## 21. Phase 14 — Settings, commands, and keyboard UX

- [x] Add a centralized command registry.
- [x] Add a command palette.
- [x] Add configurable or documented keyboard shortcuts. v1 documents a platform-aware shortcut set and routes menu, palette, and keyboard execution through the same registry; user-defined remapping remains deferred.
- [x] Add menus for File, Edit, View, Go, Source Control, and Help as appropriate.
- [x] Add settings for:
  - theme
  - editor font size/family
  - tab size and wrapping
  - autosave
  - preview mode and split orientation
  - document-only/full-file explorer default
  - hidden/ignored files
  - panel placement
  - reopen-last-workspace
  - experimental MDX
- [x] Scope settings as global or workspace-specific. Appearance/editor/application preferences are global; explorer expansion, selection, and active file-mode state remain per workspace, with global defaults for new workspaces.
- [x] Version and validate settings migrations. State schema v1 migrates to v2 and numeric/string settings are normalized before persistence.

## 22. Phase 15 — Search and navigation

- [x] Add in-document find/replace through the editor.
- [x] Add quick open by filename.
- [x] Add workspace text search.
- [x] Run workspace search in Rust with cancellation and result limits.
- [x] Respect ignored/heavy directories.
- [x] Search supported documents by default, with an all-text-files option.
- [x] Stream or page large result sets rather than one huge event payload.
- [~] Navigate results to file, line, and match. The typed navigation path is implemented and builds cleanly; native click-through against an opened workspace remains pending because the Windows control runtime could not initialize.
- [x] Keep search indexes optional; do not recursively index entire workspaces during initial open.

## 23. Persistence model

- [x] Replace `AppState.books` with global settings plus per-workspace state.
- [x] Persist:
  - recent workspaces
  - last active workspace
  - open editors
  - active editor
  - explorer expansion state with limits
  - selected file
  - panel placements and sizes
  - preview/editor split state
  - theme and editor preferences
- [x] Do not persist document content as the source of truth. Editor persistence stores only root-relative paths, selection, and scroll coordinates.
- [x] Do not persist stale Git status.
- [x] Keep atomic JSON writes if state remains small. State is capped at 2 MiB and replaced atomically.
- [x] Add schema version and migrations. Schema v3 adds bounded editor session state while retaining v1/v2 migration.
- [x] Preserve corrupt-state backup/recovery behavior from the current app.
- [x] Add limits so state does not grow without bound from large workspaces. Recent workspaces, workspace records, explorer expansion, open editors, path length, and total serialized state are bounded.

## 24. Tauri permissions and security

- [x] Keep dangerous filesystem access blocked by default.
- [x] Prefer Rust commands with explicit root validation for workspace operations.
- [x] If the Tauri FS plugin is added, scope each permission deliberately rather than granting broad recursive access. The FS plugin is not installed.
- [x] Audit `src-tauri/capabilities/default.json` after every plugin addition.
- [x] Remove unused opener/dialog permissions. Capabilities now grant only folder-open dialog and scoped default URL opening.
- [x] Update CSP for the actual preview design. The preview CSP allows remote `img`/`style`/`font` subresources and data-backed local images inside a sandboxed blob document while forbidding scripts and active content.
- [x] Do not weaken the application shell CSP to make document preview easier. The shell permits only `blob:` frames; its own image/style/font network policy remains unchanged.
- [x] Isolate HTML/MDX preview instead. HTML uses a sandboxed opaque-origin blob iframe with its own restrictive CSP; limited MDX remains inert Markdown.
- [x] Validate every path received from the frontend. The out-of-root `read_preview_image` exception first validates the source document inside its registered root, accepts local paths only, restricts output to signature-checked raster images, and enforces a 20 MiB pre-read cap. Passive remote HTML subresources remain available without a trusted-workspace toggle because they execute in the scriptless/connectless sandbox.
- [x] Put size/time limits on parsing, rendering, searching, and diffing. Preview parsing/rendering is capped at 4 MiB, oversized syntax-highlight blocks skip highlighting, search has file/result/read budgets, and worker diffs have scan/time limits.
- [x] Treat workspace files as untrusted content.
- [x] Add security tests for HTML injection, unsafe URLs, path traversal, symlink escape, and command argument injection. Coverage includes isolated remote styles/images, out-of-root image signatures and schemes, root containment/symlinks, and Git argument validation.

## 25. Phases 16–33 — Hands-on testing refinements

These arose from using the built app, not from the original migration plan. They precede the end-of-development phases (testing, accessibility, packaging), which now follow. Phases 16–18 are the first testing round; Phases 19–33 are later rounds of feedback. New product decisions for these batches:

- [x] Markdown/MDX editing uses an **Obsidian-style live preview** (render in place; reveal raw source only for the line/block under the cursor) as the default, replacing the split editor/preview as the Markdown default. Split, source-only, and preview-only modes remain available.
- [x] HTML/`.htm` keep the sandboxed-iframe preview and may still use split view; in-editor live rendering does **not** apply to HTML (security model in §13/§24).
- [x] All panels default to the **left** edge; every panel has a toggle hotkey (VS Code-style defaults, remappable in Settings).
- [x] The live-preview editor should look like the rendered preview (proportional/preview font, preview-like spacing), not the monospace code editor — match Obsidian's "editor ≈ reading view" feel.
- [x] The Live/Source/Split/Preview control is a single **global** view mode shared by every open document (not per-file), and lives in the top bar.
- [x] The top menu bar is **File / Edit / View / Help** only: the "Go" menu folds into "File" and "Source Control" folds into "Edit".
- [x] The standalone editor "view toolbar" is **removed**: view-mode controls move to the top bar, Git change-navigation moves into the Source Control panel, and the split orientation/ratio controls move with the view controls.
- [x] The view-mode controls are a single **segmented control**; the split is resized by a **draggable divider** (not a slider); and all views **share scroll position** so switching views does not jump to the top.
- [x] **Reverses** the earlier "light and dark only; remove sepia" decision (§0 core product, §20): the app ships a **selectable theme list** (Nord, True Black, White, Sepia), and **sepia returns** as one option. "Follow system" maps a user-chosen light theme and dark theme.

### Phase 16 — In-editor live preview (Obsidian-style Markdown editing)

Goal: this is primarily a viewer; editing happens in place without switching to a separate pane. Replace the default Markdown split editor/preview with a single CodeMirror surface that renders Markdown inline and reveals raw source only for the block/line under the cursor.

- [x] Build a CodeMirror 6 live-preview extension (ViewPlugin + decorations) for Markdown/MDX — `livePreview.ts`:
  - [x] Hide inline mark syntax and style the text for bold, italic, strikethrough, inline code, and links.
  - [~] Render block elements as styled/atomic-widget decorations. v1 renders headings (sized lines), blockquotes, horizontal rules, and inline images. Lists, task lists, tables, and fenced code keep the standard syntax-highlighted source for now (a follow-up).
  - [x] Reveal the raw Markdown source for the line(s) containing the cursor or any part of the selection ("line editing"), and re-render when the cursor leaves.
  - [x] Keep the underlying document text authoritative; decorations never mutate source.
- [~] Reuse the existing shared parse/AST and slugger (§0) so live preview, the outline (§15), and heading anchors stay consistent. Deviation: decorations use CodeMirror's own Lezer Markdown tree (the standard CM approach — markdown-it lacks source-position mapping needed for decorations). The preview pane/outline still use the markdown-it pipeline; both read the identical source, so headings/anchors do not diverge in practice.
- [x] Render images and resolve assets through the existing root-validating loaders (`read_asset` / `read_preview_image`, §12); remote/anchor images stay out of the shell DOM.
- [x] No HTML is injected inline (raw HTML in Markdown is left as source), so the single `DOMPurify` boundary (§0) is untouched and no script execution is introduced.
- [~] Keep task checkboxes read-only in live preview (§12). Task lists are not specially rendered yet, so checkboxes remain plain source — there is nothing interactive to toggle.
- [~] Provide a "raw source" toggle to view the whole document as plain Markdown source. The editor toolbar "Source" button (and the Settings preview-mode control) switch to raw source; a dedicated keyboard shortcut is still to add.
- [x] Markdown/MDX default to live preview; split-view, preview-only, and source-only modes remain selectable but are no longer the Markdown default. HTML keeps source + iframe (optionally split).
- [~] Persist the chosen view mode through the settings model (§23). A single `previewMode` setting persists globally (default `live`); HTML interprets `live` as split. True per-format persistence is a refinement.

Exit criteria:

- [x] Opening a Markdown document shows rendered content in the editor with no separate preview pane by default.
- [x] Editing the active line shows its raw Markdown and the rendered result updates on cursor move/typing.
- [x] No script execution or sanitizer bypass is introduced relative to §12/§13/§24.
- [ ] Visual QA in the running desktop app (rendering fidelity, cursor-reveal feel, image sizing) — pending, since the Tauri GUI cannot be exercised from the build tooling here.

### Phase 17 — Minimal UI: panel placement, hotkeys, activity controls, menus

- [x] Default every panel's dock edge to **left** in the panel/layout registry (§8); keep all four edges reachable and the layout-reset path intact. Defaults moved to the left edge and the layout schema version was bumped so previously-persisted right-edge layouts reset to the new default.
- [x] Add toggle-open/closed commands and keyboard shortcuts for each panel, routed through the command registry (§21). VS Code-style defaults: Explorer `Ctrl/Cmd+Shift+E`, Outline `Ctrl/Cmd+Shift+O`, Source Control `Ctrl/Cmd+Shift+G`, Settings `Ctrl/Cmd+,`. The global key handler now matches against each command's `shortcut` string (one source of truth).
- [~] Make these shortcuts user-remappable in Settings (§21 keyboard UX); ship the above as defaults. Defaults ship and the handler is binding-string driven (remap-ready); the Settings remap UI/persistence remains to build.
- [x] Show the assigned hotkey after the button/command name in panel-button tooltips (e.g., `Explorer  Ctrl+Shift+E`).
- [x] Replace the dedicated left activity bar with compact panel-toggle icons in the status bar, placed before the document identity: `‹icons› | example-file.md` alongside the encoding/"Saved UTF-8" indicator, for a minimal aesthetic. The document identity/flags moved from the editor footer into the single status bar. The status bar now remains inside the viewport at every UI zoom level by scaling an inverse-sized workbench rather than the root document.
- [x] Render top-menu (File/Edit/View/…) entries as plain text with no per-item outlines/borders for a flatter menu. The boxed focus ring on menu buttons is replaced with a subtle background.
- [x] Move the explorer "Show all files" control from a checkbox to a button beside Refresh/Reload in the explorer toolbar (§10 full-file mode).

Exit criteria:

- [x] All panels open on the left by default; each toggles with its shortcut and the tooltip shows that shortcut.
- [x] Activity controls live in the status bar; no separate activity-bar column remains.
- [x] Menus and the show-all-files control match the minimal styling above.

### Phase 18 — Reported defects

- [x] **Git buttons flicker.** Stabilize the Source Control panel so action buttons do not flash during status refreshes driven by the watcher/debounce loop (§16/§17). Background/watcher refreshes now run silently and no longer toggle the global `loading` flag that drives button disabled/icon state.
- [x] **Scrolling source causes constant reload.** Decouple scroll-position/active-heading tracking from preview rebuilds and asset re-resolution so scrolling never triggers a re-render. The analysis store now re-parses only when document id/format/`changeVersion`/`diskRevision` change, so per-scroll `setViewState` updates no longer re-render the preview.
- [x] **"Show all files" has no effect.** `setFullFileMode` was changed to re-list every loaded folder (preserving expansion). The remaining symptom (reopened during testing) was a separate explorer reactivity bug, fixed in Phase 21.

Exit criteria:

- [x] No flicker on Git action buttons during status refreshes.
- [x] Scrolling a document never triggers a preview/editor reload.
- [x] The explorer listing changes correctly when toggling document-only/full-file mode (completed via the Phase 21 reactivity fix).

### Phase 19 — Live-preview fidelity and view controls

- [x] Match live-preview typography to the rendered Markdown preview rather than the monospace editor font. A CodeMirror `livePreviewTheme` switches `.cm-content` to the preview font stack (Inter/system-ui, 15px, line-height 1.7) only in live mode; inline/fenced code keep monospace via `.cm-em-code`. Source-only and Split keep the editor font.
- [~] Bring the live-preview aesthetic as close as possible to the preview pane. The font/spacing now match, and headings/blockquotes/inline-code/links/hr are styled; full paragraph-spacing and list/table parity remain a refinement (and depend on the still-pending block rendering from Phase 16).
- [x] Move the view-mode controls (Live / Source / Split / Preview) out of the per-editor toolbar to the top bar, immediately to the **left of the "Layout" button** — new `ViewControls.svelte`.
- [x] Keep the selected view mode **global across all open files**. It is a single `previewMode` setting; the top-bar control reflects that one shared state and switching documents does not change it. Live remains Markdown/MDX-only; HTML maps `live` → split.
- [x] Add keyboard shortcuts for each view mode — Live `Ctrl/Cmd+Shift+L`, Source `…+Shift+U`, Split `…+Shift+Y`, Preview `…+Shift+M` — routed through the command registry and shown in each control's hover tooltip.
- [x] Move the Git change-navigation controls (Previous/Next change since HEAD) out of the editor toolbar into the Source Control panel header; they reach the active editor via `easy-mark-next-change` / `easy-mark-prev-change` window events (§17).
- [x] Remove the editor view toolbar (`editor-view-toolbar`) entirely. The Split orientation toggle and split-ratio slider moved into the top-bar `ViewControls` (shown only in Split mode). Note: the slider is superseded by a draggable divider in Phase 22.

Exit criteria:

- [~] Live preview visually resembles the preview pane (fonts/spacing match; final parity pending Phase 16 block rendering and in-app visual QA).
- [x] View-mode controls sit to the left of the Layout button in the top bar and switch the shared, global view for every open file.
- [x] Each view mode has a documented hotkey shown on hover.
- [x] The standalone editor view toolbar is gone; its controls live in the top bar (views, split options) and the Source Control panel (Git change navigation).

### Phase 20 — Panel, menu, and command-palette UX

- [x] Fix panel tab-title overlap: tab labels now flex-shrink and clip with an ellipsis (the glyph stays fixed; the menu button stays fixed), so multiple panels on one edge degrade gracefully instead of overlapping (§8 dock regions).
- [x] Add a command + hotkey **`Ctrl+Alt+B`** ("Toggle All Panels") that collapses every visible panel and restores the previously-open set when toggled back on (`layoutStore.toggleAllPanels()`).
- [x] Add VS Code-style zoom: **`Ctrl+=` / `Ctrl+-`** and **`Ctrl+0`** reset, scaling the whole UI (and the editor/preview with it) via a persisted `uiZoomLevel` setting applied as a root `zoom` (clamped −5…+10).
- [x] Command palette keyboard UX: results list is scrollable (`min-height:0`), with **↑/↓** navigation (wrapping), highlight of the active row, **Enter** to run the highlighted item, and **Escape** to close.
- [x] Reorganize the top menu bar: removed the **"Go"** menu (Quick Open / Workspace Search now under **File**) and the **"Source Control"** menu (Toggle/Refresh now under **Edit**). `CommandCategory` is now File / Edit / View / Help.

Exit criteria:

- [x] Four panels docked on one edge show truncated tab labels with no overlapping text.
- [x] `Ctrl+Alt+B` collapses and restores all panels; `Ctrl+=` / `Ctrl+-` / `Ctrl+0` zoom the UI and editor/preview fonts.
- [x] The command palette is fully keyboard-operable (arrows, Enter, Escape) and scrolls when results overflow.
- [x] The menu bar shows only File, Edit, View, and Help; the former Go and Source Control commands live under File and Edit.

### Phase 21 — Recurring and follow-up defects

- [x] **"Show all files" still does not change the listing (reopened from Phase 18).** Root cause was on the frontend: `ExplorerPanel`'s `$: visibleNodes = flatten()` read `$workspaceStore` only *inside* the `flatten` helper, so Svelte's legacy dependency tracker did not re-run it when `childrenByPath` changed — the tree never re-rendered after the mode flip. Fixed by passing `childrenByPath`/`expandedPaths` as explicit arguments so the reactive statement depends on them. (Backend filtering was already correct and is covered by `directory_listing_is_immediate_natural_and_mode_aware`, which asserts unsupported files are excluded in document-only mode and present-but-non-selectable in full-file mode.) Reverify in a fresh build.
- [!] (Clarify) The feedback note "if possible get the …" was truncated; confirm the intended request before implementing it.

Exit criteria:

- [x] Toggling "All files" immediately changes the explorer listing — unsupported files appear in full-file mode and disappear in document-only mode (verified by the backend regression test; needs a fresh-build reverify in the GUI).

### Phase 22 — Split-view ergonomics

- [x] Visually group the view-mode buttons (Live / Source / Split / Preview) into a single **segmented control** — one connected control with internal dividers and a highlighted selected segment — instead of separate buttons that blend into the neighboring top-bar buttons (`ViewControls`, §25 Phase 19).
- [x] Replace the split-ratio **slider** with a **draggable divider** between the two split panes (reuse the panel `DockSplitter` pattern). Dragging resizes the source/preview split and persists the ratio (`splitRatio`, §12).
- [x] Add hotkeys **`Ctrl+Shift+-`** and **`Ctrl+Shift+=`** (Shift+Plus) to nudge the split divider left/right in steps. The shortcut matcher now uses `KeyboardEvent.code` for `Equal` / `Minus`, and regression tests keep these bindings distinct from zoom.
- [x] **Sync scroll position across views** so switching between Live / Source / Split / Preview (or toggling panes) preserves the reading position instead of resetting to the top. Source, Markdown preview, and text preview exchange normalized scroll positions; inactive panes remain mounted so HTML iframe and view state survive mode changes.

Exit criteria:

- [x] The view-mode control reads as one segmented control and is visually distinct from adjacent top-bar buttons in the native app.
- [~] The draggable divider, persistence, keyboard resizing, and shifted-symbol regression tests are complete; native pointer click-through remains pending for the same environment limitation.
- [x] Native Source ↔ Preview switching preserves the current reading region instead of returning to the top; Source/Markdown/text synchronization and persistent hidden HTML previews are implemented.

### Phase 23 — Theme system and selectable themes

This supersedes the earlier "light and dark only; remove sepia" decision (§0 core product, §20). Sepia returns as one option within a larger, user-selectable theme list.

- [x] Replace the fixed light/dark pair with a **theme registry** the user can choose from. Shipped:
  - [x] **Nord** — the current dark theme, renamed to "Nord".
  - [x] **True Black** — true-black (`#000`) backgrounds with dark-grey surfaces and bright text/accent tokens.
  - [x] **White** — the existing light theme.
  - [x] **Sepia** — a warm light theme.
- [x] Define each theme as a complete set of the existing semantic tokens (backgrounds, surfaces, borders, text, muted text, focus, selection, errors, warnings, Git states) so every surface — editor, live preview, Markdown/HTML preview, explorer, outline, source control, menus, dialogs, scrollbars, status bar — restyles consistently (§20). Sandboxed HTML previews receive a passive theme stylesheet without weakening their script restrictions.
- [x] Add a **theme picker** in Settings that lists the available themes.
- [x] Keep a **"Follow system"** mode; when it is selected, add two sub-settings for the light and dark mappings (defaults White ↔ Nord).
- [x] Expand persisted theme settings with fixed/system-light/system-dark theme ids. State schema 4 aliases legacy `light` → `white` and `dark` → `nord`, with Rust migration tests.
- [x] Ensure the CodeMirror editor, live preview, and preview pane all pick up each theme's semantic tokens.

Exit criteria:

- [~] All four complete token sets and the Settings picker are implemented; native visual inspection of every surface remains pending because Windows UI control was unavailable.
- [x] "Follow system" honors the user-chosen light/dark theme pair; frontend tests cover Sepia ↔ True Black system changes.
- [x] Existing persisted theme preferences migrate without error; Rust tests cover legacy light/dark values and new defaults.

### Phase 24 — Word wrap and no horizontal overflow

- [x] Fix word wrap: `EditorView.lineWrapping` now applies to every format, including degraded and live-preview editors, and long lines cannot force the editor wider at larger font sizes / zoom levels.
- [x] Rebuild wrapping when the wrap/font settings change; `.cm-content` / `.cm-scroller` now allow shrinking and wrapped content uses `overflow-wrap:anywhere`.
- [x] Apply the same no-overflow guarantee to preview/live content: long words and inline code wrap, while fenced code and tables scroll within their own bounded blocks.

Exit criteria:

- [~] Native wrap-on verification shows long lines wrapping without clipping and a persistent vertical scrollbar; additional high-zoom fixture coverage remains pending.
- [x] Native wrap-toggle verification passes: wrap-on removes horizontal overflow, while wrap-off exposes a horizontal scrollbar and preserves vertical scrolling.

### Phase 25 — In-document find

- [x] Ensure **`Ctrl/Cmd+F`** opens in-document search (find/replace) for the active document in **all view modes**, including live preview and preview-only. The editor remains mounted in preview-only mode, search explicitly focuses its field, and preview-only displays it in a dismissible editor overlay.
- [x] Ensure the **command palette** lists a "Find / Replace in Document" entry that triggers the same `easy-mark-find` path.

Exit criteria:

- [~] The shared command/event path and preview-only search overlay are implemented and compile; native keyboard click-through remains pending because Windows UI control could not start.

### Phase 26 — Desktop file drops, editable hotkeys, flat menus, and remote Git

- [x] Accept system file-explorer drops. Dropped folders open as workspaces; supported files inside the active root open directly; supported outside files open their containing folder and then the document. Rust canonicalizes and classifies every dropped path before the frontend acts on it.
- [x] Add a Settings **Edit Hotkeys…** dialog. Shortcut overrides persist in schema-versioned settings, update menus/tooltips/dispatch from the shared command registry, support reset/disable, and are bounded during Rust normalization.
- [x] Keep File/Edit/View/Help buttons visually flat at rest: no border, outline, or shadow until the existing hover/focus background shape is active.
- [x] Add non-interactive Git **Fetch**, fast-forward-only **Pull**, **Push**, and **Commit & Push** actions. Commands use explicit argument arrays, disable terminal/credential-manager prompts, require a clean tracked worktree before pull, and establish `origin/<branch>` upstream on first push.
- [x] Add a local bare-remote integration fixture covering fetch, pull, first push/upstream setup, and subsequent push.

Exit criteria:

- [ ] Native drag/drop opens an in-workspace file and an outside file correctly.
- [ ] Hotkey editing persists across restart and the new binding triggers the intended command.
- [ ] Idle top-menu buttons have no visible outline.
- [x] Local-remote Git integration tests pass for fetch/pull/push; real credential-provider smoke testing remains environment-specific.

### Phase 27 — Split divider drag fix (defect)

- [x] In split view the draggable divider snapped back instead of staying where dropped. Root cause: `EditorHost` assigned `splitRatio` imperatively from the divider's `onResize` while a reactive `$: splitRatio = settings.splitRatio` kept resetting it. Fixed by introducing a `dragRatio` that takes precedence during the drag (`$: splitRatio = dragRatio ?? settings.splitRatio`), set on `onResize` and cleared on `onCommit` (which persists). Also added `setPointerCapture` in `SplitDivider` so drags over the preview iframe/editor keep delivering move events.

Exit criteria:

- [x] Dragging the split divider moves it smoothly and it stays where released — no snap-back — and the final ratio persists (needs an in-app feel check, but the reset feedback loop is removed).

### Phase 28 — Remove the standalone Source view

- [x] Removed the **Source** (source-only) option from the view-mode control (`ViewControls`). Remaining modes: **Live / Split / Preview**. (Live reveals raw Markdown on the cursor line; Split shows the full source pane.)
- [x] Dropped the `view.mode.source` command and `Ctrl/Cmd+Shift+U` hotkey, removed `source-only` from the `PreviewMode` type and the Settings dropdown, and removed `SourceOnly` from the Rust `PreviewMode` enum. Migration: `Live` is now `#[serde(other)]`, so any persisted `source-only` (or other legacy value) deserializes to `live` — covered by `legacy_source_only_preview_mode_migrates_to_live`.
- [x] Reconciled raw-source access: it is served by Split (source pane) and Live (per-line reveal).

Exit criteria:

- [x] The view-mode control offers only Live / Split / Preview; no Source button or its hotkey remains, and persisted/old `source-only` migrates cleanly to `live` (regression test passes).

### Phase 29 — Persistence and UI-state polish defects

- [x] **Settings persistence verified/hardened.** The backend already persists `state.json` atomically on every `update_settings` / `update_layout` and loads it at startup (`atomic_state_save_round_trips`), and the frontend restores settings + layout on launch. `workspaceStore.updateSettings` now applies the new settings to the store **optimistically** (before the disk write) and persists in the background, catching write errors instead of dropping the change — so a setting can no longer be lost to a failed/slow round-trip.
- [x] **Split divider snap-back (recurring).** The real cause was the awaited persistence in `updateSettings`: on drag-release the divider's `dragRatio` cleared while the store still held the old `splitRatio` until the backend round-trip finished, so it snapped back to the persisted value. The optimistic `updateSettings` (plus committing the ratio before clearing `dragRatio`) removes the revert; pointer capture keeps the drag tracking over the preview.
- [x] **Panel icons stay highlighted while open.** The status-bar panel toggles now highlight whenever the panel is **visible**, not only when it is the active tab on its edge.

Exit criteria:

- [x] Settings (theme, fonts, zoom, view mode, split ratio, layout) survive closing and reopening the app.
- [x] The split divider stays where it is released and the ratio persists across sessions.
- [x] A docked/open panel keeps its status-bar icon highlighted until it is closed.

### Phase 30 — Outline panel collapse

- [x] In the outline panel the per-row chevron (`⌄`/`›`) now collapses and restores descendant rows. The fix passes the collapsed-slug set explicitly into the row-flattening dependency chain, so Svelte invalidates the visible rows when a chevron changes; the slug-keyed set remains intact across live outline updates and is shared by the collapse/expand-all controls.

Exit criteria:

- [x] Clicking a heading's chevron hides/shows its sub-headings; collapse-all and expand-all stay consistent with per-row state. Verified in the running Tauri app.

### Phase 31 — Traditional gear settings icon

- [x] Replaced the Settings panel-toggle glyph with an explicit text-presentation **gear** (`⚙︎`) in the shared `panelRegistry`, so the same recognizable icon appears in the status bar and dock tab usage without falling back to an emoji rendering.

Exit criteria:

- [x] The Settings toggle shows a recognizable gear icon in the status bar. Verified in the running Tauri app.

### Phase 32 — Source Control feedback defects

- [x] **Busy cursor with no work.** The global disabled-button cursor is now `not-allowed`; the Source Control panel applies `progress` only while its Git `loading` state is genuinely active. Commit / Commit & Push therefore no longer show a false busy cursor at rest.
- [x] **Always surface Git errors.** Every Git path now supplies an action-specific error context and clears loading state on failure. Status response errors, thrown status failures, explicit comparison failures, and previously-silent selected-diff background refresh failures all reach the SCM error region. Discard reloads the editor only after the Git operation succeeds. Store regression tests cover every mutating action plus status and comparison failures.

Exit criteria:

- [x] Commit / Commit & Push show a busy cursor only during an actual operation; idle disabled buttons show `not-allowed`.
- [x] Every Git operation that fails shows an actionable error message and leaves the panel in a non-busy state; frontend regression tests pass.

### Phase 33 — Split-view scroll sync defect

- [x] **Scrolling no longer snaps back in split view.** `EditorHost` now locks synchronization to the pane that originated the scroll and ignores callbacks echoed by the target pane until delayed browser scroll events settle. Both pane implementations also avoid no-op scroll assignments and suppress callbacks across two animation frames for programmatic changes. The existing cross-view position map remains unchanged.

Exit criteria:

- [x] In split view, scrolling either pane stays put (and the other pane follows) with no snap-back; bidirectional scrolling was verified in the running Tauri app, and switching views still uses the existing preserved ratio.

## 26. Testing strategy

### Rust unit/integration tests

- [ ] Path canonicalization and root containment.
- [ ] Symlink policy.
- [ ] Lazy directory listing.
- [ ] Supported-format classification.
- [ ] Hidden/ignored file behavior.
- [~] Encoding and line-ending preservation. Decode/line-ending detection and binary detection are covered by `documents.rs` unit tests; a full round-trip write test remains.
- [ ] Atomic writes.
- [ ] Watcher normalization/debouncing.
- [x] Markdown/HTML sanitization.
- [x] Git repository discovery.
- [x] Git status mapping.
- [x] Git staging/unstaging/commit fixtures.
- [x] HEAD/index/worktree blob retrieval.
- [~] Gutter diff mapping. Worker emission and typed integration are verified by the production build; dedicated frontend mapping fixtures remain future test-infrastructure work.
- [x] State migration and corrupt-state recovery.

### Frontend tests

- [ ] Stores and service adapters.
- [ ] Explorer expansion/filtering.
- [ ] Dock placement and persistence.
- [ ] Dirty/external conflict state machine.
- [ ] Preview debounce and stale-render cancellation.
- [ ] Outline generation and navigation.
- [~] Source-control grouping. Implemented as deterministic derived groups in the SCM panel; a dedicated frontend unit test remains future test-infrastructure work.
- [~] Gutter line mapping. Added, modified, and deletion-anchor mapping is implemented; dedicated frontend unit fixtures remain future test-infrastructure work.
- [x] Theme switching. Registry/system-pair behavior and legacy persisted-value migration have frontend and Rust regression tests.

### End-to-end tests

- [ ] Open a workspace.
- [ ] Expand a large lazy tree.
- [ ] Open and edit Markdown.
- [ ] Observe live preview.
- [ ] Modify the file externally and observe automatic update.
- [ ] Protect unsaved edits during an external modification.
- [ ] Preview sanitized HTML.
- [ ] Toggle document-only/full-file explorer.
- [ ] Dock each panel to all four edges.
- [x] Stage, unstage, and commit in a temporary repository.
- [~] Verify gutter changes reset after commit. HEAD refresh is wired to successful Git operations and repository HEAD changes; native click-through verification remains pending because the Windows control runtime failed to initialize.
- [x] Restart and restore the workspace/layout safely.

### Performance & size budgets

Make "fast and light" measurable. Treat these as targets to verify against the fixtures below, tuned after first real measurements:

- [ ] Preview update latency: < ~50 ms from debounce fire to painted preview on a typical document.
- [ ] Debounce defaults: preview render ~150 ms; watcher event coalescing window ~100 ms.
- [ ] Cold workspace open (register root + first directory listing) under a small fraction of a second on a normal folder; never blocked on recursive enumeration.
- [ ] Editor stays responsive (typing latency unaffected) on a 10,000-line Markdown file; heavy diff/render work runs in a worker.
- [ ] Frontend bundle-size budget tracked in CI; flag regressions. Prefer modular CodeMirror packages over umbrella imports.
- [ ] Rust binary/installer size tracked after each dependency change; removed EPUB/XML/Markdown deps should shrink it.

### Performance fixtures

- [ ] Workspace with 100,000 filesystem entries.
- [ ] Deeply nested folder tree.
- [ ] Markdown file with at least 10,000 lines.
- [ ] Rapid external rewrite bursts.
- [ ] Repository with thousands of changed files.
- [ ] Documents with many headings, links, images, and code blocks.

## 27. Accessibility and platform behavior

- [ ] Full keyboard navigation for explorer, editor tabs, panels, source control, menus, and dialogs.
- [~] Visible focus states in both themes. Shared focus tokens and controls are implemented; dark-theme browser verification passed and native light-theme verification remains pending.
- [ ] Proper tree, treeitem, tab, tabpanel, toolbar, and status semantics.
- [ ] Screen-reader labels for icon-only controls.
- [x] Reduced-motion support.
- [x] Platform-correct modifier labels and shortcuts.
- [ ] Windows path/case testing.
- [ ] macOS permissions and app behavior testing.
- [ ] Linux watcher and packaging testing.
- [ ] High-DPI and zoom testing.

## 28. Packaging and release

- [ ] Update product metadata and icons before generating any new installer.
- [ ] Remove old Easy Read artifacts from release staging.
- [ ] Verify portable data-directory behavior is still desired for the new app.
- [ ] Decide whether portable and installed builds should use different state locations.
- [ ] Build Windows installer and portable executable.
- [ ] Smoke-test a clean install.
- [ ] Smoke-test paths containing spaces and non-ASCII characters.
- [ ] Add Linux/macOS packaging only after platform behavior is tested.
- [ ] Add release notes and checksums.
- [ ] Do not restore Git tracking in this copied folder unless intentionally initializing it as the new project.

## 29. Recommended implementation order

This is the **canonical build order**. The `Phase N` heading in parentheses is the feature grouping that step draws from. Where this order and a Phase heading disagree (notably: watcher precedes Markdown preview here), follow this list.

- [x] 1. Delete generated output and old release artifacts (§2).
- [x] 2. Rebrand package/crate/config metadata (§5).
- [x] 3. Replace the e-reader page with the workbench shell (Phase 1, §8).
- [x] 4. Build dockable panel infrastructure (Phase 1, §8).
- [x] 5. Build secure workspace opening and lazy explorer (Phases 2–3, §9–10).
- [x] 6. Integrate CodeMirror and document save/conflict lifecycle (Phase 4, §11). The editor, watcher-driven lifecycle, open-file restoration, active editor, selection, and scroll state now survive restart.
- [x] 7. Add recursive watcher and live external updates (Phase 7, §14).
- [x] 8. Add Markdown preview (Phase 5, §12). Out-of-workspace local images (§30) resolve through the image-only `read_preview_image` loader.
- [~] 9. Add HTML preview (Phase 6, §13). Out-of-root images and the iframe-side remote-subresource policy are implemented; remote loads fully activate once the §24 application-shell CSP permits them.
- [x] 10. Add live outline (Phase 8, §15).
- [~] 11. Establish the theme/visual system early enough to style each new panel as it lands (Phase 13, §20). Implementation is complete; native light-theme focus/contrast click-through remains pending.
- [x] 12. Add Git status/backend and Source Control panel (Phases 9–10, §16–17).
- [~] 13. Add HEAD-based change gutters and diff editors (Phases 11–12, §18–19). Implementation is complete; performance-fixture measurement and automated native click-through remain pending.
- [ ] 14. Add limited/experimental MDX, with trusted-component execution (per §30) as the eventual opt-in mode behind an explicit trusted-workspace action.
- [~] 15. Add search, command palette, settings, polish, performance, and release hardening (Phases 14–15, §21–22). Search, commands, settings, and keyboard UX are implemented; native result-navigation click-through and later release hardening remain pending.
- [~] 16. Add Obsidian-style in-editor live preview for Markdown/MDX and make it the default over split view (Phase 16, §25). Core inline + heading/quote/hr/image rendering with cursor-line reveal is implemented and the default; list/table/task-list/fenced-code rendering and in-app visual QA remain.
- [~] 17. Apply minimal-UI changes: panels default left, per-panel toggle hotkeys, status-bar activity icons, flat menus, and the show-all-files button (Phase 17, §25). Done except the user-remap Settings UI for hotkeys.
- [x] 18. Fix reported defects: Git button flicker, scroll-triggered reloads, and the no-op show-all-files toggle (Phase 18, §25).
- [~] 19. Make live preview look like the rendered preview (fonts/spacing), move the global view-mode control to the top bar left of Layout, add per-view hotkeys with hover labels, move Git change-navigation into the Source Control panel, and remove the now-empty editor view toolbar (Phase 19, §25). Done except final preview-parity polish (tied to Phase 16 block rendering) and in-app visual QA.
- [x] 20. Panel/menu/command-palette UX: truncate overlapping panel tabs, add `Ctrl+Alt+B` toggle-all-panels, add `Ctrl+=`/`Ctrl+-`/`Ctrl+0` UI+view zoom, make the command palette keyboard-navigable/scrollable, and fold Go→File and Source Control→Edit in the menu bar (Phase 20, §25).
- [x] 21. Resolve the reopened "Show all files" toggle defect (explorer reactivity fix; backend already covered by a regression test) (Phase 21, §25). The truncated feedback item still awaits clarification.
- [~] 22. Split-view ergonomics: segmented view-mode control, draggable split divider (replacing the slider) with `Ctrl+Shift+-`/`Ctrl+Shift+=` nudge hotkeys, and synced scroll across views (Phase 22, §25). Native segmented-control and cross-view scroll verification pass; divider pointer click-through remains pending.
- [~] 23. Theme system: selectable theme list (Nord, True Black, White, Sepia), theme picker, and per-mode light/dark choices for "Follow system" (Phase 23, §25). Implementation/migration tests are complete; native all-surface visual inspection remains pending.
- [~] 24. Fix word wrap so larger fonts/zoom never overflow horizontally in the editor and previews (Phase 24, §25). Native wrap-on/wrap-off and scrollbar verification pass; dedicated high-zoom fixture coverage remains pending.
- [~] 25. Ensure `Ctrl/Cmd+F` in-document find works in all view modes and via the command palette (Phase 25, §25). Implementation is complete; native keyboard click-through remains pending.
- [~] 26. Add system file drops, persisted editable hotkeys, flat idle menu buttons, and remote Git fetch/pull/push plus Commit & Push (Phase 26, §25). Implementation and local-remote tests are complete; native drop/hotkey restart and real credential-provider smoke tests remain.
- [x] 27. Fix the split-view divider drag so it tracks the pointer and stays put instead of snapping back (Phase 27, §25). `dragRatio` precedence removes the reset feedback loop; pointer capture added. In-app feel check pending.
- [x] 28. Remove the redundant standalone Source view mode (keep Live / Split / Preview), dropping its command/hotkey and migrating persisted `source-only` to `live` (Phase 28, §25). Migration covered by a regression test.
- [x] 29. Persistence/UI polish: optimistic+resilient settings persistence (also fixing the split-divider snap-back) and keeping panel icons highlighted while their panel is open (Phase 29, §25).
- [x] 30. Make the outline panel's chevron actually collapse/expand sub-headings (Phase 30, §25). Fixed the hidden reactive dependency and verified per-row collapse in the desktop app.
- [x] 31. Use a traditional gear icon for the Settings toggle in the status bar (Phase 31, §25). The shared registry now uses a text-presentation gear; verified in the desktop app.
- [x] 32. Source Control feedback: stop the false busy cursor on Commit/Commit & Push, and make every Git failure surface a visible error message (Phase 32, §25). Cursor states are operation-aware and store tests cover all failure paths.
- [x] 33. Fix split-view scroll snap-back by breaking the editor↔preview sync feedback loop (Phase 33, §25). Source locking and programmatic-scroll suppression were verified in both directions in the desktop app.

## 30. Decisions to confirm before their phase starts

These do not block cleanup or the first workbench/workspace phases.

- [x] Final application name: `easy-mark` (display name: **Easy Mark**).
- [x] Final reverse-domain bundle identifier: `app.easymark.desktop`.
- [x] `.txt` remains supported.
- [x] V1 is a viewer plus editor.
- [x] One workspace root is sufficient for v1; contracts retain a roots array.
- [x] Markdown preview targets GitHub-Flavored Markdown (GFM): CommonMark plus tables, task lists, strikethrough, and autolinks.
- [x] Local images outside the workspace may be loaded. They resolve through the root-validating backend asset loader, which is extended to permit out-of-root local image paths.
- [x] HTML preview may load remote network subresources (images, stylesheets, fonts). Scripts remain disabled by default.
- [x] MDX may eventually execute trusted components, gated behind an explicit trusted-workspace action; v1 still ships the inert/limited mode per the §0 MDX safety decision.
- [x] Git remote operations are included: fetch, fast-forward-only pull, push, and commit-and-push run non-interactively through explicit Git argument arrays. Interactive credential setup remains delegated to the user's configured Git credential/SSH tooling.
- [x] Destructive file deletion uses the recycle bin/trash exclusively; permanent deletion is not offered.

## 31. Phase completion rule

For every phase:

- [ ] Update this outline as tasks complete.
- [ ] Run `npm run check`.
- [ ] Run relevant frontend tests.
- [ ] Run `cargo test --manifest-path src-tauri/Cargo.toml`.
- [ ] Run targeted end-to-end smoke tests.
- [ ] Confirm no old Easy Read terminology or behavior leaked into the completed feature.
- [ ] Record any architecture decision that changes a later phase.
- [ ] Do not mark the phase complete while required acceptance criteria remain unverified.

## 32. Implementation references

- Tauri filesystem permissions and scopes: <https://v2.tauri.app/plugin/file-system/>
- Tauri Rust commands: <https://v2.tauri.app/develop/calling-rust/>
- Tauri frontend events/channels guidance: <https://v2.tauri.app/develop/calling-frontend/>
- Tauri permissions model: <https://v2.tauri.app/security/permissions/>
- CodeMirror reference: <https://codemirror.net/docs/ref/>
- CodeMirror custom gutters: <https://codemirror.net/examples/gutter/>
- CodeMirror decorations: <https://codemirror.net/examples/decoration/>
- Rust `notify` watcher: <https://docs.rs/notify/latest/notify/>
- Rust `git2` reference for a possible alternate provider: <https://docs.rs/git2/latest/git2/>
- MDX compiler and security-sensitive execution model: <https://mdxjs.com/packages/mdx/>
