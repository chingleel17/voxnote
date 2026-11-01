//! 系統通知發送。
//!
//! macOS 打包版使用 UNUserNotificationCenter，才能取得真實授權狀態並註冊到系統通知設定。
//! 其餘情況（Windows、macOS 未打包的開發模式）沿用通知 plugin；
//! UNUserNotificationCenter 無法在 .app 以外的執行檔使用。

use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

/// 註冊平台通知所需的處理器，須在 App 啟動時呼叫。
pub fn init() {
    #[cfg(target_os = "macos")]
    if macos::is_app_bundle() {
        macos::install_delegate();
    }
}

/// 發送系統通知；回傳 `false` 代表使用者未授權，通知不會顯示。
pub async fn send(app: &AppHandle, title: &str, body: &str) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    if macos::is_app_bundle() {
        return macos::send(title, body).await;
    }

    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|error| error.to_string())?;
    Ok(true)
}

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::Mutex;

    use block2::{DynBlock, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{define_class, msg_send, ClassType};
    use objc2_foundation::{NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
        UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationSound,
        UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };
    use tokio::sync::oneshot;

    const APP_BUNDLE_EXECUTABLE_DIR: &str = ".app/Contents/MacOS/";

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "VoxNoteNotificationDelegate"]
        struct NotificationDelegate;

        unsafe impl NSObjectProtocol for NotificationDelegate {}

        unsafe impl UNUserNotificationCenterDelegate for NotificationDelegate {
            // 系統預設不顯示前景 App 的橫幅；測試通知會在前景發送，因此需明確要求顯示。
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                completion_handler: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                completion_handler.call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound,));
            }
        }
    );

    pub fn is_app_bundle() -> bool {
        std::env::current_exe()
            .is_ok_and(|path| path.to_string_lossy().contains(APP_BUNDLE_EXECUTABLE_DIR))
    }

    pub fn install_delegate() {
        let delegate: Retained<NotificationDelegate> =
            unsafe { msg_send![NotificationDelegate::class(), new] };
        UNUserNotificationCenter::currentNotificationCenter()
            .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        // 系統只保留 delegate 的弱參照，需讓它存活到 App 結束。
        std::mem::forget(delegate);
    }

    pub async fn send(title: &str, body: &str) -> Result<bool, String> {
        if !request_authorization().await.unwrap_or(false) {
            return Ok(false);
        }
        add_request(title, body)
            .await
            .map_err(|error| error.to_string())??;
        Ok(true)
    }

    /// 尚未決定時由系統詢問使用者；已決定時直接回傳結果，不會重複詢問。
    fn request_authorization() -> oneshot::Receiver<bool> {
        let (sender, receiver) = oneshot::channel();
        let sender = Mutex::new(Some(sender));
        let handler = RcBlock::new(move |granted: Bool, error: *mut NSError| {
            if let Some(error) = unsafe { error.as_ref() } {
                eprintln!("[notification] 通知授權失敗：{}", error.localizedDescription());
            }
            if let Some(sender) = sender.lock().ok().and_then(|mut slot| slot.take()) {
                let _ = sender.send(granted.as_bool());
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
                &handler,
            );
        receiver
    }

    fn add_request(title: &str, body: &str) -> oneshot::Receiver<Result<(), String>> {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let identifier = NSString::from_str(&uuid::Uuid::new_v4().to_string());
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &identifier,
            &content,
            None,
        );

        let (sender, receiver) = oneshot::channel();
        let sender = Mutex::new(Some(sender));
        let handler = RcBlock::new(move |error: *mut NSError| {
            let result = match unsafe { error.as_ref() } {
                Some(error) => Err(error.localizedDescription().to_string()),
                None => Ok(()),
            };
            if let Some(sender) = sender.lock().ok().and_then(|mut slot| slot.take()) {
                let _ = sender.send(result);
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, Some(&handler));
        receiver
    }
}
