//! The README's two pictures (`-- docs --readme`): a calm, made-up project,
//! one flow whose planner, coders and reviewer are done, so the pictures
//! show the app more than its statuses.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use leon_core::{ConversationView, FlowView, Snapshot, TranscriptView};
use leon_domain::{
    BackendKind, Check, CheckState, Conversation, ConversationId, ConversationSettings, Entry,
    Flow, FlowId, GhRef, Issue, PrState, Project, ProjectId, PullRequest, Status, Todo, TodoId,
    Usage,
};
use leon_ui::preview::Shot;

use crate::{hours_ago, options, repo};

const API: &str = "acme/bookshelf-api";
const WORKTREE: &str = "/code/bookshelf-api/.worktrees/rate-limit";

/// The pictures, named as the README shows them.
pub fn shots() -> Vec<(String, Shot)> {
    vec![
        (
            "conversation".to_owned(),
            Shot::Agent(FlowId(1), ConversationId(1)),
        ),
        ("flow".to_owned(), Shot::Flow(FlowId(1))),
    ]
}

/// An agent's conversation in flow `flow`, `started_by` another one.
fn conversation(
    id: i64,
    flow: i64,
    (agent, name): (&str, &str),
    backend: BackendKind,
    started_by: Option<i64>,
) -> ConversationView {
    let model = if backend == BackendKind::Codex {
        "gpt-6-luna"
    } else {
        "claude-opus-5-5"
    };
    ConversationView {
        conversation: Conversation {
            id: ConversationId(id),
            flow: FlowId(flow),
            started_by: started_by.map(ConversationId),
            continues: None,
            settings: ConversationSettings {
                backend,
                agent: Some(agent.to_owned()),
                model: Some(model.to_owned()),
                effort: Some("high".to_owned()),
                permission: "auto".to_owned(),
            },
            working_dir: PathBuf::from(WORKTREE),
            cli_session: Some("s".to_owned()),
            unread: false,
            folder: None,
            tab_closed: false,
            failed: false,
        },
        status: Status::Idle,
        subagents: leon_core::Subagents::default(),
        plan: Vec::new(),
        question: None,
        suggestions: Vec::new(),
        name: name.into(),
        folder: None,
        waiting_for: Vec::new(),
        queued: Vec::new(),
    }
}

fn flow(id: i64, project: i64, title: &str, links: Vec<GhRef>) -> FlowView {
    let issues = links
        .iter()
        .filter(|link| link.kind == leon_domain::GhKind::Issue)
        .cloned()
        .collect();
    FlowView {
        flow: Flow {
            id: FlowId(id),
            project: ProjectId(project),
            title: title.into(),
            pinned: false,
            archived: None,
            unread: false,
            updated_at: hours_ago(id * 3),
            folders: Vec::new(),
            links,
            after: Vec::new(),
            todo_position: id,
        },
        status: if id == 3 {
            Status::Running
        } else {
            Status::Idle
        },
        conversations: if id == 1 {
            (1..=5).map(ConversationId).collect()
        } else {
            Vec::new()
        },
        folders: Vec::new(),
        issues,
    }
}

/// Entries a minute apart, ending an hour ago.
fn entries(list: Vec<Entry>) -> Arc<TranscriptView> {
    let start = hours_ago(1) - i64::try_from(list.len()).unwrap_or(0) * 60_000;
    Arc::new(TranscriptView {
        entries: Arc::new(
            list.into_iter()
                .zip(0..)
                .map(|(entry, ix)| leon_domain::TimedEntry {
                    at: start + ix * 60_000,
                    entry,
                })
                .collect(),
        ),
        partial: None,
    })
}

fn tool(id: &str, name: &str, detail: &str) -> Entry {
    Entry::Tool {
        id: id.into(),
        name: name.into(),
        detail: detail.into(),
        purpose: None,
        output: Some("…".into()),
        failed: false,
    }
}

fn said(text: &str) -> Entry {
    Entry::Agent { text: text.into() }
}

fn from(id: i64, text: &str, answer: bool) -> Entry {
    Entry::FromAgent {
        from: ConversationId(id),
        text: text.into(),
        answer,
    }
}

fn end(input_tokens: u64, output_tokens: u64, cost: f64) -> Entry {
    Entry::TurnEnd {
        usage: Some(Usage {
            input_tokens,
            output_tokens,
            cost_usd: Some(cost),
        }),
    }
}

/// The planner: the request, its plan, the go-ahead, the team's reports,
/// its summary.
fn planner() -> Arc<TranscriptView> {
    entries(vec![
        Entry::User {
            text: "Clients of the public API can flood `/search`. Add a rate limit per API key, 60 requests a minute, and tell clients when they can retry.".into(),
        },
        tool("p1", "Read", "src/api/router.rs"),
        tool("p2", "Read", "src/auth/api_key.rs"),
        said("**Plan**\n\n1. A token bucket per API key, kept in memory: 60 requests a minute.\n2. Over the limit, answer `429 Too Many Requests` with a `Retry-After` header.\n3. Test the limit, its reset and the header.\n\n| File | Change |\n|---|---|\n| `src/api/rate_limit.rs` | new: the bucket and its middleware |\n| `src/api/router.rs` | apply it to `/search` and `/books` |\n| `docs/api.md` | document the limit |\n\n**TLDR:** 60 requests a minute per key, then `429` with `Retry-After`. Approve it to start."),
        end(38_400, 1_240, 0.31),
        Entry::User { text: "Go ahead".into() },
        from(2, "Done on branch `rate-limit`: the bucket, its middleware on `/search` and `/books`, and 5 tests, all passing.", true),
        from(4, "Done: `docs/api.md` has a \"Rate limits\" section with an example `429` answer.", true),
        from(3, "Approved. One minor point: buckets of keys no longer used are never cleared. Fine at today's traffic; worth a sweep later.", true),
        said("**Done.** Pull request #128 adds the rate limit, reviewed and with its checks green.\n\n- Over 60 requests a minute, a key gets `429` and `Retry-After` in seconds.\n- The reviewer's note, clearing unused buckets, is left as a to-do.\n\n**TLDR:** #128 is ready to merge."),
        end(52_100, 860, 0.27),
    ])
}

