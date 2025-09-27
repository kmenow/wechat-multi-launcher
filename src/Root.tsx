import { useEffect, useState } from "react";

import App from "./App";
import FloatingPanel from "./floating/FloatingPanel";

function resolveInitialLabel(): string {
  if (typeof window === "undefined") {
    return "main";
  }

  const params = new URLSearchParams(window.location.search);
  const hinted = params.get("window");
  if (hinted) {
    return hinted;
  }

  const metadata = (window as any).__TAURI_METADATA__;
  const metaLabel = metadata?.currentWindow?.label;
  if (typeof metaLabel === "string") {
    return metaLabel;
  }

  return "main";
}

export default function Root() {
  const [label, setLabel] = useState<string>(() => resolveInitialLabel());

  useEffect(() => {
    let active = true;

    async function updateFromTauri() {
      if (typeof window === "undefined" || !(window as any).__TAURI__) {
        return;
      }

      try {
        const { getCurrentWebviewWindow } = await import("@tauri-apps/api/webviewWindow");
        const current = getCurrentWebviewWindow();
        if (active && current.label !== label) {
          setLabel(current.label);
        }
      } catch (error) {
        console.warn("无法通过 API 获取窗口标签", error);
      }
    }

    updateFromTauri();

    return () => {
      active = false;
    };
  }, [label]);

  if (label === "float") {
    return <FloatingPanel />;
  }

  return <App />;
}
