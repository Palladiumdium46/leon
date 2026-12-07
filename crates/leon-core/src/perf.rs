//! Timings for the debug log (SETTINGS-6): work on the core's loop slower
//! than a frame, and how long an action waited for it. Only names and
//! durations: no message, prompt or diff. Free while the debug log is off:
//! a step is named only when the line would be written.

use std::fmt::{self, Write as _};
use std::time::Duration;

/// Slower than this, a step holds the next one past a frame.
pub const SLOW: Duration = Duration::from_millis(16);

/// Whether the debug log takes these lines.
pub fn on() -> bool {
    tracing::enabled!(tracing::Level::DEBUG)
}

/// The variant name of `value` (an intent, a result), from its `Debug`
/// form, stopped at the name's end: none of its contents is formatted.
pub(crate) fn name(value: &impl fmt::Debug) -> String {
    struct Head(String);
    impl fmt::Write for Head {
        fn write_str(&mut self, text: &str) -> fmt::Result {
            for c in text.chars() {
                if !(c.is_alphanumeric() || c == '_') {
                    // Stops the formatting there.
                    return Err(fmt::Error);
                }
                self.0.push(c);
            }
            Ok(())
        }
    }
    let mut head = Head(String::new());
    // An error is how the name ends: nothing to report.
    write!(head, "{value:?}").ok();
    head.0
}

/// Logs `what` when it took longer than `limit`.
pub fn slow(what: &str, took: Duration, limit: Duration) {
    if took > limit {
        tracing::debug!(
            ms = u64::try_from(took.as_millis()).unwrap_or(u64::MAX),
            "slow: {what}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::name;

    #[derive(Debug)]
    #[allow(dead_code, reason = "formatted only")]
    enum Sample {
        Unit,
        Tuple(String),
        Fields { text: String },
    }

    /// Only the variant's name, never what it holds.
    #[test]
    fn a_step_is_named_by_its_variant_alone() {
        let cases = [
            (Sample::Unit, "Unit"),
            (Sample::Tuple("secret".into()), "Tuple"),
            (
                Sample::Fields {
                    text: "secret".into(),
                },
                "Fields",
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(name(&value), expected);
        }
    }
}
