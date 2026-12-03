//! The user's shortcuts (QUAL-6, I35): bound from Settings, bound again
//! when they change, read back as a button shows them ("Send ↵").
//!
//! Most go through GPUI's keymap. Three act in a text box or on what runs,
//! so they are caught first, in `intercept_keys`: Stop, and Send and Add
//! comment when set to a key other than Enter (with Enter, the text box
//! sends on Enter itself and Shift+Enter starts a line).

use std::collections::BTreeMap;

use gpui::{Action, App, Context, Global, KeyBinding, Keystroke, OperatingSystem, Window};
use leon_core::Intent;
use leon_domain::{Settings, Shortcut, Status};

use crate::shortcuts::{
    FocusMessage, FocusSearch, GoBack, GoForward, NewFlow, NextFlow, OpenSettings, SendReview,
    ToggleRightPane, ToggleTodos,
};
use crate::workspace::Workspace;

/// The user's keys last bound; `None` before the first snapshot.
pub(crate) type Applied = Option<BTreeMap<Shortcut, String>>;

/// The bindings Leon does not own (the text boxes', the lists'…), kept to
/// bind again after the keymap is cleared.
struct Base(Vec<KeyBinding>);

impl Global for Base {}

/// Keeps the bindings already there, then binds Leon's fixed ones and the
/// default keys; the user's come with the first snapshot.
pub(crate) fn install(cx: &mut App, fixed: Vec<KeyBinding>) {
    let base = cx.key_bindings().borrow().bindings().cloned().collect();
    cx.set_global(Base(base));
    cx.bind_keys(fixed);
    cx.bind_keys(user_bindings(&Settings::default(), cx));
}

/// Binds the keys of `settings` in place of the ones bound before.
fn apply(settings: &Settings, cx: &mut App) {
    let base = cx.global::<Base>().0.clone();
    let user = user_bindings(settings, cx);
    cx.clear_key_bindings();
    cx.bind_keys(base);
    cx.bind_keys(crate::shortcuts::fixed());
    cx.bind_keys(user);
    crate::shortcuts::set_menus(cx);
}

/// The action a key is bound to in the keymap, with its key context;
/// `None` for those caught in `intercept_keys`.
fn action(shortcut: Shortcut) -> Option<(Box<dyn Action>, Option<&'static str>)> {
    let action: Box<dyn Action> = match shortcut {
        Shortcut::NewFlow => Box::new(NewFlow),
        Shortcut::OpenSettings => Box::new(OpenSettings),
        Shortcut::FocusMessage => Box::new(FocusMessage),
        Shortcut::FocusSearch => Box::new(FocusSearch),
        Shortcut::NextFlow => Box::new(NextFlow),
        Shortcut::ToggleRightPane => Box::new(ToggleRightPane),
        Shortcut::ToggleTodos => Box::new(ToggleTodos),
        Shortcut::GoBack => Box::new(GoBack),
        Shortcut::GoForward => Box::new(GoForward),
        // Once a comment is added, the focus is on the pending review.
        Shortcut::SendReview => return Some((Box::new(SendReview), Some(PENDING_REVIEW))),
        Shortcut::Send | Shortcut::Stop | Shortcut::AddComment => return None,
    };
    Some((action, None))
}

/// The pending review's key context (GIT-5).
pub(crate) const PENDING_REVIEW: &str = "PendingReview";

fn user_bindings(settings: &Settings, cx: &App) -> Vec<KeyBinding> {
    Shortcut::ALL
        .into_iter()
        .filter_map(|shortcut| {
            let (action, context) = action(shortcut)?;
            let context = context.and_then(|c| gpui::KeyBindingContextPredicate::parse(c).ok());
            let key = settings.shortcut(shortcut);
            KeyBinding::load(key, action, context.map(Into::into), false, None, cx)
                .map_err(|error| tracing::warn!(key, %error, "a shortcut's key, skipped"))
                .ok()
        })
        .collect()
}

/// How `key` reads on a button or in Settings: "⌘⇧O", "↵", "esc"; `None`
/// when GPUI cannot read it, or it names modifiers only.
pub(crate) fn label(key: &str, os: OperatingSystem) -> Option<String> {
    let keystroke = Keystroke::parse_with_os(key, os)
        .ok()
        .filter(|k| !k.key.is_empty())?;
    let shown = keystroke.display(os).to_string();
    Some(match keystroke.key.as_str() {
        "enter" => shown.replace("enter", "↵"),
        "escape" => shown.replace('⎋', "esc"),
        _ => shown,
    })
}

/// Whether `typed` is `key`.
fn pressed(typed: &Keystroke, key: &str, os: OperatingSystem) -> bool {
    Keystroke::parse_with_os(key, os)
        .is_ok_and(|k| k.modifiers == typed.modifiers && k.key == typed.key)
}

impl Workspace {
    /// The label of `shortcut`'s key, for a button.
    pub(crate) fn key_label(&self, shortcut: Shortcut, cx: &App) -> Option<String> {
        label(
            self.snapshot.settings.shortcut(shortcut),
            cx.platform_info().os,
        )
    }