/// The planner's helpers: two coders and a reviewer, each asked once.
fn helpers(transcripts: &mut HashMap<ConversationId, Arc<TranscriptView>>) {
    let helper = |request: &str, work: Vec<Entry>, answer: &str| {
        let mut list = vec![from(1, request, false)];
        list.extend(work);
        list.extend([said(answer), end(24_000, 700, 0.12)]);
        entries(list)
    };
    transcripts.insert(
        ConversationId(2),
        helper(
            "Implement steps 1 and 2 of the plan in the `rate-limit` worktree, with tests.",
            vec![
                tool("c1", "Edited", "src/api/rate_limit.rs"),
                tool("c2", "Edited", "src/api/router.rs"),
                tool("c3", "Ran", "cargo test rate_limit"),
            ],
            "Done on branch `rate-limit`: the bucket, its middleware on `/search` and `/books`, and 5 tests, all passing.",
        ),
    );
    transcripts.insert(
        ConversationId(3),
        helper(
            "Review the `rate-limit` branch against `main`.",
            vec![tool("r1", "Read", "src/api/rate_limit.rs")],
            "Approved. One minor point: buckets of keys no longer used are never cleared. Fine at today's traffic; worth a sweep later.",
        ),
    );
    transcripts.insert(
        ConversationId(4),
        helper(
            "Document the limit in `docs/api.md`.",
            vec![tool("d1", "Edited", "docs/api.md")],
            "Done: `docs/api.md` has a \"Rate limits\" section with an example `429` answer.",
        ),
    );
    transcripts.insert(
        ConversationId(5),
        helper(
            "Check that `/search` still answers in under 50 ms with the limit on.",
            vec![tool("b1", "Ran", "cargo bench search")],
            "Still 31 ms at the 95th percentile, as before.",
        ),
    );
}

/// The flow's pull request, checks green, and the issue it closes.
/// What GitHub said, by reference.
type Linked<T> = Arc<HashMap<GhRef, T>>;

fn github() -> (Linked<PullRequest>, Linked<Issue>) {
    let check = |name: &str| Check {
        name: name.into(),
        state: CheckState::Pass,
        url: None,
    };
    let pr = PullRequest {
        repo: API.into(),
        branch: "rate-limit".into(),
        labels: Vec::new(),
        checks: vec![check("build"), check("test")],
        comments: Vec::new(),
        threads: Vec::new(),
        closes: vec![GhRef::issue(API, 121)],
        lines: Some((164, 3)),
        conflicts: false,
        ..repo::pr(128, "Rate limit the public API per key", PrState::Open)
    };
    let issue = Issue {
        repo: API.into(),
        number: 121,
        title: "Public API has no rate limit".into(),
        labels: Vec::new(),
        status: None,
        priority: None,
        iterations: Vec::new(),
        ..repo::my_issues()[0].clone()
    };
    (
        Arc::new(HashMap::from([(GhRef::pull_request(API, 128), pr)])),
        Arc::new(HashMap::from([(GhRef::issue(API, 121), issue)])),
    )
}

pub fn sample() -> Snapshot {
    let flows = vec![
        flow(
            1,
            1,
            "Rate limit the public API",
            vec![GhRef::issue(API, 121), GhRef::pull_request(API, 128)],
        ),
        flow(2, 1, "Paginate search results", Vec::new()),
        flow(3, 2, "Dark mode for settings", Vec::new()),
        flow(4, 2, "Upgrade the date picker", Vec::new()),
    ];
    let conversations = [
        conversation(1, 1, ("planner", "planner"), BackendKind::ClaudeCode, None),
        conversation(2, 1, ("coder", "coder 1"), BackendKind::Codex, Some(1)),
        conversation(
            3,
            1,
            ("reviewer", "reviewer"),
            BackendKind::ClaudeCode,
            Some(1),
        ),
        conversation(4, 1, ("coder", "coder 2"), BackendKind::Codex, Some(1)),
        conversation(5, 1, ("tester", "tester"), BackendKind::ClaudeCode, Some(1)),
    ];
    let mut transcripts = HashMap::from([(ConversationId(1), planner())]);
    helpers(&mut transcripts);
    let (linked_prs, linked_issues) = github();
    let project = |id, name: &str| Project {
        id: ProjectId(id),
        name: name.into(),
        path: format!("/code/{name}").into(),
        collapsed: false,
    };
    Snapshot {
        loaded: true,
        projects: Arc::new(vec![
            project(1, "bookshelf-api"),
            project(2, "bookshelf-web"),
        ]),
        flows: Arc::new(flows),
        conversations: Arc::new(
            conversations
                .into_iter()
                .map(|c| (c.conversation.id, c))
                .collect(),
        ),
        transcripts,
        options: Arc::new(options()),
        linked_prs,
        linked_issues,
        todos: Arc::new(vec![Todo {
            id: TodoId(1),
            flow: FlowId(1),
            when: "Once #128 is deployed".into(),
            what: "Clear the buckets of unused keys".into(),
            done: false,
            by: Some(ConversationId(1)),
            added_at: hours_ago(1),
        }]),
        notifications: Arc::new(Vec::new()),
        ..Snapshot::default()
    }
}
