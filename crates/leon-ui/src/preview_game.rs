//! The game in the preview (GAME-1, feature `preview`): started over a
//! shot and played a few frames by script, its ground outlined for the
//! debug shot; and a benchmark of its frames, in the real (hidden) window.

use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, App, AppContext as _, AsyncApp, Entity};
use leon_core::CoreHandle;

use crate::game::Key;
use crate::preview::{Shot, open, show};
use crate::workspace::Workspace;

/// What the script presses, by frame: run right, jump, dash.
const SCRIPT: [(u32, Key, bool); 5] = [
    (0, Key::Right, true),
    (14, Key::Jump, true),
    (30, Key::Jump, false),
    (32, Key::Dash, true),
    (33, Key::Dash, false),
];
/// The frames played before the shot.
const FRAMES: u32 = 36;

/// A frame of the window, as the app draws one.
fn frame(window: AnyWindowHandle, cx: &mut AsyncApp) -> Duration {
    cx.update_window(window, |_, window, cx| {
        let started = Instant::now();
        window.draw(cx).clear(cx);
        started.elapsed()
    })
    .unwrap_or_default()
}

/// Opens the game over what the window shows, its ground outlined when
/// `ground`, and plays the script, a frame every 16 ms.
pub(crate) async fn start(
    window: AnyWindowHandle,
    view: &Entity<Workspace>,
    ground: bool,
    cx: &mut AsyncApp,
) {
    let game = cx
        .update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |view, cx| view.toggle_game(window, cx));
            let game = view.read(cx).game.clone();
            if let Some(game) = &game {
                game.update(cx, |game, _| {
                    game.show_ground = ground;
                    game.driven = true;
                    if !ground {
                        game.in_full_swing();
                    }
                });
            }
            game
        })
        .ok()
        .flatten();
    let Some(game) = game else { return };
    for at in 0..FRAMES {
        cx.update(|cx| {
            game.update(cx, |game, cx| {
                for (when, key, down) in SCRIPT {
                    match (when == at, down) {
                        (true, true) => game.press(key, cx),
                        (true, false) => game.release(key),
                        (false, _) => {}
                    }
                }
                cx.notify();
            });
        });
        frame(window, cx);
        cx.background_executor()
            .timer(Duration::from_millis(16))
            .await;
    }
}

/// Average and worst of `samples`, in microseconds.
fn summary(samples: &[Duration]) -> (u128, u128) {
    let total: u128 = samples.iter().map(Duration::as_micros).sum();
    let count = u128::try_from(samples.len()).unwrap_or(1).max(1);
    let worst = samples.iter().map(Duration::as_micros).max().unwrap_or(0);
    (total / count, worst)
}

/// Times, for each shot: building the ground from the last frame, a game
/// frame (the workspace cached), a game frame with the workspace drawn
/// again too (as when the game lived inside it), and a frame with no
/// game. Logged, then the app quits.
pub fn bench(core: &CoreHandle, shots: Vec<(String, Shot)>, cx: &mut App) {
    let Some((window, view)) = open(core, cx) else {
        return;
    };
    let window: AnyWindowHandle = window.into();
    cx.spawn(async move |cx| {
        for (name, shot) in shots {
            show(window, &view, &shot, cx).await;
            let mut bare = Vec::new();
            for _ in 0..60 {
                cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
                bare.push(frame(window, cx));
            }
            start(window, &view, false, cx).await;
            let Some(game) = cx.update(|cx| view.read(cx).game.clone()) else {
                continue;
            };
            let mut ground = (Vec::new(), Vec::new(), 0, 0);
            let mut cached = Vec::new();
            let mut drawn = Vec::new();
            for _ in 0..120 {
                let timed = cx.update_window(window, |_, window, cx| {
                    game.update(cx, |game, _| game.time_ground(window))
                });
                if let Ok(Some((read, build, prims, solids))) = timed {
                    ground.0.push(read);
                    ground.1.push(build);
                    (ground.2, ground.3) = (prims, solids);
                }
                cx.update(|cx| game.update(cx, |_, cx| cx.notify()));
                cached.push(frame(window, cx));
                cx.update(|cx| {
                    view.update(cx, |_, cx| cx.notify());
                    game.update(cx, |_, cx| cx.notify());
                });
                drawn.push(frame(window, cx));
            }
            let (read, build) = (summary(&ground.0), summary(&ground.1));
            let (cached, drawn, bare) = (summary(&cached), summary(&drawn), summary(&bare));
            tracing::info!(
                shot = name,
                pieces = ground.2,
                solids = ground.3,
                read_us = ?read,
                build_us = ?build,
                game_frame_us = ?cached,
                game_frame_workspace_drawn_us = ?drawn,
                frame_without_game_us = ?bare,
                "game bench (average, worst)"
            );
            cx.update(|cx| view.update(cx, |view, _| view.game = None));
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}