    /// Binds the user's keys again once they changed, and tells the text
    /// boxes whether Enter sends.
    pub(crate) fn apply_shortcuts(&mut self, cx: &mut Context<Self>) {
        let shortcuts = &self.snapshot.settings.shortcuts;
        if self.applied_shortcuts.as_ref() == Some(shortcuts) {
            return;
        }
        self.applied_shortcuts = Some(shortcuts.clone());
        let settings = self.snapshot.settings.clone();
        apply(&settings, cx);
        let on_enter = |shortcut| settings.shortcut(shortcut) == "enter";
        let (send, comment) = (on_enter(Shortcut::Send), on_enter(Shortcut::AddComment));
        for (input, enter) in [
            (self.composer.clone(), send),
            (self.form_text.clone(), send),
            (self.right.comment.clone(), comment),
        ] {
            input.update(cx, |state, cx| state.set_submit_on_enter(enter, cx));
        }
    }

    /// Keys caught before anything else gets them, wherever the focus is: a
    /// key being set in Settings, Esc closing what is open on top, then
    /// Stop, Send and Add comment.
    pub(crate) fn intercept_keys(cx: &mut Context<Self>) -> gpui::Subscription {
        let view = cx.entity().downgrade();
        cx.intercept_keystrokes(move |e, window, cx| {
            let typed = e.keystroke.clone();
            let caught = view
                .update(cx, |this, cx| this.catch_key(&typed, window, cx))
                .unwrap_or(false);
            if caught {
                cx.stop_propagation();
            }
        })
    }

    fn catch_key(
        &mut self,
        typed: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // Typing in the main view's message box is being back on it (NAV-4).
        let typing = [&self.composer, &self.form_text]
            .iter()
            .any(|input| gpui::Focusable::focus_handle(input.read(cx), cx).is_focused(window));
        if typing {
            crate::presence::arrive(&self.present, &self.core);
        }
        let os = cx.platform_info().os;
        if let Some(shortcut) = self.recording {
            // Only while Settings shows it waiting.
            if self.screen == crate::workspace::Screen::Settings {
                return self.record(shortcut, typed, os);
            }
            self.recording = None;
        }
        if typed.key == "escape" && self.close_top(cx) {
            return true;
        }
        let snapshot = std::sync::Arc::clone(&self.snapshot);
        let settings = &snapshot.settings;
        let is = |shortcut| pressed(typed, settings.shortcut(shortcut), os);
        if is(Shortcut::Stop)
            && let Some(conversation) = self.current_conversation()
            && self
                .snapshot
                .conversations
                .get(&conversation)
                .is_some_and(|c| c.status == Status::Running)
        {
            self.core.send(Intent::Stop(conversation));
            return true;
        }
        let focused = |input: &gpui::Entity<gpui_component::input::TextareaState>| {
            gpui::Focusable::focus_handle(input.read(cx), cx).is_focused(window)
        };
        // With Enter, the text boxes send on their own.
        let custom = |shortcut| settings.shortcut(shortcut) != "enter" && is(shortcut);
        if custom(Shortcut::Send) && focused(&self.composer) {
            self.send_composer(window, cx);
        } else if custom(Shortcut::Send) && focused(&self.form_text) {
            self.submit_form(window, cx);
        } else if custom(Shortcut::AddComment) && focused(&self.right.comment) {
            self.save_comment(window, cx);
        } else {
            return false;
        }
        true
    }

    /// The key typed while `shortcut`'s is being set in Settings becomes
    /// its key; a modifier alone waits for the rest.
    fn record(&mut self, shortcut: Shortcut, typed: &Keystroke, os: OperatingSystem) -> bool {
        if typed.key.is_empty()
            || ["shift", "control", "alt", "platform", "function"].contains(&typed.key.as_str())
        {
            return false;
        }
        self.recording = None;
        let key = typed.unparse(os);
        let mut settings = self.snapshot.settings.clone();
        if key == shortcut.default_key() {
            settings.shortcuts.remove(&shortcut);
        } else {
            settings.shortcuts.insert(shortcut, key);
        }
        self.save(settings);
        true
    }
}

#[cfg(test)]
mod tests {
    use gpui::OperatingSystem::Mac;
    use leon_domain::Shortcut;

    use super::label;

    /// Every default reads; a few labels.
    #[test]
    fn keys_read_as_buttons_show_them() {
        for shortcut in Shortcut::ALL {
            let key = shortcut.default_key();
            assert!(label(key, Mac).is_some(), "{shortcut:?}: {key}");
        }
        let cases = [
            ("enter", "↵"),
            ("escape", "esc"),
            ("cmd-shift-o", "⌘⇧O"),
            ("cmd-enter", "⌘↵"),
        ];
        for (key, shown) in cases {
            assert_eq!(label(key, Mac).as_deref(), Some(shown), "{key}");
        }
        assert_eq!(label("cmd-", Mac), None);
    }
}
