//! The view choices of the window to and from the settings file's types.
//!
//! What is saved is what the window holds as a choice of the user: the diff view's four choices,
//! Path or Tree in the three panels of the right side, the graph's column widths and the widths
//! of the two side panels. Not saved: whether the right panel is open (it follows the selection,
//! see `shell::collapse`).

use crate::diff::{DiffChoices, DiffMode};
use crate::graph::Chosen;
use crate::page::PanelChoices;
use crate::shell::commit_details::{DetailsChoices, FileLayout};
use crate::shell::panels::{LEFT_DEFAULT, LEFT_MAX, LEFT_MIN, RIGHT_DEFAULT, RIGHT_MAX, RIGHT_MIN};
use gitmedussa_core::settings::{
    ColumnWidths, DiffModeSetting, DiffSettings, FileLayoutSetting, LayoutKey, LayoutSettings,
    ViewSettings,
};

/// The view choices as the window holds them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Live {
    pub diff: DiffChoices,
    pub panels: PanelChoices,
    pub columns: Chosen,
    pub left_width: f32,
    pub right_width: f32,
}

impl Default for Live {
    fn default() -> Live {
        Live {
            diff: DiffChoices::default(),
            panels: PanelChoices::default(),
            columns: Chosen::default(),
            left_width: LEFT_DEFAULT,
            right_width: RIGHT_DEFAULT,
        }
    }
}

/// What the file keeps for `live`: a width that is the default is left out.
pub(crate) fn to_settings(live: &Live) -> ViewSettings {
    let diff = &live.diff;
    let columns = &live.columns;
    let not_default = |width: f32, default: f32| (width != default).then_some(width);
    let mut layout = LayoutSettings::default();
    layout.set_size(
        LayoutKey::LeftPanel,
        not_default(live.left_width, LEFT_DEFAULT),
    );
    layout.set_size(
        LayoutKey::RightPanel,
        not_default(live.right_width, RIGHT_DEFAULT),
    );
    ViewSettings {
        diff: DiffSettings {
            mode: match diff.mode {
                DiffMode::Unified => DiffModeSetting::Unified,
                DiffMode::Split => DiffModeSetting::Split,
                DiffMode::Inline => DiffModeSetting::Inline,
            },
            word_diff: diff.word_diff,
            ignore_whitespace: diff.ignore_whitespace,
            whole_file: diff.whole_file,
        },
        file_layout: layout_setting(live.panels.details.file_layout),
        uncommitted_layout: layout_setting(live.panels.uncommitted),
        stash_layout: layout_setting(live.panels.stash),
        columns: ColumnWidths {
            labels: columns.labels,
            graph: columns.graph,
            author: columns.author,
            date: columns.date,
            sha: columns.sha,
            meta: columns.meta,
        },
        layout,
    }
}

/// The choices the file holds, cut to the limits the window enforces on a drag.
pub(crate) fn from_settings(view: &ViewSettings) -> Live {
    let columns = &view.columns;
    Live {
        diff: DiffChoices {
            mode: match view.diff.mode {
                DiffModeSetting::Unified => DiffMode::Unified,
                DiffModeSetting::Split => DiffMode::Split,
                DiffModeSetting::Inline => DiffMode::Inline,
            },
            word_diff: view.diff.word_diff,
            ignore_whitespace: view.diff.ignore_whitespace,
            whole_file: view.diff.whole_file,
        },
        panels: PanelChoices {
            details: DetailsChoices {
                file_layout: layout(view.file_layout),
            },
            uncommitted: layout(view.uncommitted_layout),
            stash: layout(view.stash_layout),
        },
        columns: Chosen {
            labels: columns.labels,
            graph: columns.graph,
            author: columns.author,
            date: columns.date,
            sha: columns.sha,
            meta: columns.meta,
        },
        left_width: view
            .layout
            .size(LayoutKey::LeftPanel)
            .map_or(LEFT_DEFAULT, |w| w.clamp(LEFT_MIN, LEFT_MAX)),
        right_width: view
            .layout
            .size(LayoutKey::RightPanel)
            .map_or(RIGHT_DEFAULT, |w| w.clamp(RIGHT_MIN, RIGHT_MAX)),
    }
}

fn layout_setting(layout: FileLayout) -> FileLayoutSetting {
    match layout {
        FileLayout::Path => FileLayoutSetting::Path,
        FileLayout::Tree => FileLayoutSetting::Tree,
    }
}

