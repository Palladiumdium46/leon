//! The subagents Claude Code runs in a conversation (CONV-13): each started
//! by its Agent (or Task) tool and running until that call's result comes,
//! or, sent to the background, until Claude Code says it ended; with what
//! each does now.
//!
//! Background tasks as Claude Code 2.1.332 reports them on stream-json (a
//! real run, 2026-12-03): `system` events `task_started` (`tool_use_id`,
//! `is_backgrounded`, `task_type` `local_agent`, `parent_task_id` on a
//! subagent's own tasks), `task_progress` (`description` "Running <step>"),
//! `task_notification` (its end) and `background_tasks_changed` (those still
//! running). Shell commands sent to the background come the same way, with
//! `task_type` `local_bash` (2.1.337, real runs, 2026-12-07), and
//! `task_updated` (`patch.status` `completed`) as they end: they show and
//! keep the CLI from looking idle until then, but are not subagents.

use leon_core::ports::BackendEvent;
use serde_json::Value;

/// The subagents started so far, and those running.
#[derive(Debug, Default)]
pub(crate) struct Tracker {
    started: u32,
    running: Vec<Running>,
    /// The background shell commands running: task id, what each is for.
    commands: Vec<(String, String)>,
}

/// A subagent still running.
#[derive(Debug)]
struct Running {
    /// The id of the tool call that started it.
    call: String,
    /// Claude Code's task id, once it reports one.
    task: Option<String>,
    /// What it is for, as the call says.
    what: String,
    /// What it does now, as Claude Code last said.
    step: Option<String>,
    /// Sent to the background: it outlives its call's result.
    background: bool,
}

impl Tracker {
    /// Agent tool call `call`, for `what`: one more subagent runs.
    pub(crate) fn called(&mut self, call: &str, what: &str) -> BackendEvent {
        self.started += 1;
        self.running.push(Running {
            call: call.to_owned(),
            task: None,
            what: what.to_owned(),
            step: None,
            background: false,
        });
        self.event()
    }

    /// Call `call`'s result came: it ends the subagent it started, unless
    /// that one went to the background.
    pub(crate) fn result(&mut self, call: &str) -> Option<BackendEvent> {
        let at = self
            .running
            .iter()
            .position(|r| r.call == call && !r.background)?;
        self.running.remove(at);
        Some(self.event())
    }

    /// A `system` event about tasks; an event when what shows changed.
    pub(crate) fn system(&mut self, v: &Value) -> Option<BackendEvent> {
        let call = v["tool_use_id"].as_str().unwrap_or_default();
        let mine = |r: &&mut Running| r.call == call;
        let task_id = v["task_id"].as_str().unwrap_or_default();
        match v["subtype"].as_str()? {
            "task_started"
                if v["is_backgrounded"] == true
                    && v["parent_task_id"].is_null()
                    && v["task_type"] == "local_bash" =>
            {
                if task_id.is_empty() || self.commands.iter().any(|(t, _)| t == task_id) {
                    return None;
                }
                let what = v["description"].as_str().unwrap_or_default();
                self.commands.push((task_id.to_owned(), what.to_owned()));
                Some(self.event())
            }
            "task_updated"
                if v["patch"]["status"]
                    .as_str()
                    .is_some_and(|s| s != "running") =>
            {
                self.end_command(task_id)
            }
            "task_notification" if self.commands.iter().any(|(t, _)| t == task_id) => {
                self.end_command(task_id)
            }
            "task_started" if v["is_backgrounded"] == true && v["parent_task_id"].is_null() => {
                let task = v["task_id"].as_str().map(str::to_owned);
                if let Some(running) = self.running.iter_mut().find(mine) {
                    running.background = true;
                    running.task = task;
                    return None;
                }
                // A subagent with no Agent call seen: resumed with
                // `SendMessage`, or started before this CLI. Its own tasks
                // and background shell commands are not subagents.
                let agent = v["task_type"] == "local_agent" && v["owned_by_subagent"] != true;
                let known = self
                    .running
                    .iter()
                    .any(|r| r.task.is_some() && r.task == task);
                if !agent || known || task.is_none() {
                    return None;
                }
                self.started += 1;
                self.running.push(Running {
                    call: call.to_owned(),
                    task,
                    what: v["description"].as_str().unwrap_or_default().to_owned(),
                    step: None,
                    background: true,
                });
                Some(self.event())
            }
            "task_progress" => {
                let running = self.running.iter_mut().find(mine)?;
                let said = v["description"].as_str()?;
                let step = said.strip_prefix("Running ").unwrap_or(said).to_owned();
                (running.step.as_ref() != Some(&step)).then(|| {
                    running.step = Some(step);
                })?;
                Some(self.event())
            }
            "task_notification" => {
                let task = v["task_id"].as_str();
                let at = self.running.iter().position(|r| {
                    r.call == call || (task.is_some() && r.task.as_deref() == task)
                })?;
                self.running.remove(at);
                Some(self.event())
            }
            "background_tasks_changed" => {
                let listed: Vec<&str> = v["tasks"]
                    .as_array()?
                    .iter()
                    .filter_map(|t| t["task_id"].as_str())
                    .collect();
                let before = (self.running.len(), self.commands.len());
                self.running.retain(|r| {
                    !r.background || r.task.as_deref().is_none_or(|t| listed.contains(&t))
                });
                self.commands.retain(|(t, _)| listed.contains(&t.as_str()));
                ((self.running.len(), self.commands.len()) != before).then(|| self.event())
            }
            _ => None,
        }
    }

