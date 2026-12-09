//! When the window lets a refresh run: the platform's rule, as a pure function.
//!
//! The maintainer's decision (2026-12-06): on macOS a refresh runs while any part of the window
//! is visible (macOS reports a fully covered window); on Windows only while gitMedussa is the
//! active window (Windows reports minimised and hidden windows, not covered ones). GPUI gives
//! both facts: `Window::is_visible` (macOS: `NSWindow.occlusionState`; Windows: shown and not
//! minimised) and `Window::is_window_active`.

/// Which fact of the window decides whether a refresh may run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshRule {
    /// While any part of the window is visible (macOS).
    WhileVisible,
    /// While the window is the active one (Windows).
    WhileActive,
}

impl RefreshRule {
    /// The rule of the platform this program was built for: [`RefreshRule::WhileVisible`] on
    /// macOS, [`RefreshRule::WhileActive`] everywhere else.
    pub const fn for_this_platform() -> RefreshRule {
        if cfg!(target_os = "macos") {
            RefreshRule::WhileVisible
        } else {
            RefreshRule::WhileActive
        }
    }
}

/// What the window says about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowFacts {
    /// At least part of the window is presented on screen.
    pub visible: bool,
    /// The window is the active one (it takes the keyboard).
    pub active: bool,
}

/// True when `rule` lets a refresh run in a window with these `facts`. A window that is not
/// presented at all never does, whatever it says about being active.
pub fn refresh_allowed(rule: RefreshRule, facts: WindowFacts) -> bool {
    match rule {
        RefreshRule::WhileVisible => facts.visible,
        RefreshRule::WhileActive => facts.visible && facts.active,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(visible: bool, active: bool) -> WindowFacts {
        WindowFacts { visible, active }
    }

    #[test]
    fn the_macos_rule_runs_while_any_part_is_visible_active_or_not() {
        let rule = RefreshRule::WhileVisible;
        assert!(refresh_allowed(rule, facts(true, true)));
        assert!(refresh_allowed(rule, facts(true, false)));
        assert!(!refresh_allowed(rule, facts(false, false)));
    }

    #[test]
    fn the_windows_rule_runs_only_while_the_window_is_active() {
        let rule = RefreshRule::WhileActive;
        assert!(refresh_allowed(rule, facts(true, true)));
        assert!(!refresh_allowed(rule, facts(true, false)));
        assert!(!refresh_allowed(rule, facts(false, false)));
    }

    #[test]
    fn a_window_that_is_not_presented_never_refreshes() {
        // A minimised window can still be reported active for a moment on some systems.
        for rule in [RefreshRule::WhileVisible, RefreshRule::WhileActive] {
            assert!(!refresh_allowed(rule, facts(false, true)), "{rule:?}");
        }
    }

    #[test]
    fn this_platform_has_its_rule() {
        let expected = if cfg!(target_os = "macos") {
            RefreshRule::WhileVisible
        } else {
            RefreshRule::WhileActive
        };
        assert_eq!(RefreshRule::for_this_platform(), expected);
    }
}
