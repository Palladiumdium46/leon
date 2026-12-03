//! Keyboard shortcuts (QUAL-6): the actions a key is set for, each with
//! its default; the user's own keys are kept in [`Settings::shortcuts`],
//! as GPUI writes keys ("cmd-shift-o", "escape").

use crate::Settings;

/// An action the user can set a key for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shortcut {
    /// Open the new-flow form.
    NewFlow,
    /// Open Settings.
    OpenSettings,
    /// Put the focus in the message box.
    FocusMessage,
    /// Put the focus in the search box.
    FocusSearch,
    /// Open the next flow of the left pane.
    NextFlow,
    /// Open or close the right pane.
    ToggleRightPane,
    /// Open or close the To do page (TODO-3).
    ToggleTodos,
    /// Back to the place visited before (NAV-12).
    GoBack,
    /// Forward again (NAV-12).
    GoForward,
    /// Send the message written, from the message box.
    Send,
    /// Stop the conversation shown while it runs.
    Stop,
    /// Add the comment written on a diff to the pending review.
    AddComment,
    /// Send the pending review, once a comment is added.
    SendReview,
}

impl Shortcut {
    /// Every action, in the order Settings lists them.
    pub const ALL: [Self; 13] = [
        Self::Send,
        Self::Stop,
        Self::AddComment,
        Self::SendReview,
        Self::NewFlow,
        Self::OpenSettings,
        Self::FocusMessage,
        Self::FocusSearch,
        Self::NextFlow,
        Self::ToggleRightPane,
        Self::ToggleTodos,
        Self::GoBack,
        Self::GoForward,
    ];

    /// As the config file writes it.
    pub fn id(self) -> &'static str {
        match self {
            Self::NewFlow => "new_flow",
            Self::OpenSettings => "open_settings",
            Self::FocusMessage => "focus_message",
            Self::FocusSearch => "focus_search",
            Self::NextFlow => "next_flow",
            Self::ToggleRightPane => "toggle_right_pane",
            Self::ToggleTodos => "toggle_todos",
            Self::GoBack => "go_back",
            Self::GoForward => "go_forward",
            Self::Send => "send",
            Self::Stop => "stop",
            Self::AddComment => "add_comment",
            Self::SendReview => "send_review",
        }
    }

    /// From the config file's word.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// What it does, as Settings shows it.
    pub fn label(self) -> &'static str {
        match self {
            Self::NewFlow => "New flow",
            Self::OpenSettings => "Settings",
            Self::FocusMessage => "Message box",
            Self::FocusSearch => "Search flows",
            Self::NextFlow => "Next flow",
            Self::ToggleRightPane => "Right pane",
            Self::ToggleTodos => "To do page",
            Self::GoBack => "Back",
            Self::GoForward => "Forward",
            Self::Send => "Send message",
            Self::Stop => "Stop agent",
            Self::AddComment => "Add review comment",
            Self::SendReview => "Send review",
        }
    }

    /// Its key unless the user sets another: with ⌘ on macOS, Ctrl
    /// elsewhere.
    pub fn default_key(self) -> &'static str {
        let mac = cfg!(target_os = "macos");
        let primary = |mac_key, other| if mac { mac_key } else { other };
        match self {
            Self::NewFlow => primary("cmd-n", "ctrl-n"),
            Self::OpenSettings => primary("cmd-,", "ctrl-,"),
            Self::FocusMessage => primary("cmd-l", "ctrl-l"),
            Self::FocusSearch => primary("cmd-k", "ctrl-k"),
            Self::NextFlow => "ctrl-tab",
            Self::ToggleRightPane => primary("cmd-b", "ctrl-b"),
            Self::ToggleTodos => primary("cmd-t", "ctrl-t"),
            Self::GoBack => primary("cmd-[", "ctrl-["),
            Self::GoForward => primary("cmd-]", "ctrl-]"),
            Self::Send | Self::AddComment | Self::SendReview => "enter",
            Self::Stop => "escape",
        }
    }
}

impl Settings {
    /// The key of `action`: the user's, else its default.
    pub fn shortcut(&self, action: Shortcut) -> &str {
        self.shortcuts
            .get(&action)
            .map_or(action.default_key(), String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::Shortcut;
    use crate::Settings;

    #[test]
    fn each_action_reads_back_and_has_its_key() {
        for action in Shortcut::ALL {
            assert_eq!(Shortcut::from_id(action.id()), Some(action));
        }
        assert_eq!(Shortcut::from_id("quit"), None);
        let mut settings = Settings::default();
        assert_eq!(settings.shortcut(Shortcut::Stop), "escape");
        settings
            .shortcuts
            .insert(Shortcut::Send, "cmd-enter".into());
        assert_eq!(settings.shortcut(Shortcut::Send), "cmd-enter");
    }
}