    /// Background command `task` ended; an event if it was running.
    fn end_command(&mut self, task: &str) -> Option<BackendEvent> {
        let at = self.commands.iter().position(|(t, _)| t == task)?;
        self.commands.remove(at);
        Some(self.event())
    }

    /// The CLI stopped: nothing it started runs any more.
    pub(crate) fn ended(&mut self) -> Option<BackendEvent> {
        if self.running.is_empty() && self.commands.is_empty() {
            return None;
        }
        self.running.clear();
        self.commands.clear();
        Some(self.event())
    }

    fn event(&self) -> BackendEvent {
        BackendEvent::Subagents(leon_core::Subagents {
            started: self.started,
            running: u32::try_from(self.running.len()).unwrap_or(u32::MAX),
            doing: self
                .running
                .iter()
                .map(|r| {
                    let what = if r.what.trim().is_empty() {
                        "Subagent"
                    } else {
                        r.what.as_str()
                    };
                    match &r.step {
                        Some(step) => format!("{what}: {step}"),
                        None => what.to_owned(),
                    }
                })
                .collect(),
            commands: self.commands.iter().map(|(_, what)| what.clone()).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use leon_core::Subagents;
    use leon_core::ports::BackendEvent;

    use crate::claude::Parser;

    /// A subagent sent to the background outlives its call and the answer;
    /// its steps show, and it ends when Claude Code says so.
    #[test]
    fn a_background_subagent_runs_past_the_answer() {
        let mut parser = Parser::default();
        let shown: Vec<Subagents> =
            include_str!("../fixtures/claude/2.1.332/background-agent.jsonl")
                .lines()
                .flat_map(|line| parser.parse(line))
                .filter_map(|event| match event {
                    BackendEvent::Subagents(s) => Some(s),
                    _ => None,
                })
                .collect();
        let at = |running, doing: &[&str]| Subagents {
            started: 1,
            running,
            doing: doing.iter().map(|d| (*d).to_owned()).collect(),
            commands: Vec::new(),
        };
        assert_eq!(
            shown,
            [
                at(1, &["Investigate text selection bugs"]),
                at(
                    1,
                    &[
                        "Investigate text selection bugs: Read global agent rules and list UI sources"
                    ]
                ),
                at(
                    1,
                    &["Investigate text selection bugs: Read list layout_items"]
                ),
                at(0, &[]),
            ]
        );
    }

    /// A background subagent Leon saw no Agent call for — one resumed with
    /// `SendMessage`, as Claude Code 2.1.332 reports it (a real run,
    /// 2026-12-04) — still counts, shows its steps and ends; a background
    /// shell command or a subagent's own task does not.
    #[test]
    fn a_resumed_background_subagent_counts() {
        let mut tracker = super::Tracker::default();
        let started = serde_json::json!({ "subtype": "task_started", "task_id": "a1",
            "tool_use_id": "send-1", "description": "Rebuild the game", "is_backgrounded": true,
            "task_type": "local_agent", "subagent_type": "general-purpose" });
        let Some(BackendEvent::Subagents(s)) = tracker.system(&started) else {
            panic!("no event");
        };
        assert_eq!((s.started, s.running), (1, 1));
        assert_eq!(s.doing, ["Rebuild the game"]);
        let progress = serde_json::json!({ "subtype": "task_progress", "task_id": "a1",
            "tool_use_id": "send-1", "description": "Running Read scene" });
        let Some(BackendEvent::Subagents(s)) = tracker.system(&progress) else {
            panic!("no event");
        };
        assert_eq!(s.doing, ["Rebuild the game: Read scene"]);
        let shell = serde_json::json!({ "subtype": "task_started", "task_id": "b1",
            "tool_use_id": "bash-1", "description": "Log", "is_backgrounded": true,
            "task_type": "local_bash" });
        // A background shell command shows as a command, not a subagent.
        let Some(BackendEvent::Subagents(s)) = tracker.system(&shell) else {
            panic!("no event");
        };
        assert_eq!(
            (s.started, s.running, s.commands),
            (1, 1, vec!["Log".to_owned()])
        );
        let own = serde_json::json!({ "subtype": "task_started", "task_id": "c1",
            "tool_use_id": "x", "description": "Its own", "is_backgrounded": true,
            "task_type": "local_agent", "owned_by_subagent": true });
        assert!(tracker.system(&own).is_none());
        // Announced twice, it still counts once.
        assert!(tracker.system(&started).is_none());
        let done = serde_json::json!({ "subtype": "task_notification", "task_id": "a1",
            "tool_use_id": "send-1", "status": "completed" });
        let Some(BackendEvent::Subagents(s)) = tracker.system(&done) else {
            panic!("no event");
        };
        assert_eq!((s.started, s.running), (1, 0));
    }

    /// A subagent in the foreground ends with its call; one the CLI no
    /// longer lists, or a CLI that stops, leaves none running.
    #[test]
    fn subagents_end_with_their_call_their_task_or_the_cli() {
        let mut tracker = super::Tracker::default();
        tracker.called("t1", "explore");
        assert!(tracker.result("t1").is_some());
        assert!(tracker.result("t1").is_none());
        tracker.called("t2", "review");
        let started = serde_json::json!({ "subtype": "task_started", "tool_use_id": "t2",
            "task_id": "k2", "is_backgrounded": true, "task_type": "local_agent" });
        assert!(tracker.system(&started).is_none());
        // Its call's result does not end it: it went to the background.
        assert!(tracker.result("t2").is_none());
        let changed = serde_json::json!({ "subtype": "background_tasks_changed", "tasks": [] });
        let Some(BackendEvent::Subagents(s)) = tracker.system(&changed) else {
            panic!("no event");
        };
        assert_eq!((s.started, s.running), (2, 0));
        tracker.called("t3", "");
        let Some(BackendEvent::Subagents(s)) = tracker.ended() else {
            panic!("no event");
        };
        assert_eq!((s.running, s.doing.len()), (0, 0));
        assert!(tracker.ended().is_none());
    }

    /// A shell command sent to the background shows, and keeps the CLI
    /// from looking idle, until Claude Code says it ended; a command run
    /// in the foreground is none of it.
    #[test]
    fn a_background_command_runs_until_it_ends() {
        let mut parser = Parser::default();
        let shown: Vec<Vec<String>> =
            include_str!("../fixtures/claude/2.1.337/background-command.jsonl")
                .lines()
                .flat_map(|line| parser.parse(line))
                .filter_map(|event| match event {
                    BackendEvent::Subagents(s) => Some(s.commands),
                    _ => None,
                })
                .collect();
        assert_eq!(
            shown,
            [vec!["Wait for the CI to finish".to_owned()], vec![]]
        );
    }
}
