use egui_dock::{DockState, NodeIndex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditorKind {
    Viewport,
    Outliner,
    Properties,
}

impl EditorKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Viewport => "3D Viewport",
            Self::Outliner => "Outliner",
            Self::Properties => "Properties",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EditorTab {
    pub id: u64,
    pub kind: EditorKind,
}

impl EditorTab {
    pub fn new(id: u64, kind: EditorKind) -> Self {
        Self { id, kind }
    }
}

pub fn default_workspace() -> DockState<EditorTab> {
    let mut workspace = DockState::new(vec![EditorTab::new(1, EditorKind::Viewport)]);
    let [_viewport, right] = workspace.main_surface_mut().split_right(
        NodeIndex::root(),
        0.72,
        vec![EditorTab::new(2, EditorKind::Outliner)],
    );
    workspace.main_surface_mut().split_below(
        right,
        0.5,
        vec![EditorTab::new(3, EditorKind::Properties)],
    );
    workspace
}

pub fn has_editor(workspace: &DockState<EditorTab>, kind: EditorKind) -> bool {
    workspace.find_tab_from(|tab| tab.kind == kind).is_some()
}

pub fn add_editor(
    workspace: &mut DockState<EditorTab>,
    next_id: &mut u64,
    kind: EditorKind,
) {
    if has_editor(workspace, kind) {
        return;
    }
    let tab = EditorTab::new(*next_id, kind);
    *next_id += 1;
    workspace.push_to_focused_leaf(tab);
}

pub fn remove_editor(workspace: &mut DockState<EditorTab>, kind: EditorKind) {
    workspace.retain_tabs(|tab| tab.kind != kind);
}
