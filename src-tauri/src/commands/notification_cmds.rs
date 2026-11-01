use tauri::AppHandle;

use crate::notification;

#[tauri::command]
pub async fn send_system_notification(
    app: AppHandle,
    title: String,
    body: String,
) -> Result<bool, String> {
    notification::send(&app, &title, &body).await
}
