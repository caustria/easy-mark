use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Component, Path};

pub const LAYOUT_SCHEMA_VERSION: u32 = 1;
pub const MIN_PANEL_SIZE: u32 = 160;
pub const MAX_PANEL_SIZE: u32 = 720;
pub const STATE_SCHEMA_VERSION: u32 = 5;
pub const MAX_RECENT_WORKSPACES: usize = 10;
pub const MAX_WORKSPACE_STATES: usize = 32;
pub const MAX_EXPANDED_PATHS: usize = 500;
pub const MAX_OPEN_EDITORS: usize = 50;
pub const MAX_PERSISTED_PATH_BYTES: usize = 4096;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub roots: Vec<WorkspaceRoot>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRoot {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineEnding {
    #[default]
    Lf,
    Crlf,
}

impl LineEnding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Crlf => "\r\n",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentFormat {
    Markdown,
    Mdx,
    Html,
    Text,
    Unsupported,
}

impl DocumentFormat {
    pub fn is_supported(self) -> bool {
        !matches!(self, Self::Unsupported)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeNode {
    pub id: String,
    pub root_id: String,
    pub name: String,
    pub relative_path: String,
    pub kind: NodeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<DocumentFormat>,
    pub selectable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_children: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children_loaded: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_status: Option<GitFileStatus>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    File,
    Folder,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenDocument {
    pub id: String,
    pub root_id: String,
    pub relative_path: String,
    pub format: DocumentFormat,
    pub text: String,
    pub encoding: String,
    pub had_bom: bool,
    pub line_ending: LineEnding,
    pub editor_config: EditorConfig,
    pub degraded_mode: bool,
    pub disk_revision: String,
    pub dirty: bool,
    pub externally_modified: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorConfig {
    pub indent_style: Option<IndentStyle>,
    pub indent_size: Option<u32>,
    pub tab_width: Option<u32>,
    pub end_of_line: Option<LineEnding>,
    pub insert_final_newline: Option<bool>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IndentStyle {
    Space,
    Tab,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub system_light_theme: ThemeId,
    pub system_dark_theme: ThemeId,
    pub editor_font_size: u32,
    pub editor_font_family: String,
    pub editor_tab_size: u32,
    pub editor_word_wrap: bool,
    pub reopen_last_workspace: bool,
    pub experimental_mdx: bool,
    pub default_full_file_mode: bool,
    pub show_hidden_files: bool,
    pub respect_ignored_files: bool,
    pub autosave: AutosaveMode,
    pub autosave_delay_ms: u32,
    pub preview_mode: PreviewMode,
    pub split_orientation: SplitOrientation,
    pub split_ratio: u32,
    pub ui_zoom_level: i32,
    pub keyboard_shortcuts: HashMap<String, String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            system_light_theme: ThemeId::White,
            system_dark_theme: ThemeId::Nord,
            editor_font_size: 13,
            editor_font_family: "JetBrains Mono".into(),
            editor_tab_size: 4,
            editor_word_wrap: true,
            reopen_last_workspace: true,
            experimental_mdx: false,
            default_full_file_mode: false,
            show_hidden_files: false,
            respect_ignored_files: true,
            autosave: AutosaveMode::Off,
            autosave_delay_ms: 1000,
            preview_mode: PreviewMode::Live,
            split_orientation: SplitOrientation::Vertical,
            split_ratio: 50,
            ui_zoom_level: 0,
            keyboard_shortcuts: HashMap::new(),
        }
    }
}

impl AppSettings {
    pub fn normalize(mut self) -> Self {
        self.editor_font_size = self.editor_font_size.clamp(9, 32);
        self.editor_tab_size = self.editor_tab_size.clamp(1, 16);
        self.autosave_delay_ms = self.autosave_delay_ms.clamp(250, 60_000);
        self.split_ratio = self.split_ratio.clamp(25, 75);
        self.ui_zoom_level = self.ui_zoom_level.clamp(-5, 10);
        self.keyboard_shortcuts.retain(|command, shortcut| {
            !command.trim().is_empty()
                && command.len() <= 128
                && shortcut.len() <= 64
                && !shortcut
                    .chars()
                    .any(|character| matches!(character, '\r' | '\n' | '\0'))
        });
        if self.keyboard_shortcuts.len() > 64 {
            self.keyboard_shortcuts = self.keyboard_shortcuts.into_iter().take(64).collect();
        }
        if self.system_light_theme.is_dark() {
            self.system_light_theme = ThemeId::White;
        }
        if !self.system_dark_theme.is_dark() {
            self.system_dark_theme = ThemeId::Nord;
        }
        if self.editor_font_family.trim().is_empty() {
            self.editor_font_family = "JetBrains Mono".into();
        }
        self
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedPath {
    pub kind: DroppedPathKind,
    pub workspace_path: String,
    pub relative_path: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DroppedPathKind {
    Folder,
    Document,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AutosaveMode {
    #[default]
    Off,
    AfterDelay,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PreviewMode {
    Split,
    PreviewOnly,
    /// Obsidian-style in-editor live preview (the Markdown default; see §25).
    /// `#[serde(other)]` migrates any legacy/unknown value — including the
    /// removed `source-only` (§25 Phase 28) — to live on load.
    #[default]
    #[serde(other)]
    Live,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitOrientation {
    #[default]
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreference {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "nord", alias = "dark")]
    Nord,
    #[serde(rename = "true-black")]
    TrueBlack,
    #[serde(rename = "white", alias = "light")]
    White,
    #[serde(rename = "sepia")]
    Sepia,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeId {
    #[default]
    #[serde(rename = "nord", alias = "dark")]
    Nord,
    #[serde(rename = "true-black")]
    TrueBlack,
    #[serde(rename = "white", alias = "light")]
    White,
    #[serde(rename = "sepia")]
    Sepia,
}

impl ThemeId {
    fn is_dark(self) -> bool {
        matches!(self, Self::Nord | Self::TrueBlack)
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelId {
    Explorer,
    Outline,
    SourceControl,
    Settings,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockEdge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelPlacement {
    pub panel_id: PanelId,
    pub edge: DockEdge,
    pub order: u32,
    pub size: u32,
    pub visible: bool,
}

impl PanelPlacement {
    pub fn normalize(&mut self) {
        self.size = self.size.clamp(MIN_PANEL_SIZE, MAX_PANEL_SIZE);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockLayout {
    pub schema_version: u32,
    pub active_panel_by_edge: HashMap<DockEdge, PanelId>,
    pub panels: Vec<PanelPlacement>,
}

impl Default for DockLayout {
    fn default() -> Self {
        let mut active_panel_by_edge = HashMap::new();
        active_panel_by_edge.insert(DockEdge::Left, PanelId::Explorer);
        Self {
            schema_version: LAYOUT_SCHEMA_VERSION,
            active_panel_by_edge,
            panels: vec![
                PanelPlacement {
                    panel_id: PanelId::Explorer,
                    edge: DockEdge::Left,
                    order: 0,
                    size: 250,
                    visible: true,
                },
                PanelPlacement {
                    panel_id: PanelId::Outline,
                    edge: DockEdge::Right,
                    order: 0,
                    size: 250,
                    visible: false,
                },
                PanelPlacement {
                    panel_id: PanelId::SourceControl,
                    edge: DockEdge::Left,
                    order: 1,
                    size: 250,
                    visible: false,
                },
                PanelPlacement {
                    panel_id: PanelId::Settings,
                    edge: DockEdge::Right,
                    order: 1,
                    size: 250,
                    visible: false,
                },
            ],
        }
    }
}

impl DockLayout {
    pub fn normalize(mut self) -> Self {
        if self.schema_version != LAYOUT_SCHEMA_VERSION {
            return Self::default();
        }
        for placement in &mut self.panels {
            placement.normalize();
        }
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    pub schema_version: u32,
    pub settings: AppSettings,
    pub recent_workspaces: Vec<String>,
    pub last_workspace: Option<String>,
    #[serde(default)]
    pub workspace_states: HashMap<String, WorkspaceUiState>,
    pub layout: DockLayout,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceUiState {
    pub initialized: bool,
    pub expanded_paths: Vec<String>,
    pub selected_path: Option<String>,
    pub full_file_mode: bool,
    pub open_editors: Vec<PersistedEditorState>,
    pub active_editor: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[serde(rename_all = "camelCase")]
pub struct PersistedEditorState {
    pub relative_path: String,
    pub selection_anchor: u32,
    pub selection_head: u32,
    pub scroll_top: u32,
    pub scroll_left: u32,
}

impl WorkspaceUiState {
    pub fn normalize(mut self) -> Self {
        self.expanded_paths = normalize_paths(self.expanded_paths, MAX_EXPANDED_PATHS);
        self.selected_path = self.selected_path.and_then(normalize_relative_path);

        let mut seen = std::collections::HashSet::new();
        self.open_editors = self
            .open_editors
            .into_iter()
            .filter_map(|mut editor| {
                editor.relative_path = normalize_relative_path(editor.relative_path)?;
                let key = path_comparison_key(&editor.relative_path);
                seen.insert(key).then_some(editor)
            })
            .take(MAX_OPEN_EDITORS)
            .collect();
        self.active_editor =
            self.active_editor
                .and_then(normalize_relative_path)
                .filter(|active| {
                    let key = path_comparison_key(active);
                    self.open_editors
                        .iter()
                        .any(|editor| path_comparison_key(&editor.relative_path) == key)
                });
        self
    }
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            schema_version: STATE_SCHEMA_VERSION,
            settings: AppSettings::default(),
            recent_workspaces: Vec::new(),
            last_workspace: None,
            workspace_states: HashMap::new(),
            layout: DockLayout::default(),
        }
    }
}

impl PersistedState {
    pub fn normalize(mut self) -> Self {
        if self.schema_version > STATE_SCHEMA_VERSION || self.schema_version == 0 {
            return Self::default();
        }
        self.schema_version = STATE_SCHEMA_VERSION;
        self.settings = self.settings.normalize();
        self.layout = self.layout.normalize();
        let mut recent_seen = std::collections::HashSet::new();
        self.recent_workspaces.retain(|path| {
            !path.is_empty()
                && path.len() <= MAX_PERSISTED_PATH_BYTES
                && recent_seen.insert(path_comparison_key(path))
        });
        self.recent_workspaces.truncate(MAX_RECENT_WORKSPACES);
        if self
            .last_workspace
            .as_ref()
            .is_some_and(|path| path.is_empty() || path.len() > MAX_PERSISTED_PATH_BYTES)
        {
            self.last_workspace = None;
        }
        self.workspace_states = self
            .workspace_states
            .into_iter()
            .filter(|(root_id, _)| !root_id.is_empty() && root_id.len() <= 128)
            .map(|(root_id, state)| (root_id, state.normalize()))
            .take(MAX_WORKSPACE_STATES)
            .collect();
        self
    }
}

fn normalize_paths(paths: Vec<String>, limit: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    paths
        .into_iter()
        .filter_map(normalize_relative_path)
        .filter(|path| seen.insert(path_comparison_key(path)))
        .take(limit)
        .collect()
}

fn normalize_relative_path(path: String) -> Option<String> {
    if path.is_empty() || path.len() > MAX_PERSISTED_PATH_BYTES {
        return None;
    }
    let normalized = path.replace('\\', "/");
    let candidate = Path::new(&normalized);
    if candidate.is_absolute()
        || normalized.starts_with('/')
        || normalized
            .as_bytes()
            .get(1)
            .is_some_and(|character| *character == b':')
        || candidate
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return None;
    }
    Some(normalized)
}

fn path_comparison_key(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    if cfg!(windows) {
        normalized.to_lowercase()
    } else {
        normalized
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FilesystemEventKind {
    Create,
    Modify,
    Remove,
    Rename,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesystemEvent {
    pub event_id: String,
    pub root_id: String,
    pub kind: FilesystemEventKind,
    pub relative_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_relative_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    pub observed_at_ms: u64,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GitStatusCode {
    Unmodified,
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    Untracked,
    Ignored,
    Conflicted,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitFileStatus {
    pub relative_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_relative_path: Option<String>,
    pub index_status: GitStatusCode,
    pub worktree_status: GitStatusCode,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitRepositoryStatus {
    pub id: String,
    pub root_id: String,
    pub repository_root: String,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub files: Vec<GitFileStatus>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStatusResponse {
    pub git_available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository: Option<GitRepositoryStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitOperationResult {
    pub message: String,
    pub changed_paths: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitFileVersions {
    pub relative_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSearchRequest {
    pub request_id: String,
    pub root_id: String,
    pub query: String,
    #[serde(default)]
    pub all_text_files: bool,
    #[serde(default)]
    pub include_hidden: bool,
    #[serde(default = "default_true")]
    pub respect_ignored: bool,
    #[serde(default)]
    pub cursor: usize,
    #[serde(default = "default_search_limit")]
    pub limit: usize,
    #[serde(default)]
    pub filenames_only: bool,
}

fn default_true() -> bool {
    true
}

fn default_search_limit() -> usize {
    100
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSearchMatch {
    pub relative_path: String,
    pub line: usize,
    pub column: usize,
    pub offset: usize,
    pub preview: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSearchPage {
    pub request_id: String,
    pub results: Vec<WorkspaceSearchMatch>,
    pub next_cursor: Option<usize>,
    pub truncated: bool,
}

#[cfg(test)]
mod tests {
    use super::{
        AppSettings, AutosaveMode, DockLayout, FilesystemEvent, FilesystemEventKind, PanelId,
        PanelPlacement, PersistedEditorState, PersistedState, ThemeId, ThemePreference,
        WorkspaceUiState, MAX_EXPANDED_PATHS, MAX_OPEN_EDITORS, MAX_PANEL_SIZE, MIN_PANEL_SIZE,
        STATE_SCHEMA_VERSION,
    };

    #[test]
    fn clamps_persisted_panel_sizes() {
        let mut layout = DockLayout::default();
        layout.panels[0].size = 1;
        layout.panels[1].size = u32::MAX;
        let normalized = layout.normalize();
        assert_eq!(normalized.panels[0].size, MIN_PANEL_SIZE);
        assert_eq!(normalized.panels[1].size, MAX_PANEL_SIZE);
    }

    #[test]
    fn invalid_layout_schema_resets_to_safe_defaults() {
        let mut layout = DockLayout::default();
        layout.schema_version = 99;
        let normalized = layout.normalize();
        assert_eq!(normalized.schema_version, 1);
        assert!(normalized
            .panels
            .iter()
            .any(|panel| panel.panel_id == PanelId::Explorer && panel.visible));
    }

    #[test]
    fn contract_serialization_uses_camel_case_and_string_enums() {
        let state = PersistedState::default();
        let json = serde_json::to_value(state).unwrap();
        assert_eq!(json["schemaVersion"], STATE_SCHEMA_VERSION);
        assert_eq!(json["settings"]["theme"], "system");
        assert_eq!(json["layout"]["panels"][0]["panelId"], "explorer");
        assert_eq!(json["layout"]["panels"][0]["edge"], "left");
    }

    #[test]
    fn placement_type_remains_serializable() {
        let placement: PanelPlacement = DockLayout::default().panels.remove(0);
        assert_eq!(serde_json::to_value(placement).unwrap()["size"], 250);
    }

    #[test]
    fn filesystem_event_contract_has_deduplication_fields() {
        let event = FilesystemEvent {
            event_id: "event-1".into(),
            root_id: "root-1".into(),
            kind: FilesystemEventKind::Rename,
            relative_path: "new.md".into(),
            previous_relative_path: Some("old.md".into()),
            revision: Some("v1-10-20-hash".into()),
            observed_at_ms: 42,
        };
        let json = serde_json::to_value(event).unwrap();
        assert_eq!(json["kind"], "rename");
        assert_eq!(json["previousRelativePath"], "old.md");
        assert_eq!(json["eventId"], "event-1");
        assert_eq!(json["observedAtMs"], 42);
    }

    #[test]
    fn older_settings_gain_safe_autosave_defaults() {
        let settings: AppSettings = serde_json::from_value(serde_json::json!({
            "theme": "system",
            "reopenLastWorkspace": true,
            "experimentalMdx": false
        }))
        .unwrap();
        assert!(matches!(settings.autosave, AutosaveMode::Off));
        assert_eq!(settings.autosave_delay_ms, 1000);
        assert_eq!(settings.editor_font_size, 13);
        assert_eq!(settings.editor_tab_size, 4);
        assert_eq!(settings.system_light_theme, ThemeId::White);
        assert_eq!(settings.system_dark_theme, ThemeId::Nord);
    }

    #[test]
    fn legacy_light_and_dark_theme_values_migrate_to_registry_ids() {
        let light: AppSettings =
            serde_json::from_value(serde_json::json!({ "theme": "light" })).unwrap();
        let dark: AppSettings =
            serde_json::from_value(serde_json::json!({ "theme": "dark" })).unwrap();
        assert_eq!(light.theme, ThemePreference::White);
        assert_eq!(dark.theme, ThemePreference::Nord);
    }

    #[test]
    fn legacy_source_only_preview_mode_migrates_to_live() {
        // The removed `source-only` view mode (§25 Phase 28) must not break
        // deserialization; it falls back to the live default.
        let legacy: AppSettings =
            serde_json::from_value(serde_json::json!({ "previewMode": "source-only" })).unwrap();
        assert!(matches!(legacy.preview_mode, super::PreviewMode::Live));
        let split: AppSettings =
            serde_json::from_value(serde_json::json!({ "previewMode": "split" })).unwrap();
        assert!(matches!(split.preview_mode, super::PreviewMode::Split));
    }

    #[test]
    fn version_one_state_migrates_and_clamps_settings() {
        let mut state = PersistedState::default();
        state.schema_version = 1;
        state.settings.editor_font_size = 100;
        state.settings.editor_tab_size = 0;
        let migrated = state.normalize();
        assert_eq!(migrated.schema_version, STATE_SCHEMA_VERSION);
        assert_eq!(migrated.settings.editor_font_size, 32);
        assert_eq!(migrated.settings.editor_tab_size, 1);
    }

    #[test]
    fn older_workspace_state_defaults_the_initialized_marker() {
        let mut json = serde_json::to_value(PersistedState::default()).unwrap();
        json["schemaVersion"] = serde_json::json!(1);
        json["workspaceStates"] = serde_json::json!({
            "root-old": {
                "expandedPaths": ["docs"],
                "selectedPath": "docs/readme.md",
                "fullFileMode": false
            }
        });
        let state: PersistedState = serde_json::from_value(json).unwrap();
        let migrated = state.normalize();
        assert!(!migrated.workspace_states["root-old"].initialized);
        assert_eq!(
            migrated.workspace_states["root-old"]
                .selected_path
                .as_deref(),
            Some("docs/readme.md")
        );
    }

    #[test]
    fn workspace_state_is_bounded_and_rejects_untrusted_paths() {
        let state = WorkspaceUiState {
            initialized: true,
            expanded_paths: (0..MAX_EXPANDED_PATHS + 20)
                .map(|index| format!("folder-{index}"))
                .chain(["../escape".into(), "C:/absolute".into()])
                .collect(),
            selected_path: Some("../escape.md".into()),
            full_file_mode: false,
            open_editors: (0..MAX_OPEN_EDITORS + 10)
                .map(|index| PersistedEditorState {
                    relative_path: format!("note-{index}.md"),
                    ..PersistedEditorState::default()
                })
                .chain([PersistedEditorState {
                    relative_path: "../secret.md".into(),
                    ..PersistedEditorState::default()
                }])
                .collect(),
            active_editor: Some("../secret.md".into()),
        }
        .normalize();
        assert_eq!(state.expanded_paths.len(), MAX_EXPANDED_PATHS);
        assert_eq!(state.open_editors.len(), MAX_OPEN_EDITORS);
        assert!(state.selected_path.is_none());
        assert!(state.active_editor.is_none());
    }

    #[test]
    fn persisted_editor_state_never_contains_document_content() {
        let json = serde_json::to_string(&PersistedEditorState {
            relative_path: "notes/private.md".into(),
            selection_anchor: 3,
            selection_head: 7,
            scroll_top: 20,
            scroll_left: 0,
        })
        .unwrap();
        assert!(!json.contains("\"text\""));
        assert!(!json.contains("diskRevision"));
        assert!(!json.contains("gitStatus"));
    }
}
