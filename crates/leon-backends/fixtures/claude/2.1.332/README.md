# Claude Code 2.1.332

`initialize.jsonl`: the answer to an `initialize` control request over
stream-json (`claude -p --input-format stream-json --output-format
stream-json --verbose`), recorded on 2026-11-26. Changes from the recording:
only its `models` are kept (the account, agents and commands are left out);
the request id is `leon`.

`rate-limit-fable.jsonl`: the `rate_limit_event` of a one-line Fable turn
(`claude -p --model fable --output-format stream-json --verbose`), recorded on
2026-11-27: its windows include `seven_day_overage_included`, which Claude
Code labels "Fable limit". Changes from the recording: the uuid and session
id are zeros.

`get-usage.jsonl`: the answer to a `get_usage` control request, sent the same
way with `--no-session-persistence`, recorded on 2026-11-27: no turn runs.
Changes from the recording: only `rate_limits.limits` is kept (the account's
plan, spend and tips are left out); the request id is `leon`.

`background-agent.jsonl`: an Agent tool call sent to the background and its
`system` task events, from a real run on 2026-12-03 (`task_started` with
`is_backgrounded`, `background_tasks_changed`, two `task_progress`).
Changes from the recording: ids replaced, the prompt and the tool result
shortened, the turn's `result` reduced to its usage. The closing
`task_notification` keeps the fields the same run recorded at the agent's
end (`task_id`, `tool_use_id`, `status` "completed"); Claude Code then also
sent `background_tasks_changed` with no task.
