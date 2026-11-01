import { invoke } from '@tauri-apps/api/core';

/** 回傳 false 代表使用者未授權系統通知 */
export const sendSystemNotification = (title: string, body: string) =>
  invoke<boolean>('send_system_notification', { title, body });
