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
use crate::shell::panels::{RIGHT_DEFAULT, RIGHT_MAX, RIGHT_MIN};
use gitmedussa_core::settings::{
    ColumnWidths, DiffModeSetting, DiffSettings, FileLayoutSetting, LayoutKey, LayoutSettings,
    ViewSettings,
};

/// The view choices as the window holds them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Live {
    pub diff: DiffChoices,
    pub panels: PanelChoices,
    pub columns: Chosen,
    /// The sizes of the dividers and the collapsed panels, as saved.
    pub layout: LayoutSettings,
}

/// What the file keeps for `live`.
pub(crate) fn to_settings(live: &Live) -> ViewSettings {
    let diff = &live.diff;
    let columns = &live.columns;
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
        layout: live.layout,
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
        layout: view.layout,
    }
}

/// The right panel's width the window starts with: the saved one cut to the limits of a drag,
/// or the default.
pub(crate) fn right_width(layout: &LayoutSettings) -> f32 {
    layout
        .size(LayoutKey::RightPanel)
        .map_or(RIGHT_DEFAULT, |w| w.clamp(RIGHT_MIN, RIGHT_MAX))
}

/// `layout` with the right panel's width the window holds: a width that is the default is left
/// out. (The right panel keeps its width in the window itself until its edge is a shared
/// divider.)
pub(crate) fn with_right_width(mut layout: LayoutSettings, width: f32) -> LayoutSettings {
    layout.set_size(
        LayoutKey::RightPanel,
        (width != RIGHT_DEFAULT).then_some(width),
    );
    layout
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
    fn the_layout_is_carried_as_it_is() {
        let mut layout = LayoutSettings::default();
        layout.set_size(LayoutKey::LeftPanel, Some(300.));
        layout.set_size(LayoutKey::HistoryList, Some(250.));
        layout.left_collapsed = true;
        let live = Live {
            layout,
            ..Live::default()
        };
        let view = to_settings(&live);
        assert_eq!(view.layout, layout);
        assert_eq!(from_settings(&view), live);
    }

    #[test]
    fn a_right_width_that_is_the_default_is_not_saved_and_another_is() {
        let layout = with_right_width(LayoutSettings::default(), RIGHT_DEFAULT);
        assert_eq!(layout.size(LayoutKey::RightPanel), None);
        let layout = with_right_width(layout, 500.);
        assert_eq!(layout.size(LayoutKey::RightPanel), Some(500.));
        assert_eq!(right_width(&layout), 500.);
    }

    #[test]
    fn setting_the_right_width_keeps_the_other_sizes_and_the_collapsed_flags() {
        let mut layout = LayoutSettings::default();
        layout.set_size(LayoutKey::LeftPanel, Some(300.));
        layout.set_size(LayoutKey::HistoryList, Some(250.));
        layout.left_collapsed = true;
        layout.right_collapsed = true;
        let after = with_right_width(layout, 500.);
        assert_eq!(after.size(LayoutKey::RightPanel), Some(500.));
        assert_eq!(after.size(LayoutKey::LeftPanel), Some(300.));
        assert_eq!(after.size(LayoutKey::HistoryList), Some(250.));
        assert!(after.left_collapsed && after.right_collapsed);
    }

    #[test]
    fn a_saved_right_width_is_cut_to_the_limits_of_a_drag() {
        let mut layout = LayoutSettings::default();
        assert_eq!(right_width(&layout), RIGHT_DEFAULT);
        layout.set_size(LayoutKey::RightPanel, Some(MAX_WIDTH));
        assert_eq!(right_width(&layout), RIGHT_MAX);
        layout.set_size(LayoutKey::RightPanel, Some(1.));
        assert_eq!(right_width(&layout), RIGHT_MIN);
    }
}
