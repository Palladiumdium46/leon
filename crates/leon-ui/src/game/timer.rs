//! Timed flags (GAME-1): from 10 points on, each new flag must be reached
//! in a limited time, fair but tight: a base, plus the way to it at a
//! brisk run, a little less for each point past 10, never under a floor.
//! The way is counted across and up or down (the ground in between is
//! not walked): a fair stand-in for the path along the platforms.

/// The score from which flags are timed.
pub(crate) const TIMED_FROM: u32 = 10;
/// Seconds to start with, and the run's speed the way is counted at.
const BASE: f32 = 2.5;
const SPEED: f32 = 220.;
/// Each point past `TIMED_FROM` keeps this share of the time…
const SHRINK: f32 = 0.98;
/// …but never under this.
pub(crate) const FLOOR: f32 = 3.;
/// The last seconds, shown in `warn` then `err`.
pub(crate) const WARN: f32 = 2.;
pub(crate) const DANGER: f32 = 1.;

/// The time to reach a flag `way` pixels off (across plus up or down) at
/// `score`; `None` under `TIMED_FROM`.
pub(crate) fn limit(score: u32, way: f32) -> Option<f32> {
    if score < TIMED_FROM {
        return None;
    }
    let past = i32::try_from(score - TIMED_FROM).unwrap_or(i32::MAX);
    Some(((BASE + way / SPEED) * SHRINK.powi(past)).max(FLOOR))
}
