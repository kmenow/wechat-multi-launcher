import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { PhysicalPosition } from "@tauri-apps/api/dpi";
import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import { restoreStateCurrent, saveWindowState, StateFlags } from "@tauri-apps/plugin-window-state";
import { showErrorDialog, showSuccessDialog } from "../utils/dialog";

type DragAwareStyle = CSSProperties & { WebkitAppRegion?: "drag" | "no-drag" };

interface FloatWindowSnapshot {
  visible: boolean;
  click_through: boolean;
}

interface FloatAccount {
  wxid: string;
  nickname?: string | null;
  avatarUrl?: string | null;
  online: boolean;
}

type ActionKind = "offline" | "terminate";

const EMPTY_STATE: FloatWindowSnapshot = {
  visible: false,
  click_through: false,
};

const FETCH_INTERVAL = 15_000;
const ANIMATION_STEPS = 12;
const ANIMATION_DELAY = 16;

const PRIMARY_BASE = "#2c5bff";
const PRIMARY_LIGHT = "#6a8aff";
const SURFACE_BACKGROUND = "transparent";
const SURFACE_GLOSS = "transparent";
const TEXT_PRIMARY = "#edf1ff";
const TEXT_SECONDARY = "rgba(237, 241, 255, 0.72)";
const AVATAR_FALLBACK_GRADIENT = "linear-gradient(145deg, rgba(44, 91, 255, 0.72), rgba(18, 24, 54, 0.82))";
const ROOT_OVERLAY = "transparent";