fn layout(setting: FileLayoutSetting) -> FileLayout {
    match setting {
        FileLayoutSetting::Path => FileLayout::Path,
        FileLayoutSetting::Tree => FileLayout::Tree,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::settings::{DiffModeSetting, FileLayoutSetting, MAX_WIDTH};

    #[test]
    fn the_defaults_are_the_files_defaults_both_ways() {
        assert_eq!(to_settings(&Live::default()), ViewSettings::default());
        assert_eq!(from_settings(&ViewSettings::default()), Live::default());
    }

    #[test]
    fn every_diff_choice_makes_the_round_trip() {
        for mode in [DiffMode::Unified, DiffMode::Split, DiffMode::Inline] {
            for (word_diff, ignore_whitespace, whole_file) in [
                (true, false, false),
                (false, true, true),
                (false, false, true),
            ] {
                let live = Live {
                    diff: DiffChoices {
                        mode,
                        word_diff,
                        ignore_whitespace,
                        whole_file,
                    },
                    ..Live::default()
                };
                assert_eq!(from_settings(&to_settings(&live)), live);
            }
        }
        let live = Live {
            diff: DiffChoices {
                mode: DiffMode::Split,
                ..DiffChoices::default()
            },
            ..Live::default()
        };
        assert_eq!(to_settings(&live).diff.mode, DiffModeSetting::Split);
    }

    #[test]
    fn the_three_file_layouts_are_kept_apart() {
        for (details, uncommitted, stash) in [
            (FileLayout::Tree, FileLayout::Path, FileLayout::Path),
            (FileLayout::Path, FileLayout::Tree, FileLayout::Path),
            (FileLayout::Path, FileLayout::Path, FileLayout::Tree),
            (FileLayout::Tree, FileLayout::Tree, FileLayout::Tree),
        ] {
            let live = Live {
                panels: PanelChoices {
                    details: DetailsChoices {
                        file_layout: details,
                    },
                    uncommitted,
                    stash,
                },
                ..Live::default()
            };
            let view = to_settings(&live);
            assert_eq!(
                view.file_layout == FileLayoutSetting::Tree,
                details == FileLayout::Tree
            );
            assert_eq!(from_settings(&view), live);
        }
    }

    #[test]
    fn the_column_widths_the_user_chose_are_kept_and_the_rest_stay_unset() {
        let live = Live {
            columns: Chosen {
                labels: Some(210.),
                graph: None,
                author: Some(150.5),
                date: None,
                sha: Some(80.),
                meta: Some(120.),
            },
            ..Live::default()
        };
        let view = to_settings(&live);
        assert_eq!(view.columns.labels, Some(210.));
        assert_eq!(view.columns.graph, None);
        assert_eq!(view.columns.author, Some(150.5));
        assert_eq!(view.columns.sha, Some(80.));
        assert_eq!(view.columns.meta, Some(120.));
        assert_eq!(from_settings(&view), live);
    }

    #[test]
    fn a_panel_width_that_is_the_default_is_not_saved_and_another_is() {
        let live = Live {
            left_width: 300.,
            ..Live::default()
        };
        let view = to_settings(&live);
        assert_eq!(view.layout.size(LayoutKey::LeftPanel), Some(300.));
        assert_eq!(view.layout.size(LayoutKey::RightPanel), None);
        assert!(
            !view.layout.right_collapsed,
            "the panel follows the selection"
        );
        assert_eq!(from_settings(&view), live);
    }

    #[test]
    fn saved_panel_widths_are_cut_to_the_limits_of_a_drag() {
        let mut view = ViewSettings::default();
        view.layout.set_size(LayoutKey::LeftPanel, Some(MAX_WIDTH));
        view.layout.set_size(LayoutKey::RightPanel, Some(1.));
        let live = from_settings(&view);
        assert_eq!(live.left_width, LEFT_MAX);
        assert_eq!(live.right_width, RIGHT_MIN);
        view.layout.set_size(LayoutKey::LeftPanel, Some(2.));
        view.layout.set_size(LayoutKey::RightPanel, Some(MAX_WIDTH));
        let live = from_settings(&view);
        assert_eq!(live.left_width, LEFT_MIN);
        assert_eq!(live.right_width, RIGHT_MAX);
    }
}
