//! The game's keys (GAME-1): which of the user's keys is which of the
//! game's, what a key typed while it runs does (`game_route`, called first
//! by `keys::intercept_keys`), and the keys let go: their releases, and a
//! game key set to a modifier alone (Dash on Shift), which GPUI reports as
//! the modifiers changing.

use gpui::{Context, Keystroke, Modifiers, OperatingSystem};
use leon_domain::{Settings, Shortcut};

use crate::game::Key;
use crate::keys::pressed;
use crate::workspace::Workspace;

/// The game's action set for each of its keys.
fn game_shortcut(key: Key) -> Shortcut {
    match key {
        Key::Left => Shortcut::GameLeft,
        Key::Right => Shortcut::GameRight,
        Key::Jump => Shortcut::GameJump,
        Key::Down => Shortcut::GameDown,
        Key::Dash => Shortcut::GameDash,
    }
}

/// Whether the modifier GPUI names `name` ("shift", "control"…) is held
/// in `modifiers`.
fn modifier_held(name: &str, modifiers: Modifiers) -> bool {
    match name {
        "shift" => modifiers.shift,
        "control" => modifiers.control,
        "alt" => modifiers.alt,
        "platform" => modifiers.platform,
        "function" => modifiers.function,
        _ => false,
    }
}

/// The game's keys with their keystrokes as set.
fn game_keys(settings: &Settings, os: OperatingSystem) -> impl Iterator<Item = (Key, Keystroke)> {
    Key::ALL.into_iter().filter_map(move |key| {
        let set = settings.shortcut(game_shortcut(key));
        Some((key, Keystroke::parse_with_os(set, os).ok()?))
    })
}

/// The game's key `typed` is, if any: with its modifiers when it goes
/// down (less those set as game keys themselves, so A still runs with
/// Shift held for a dash), by its key alone when it comes up (a modifier
/// pressed meanwhile must not leave it held).
fn game_key(typed: &Keystroke, settings: &Settings, up: bool, os: OperatingSystem) -> Option<Key> {
    let mut playing = Modifiers::default();
    for (_, set) in game_keys(settings, os).filter(|(_, set)| set.is_modifier_key()) {
        let names = ["shift", "control", "alt", "platform", "function"];
        let flags = [
            &mut playing.shift,
            &mut playing.control,
            &mut playing.alt,
            &mut playing.platform,
            &mut playing.function,
        ];
        for (name, flag) in names.into_iter().zip(flags) {
            *flag |= set.key == name;
        }
    }
    let m = &typed.modifiers;
    let typed_mods = Modifiers {
        shift: m.shift && !playing.shift,
        control: m.control && !playing.control,
        alt: m.alt && !playing.alt,
        platform: m.platform && !playing.platform,
        function: m.function && !playing.function,
    };
    game_keys(settings, os)
        .find(|(_, set)| set.key == typed.key && (up || set.modifiers == typed_mods))
        .map(|(key, _)| key)
}

/// What a key typed while a game runs does (GAME-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GameRoute {
    /// The game ends: its quit key, or its own shortcut.
    Quit,
    /// One of its keys went down.
    Press(Key),
    /// Caught and dropped: typing and editing keys. Nothing types in a
    /// text box while a game runs.
    Swallow,
    /// Not caught: GPUI's keystroke for a modifier pressed and let go alone,
    /// sent before the modifiers' change; caught, it would stop that change
    /// from reaching the game, and a game key set to the modifier (Dash on
    /// Shift) would stay down, its next press lost.
    Through,
    /// An app shortcut that edits no text (⌘, ⌘B, ⌘Q…): the app does
    /// what it does with it.
    Pass,
    /// Leon alone clicks what it stands on (GAME-2).
    Click,
    /// Leon alone scrolls the view it is in up or down (GAME-2).
    ScrollUp,
    ScrollDown,
}

/// Keys that edit text even with ⌘ or Ctrl: paste, cut, copy, undo, redo,
/// select all, deleting, moving the caret, a new line.
const EDITING: [&str; 15] = [
    "v",
    "x",
    "c",
    "z",
    "y",
    "a",
    "backspace",
    "delete",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "enter",
];

pub(crate) fn game_route(typed: &Keystroke, settings: &Settings, os: OperatingSystem) -> GameRoute {
    let is = |shortcut| pressed(typed, settings.shortcut(shortcut), os);
    if is(Shortcut::GameQuit) || is(Shortcut::ToggleGame) {
        return GameRoute::Quit;
    }
    if typed.is_modifier_key() {
        return GameRoute::Through;
    }
    if let Some(key) = game_key(typed, settings, false, os) {
        return GameRoute::Press(key);
    }
    let shortcut = typed.modifiers.platform || typed.modifiers.control;
    if shortcut && !EDITING.contains(&typed.key.as_str()) {
        GameRoute::Pass
    } else {
        GameRoute::Swallow
    }
}

