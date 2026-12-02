//! Desktop notifications (NOTIF-1): each new one the core lists is shown
//! with a short sound; a click on one brings Leon forward on its flow, as a
//! click on the flow's row in the left pane does.

use gpui::{AnyWindowHandle, App, Context, SystemNotification, WeakEntity};
use leon_domain::FlowId;

use crate::workspace::Workspace;

/// A notification's tag: its flow. A newer one about the same flow
/// replaces it.
fn tag(flow: FlowId) -> String {
    format!("flow-{}", flow.0)
}

/// The flow a notification's tag names; `None` for any other tag.
fn flow_of(tag: &str) -> Option<FlowId> {
    tag.strip_prefix("flow-")?.parse().ok().map(FlowId)
}

/// Opens the flow of a notification the user clicks, in `window`.
pub(crate) fn on_click(view: WeakEntity<Workspace>, window: AnyWindowHandle, cx: &mut App) {
    cx.on_system_notification_response(move |response, cx| {
        let Some(flow) = flow_of(&response.tag) else {
            return;
        };
        cx.activate(true);
        let _ = window.update(cx, |_, window, _| window.activate_window());
        let _ = view.update(cx, |this, cx| {
            // Opening it from its notification is being back on it (NAV-4).
            crate::presence::arrive(&this.present, &this.core);
            if this.snapshot.flow(flow).is_some() {
                this.select(flow, cx);
            }
        });
    });
}

impl Workspace {
    /// Shows the notifications listed since the last snapshot, with one
    /// short sound however many came at once; on the first load, those from
    /// before the window opened are skipped.
    pub(crate) fn show_notifications(&mut self, first_load: bool, cx: &mut Context<Self>) {
        let notifications = &self.snapshot.notifications;
        if first_load {
            self.shown_notifications = notifications.last().map_or(0, |n| n.id);
        }
        let new: Vec<_> = notifications
            .iter()
            .filter(|n| n.id > self.shown_notifications)
            .collect();
        for n in &new {
            cx.show_system_notification(SystemNotification {
                tag: tag(n.flow).into(),
                title: n.title.clone().into(),
                body: n.body.clone().into(),
                actions: Vec::new(),
            });
        }
        if let Some(last) = new.last() {
            crate::sound::play();
            self.shown_notifications = last.id;
        }
    }
}

#[cfg(test)]
mod tests {
    use leon_domain::FlowId;

    use super::{flow_of, tag};

    #[test]
    fn a_notification_names_its_flow() {
        assert_eq!(flow_of(&tag(FlowId(42))), Some(FlowId(42)));
        let others = ["", "flow-", "flow-x", "conversation-42", "42"];
        for other in others {
            assert_eq!(flow_of(other), None, "{other}");
        }
    }
}
