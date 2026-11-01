import { sendSystemNotification } from '../api/notifications';
import { showToast } from '../components/toast';
import { getCurrentConfig, initConfigStore } from './configStore';

interface CompletionNotification {
  title: string;
  body: string;
}

interface NotificationDispatchOptions {
  ignoreFocus?: boolean;
}

export interface NotificationDebugInfo {
  enabled: boolean;
  focused: boolean;
  permissionGranted: boolean;
  skippedBecauseFocused: boolean;
}

let focusTrackingInitialized = false;
let windowFocused = true;
let documentVisible = true;

function updateForegroundState(): void {
  windowFocused = window.document.hasFocus();
  documentVisible = window.document.visibilityState !== 'hidden';
}

export function initNotificationFocusTracking(): void {
  if (focusTrackingInitialized) {
    return;
  }

  focusTrackingInitialized = true;
  updateForegroundState();

  window.addEventListener('focus', () => {
    windowFocused = true;
    documentVisible = window.document.visibilityState !== 'hidden';
  });

  window.addEventListener('blur', () => {
    windowFocused = false;
  });

  window.document.addEventListener('visibilitychange', () => {
    documentVisible = window.document.visibilityState !== 'hidden';
    if (documentVisible) {
      windowFocused = window.document.hasFocus();
    }
  });
}

function isAppForeground(): boolean {
  if (!focusTrackingInitialized) {
    updateForegroundState();
  }

  return windowFocused && documentVisible;
}

async function dispatchNotification(
  notification: CompletionNotification,
  options?: NotificationDispatchOptions,
): Promise<NotificationDebugInfo> {
  const config = getCurrentConfig() ?? await initConfigStore();
  const focused = isAppForeground();
  const debug: NotificationDebugInfo = {
    enabled: config.completion_notification_enabled,
    focused,
    permissionGranted: true,
    skippedBecauseFocused: !options?.ignoreFocus && focused,
  };

  if (!debug.enabled || debug.skippedBecauseFocused) {
    return debug;
  }

  debug.permissionGranted = await sendSystemNotification(notification.title, notification.body);
  return debug;
}

export async function notifyCompletion(notification: CompletionNotification): Promise<void> {
  try {
    await dispatchNotification(notification);
  } catch (err) {
    showToast(`系統通知失敗：${String(err)}`, 'warning', 5000);
  }
}

export async function sendTestNotification(): Promise<NotificationDebugInfo> {
  try {
    return await dispatchNotification(
      {
        title: 'VoxNote 測試通知',
        body: '這是一則測試通知，用來確認系統通知是否正常。',
      },
      { ignoreFocus: true },
    );
  } catch (err) {
    showToast(`系統通知失敗：${String(err)}`, 'warning', 5000);
    throw err;
  }
}