/// What a key with jobs on top of each other does first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EscapeJob {
    /// It closed what was open on top: nothing more.
    Closed,
    /// Leon alone out, a text box typed in: it leaves the text box.
    LeaveTextBox,
    /// Its other jobs (Stop…), as without Leon.
    Others,
}

/// The order of Esc's jobs (GAME-2): what is open on top closes (`closed`:
/// it did), else the text box is left when `leaves` (Leon alone out, a
/// text box focused, the key to leave one), else its other jobs.
pub(crate) fn escape_job(closed: bool, leaves: bool) -> EscapeJob {
    if closed {
        EscapeJob::Closed
    } else if leaves {
        EscapeJob::LeaveTextBox
    } else {
        EscapeJob::Others
    }
}

/// What a key typed while Leon is out on its own does (GAME-2): nothing of
/// Leon's while a text box has the keyboard (`typing`); else Leon's own
/// keys (its moves, its click, its scroll) are Leon's, and every other key
/// is the app's as without Leon (copy, paste, Esc, Tab…): Leon alone
/// changes nothing but its keys.
pub(crate) fn alone_route(
    typed: &Keystroke,
    settings: &Settings,
    os: OperatingSystem,
    typing: bool,
) -> GameRoute {
    if typing {
        return GameRoute::Pass;
    }
    let is = |shortcut| pressed(typed, settings.shortcut(shortcut), os);
    match game_route(typed, settings, os) {
        route @ (GameRoute::Press(_) | GameRoute::Through) => route,
        _ if is(Shortcut::ClickUnderLeon) => GameRoute::Click,
        _ if is(Shortcut::LeonScrollUp) => GameRoute::ScrollUp,
        _ if is(Shortcut::LeonScrollDown) => GameRoute::ScrollDown,
        _ => GameRoute::Pass,
    }
}

impl Workspace {
    /// A key let go: the game's key it is stops (GAME-1).
    pub(crate) fn game_key_up(&mut self, typed: &Keystroke, cx: &mut Context<Self>) {
        let Some(game) = self.game.clone() else {
            return;
        };
        let os = cx.platform_info().os;
        if let Some(key) = game_key(typed, &self.snapshot.settings, true, os) {
            game.update(cx, |game, _| game.release(key));
        }
    }

