//! A flow's to-dos (TODO-1): added, marked done and removed by the user or
//! an agent of its flow, kept in storage.

use std::sync::Arc;

use leon_domain::{ConversationId, FlowId, Todo, TodoId, open_todos, todo_flows};

use crate::app::{Core, blocking};

impl Core {
    /// Reads every to-do (startup).
    pub(crate) fn load_todos(&mut self) {
        let storage = Arc::clone(&self.ports.storage);
        let todos = Self::report(blocking(|| storage.todos())).unwrap_or_default();
        self.state.todos = Arc::new(todos);
    }

    /// Adds a to-do to flow `flow` — when, what — by the agent of
    /// conversation `by` or the user; says what it did, for an agent's tool
    /// call.
    pub(crate) fn add_todo(
        &mut self,
        flow: FlowId,
        (when, what): (&str, &str),
        by: Option<ConversationId>,
    ) -> Result<String, String> {
        let (when, what) = (when.trim(), what.trim());
        if what.is_empty() {
            return Err("`what` is empty: say what the user will do.".to_owned());
        }
        let storage = Arc::clone(&self.ports.storage);
        let now = self.now_ms();
        let todo = blocking(|| storage.add_todo(flow, (when, what), by, now))
            .map_err(|e| e.to_string())?;
        let shown = open_todos(&self.state.todos, Some(flow)) > 0;
        Arc::make_mut(&mut self.state.todos).push(todo);
        self.show_last(flow, shown);
        Ok("Added the to-do: Leon shows it to the user in the flow's Info.".to_owned())
    }

    /// The user adds a to-do to flow `flow`; a failure is logged.
    pub(crate) fn user_adds_todo(&mut self, flow: FlowId, when_what: (&str, &str)) {
        if let Err(error) = self.add_todo(flow, when_what, None) {
            tracing::warn!(flow = flow.0, %error, "adding a to-do");
        }
    }

    /// Flow `flow`'s to-dos for an agent: open then done, each with its id
    /// and who added it.
    pub(crate) fn list_todos(&self, flow: FlowId) -> String {
        let (done, open): (Vec<&Todo>, Vec<&Todo>) = self
            .state
            .todos
            .iter()
            .filter(|t| t.flow == flow)
            .partition(|t| t.done);
        if open.is_empty() && done.is_empty() {
            return "This flow has no to-do.".to_owned();
        }
        let line = |t: &&Todo| {
            let by = t.by.map_or_else(
                || "the user".to_owned(),
                |c| self.state.conversation_name(c),
            );
            format!(
                "- [{}] id {}: {} (added by {by})",
                if t.done { "x" } else { " " },
                t.id.0,
                t.line()
            )
        };
        let mut lines = vec!["The flow's to-dos, open then done:".to_owned()];
        lines.extend(open.iter().chain(&done).map(line));
        lines.join("\n")
    }

    /// Changes a to-do's when and what; a what left empty keeps the old one.
    pub(crate) fn edit_todo(&mut self, id: TodoId, (when, what): (&str, &str)) {
        let (when, what) = (when.trim(), what.trim());
        if what.is_empty() {
            return;
        }
        let storage = Arc::clone(&self.ports.storage);
        if Self::report(blocking(|| storage.edit_todo(id, (when, what)))).is_some()
            && let Some(todo) = Arc::make_mut(&mut self.state.todos)
                .iter_mut()
                .find(|t| t.id == id)
        {
            when.clone_into(&mut todo.when);
            what.clone_into(&mut todo.what);
        }
    }

    /// Removes a to-do for good; whether it was.
    pub(crate) fn remove_todo(&mut self, id: TodoId) -> bool {
        let storage = Arc::clone(&self.ports.storage);
        let removed = Self::report(blocking(|| storage.remove_todo(id))).is_some();
        if removed {
            Arc::make_mut(&mut self.state.todos).retain(|t| t.id != id);
        }
        removed
    }

    /// An agent of flow `flow` marks its to-do `id` done, or removes it;
    /// says what it did. Another flow's to-do is refused.
    pub(crate) fn agent_todo(
        &mut self,
        flow: FlowId,
        id: TodoId,
        remove: bool,
    ) -> Result<String, String> {
        if !self
            .state
            .todos
            .iter()
            .any(|t| t.id == id && t.flow == flow)
        {
            return Err(format!(
                "This flow has no to-do with id {}: list_todos gives their ids.",
                id.0
            ));
        }
        let (did, said) = if remove {
            (self.remove_todo(id), "Removed the to-do.")
        } else {
            (
                self.set_todo_done(id, true),
                "Marked the to-do done: Leon shows it among the flow's done to-dos.",
            )
        };
        if did {
            Ok(said.to_owned())
        } else {
            Err("Leon could not save the change.".to_owned())
        }
    }

    /// Puts a to-do back as it was before the user ticked or removed it,
    /// in its place: an undo, so the To do page's order stays (TODO-1).
    pub(crate) fn restore_todo(&mut self, todo: Todo) {
        let storage = Arc::clone(&self.ports.storage);
        if Self::report(blocking(|| storage.restore_todo(&todo))).is_some() {
            put_back(Arc::make_mut(&mut self.state.todos), todo);
        }
    }

    /// Marks a to-do done, or open again; whether it was.
    pub(crate) fn set_todo_done(&mut self, id: TodoId, done: bool) -> bool {
        let Some(flow) = self.state.todos.iter().find(|t| t.id == id).map(|t| t.flow) else {
            return false;
        };
        let shown = open_todos(&self.state.todos, Some(flow)) > 0;
        let storage = Arc::clone(&self.ports.storage);
        if Self::report(blocking(|| storage.set_todo_done(id, done))).is_none() {
            return false;
        }
        if let Some(todo) = Arc::make_mut(&mut self.state.todos)
            .iter_mut()
            .find(|t| t.id == id)
        {
            todo.done = done;
        }
        if !done {
            self.show_last(flow, shown);
        }
        true
    }

    /// Puts the To do page's flow groups in `order`, the user's (TODO-3).
    pub(crate) fn order_todo_flows(&mut self, order: &[FlowId]) {
        let storage = Arc::clone(&self.ports.storage);
        if Self::report(blocking(|| storage.set_todo_order(order))).is_some() {
            for flow in &mut self.state.flows {
                if let Some(at) = order.iter().position(|id| *id == flow.id) {
                    flow.todo_position = i64::try_from(at).unwrap_or(i64::MAX);
                }
            }
        }
    }

    /// Flow `flow` has an open to-do: unless the To do page `shown` it
    /// already, its group comes last there (TODO-3).
    fn show_last(&mut self, flow: FlowId, shown: bool) {
        if shown {
            return;
        }
        let mut order = todo_flows(&self.state.flows, &self.state.todos);
        order.retain(|f| *f != flow);
        order.push(flow);
        self.order_todo_flows(&order);
    }
}

/// Puts `todo` in `todos`, kept in the order added (by id), in place of the
/// one with its id.
pub(crate) fn put_back(todos: &mut Vec<Todo>, todo: Todo) {
    todos.retain(|t| t.id != todo.id);
    let at = todos.partition_point(|t| t.id < todo.id);
    todos.insert(at, todo);
}
