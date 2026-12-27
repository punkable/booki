//! The notification centre, read with the person's permission.
use super::*;

/// Whether Windows lets Booki read the notification centre. `ask` requests it.
pub(crate) fn notice_access(ask: bool) -> &'static str {
    use windows::UI::Notifications::Management::{
        UserNotificationListener, UserNotificationListenerAccessStatus as Access,
    };
    let _runtime = MediaRuntime::new();
    let Ok(listener) = UserNotificationListener::Current() else {
        return "unavailable";
    };
    let status = if ask {
        listener.RequestAccessAsync().and_then(|op| op.join())
    } else {
        listener.GetAccessStatus()
    };
    match status {
        Ok(Access::Allowed) => "allowed",
        Ok(_) => "denied",
        Err(_) => "unavailable",
    }
}

/// The notifications in Windows' notification centre; None without permission.
pub(crate) fn notice_list() -> Option<Vec<crate::app_notices::Notice>> {
    use windows::UI::Notifications::Management::{
        UserNotificationListener, UserNotificationListenerAccessStatus,
    };
    use windows::UI::Notifications::{
        KnownNotificationBindings, NotificationKinds, UserNotification,
    };
    fn read(item: &UserNotification) -> windows::core::Result<crate::app_notices::Notice> {
        let app = item.AppInfo()?;
        let texts = item
            .Notification()?
            .Visual()?
            .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?
            .GetTextElements()?;
        let mut lines = Vec::new();
        for text in texts {
            lines.push(text.Text()?.to_string());
        }
        let mut lines = lines.into_iter().filter(|line| !line.trim().is_empty());
        Ok(crate::app_notices::Notice {
            id: item.Id()?,
            app_id: app.AppUserModelId()?.to_string(),
            app: app.DisplayInfo()?.DisplayName()?.to_string(),
            title: lines.next().unwrap_or_default(),
            body: lines.collect::<Vec<_>>().join(" "),
            // Tenths of a millionth of a second since 1601.
            at: item.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        })
    }
    let _runtime = MediaRuntime::new();
    let listener = UserNotificationListener::Current().ok()?;
    if listener.GetAccessStatus().ok()? != UserNotificationListenerAccessStatus::Allowed {
        return None;
    }
    let list = listener
        .GetNotificationsAsync(NotificationKinds::Toast)
        .ok()?
        .join()
        .ok()?;
    // One that cannot be read (its app was just removed) does not hide the rest.
    Some(
        list.into_iter()
            .filter_map(|item| read(&item).ok())
            .collect(),
    )
}

pub(crate) fn notice_remove(id: u32) {
    let _runtime = MediaRuntime::new();
    let _ = windows::UI::Notifications::Management::UserNotificationListener::Current()
        .and_then(|listener| listener.RemoveNotification(id));
}