function sleep(ms: number) {
  return new Promise<void>((resolve) => {
    setTimeout(resolve, ms);
  });
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

function useFloatState() {
  const [state, setState] = useState<FloatWindowSnapshot>(EMPTY_STATE);

  const refresh = useCallback(async () => {
    try {
      const snapshot = await invoke<FloatWindowSnapshot>("float_get_state");
      setState(snapshot);
    } catch (error) {
      console.error("获取浮窗状态失败", error);
    }
  }, []);

  useEffect(() => {
    let mounted = true;

    (async () => {
      await restoreStateCurrent(StateFlags.POSITION).catch(() => undefined);
      if (mounted) {
        await refresh();
      }
    })();

    const interval = setInterval(() => {
      refresh();
    }, 5_000);

    return () => {
      mounted = false;
      clearInterval(interval);
    };
  }, [refresh]);

  const actions = useMemo(() => {
    return {
      async enterInteractive() {
        try {
          const snapshot = await invoke<FloatWindowSnapshot>("show_float_window");
          setState(snapshot);
        } catch (error) {
          console.error("显示浮窗失败", error);
        }
      },
    };
  }, []);

  return { state, setState, refresh, ...actions };
}

export default function FloatingPanel() {
  const { state, enterInteractive } = useFloatState();

  const centralButtonRef = useRef<HTMLButtonElement | null>(null);

  const [accounts, setAccounts] = useState<FloatAccount[]>([]);
  const [expanded, setExpanded] = useState(false);
  const [busyAction, setBusyAction] = useState<{ wxid: string; kind: ActionKind } | null>(null);
  const [isAnimating, setIsAnimating] = useState(false);
  const [panelActive, setPanelActive] = useState(false);
  const [orbitVisible, setOrbitVisible] = useState(false);
  const [hoveredWxid, setHoveredWxid] = useState<string | null>(null);

  const snapStateRef = useRef(state.visible && !panelActive);
  const skipNextSnapRef = useRef(false);
  const shapeModeRef = useRef<'expanded' | 'compact'>(state.visible ? 'expanded' : 'compact');

  useEffect(() => {
    if (typeof document === "undefined") return;

    const originalOverflow = document.body.style.overflow;
    const originalMargin = document.body.style.margin;
    document.body.style.overflow = "hidden";
    document.body.style.margin = "0";

    return () => {
      document.body.style.overflow = originalOverflow;
      document.body.style.margin = originalMargin;
    };
  }, []);
  const applyShape = useCallback(async (compact: boolean) => {
    try {
      await invoke("float_apply_shape", { compact });
    } catch (error) {
      console.warn("设置浮窗形状失败", error);
    }
  }, []);

  const refreshAccounts = useCallback(async () => {
    try {
      const data = await invoke<FloatAccount[]>("float_accounts");
      setAccounts(data);
    } catch (error) {
      console.error("加载账号信息失败", error);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;

    (async () => {
      await refreshAccounts();
      if (!cancelled) {
        const windowState = await invoke<FloatWindowSnapshot>("float_get_state").catch(() => EMPTY_STATE);
        if (!windowState.visible) {
          setExpanded(false);
        }
      }
    })();

    const interval = setInterval(() => {
      refreshAccounts();
    }, FETCH_INTERVAL);

    return () => {
      cancelled = true;
      clearInterval(interval);
    };
  }, [refreshAccounts]);

  useEffect(() => {
    if (!state.visible) {
      setExpanded(false);
      setPanelActive(false);
      setOrbitVisible(false);
      return;
    }

    if (expanded) {
      setPanelActive(true);
      if (typeof window === "undefined") {
        setOrbitVisible(true);
        return;
      }
      const timer = window.setTimeout(() => {
        setOrbitVisible(true);
      }, 80);
      return () => {
        window.clearTimeout(timer);
      };
    }

    setOrbitVisible(false);
    if (typeof window === "undefined") {
      setPanelActive(false);
      return;
    }
    const timer = window.setTimeout(() => {
      setPanelActive(false);
    }, 180);
    return () => {
      window.clearTimeout(timer);
    };
  }, [expanded, state.visible]);

  useEffect(() => {
    if (!state.visible) {
      return;
    }

    const compact = !expanded;
    const targetMode: 'expanded' | 'compact' = compact ? 'compact' : 'expanded';
    if (shapeModeRef.current === targetMode) {
      return;
    }

    const apply = () => {
      void applyShape(compact).catch((error) => {
        console.error("applyShape error:", error);
      });
      shapeModeRef.current = targetMode;
      if (compact) {
        skipNextSnapRef.current = true;
      }
    };

    if (typeof window === "undefined") {
      apply();
      return;
    }

    let frame1: number | null = null;
    let frame2: number | null = null;

    frame1 = window.requestAnimationFrame(() => {
      frame2 = window.requestAnimationFrame(() => {
        apply();
      });
    });

    return () => {
      if (frame1 !== null) {
        window.cancelAnimationFrame(frame1);
      }
      if (frame2 !== null) {
        window.cancelAnimationFrame(frame2);
      }
    };
  }, [applyShape, expanded, state.visible]);

  const isVisible = state.visible;
  const isActivePanel = isVisible && panelActive;
  const isCompact = isVisible && !panelActive;
  const onlineCount = accounts.filter(acc => acc.online).length;
  const totalCount = accounts.length;

  const animateToPosition = useCallback(async (targetX: number, targetY: number) => {
    try {
      const window = getCurrentWindow();
      const start = await window.outerPosition();
      const deltaX = targetX - start.x;
      const deltaY = targetY - start.y;

      if (Math.abs(deltaX) < 1 && Math.abs(deltaY) < 1) {
        await window.setPosition(new PhysicalPosition(Math.round(targetX), Math.round(targetY)));
        await saveWindowState(StateFlags.POSITION).catch(() => undefined);
        return;
      }

      for (let i = 1; i <= ANIMATION_STEPS; i += 1) {
        const t = i / ANIMATION_STEPS;
        const eased = 1 - Math.pow(1 - t, 3);
        const x = start.x + deltaX * eased;
        const y = start.y + deltaY * eased;
        await window.setPosition(new PhysicalPosition(Math.round(x), Math.round(y)));
        await sleep(ANIMATION_DELAY);
      }

      await saveWindowState(StateFlags.POSITION).catch(() => undefined);
    } catch (error) {
      console.error("贴边动画失败", error);
    }
  }, []);

  const snapToEdge = useCallback(async () => {
    if (!isCompact) {
      return;
    }

    try {
      const window = getCurrentWindow();
      const monitor = await currentMonitor();
      if (!monitor) {
        return;
      }

      const [outerPosition, outerSize] = await Promise.all([
        window.outerPosition(),
        window.outerSize(),
      ]);

      const leftX = monitor.position.x;
      const rightX = monitor.position.x + monitor.size.width - outerSize.width;

      const distanceLeft = Math.abs(outerPosition.x - leftX);
      const distanceRight = Math.abs(outerPosition.x - rightX);

      const targetX = distanceLeft <= distanceRight ? leftX : rightX;
      const minY = monitor.position.y;
      const maxY = monitor.position.y + monitor.size.height - outerSize.height;
      const targetY = clamp(outerPosition.y, minY, maxY);

      await animateToPosition(targetX, targetY);
    } catch (error) {
      console.error("自动贴边失败", error);
    }
  }, [animateToPosition, isCompact]);

  useEffect(() => {
    if (isCompact && !snapStateRef.current && !skipNextSnapRef.current) {
      snapToEdge();
    }
    if (!isCompact) {
      skipNextSnapRef.current = false;
    }
    if (isCompact && skipNextSnapRef.current) {
      skipNextSnapRef.current = false;
    }
    snapStateRef.current = isCompact;
  }, [isCompact, snapToEdge]);

  useEffect(() => {
    if (typeof window === "undefined" || !(window as any).__TAURI__) {
      return () => undefined;
    }

    const globalWindow = window;
    let timeoutId: number | null = null;
    let unlisten: (() => void) | undefined;

    (async () => {
      try {
        const current = getCurrentWindow();
        unlisten = await current.onMoved(() => {
          if (!snapStateRef.current) {
            return;
          }
          if (timeoutId !== null) {
            globalWindow.clearTimeout(timeoutId);
          }
          timeoutId = globalWindow.setTimeout(() => {
            snapToEdge();
          }, 180);
        });
      } catch (error) {
        console.warn("监听浮窗移动事件失败", error);
      }
    })();

    return () => {
      if (timeoutId !== null) {
        globalWindow.clearTimeout(timeoutId);
      }
      if (unlisten) {
        unlisten();
      }
    };
  }, [snapToEdge]);

  const handleOfflineMulti = useCallback(
    async (account: FloatAccount) => {
      setBusyAction({ wxid: account.wxid, kind: "offline" });
      try {
        const message = await invoke<string>("offline_multi_open", {
          args: { wxid: account.wxid },
        });
        void showSuccessDialog(message, "离线多开成功");
        await refreshAccounts();
      } catch (error) {
        const message =
          typeof error === "string"
            ? error
            : (error as { message?: string }).message ?? String(error);
        await showErrorDialog(`离线多开失败：${message}`, "离线多开失败");
      } finally {
        setBusyAction(null);
      }
    },
    [refreshAccounts],
  );

  const handleTerminate = useCallback(
    async (account: FloatAccount) => {
      setBusyAction({ wxid: account.wxid, kind: "terminate" });
      try {
        const message = await invoke<string>("terminate_wechat_account", {
          wxid: account.wxid,
        });
        void showSuccessDialog(message, "结束进程成功");
        await refreshAccounts();
      } catch (error) {
        const message =
          typeof error === "string"
            ? error
            : (error as { message?: string }).message ?? String(error);
        await showErrorDialog(`结束进程失败：${message}`, "结束进程失败");
      } finally {
        setBusyAction(null);
      }
    },
    [refreshAccounts],
  );

  const handleExpansionToggle = useCallback(async () => {
    if (isAnimating) return;

    setIsAnimating(true);
    const newExpanded = !expanded;
    if (newExpanded) {
      setPanelActive(true);
    } else {
      skipNextSnapRef.current = true;
    }
    setExpanded(newExpanded);
    setIsAnimating(false);
  }, [expanded, isAnimating]);

  const orbitNodes = useMemo(() => {
    if (!expanded || !orbitVisible || accounts.length === 0) {
      return [];
    }
    const radius = Math.min(118, 62 + accounts.length * 14);
    return accounts.map((account, index) => {
      const angle = (Math.PI * 2 * index) / accounts.length - Math.PI / 2;
      const x = Math.cos(angle) * radius;
      const y = Math.sin(angle) * radius;
      return { account, x, y };
    });
  }, [accounts, expanded, orbitVisible]);

  return (
    <div style={rootStyle(isActivePanel)} data-tauri-drag-region="true">
      {isActivePanel ? (
        <div style={panelStyle} data-tauri-drag-region="true">
          <div style={dragBarStyle} data-tauri-drag-region="true" />

          <div
            style={{
              ...orbitContainerStyle,
              opacity: orbitVisible ? 1 : 0,
              transform: orbitVisible ? "scale(1)" : "scale(0.94)",
              transition: "opacity 260ms ease, transform 260ms ease",
            }}
            data-tauri-drag-region="false"
          >
            <button
              type="button"
              ref={centralButtonRef}
              style={centralButtonStyle(expanded)}
              onClick={handleExpansionToggle}
              data-tauri-drag-region="false"
            >
              <div style={centralTopRowStyle}>
                <span style={centralIconStyle}>💬</span>
                <span style={centralFractionStyle}>
                  {onlineCount}
                  <span style={centralSlashStyle}>/</span>
                  {totalCount}
                </span>
              </div>
              <span style={centralLabelStyle}>在线</span>
              <span style={centralActionStyle}>{expanded ? "点击收起" : "点击展开"}</span>
            </button>

            {orbitNodes.map(({ account, x, y }, index) => {
              const displayName = account.nickname && account.nickname.trim().length > 0
                ? account.nickname
                : account.wxid;
              const label = displayName.charAt(0).toUpperCase();
              const animationDelay = index * 100;
              const actionHandler = account.online ? handleTerminate : handleOfflineMulti;
              const isBusy = busyAction?.wxid === account.wxid;

              return (
                <div
                  key={account.wxid}
                  style={{
                    ...orbitButtonStyle(x, y, account.online),
                    animation: expanded && !isAnimating ? `fadeInScale 0.6s ease-out ${animationDelay}ms both` : "none",
                    opacity: expanded ? 1 : 0,
                    transform: expanded
                      ? `translate(calc(-50% + ${x}px), calc(-50% + ${y}px)) scale(1)`
                      : `translate(-50%, -50%) scale(0.3)`,
                    transition: "all 0.6s cubic-bezier(0.4, 0, 0.2, 1)",
                  }}
                  data-tauri-drag-region="false"
                  onMouseEnter={() => setHoveredWxid(account.wxid)}
                  onMouseLeave={() => setHoveredWxid((prev) => (prev === account.wxid ? null : prev))}
                >
                  <span style={orbitAvatarWrapperStyle(account.online)} data-tauri-drag-region="false">
                    <span style={orbitAvatarStyle(account.avatarUrl)}>
                      {account.avatarUrl ? undefined : label}
                    </span>
                    <button
                      type="button"
                      style={orbitActionButtonStyle(account.online, hoveredWxid === account.wxid, isBusy)}
                      disabled={isBusy}
                      onClick={() => actionHandler(account)}
                      data-tauri-drag-region="false"
                    >
                      {account.online ? "✕" : "+"}
                    </button>
                  </span>
                  <span style={orbitCaptionStyle}>{displayName}</span>
                </div>
              );
            })}
          </div>

        </div>
      ) : isCompact ? (
        // 紧凑模式：只显示中心小圆球，其他区域透明穿透，小球可拖拽
        <div style={compactModeStyle}>
          <button
            type="button"
            ref={centralButtonRef}
            style={compactButtonStyle}
            onClick={handleExpansionToggle}
            data-tauri-drag-region="true"
          >
            <div style={compactDisplayStyle}>
              <div style={compactTopRowStyle}>
                <span style={compactIconStyle}>💬</span>
                <span style={compactFractionStyle}>
                  {onlineCount}
                  <span style={{ opacity: 0.6 }}>/</span>
                  {totalCount}
                </span>
              </div>
              <span style={compactLabelStyle}>在线</span>
            </div>
            <div style={compactStatusDotStyle(onlineCount > 0)} />
          </button>
        </div>
      ) : (
        // 隐藏状态：显示唤醒按钮
        <div style={compactContainerStyle} data-tauri-drag-region="true">
          <div style={{ position: "absolute", top: "50%", left: "50%", transform: "translate(-50%, -50%)" }}>
            <button style={wakeButtonStyle} type="button" onClick={enterInteractive}>
              唤醒浮窗
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

const rootStyle = (active: boolean): DragAwareStyle => ({
  position: "absolute",
  top: 0,
  left: 0,
  width: "100vw",
  height: "100vh",
  margin: 0,
  padding: 0,
  border: "none",
  outline: "none",
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  background: active ? ROOT_OVERLAY : "transparent",
  backdropFilter: "none",
  color: TEXT_PRIMARY,
  fontFamily: "'Inter', 'Segoe UI', sans-serif",
  userSelect: "none",
  cursor: active ? "default" : "pointer",
  WebkitAppRegion: "drag",
  boxSizing: "border-box",
  overflow: "hidden",
});

const panelStyle: DragAwareStyle = {
  width: "100%",
  height: "100%",
  position: "relative",
  display: "flex",
  flexDirection: "column",
  padding: "0px 14px 28px",
  boxSizing: "border-box",
  WebkitAppRegion: "drag",
  background: SURFACE_BACKGROUND,
  backdropFilter: "none",
  borderRadius: "20px",
  border: "none",
  boxShadow: "none",
  transition: "opacity 0.35s ease",
};

const compactContainerStyle: DragAwareStyle = {
  width: "100%",
  height: "100%",
  position: "relative",
  WebkitAppRegion: "drag",
};

const dragBarStyle: DragAwareStyle = {
  height: "12px",
  borderRadius: "999px",
  background: SURFACE_GLOSS,
  marginBottom: "8px",
  WebkitAppRegion: "drag",
  cursor: "grab",
  userSelect: "none",
};

const orbitContainerStyle: DragAwareStyle = {
  flex: 1,
  position: "relative",
  paddingTop: "0",
  paddingBottom: "24px",
  WebkitAppRegion: "no-drag",
};

const centralButtonStyle = (expanded: boolean): DragAwareStyle => ({
  position: "absolute",
  left: "50%",
  top: "46%",
  transform: expanded ? "translate(-50%, -50%) scale(1.02)" : "translate(-50%, -50%)",
  width: "86px",
  height: "86px",
  borderRadius: "50%",
  border: "1px solid rgba(255, 255, 255, 0.22)",
  background: `radial-gradient(circle at 32% 28%, rgba(255, 255, 255, 0.28), rgba(44, 91, 255, 0.86))`,
  color: TEXT_PRIMARY,
  display: "flex",
  flexDirection: "column",
  alignItems: "center",
  justifyContent: "center",
  gap: "4px",
  cursor: "pointer",
  boxShadow: expanded
    ? "0 28px 46px rgba(36, 68, 180, 0.42), 0 12px 26px rgba(12, 20, 52, 0.34)"
    : "0 18px 34px rgba(28, 48, 120, 0.38), 0 8px 20px rgba(12, 20, 48, 0.3)",
  filter: "drop-shadow(0 8px 18px rgba(18, 28, 72, 0.33))",
  WebkitAppRegion: "no-drag",
  userSelect: "none",
  transition: "all 0.4s cubic-bezier(0.4, 0, 0.2, 1)",
  overflow: "hidden",
});

const orbitButtonStyle = (x: number, y: number, online: boolean): DragAwareStyle => ({
  position: "absolute",
  left: "50%",
  top: "45%",
  transform: `translate(calc(-50% + ${x}px), calc(-50% + ${y}px))`,
  width: "50px",
  height: "50px",
  borderRadius: "50%",
  border: "1px solid rgba(255, 255, 255, 0.18)",
  background: online
    ? "linear-gradient(150deg, rgba(68, 220, 150, 0.8), rgba(32, 190, 120, 0.85))"
    : "linear-gradient(150deg, rgba(30, 40, 78, 0.85), rgba(20, 27, 56, 0.82))",
  color: TEXT_PRIMARY,
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  flexDirection: "column",
  transition: "all 0.4s cubic-bezier(0.4, 0, 0.2, 1)",
  boxShadow: online
    ? "0 16px 32px rgba(34, 188, 134, 0.35), 0 8px 18px rgba(18, 60, 40, 0.26)"
    : "0 10px 20px rgba(14, 20, 48, 0.34), 0 4px 14px rgba(12, 18, 38, 0.24)",
  WebkitAppRegion: "no-drag",
  userSelect: "none",
  backdropFilter: "blur(10px)",
  overflow: "visible",
});

const orbitAvatarWrapperStyle = (online: boolean): DragAwareStyle => ({
  position: "relative",
  width: "100%",
  height: "100%",
  borderRadius: "50%",
  border: online ? "2px solid rgba(80, 220, 160, 0.9)" : "1px solid rgba(255, 255, 255, 0.18)",
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  overflow: "visible",
  transition: "border 0.25s ease",
});

const orbitAvatarStyle = (src: string | null | undefined): DragAwareStyle => ({
  width: "100%",
  height: "100%",
  borderRadius: "50%",
  overflow: "hidden",
  background: src ? `url('${src}') center/cover no-repeat` : AVATAR_FALLBACK_GRADIENT,
  border: "1px solid rgba(255, 255, 255, 0.12)",
  boxShadow: "inset 0 0 0 1px rgba(255, 255, 255, 0.08)",
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  color: TEXT_PRIMARY,
  fontWeight: 600,
  fontSize: "14px",
  textTransform: "uppercase",
  letterSpacing: "0.4px",
});

const orbitActionButtonStyle = (
  online: boolean,
  visible: boolean,
  busy: boolean,
): DragAwareStyle => ({
  position: "absolute",
  top: "50%",
  left: "50%",
  transform: "translate(-50%, -50%)",
  width: "100%",
  height: "100%",
  border: "none",
  borderRadius: "50%",
  background: online
    ? "radial-gradient(circle, rgba(72, 210, 150, 0.58), rgba(72, 210, 150, 0.05))"
    : "radial-gradient(circle, rgba(68, 110, 255, 0.55), rgba(68, 110, 255, 0.05))",
  backdropFilter: "blur(2px)",
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  color: "rgba(255, 255, 255, 0.86)",
  fontSize: "20px",
  fontWeight: 700,
  cursor: busy ? "progress" : "pointer",
  opacity: visible ? (busy ? 0.6 : 1) : 0,
  transition: "opacity 0.25s ease, transform 0.25s ease",
  transformOrigin: "center",
  pointerEvents: visible ? "auto" : "none",
  WebkitAppRegion: "no-drag",
});

const orbitCaptionStyle: DragAwareStyle = {
  position: "absolute",
  top: "calc(100% + 6px)",
  left: "50%",
  transform: "translateX(-50%)",
  fontSize: "10px",
  fontWeight: 500,
  letterSpacing: "0.2px",
  color: TEXT_SECONDARY,
  maxWidth: "100px",
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
};

const compactModeStyle: DragAwareStyle = {
  width: "100%",
  height: "100%",
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  background: "transparent",
  WebkitAppRegion: "no-drag",
};

const compactButtonStyle: DragAwareStyle = {
  width: "67px",
  height: "67px",
  borderRadius: "50%",
  background: `radial-gradient(circle at 32% 28%, rgba(255, 255, 255, 0.28), rgba(44, 91, 255, 0.86))`,
  color: TEXT_PRIMARY,
  display: "flex",
  flexDirection: "column",
  alignItems: "center",
  justifyContent: "center",
  cursor: "grab",
  boxShadow: "0 20px 36px rgba(41, 72, 180, 0.42), 0 10px 24px rgba(12, 20, 48, 0.34)",
  filter: "drop-shadow(0 8px 14px rgba(20, 30, 80, 0.35))",
  border: "1px solid rgba(255, 255, 255, 0.18)",
  WebkitAppRegion: "drag",
  userSelect: "none",
  transition: "all 0.3s cubic-bezier(0.4, 0, 0.2, 1)",
  position: "relative",
  overflow: "hidden",
};

const wakeButtonStyle: DragAwareStyle = {
  border: "none",
  borderRadius: "999px",
  padding: "6px 20px",
  fontSize: "12px",
  fontWeight: 600,
  color: TEXT_PRIMARY,
  background: `linear-gradient(135deg, ${PRIMARY_BASE}, ${PRIMARY_LIGHT})`,
  boxShadow: "0 12px 24px rgba(28, 48, 120, 0.32)",
  cursor: "pointer",
  WebkitAppRegion: "no-drag",
};

// Modern style definitions for enhanced UI
const compactDisplayStyle: DragAwareStyle = {
  display: "flex",
  flexDirection: "column",
  alignItems: "center",
  justifyContent: "center",
  position: "relative",
  gap: "4px",
};

const compactTopRowStyle: DragAwareStyle = {
  display: "flex",
  alignItems: "center",
  gap: "6px",
  fontWeight: 600,
  fontSize: "11px",
  letterSpacing: "0.2px",
};

const compactIconStyle: DragAwareStyle = {
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  width: "16px",
  height: "16px",
  borderRadius: "50%",
  background: "rgba(255, 255, 255, 0.18)",
  fontSize: "10px",
  boxShadow: "0 4px 8px rgba(0, 0, 0, 0.16)",
};

const compactFractionStyle: DragAwareStyle = {
  fontSize: "11px",
  fontWeight: 600,
};

const compactLabelStyle: DragAwareStyle = {
  fontSize: "9px",
  opacity: 0.74,
  letterSpacing: "0.2px",
};

const compactStatusDotStyle = (online: boolean): DragAwareStyle => ({
  position: "absolute",
  top: "8px",
  right: "8px",
  width: "7px",
  height: "7px",
  borderRadius: "50%",
  background: online ? PRIMARY_LIGHT : "rgba(82, 92, 126, 0.6)",
  boxShadow: online ? "0 0 8px rgba(106, 138, 255, 0.7)" : "none",
});

const centralTopRowStyle: DragAwareStyle = {
  display: "flex",
  alignItems: "center",
  gap: "8px",
  fontWeight: 700,
  fontSize: "16px",
  letterSpacing: "0.4px",
};

const centralIconStyle: DragAwareStyle = {
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  width: "20px",
  height: "20px",
  borderRadius: "50%",
  background: "rgba(255, 255, 255, 0.18)",
  fontSize: "12px",
  boxShadow: "0 6px 14px rgba(0, 0, 0, 0.18)",
};

const centralFractionStyle: DragAwareStyle = {
  fontSize: "18px",
  fontWeight: 700,
};

const centralSlashStyle: DragAwareStyle = {
  opacity: 0.55,
  margin: "0 2px",
};

const centralLabelStyle: DragAwareStyle = {
  fontSize: "12px",
  opacity: 0.85,
  letterSpacing: "0.3px",
};

const centralActionStyle: DragAwareStyle = {
  fontSize: "11px",
  color: TEXT_SECONDARY,
  marginTop: "4px",
};
