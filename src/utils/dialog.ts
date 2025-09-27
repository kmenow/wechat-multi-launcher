type DialogLevel = "info" | "warning" | "error";

export interface SystemDialogOptions {
  title?: string;
  type?: DialogLevel;
}

const DEFAULT_TITLE = "提示";

function logFallback(title: string, message: string, type: DialogLevel) {
  const payload = `[${title}] ${message}`;
  if (type === "error") {
    console.error(payload);
    return;
  }
  if (type === "warning") {
    console.warn(payload);
    return;
  }
  console.info(payload);
}

export async function showSystemDialog(
  message: string,
  options: SystemDialogOptions = {},
): Promise<void> {
  const { title = DEFAULT_TITLE, type = "info" } = options;

  if (typeof window === "undefined" || !(window as any).__TAURI__) {
    logFallback(title, message, type);
    return;
  }

  try {
    const { message: dialogMessage } = await import("@tauri-apps/plugin-dialog");
    await dialogMessage(message, { title, kind: type });
  } catch (error) {
    logFallback(title, `${message} (${error instanceof Error ? error.message : String(error)})`, type);
  }
}

export async function showErrorDialog(message: string, title = "操作失败"): Promise<void> {
  await showSystemDialog(message, { title, type: "error" });
}

export async function showInfoDialog(message: string, title = DEFAULT_TITLE): Promise<void> {
  await showSystemDialog(message, { title, type: "info" });
}

export async function showSuccessDialog(message: string, title = "操作成功"): Promise<void> {
  await showSystemDialog(message, { title, type: "info" });
}
