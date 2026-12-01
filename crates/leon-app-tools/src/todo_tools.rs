//! The to-do tools (TODO-1): an agent adds, lists, marks done and removes
//! its flow's to-dos for the user.

use leon_core::ports::AppToolCall;
use leon_domain::TodoId;
use serde_json::{Value, json};

use crate::tools::{ToolError, text};

const ADD_TODO: &str = "add_todo";
const LIST_TODOS: &str = "list_todos";
const MARK_TODO_DONE: &str = "mark_todo_done";
const REMOVE_TODO: &str = "remove_todo";

/// The to-do tools in `tools/list`.
pub(crate) fn list() -> [Value; 4] {
    [
        json!({
            "name": ADD_TODO,
            "description": "Add a to-do for the user to this flow: a step the user must \
                take later, once something outside the work happens — someone answers, a \
                date comes, an outside event. Both `when` and `what` are required. Not for \
                a step the user can take now (open the PR, run a command): say that in \
                your answer. Not for a ticket's routine: merging, deploying, reviewing, \
                checking it worked. Not for your own steps while you work. Leon shows it as \
                \"<when> → <what>\" in the flow's Info and among every flow's to-dos until \
                it is marked done.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "when": {
                        "type": "string",
                        "description": "What the user waits for before doing it, outside the \
                            work: someone's answer, a date, an outside event. E.g. \"Once the \
                            partner confirms their test account\", \"Monday, after the \
                            weekly export\".",
                    },
                    "what": {
                        "type": "string",
                        "description": "What the user will do then: one short sentence, \
                            markdown allowed.",
                    },
                },
                "required": ["when", "what"],
            },
        }),
        json!({
            "name": LIST_TODOS,
            "description": "List this flow's to-dos for the user, open then done, each \
                with its id and who added it.",
            "inputSchema": { "type": "object", "properties": {}, "required": [] },
        }),
        one_todo(
            MARK_TODO_DONE,
            "Mark one of this flow's to-dos done, when the user says they did it. Leon \
                then shows it among the flow's done to-dos.",
        ),
        one_todo(
            REMOVE_TODO,
            "Remove one of this flow's to-dos for good, when it is no longer needed: \
                the user dropped it, or another to-do replaces it.",
        ),
    ]
}

/// A tool acting on one to-do, given by its id.
fn one_todo(name: &str, description: &str) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": {
                "todo": {
                    "type": "integer",
                    "description": "The to-do's id, as list_todos shows it.",
                },
            },
            "required": ["todo"],
        },
    })
}

/// A to-do tool's call; `None` when `name` is not one.
pub(crate) fn parse(name: &str, arguments: &Value) -> Option<Result<AppToolCall, ToolError>> {
    let call = match name {
        ADD_TODO => (|| {
            Ok(AppToolCall::AddTodo {
                when: text(arguments, "when")?,
                what: text(arguments, "what")?,
            })
        })(),
        LIST_TODOS => Ok(AppToolCall::ListTodos),
        MARK_TODO_DONE => todo_id(arguments).map(|todo| AppToolCall::MarkTodoDone { todo }),
        REMOVE_TODO => todo_id(arguments).map(|todo| AppToolCall::RemoveTodo { todo }),
        _ => return None,
    };
    Some(call)
}

/// The `todo` argument: an id, as a number or its digits.
fn todo_id(arguments: &Value) -> Result<TodoId, ToolError> {
    let todo = &arguments["todo"];
    todo.as_i64()
        .or_else(|| todo.as_str()?.trim().parse().ok())
        .map(TodoId)
        .ok_or_else(|| {
            ToolError::Arguments(
                "`todo` is required: a to-do's id, as list_todos shows it".to_owned(),
            )
        })
}

#[cfg(test)]
mod tests {
    use leon_core::ports::AppToolCall;
    use leon_domain::TodoId;
    use serde_json::json;

    use super::parse;
    use crate::tools::ToolError;

    #[test]
    fn a_to_do_is_given_by_its_id() {
        for todo in [json!(12), json!("12"), json!(" 12 ")] {
            assert_eq!(
                parse("mark_todo_done", &json!({ "todo": todo })),
                Some(Ok(AppToolCall::MarkTodoDone { todo: TodoId(12) })),
                "{todo}"
            );
        }
        assert_eq!(
            parse("remove_todo", &json!({ "todo": 3 })),
            Some(Ok(AppToolCall::RemoveTodo { todo: TodoId(3) }))
        );
        for arguments in [json!({}), json!({ "todo": "x" }), json!({ "todo": 1.5 })] {
            assert!(
                matches!(
                    parse("remove_todo", &arguments),
                    Some(Err(ToolError::Arguments(m))) if m.contains("`todo` is required")
                ),
                "{arguments}"
            );
        }
        assert_eq!(parse("rename_flow", &json!({})), None);
    }
}
