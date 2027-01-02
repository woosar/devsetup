use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt as _;

use crate::tracking::ToolStatus;

/// More don't fit into a notification.
const NAMED: usize = 5;

/// Tells the user about `updates`. Without a notification service, the dot has to do.
pub fn announce(app: &AppHandle, updates: &[ToolStatus]) {
    let _ = app
        .notification()
        .builder()
        .title(title(updates.len()))
        .body(body(updates))
        .show();
}

#[must_use]
pub fn title(count: usize) -> String {
    match count {
        0 => "No updates".into(),
        1 => "1 update available".into(),
        _ => format!("{count} updates available"),
    }
}

#[must_use]
fn body(updates: &[ToolStatus]) -> String {
    let named = updates.iter().take(NAMED).map(ToolStatus::to_string);
    let others = updates.len().saturating_sub(NAMED);
    let rest = (others > 0).then(|| format!("and {others} more"));
    named.chain(rest).collect::<Vec<String>>().join("\n")
}

#[cfg(test)]
mod tests {
    use devsetup::{Record, Status, Step};

    use super::*;

    #[test]
    fn a_long_list_is_cut() {
        let record = Record::new("Git", Status::WouldUpdate, "1", "-> 2");
        let update = ToolStatus::from_record(Step::Git, &record);
        assert_eq!(body(std::slice::from_ref(&update)), "Git 1 → 2");
        let many = body(&vec![update; 7]);
        assert_eq!(many.lines().count(), 6);
        assert!(many.ends_with("and 2 more"));
    }
}