    /// The modifiers held changed: a game key set to a modifier alone
    /// (Dash on Shift) goes down or up with it (GAME-1).
    pub(crate) fn game_modifiers(
        &mut self,
        modifiers: Modifiers,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(game) = self.game.clone().filter(|g| !g.read(cx).quitting()) else {
            return;
        };
        // Shift in a text box is typing, not Leon's dash (GAME-2).
        let waiting = game.read(cx).is_alone() && crate::keys::text_focused(window);
        let os = cx.platform_info().os;
        let keys: Vec<(Key, bool)> = game_keys(&self.snapshot.settings, os)
            .filter(|(_, set)| set.is_modifier_key())
            .map(|(key, set)| (key, modifier_held(&set.key, modifiers)))
            .collect();
        game.update(cx, |game, cx| {
            for (key, down) in keys {
                if down && !waiting {
                    game.press(key, cx);
                } else {
                    game.release(key);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui::Keystroke;
    use gpui::OperatingSystem::Mac;
    use leon_domain::{Settings, Shortcut};

    use super::{EscapeJob, GameRoute, alone_route, escape_job, game_key, game_route};
    use crate::game::Key;

    fn route(typed: &str, settings: &Settings) -> GameRoute {
        let typed = Keystroke::parse_with_os(typed, Mac).expect("a keystroke");
        game_route(&typed, settings, Mac)
    }

    #[test]
    fn keys_typed_while_playing_reach_the_game_only() {
        let defaults = Settings::default();
        let mut custom = Settings::default();
        custom.shortcuts.insert(Shortcut::GameQuit, "q".into());
        custom.shortcuts.insert(Shortcut::GameDash, "k".into());
        let cases = [
            ("escape", &defaults, GameRoute::Quit),
            // The game's own shortcut, as set on this platform.
            (
                Shortcut::ToggleGame.default_key(),
                &defaults,
                GameRoute::Quit,
            ),
            ("a", &defaults, GameRoute::Press(Key::Left)),
            // Shift is the dash: A still runs with it held.
            ("shift-a", &defaults, GameRoute::Press(Key::Left)),
            ("space", &defaults, GameRoute::Press(Key::Jump)),
            // W is no game key by default: typing.
            ("w", &defaults, GameRoute::Swallow),
            // GPUI's keystroke for Shift let go alone: the game hears its
            // release through the modifiers' change it lets through.
            ("shift", &defaults, GameRoute::Through),
            // Typing and editing reach no text box.
            ("x", &defaults, GameRoute::Swallow),
            ("shift-x", &defaults, GameRoute::Swallow),
            ("backspace", &defaults, GameRoute::Swallow),
            ("enter", &defaults, GameRoute::Swallow),
            ("tab", &defaults, GameRoute::Swallow),
            ("cmd-v", &defaults, GameRoute::Swallow),
            ("cmd-a", &defaults, GameRoute::Swallow),
            ("ctrl-backspace", &defaults, GameRoute::Swallow),
            // App shortcuts that edit no text still work.
            ("cmd-,", &defaults, GameRoute::Pass),
            ("cmd-b", &defaults, GameRoute::Pass),
            ("ctrl-tab", &defaults, GameRoute::Pass),
            ("q", &custom, GameRoute::Quit),
            ("escape", &custom, GameRoute::Swallow),
            ("k", &custom, GameRoute::Press(Key::Dash)),
            ("shift-a", &custom, GameRoute::Swallow),
        ];
        for (typed, settings, expected) in cases {
            assert_eq!(route(typed, settings), expected, "{typed}");
        }
    }

    #[test]
    fn a_game_key_let_go_is_known_by_its_key_alone() {
        let defaults = Settings::default();
        let mut custom = Settings::default();
        custom.shortcuts.insert(Shortcut::GameJump, "k".into());
        let cases = [
            ("space", &defaults, Some(Key::Jump)),
            ("w", &defaults, None),
            // A modifier pressed meanwhile: still the jump let go.
            ("shift-space", &defaults, Some(Key::Jump)),
            ("cmd-space", &defaults, Some(Key::Jump)),
            ("a", &defaults, Some(Key::Left)),
            ("x", &defaults, None),
            ("k", &custom, Some(Key::Jump)),
            ("space", &custom, None),
        ];
        for (typed, settings, expected) in cases {
            let stroke = Keystroke::parse_with_os(typed, Mac).expect("a keystroke");
            assert_eq!(game_key(&stroke, settings, true, Mac), expected, "{typed}");
        }
    }

    #[test]
    fn leon_alone_takes_keys_only_while_no_text_box_has_the_keyboard() {
        let s = Settings::default();
        let route = |typed: &str, typing: bool| {
            let stroke = Keystroke::parse_with_os(typed, Mac).expect("a keystroke");
            alone_route(&stroke, &s, Mac, typing)
        };
        // (typed, a text box focused, what it does)
        let cases = [
            ("a", false, GameRoute::Press(Key::Left)),
            ("space", false, GameRoute::Press(Key::Jump)),
            ("a", true, GameRoute::Pass),
            ("space", true, GameRoute::Pass),
            ("x", true, GameRoute::Pass),
            ("cmd-v", true, GameRoute::Pass),
            // Esc and the game's shortcut do their app job.
            ("escape", false, GameRoute::Pass),
            (Shortcut::ToggleGame.default_key(), false, GameRoute::Pass),
            (
                Shortcut::ToggleCompanion.default_key(),
                false,
                GameRoute::Pass,
            ),
            ("cmd-b", false, GameRoute::Pass),
            // The message box's key reaches the app.
            ("tab", false, GameRoute::Pass),
            // Enter clicks what Leon stands on; in a text box, it types.
            ("enter", false, GameRoute::Click),
            ("enter", true, GameRoute::Pass),
            // The arrows scroll the view Leon is in.
            ("up", false, GameRoute::ScrollUp),
            ("down", false, GameRoute::ScrollDown),
            ("down", true, GameRoute::Pass),
            // Every other key is the app's, as without Leon: copy, paste,
            // select all, a letter, Delete.
            ("cmd-c", false, GameRoute::Pass),
            ("cmd-v", false, GameRoute::Pass),
            ("cmd-a", false, GameRoute::Pass),
            ("x", false, GameRoute::Pass),
            ("backspace", false, GameRoute::Pass),
        ];
        for (typed, typing, expected) in cases {
            assert_eq!(route(typed, typing), expected, "{typed}, typing {typing}");
        }
    }

    #[test]
    fn esc_closes_what_is_on_top_then_leaves_the_text_box_then_stops() {
        // (closed something on top, Leon alone out in a text box, job)
        let cases = [
            (true, true, EscapeJob::Closed),
            (true, false, EscapeJob::Closed),
            (false, true, EscapeJob::LeaveTextBox),
            (false, false, EscapeJob::Others),
        ];
        for (closed, leaves, expected) in cases {
            assert_eq!(escape_job(closed, leaves), expected, "{closed} {leaves}");
        }
        assert_eq!(
            Settings::default().shortcut(Shortcut::LeaveTextBox),
            "escape"
        );
    }
}
