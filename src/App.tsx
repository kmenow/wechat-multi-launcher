import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ChangeEvent,
  type SyntheticEvent,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Alert,
  Box,
  Button,
  CssBaseline,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  Divider,
  FormControlLabel,
  IconButton,
  Paper,
  Snackbar,
  Stack,
  Switch,
  ThemeProvider,
  Tooltip,
  Typography,
  createTheme,
} from "@mui/material";
import AddIcon from "@mui/icons-material/Add";
import type { AlertColor } from "@mui/material/Alert";
import type { SnackbarCloseReason } from "@mui/material/Snackbar";
import type { MenuItemOptions, PredefinedMenuItemOptions } from "@tauri-apps/api/menu";
import type { Image } from "@tauri-apps/api/image";

import TitleBar from "./components/TitleBar";
import AccountList from "./components/AccountList";
import type {
  BaseAccount,
  Account,
  AccountStatus,
  CachedAccountResponse,
} from "./types/accounts";
import { showErrorDialog } from "./utils/dialog";

const DEFAULT_MMAP_ID = "global_config";
const DEFAULT_CRYPT_KEY = "xwechat_crypt_key";
const MINI_WINDOW_WIDTH = 360;
const MINI_WINDOW_HEIGHT = 740;
const TRAY_PREF_KEY = "pref.trayEnabled";
const FLOAT_PREF_KEY = "pref.floatingEnabled";

const theme = createTheme({
  palette: {
    mode: "light",
    background: { default: "#f5f6f7" },
  },
  typography: {
    fontFamily: "'Inter', 'Segoe UI', 'Helvetica Neue', Arial, sans-serif",
  },
});

function asString(value: unknown): string | undefined {
  if (value == null) return undefined;
  if (typeof value === "string") return value;
  if (typeof value === "number" || typeof value === "boolean") return String(value);
  return undefined;
}

function parseDevices(raw: Record<string, unknown>): Array<{ wxid: string; name: string }> {
  const prefix = "mmkv_key_notify_device_name_";
  return Object.entries(raw)
    .filter(([key, value]) => key.startsWith(prefix) && typeof value === "string" && value.length > 0)
    .map(([key, value]) => {
      const wxid = key.slice(prefix.length) || "unknown";
      return { wxid, name: value as string };
    });
}

function mergeRawRecords(
  primary?: Record<string, unknown>,
  fallback?: Record<string, unknown>,
): Record<string, unknown> {
  const merged: Record<string, unknown> = fallback ? { ...fallback } : {};
  if (primary) {
    Object.assign(merged, primary);
  }
  return merged;
}

function buildAccounts(data: Record<string, unknown> | null): BaseAccount[] {
  if (!data) return [];
  const wxid =
    asString(data["mmkv_key_user_name"]) ??
    asString(data["mmkv_key_latest_login_username"]) ??
    asString(data["mmkv_key_latest_login_user_name"]) ??
    asString(data["mmkv_key_last_login_username"]);

  if (!wxid) return [];

  const nickname = asString(data["mmkv_key_nick_name"]) ?? wxid;
  const avatarUrl = asString(data["mmkv_key_head_img_url"]);
  const deviceId = asString(data["key_wechat_device_id"]);
  return [
    {
      id: wxid,
      nickname,
      wxid,
      avatarUrl,
      deviceId,
      devices: parseDevices(data),
      raw: data,
    },
  ];
}

function App() {
  const [mmkvResult, setMmkvResult] = useState<Record<string, unknown> | null>(null);
  const [mmkvError, setMmkvError] = useState<string | null>(null);
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [hasLoaded, setHasLoaded] = useState(false);
  const [selectedAccountId, setSelectedAccountId] = useState<string | null>(null);
  const [statusMap, setStatusMap] = useState<Record<string, boolean>>({});
  const [isOfflineOpening, setIsOfflineOpening] = useState(false);
  const [terminatingWxid, setTerminatingWxid] = useState<string | null>(null);
  const [cachedList, setCachedList] = useState<BaseAccount[]>([]);
  const [isWindowMaximized, setIsWindowMaximized] = useState(false);
  const [toast, setToast] = useState<{ message: string; severity: AlertColor } | null>(null);
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);
  const [trayEnabled, setTrayEnabled] = useState<boolean>(() => {
    if (typeof window === "undefined") return true;
    const stored = window.localStorage.getItem(TRAY_PREF_KEY);
    return stored === null ? true : stored === "true";
  });
  const [floatingEnabled, setFloatingEnabled] = useState<boolean>(() => {
    if (typeof window === "undefined") return true;
    const stored = window.localStorage.getItem(FLOAT_PREF_KEY);
    return stored === null ? true : stored === "true";
  });
  const [closeStep, setCloseStep] = useState<"none" | "choice">("none");

  const isFetchingRef = useRef(false);
  const cachedListRef = useRef<BaseAccount[]>([]);
  const trayRef = useRef<any>(null);
  const trayIconImageRef = useRef<Image | null>(null);
  const allowCloseRef = useRef(false);
  const hasTauri = typeof window !== "undefined" && Boolean((window as any).__TAURI_INTERNALS__);

  const loadTrayIcon = useCallback(async (): Promise<Image | null> => {
    if (!hasTauri) return null;

    if (trayIconImageRef.current) {
      return trayIconImageRef.current;
    }

    try {
      const { defaultWindowIcon } = await import("@tauri-apps/api/app");
      const icon = await defaultWindowIcon();
      if (icon) {
        trayIconImageRef.current = icon;
        return icon;
      }
    } catch (error) {
      console.warn("failed to load default tray icon", error);
    }

    try {
      const [{ resolveResource }, imageApi] = await Promise.all([
        import("@tauri-apps/api/path"),
        import("@tauri-apps/api/image"),
      ]);
      const resolvedIco = await resolveResource("icons/icon.ico").catch(() => null);
      const resolvedPng = resolvedIco ?? (await resolveResource("icons/icon.png").catch(() => null));
      if (resolvedPng) {
        const fallbackIcon = await imageApi.Image.fromPath(resolvedPng);
        trayIconImageRef.current = fallbackIcon;
        return fallbackIcon;
      }
    } catch (error) {
      console.error("failed to load fallback tray icon", error);
    }

    return null;
  }, [hasTauri]);
  useEffect(() => {
    if (typeof window === "undefined") return;
    window.localStorage.setItem(TRAY_PREF_KEY, String(trayEnabled));
  }, [trayEnabled]);

  useEffect(() => {
    if (typeof window === "undefined") return;
    window.localStorage.setItem(FLOAT_PREF_KEY, String(floatingEnabled));
  }, [floatingEnabled]);
  const handleToastClose = useCallback(
    (_event?: Event | SyntheticEvent<Element, Event>, reason?: SnackbarCloseReason) => {
      if (reason === "clickaway") {
        return;
      }
      setToast(null);
    },
    [],
  );

  const handleOpenSettings = useCallback(() => {
    setIsSettingsOpen(true);
  }, []);

  const handleCloseSettings = useCallback(() => {
    setIsSettingsOpen(false);
  }, []);

  const handleTrayToggle = useCallback((event: ChangeEvent<HTMLInputElement>) => {
    setTrayEnabled(event.target.checked);
  }, []);

  const handleFloatingToggle = useCallback((event: ChangeEvent<HTMLInputElement>) => {
    setFloatingEnabled(event.target.checked);
  }, []);

  const accounts = useMemo<Account[]>(() => {
    const mmkvAccounts = buildAccounts(mmkvResult);
    const byWxid = new Map<string, BaseAccount>();

    const mergeAccount = (candidate: BaseAccount) => {
      const existing = byWxid.get(candidate.wxid);
      if (!existing) {
        byWxid.set(candidate.wxid, candidate);
        return;
      }
      const mergedRaw = mergeRawRecords(candidate.raw, existing.raw);
      const nickname = existing.nickname.trim().length > 0 ? existing.nickname : candidate.nickname;
      const avatarUrl = existing.avatarUrl ?? candidate.avatarUrl;
      const deviceId = existing.deviceId ?? candidate.deviceId;
      byWxid.set(candidate.wxid, {
        ...existing,
        nickname,
        avatarUrl,
        deviceId,
        devices: parseDevices(mergedRaw),
        raw: mergedRaw,
      });
    };

    for (const account of mmkvAccounts) mergeAccount(account);
    for (const account of cachedList) mergeAccount(account);

    return Array.from(byWxid.values()).map((account) => ({
      ...account,
      online: statusMap[account.wxid] ?? false,
    }));
  }, [mmkvResult, statusMap, cachedList]);

  useEffect(() => {
    if (accounts.length === 0) {
      setSelectedAccountId(null);
      return;
    }
    if (!selectedAccountId || !accounts.some((acc) => acc.id === selectedAccountId)) {
      setSelectedAccountId(accounts[0].id);
    }
  }, [accounts, selectedAccountId]);

  useEffect(() => {
    if (!hasTauri) return;
    const applyWindowSize = async () => {
      try {
        const [{ getCurrentWindow }, { PhysicalSize }] = await Promise.all([
          import("@tauri-apps/api/window"),
          import("@tauri-apps/api/dpi"),
        ]);
        const current = getCurrentWindow();
        await current.setResizable(true);
        await current.setSize(new PhysicalSize(MINI_WINDOW_WIDTH, MINI_WINDOW_HEIGHT));
      } catch (error) {
        console.error("failed to resize window", error);
      }
    };
    applyWindowSize();
  }, [hasTauri]);

  const processDump = useCallback(async (payload: Record<string, unknown>) => {
    setMmkvResult(payload);
    const baseAccounts = buildAccounts(payload);
    const statusTargets = new Set<string>();
    baseAccounts.forEach((item) => statusTargets.add(item.wxid));
    cachedListRef.current.forEach((item) => statusTargets.add(item.wxid));

    if (statusTargets.size > 0) {
      try {
        const statuses = await invoke<AccountStatus[]>("detect_wechat_status", {
          wxids: Array.from(statusTargets),
        });
        const nextMap = statuses.reduce<Record<string, boolean>>((acc, item) => {
          acc[item.wxid] = item.online;
          return acc;
        }, {});
        setStatusMap(nextMap);
      } catch (error) {
        console.error(error);
        setStatusMap({});
      }
    } else {
      setStatusMap({});
    }
  }, []);

  const fetchLatest = useCallback(async () => {
    if (isFetchingRef.current) return;
    isFetchingRef.current = true;
    setIsRefreshing(true);
    setMmkvError(null);
    try {
      const payload = await invoke<Record<string, unknown>>("dump_mmkv", {
        args: { mmapId: DEFAULT_MMAP_ID, cryptKey: DEFAULT_CRYPT_KEY },
      });
      await processDump(payload);
    } catch (error) {
      const message = typeof error === "string" ? error : (error as { message?: string }).message ?? "未知错误";
      setMmkvError(message);
      setMmkvResult(null);
      setStatusMap({});
    } finally {
      isFetchingRef.current = false;
      setIsRefreshing(false);
      setHasLoaded(true);
    }
  }, [processDump]);

  useEffect(() => {
    let cancelled = false;
    const loadCachedThenFetch = async () => {
      try {
        const cached = await invoke<Array<CachedAccountResponse>>("list_cached_accounts");
        const mapped: BaseAccount[] = cached.map((item) => ({
          id: item.wxid,
          wxid: item.wxid,
          nickname: item.nickname ?? item.wxid,
          avatarUrl: item.avatar_url,
          deviceId: undefined,
          devices: [],
          raw: item.raw ?? {},
        }));
        if (!cancelled) {
          cachedListRef.current = mapped;
          setCachedList(mapped);
        }
      } catch (error) {
        console.error("failed to load cached accounts", error);
      }

      if (!cancelled) {
        await fetchLatest();
      }
    };

    loadCachedThenFetch();
    const timer = setInterval(() => {
      fetchLatest();
    }, 60_000);

    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [fetchLatest]);

  const showMainWindow = useCallback(async () => {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const window = await getCurrentWindow();
      await window.show();
      await window.setFocus();
    } catch (error) {
      console.error("failed to show main window", error);
    }
  }, []);

  const handleMinimizeWindow = useCallback(async () => {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().minimize();
    } catch (error) {
      console.error("failed to minimize window", error);
    }
  }, []);

  const quitApplication = useCallback(async () => {
    if (!hasTauri) {
      if (typeof window !== "undefined") {
        window.close();
      }
      return;
    }

    try {
      const [{ getCurrentWindow }, { exit }] = await Promise.all([
        import("@tauri-apps/api/window"),
        import("@tauri-apps/api/process"),
      ]);
      const current = getCurrentWindow();
      console.log("[close] issuing window.close()");
      allowCloseRef.current = true;
      await current.close();
      await exit(0);
    } catch (error) {
      console.error("failed to close window", error);
      allowCloseRef.current = false;
    }
  }, [hasTauri]);

  const handleToggleMaximizeWindow = useCallback(async () => {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const current = getCurrentWindow();
      await current.toggleMaximize();
      const maximized = await current.isMaximized();
      setIsWindowMaximized(maximized);
    } catch (error) {
      console.error("failed to toggle maximize", error);
    }
  }, []);

  const handleOfflineMulti = useCallback(
    async (account: Account) => {
      try {
        setIsOfflineOpening(true);
        const msg = await invoke<string>("offline_multi_open", { args: { wxid: account.wxid } });
        setToast({ message: msg, severity: "success" });
        await fetchLatest();
      } catch (error) {
        const message =
          typeof error === "string"
            ? error
            : (error as { message?: string }).message ?? String(error);
        await showErrorDialog(`离线多开失败：${message}`, "离线多开失败");
      } finally {
        setIsOfflineOpening(false);
      }
    },
    [fetchLatest],
  );

  const handleTerminate = useCallback(
    async (account: Account) => {
      try {
        setTerminatingWxid(account.wxid);
        const msg = await invoke<string>("terminate_wechat_account", { wxid: account.wxid });
        setToast({ message: msg, severity: "success" });
        await fetchLatest();
      } catch (error) {
        const message =
          typeof error === "string"
            ? error
            : (error as { message?: string }).message ?? String(error);
        await showErrorDialog(`结束进程失败：${message}`, "结束进程失败");
      } finally {
        setTerminatingWxid(null);
      }
    },
    [fetchLatest],
  );

  const handleClearGlobalConfig = useCallback(async () => {
    try {
      const msg = await invoke<string>("clear_global_config");
      setToast({ message: msg, severity: "success" });
      await fetchLatest();
    } catch (error) {
      const message =
        typeof error === "string"
          ? error
          : (error as { message?: string }).message ?? String(error);
      await showErrorDialog(`操作失败：${message}`);
    }
  }, [fetchLatest]);

  const removeTray = useCallback(async () => {
    if (typeof window === "undefined") {
      trayRef.current = null;
      return;
    }

    try {
      const { TrayIcon } = await import("@tauri-apps/api/tray");
      const existing = await TrayIcon.getById("wx4-tray").catch(() => null);
      if (existing) {
        await existing.setVisible(false).catch(() => undefined);
        await existing.setMenu(null).catch(() => undefined);
        await existing.setIcon(null).catch(() => undefined);
      }
      await TrayIcon.removeById("wx4-tray").catch(() => undefined);
    } catch (error) {
      console.error("Failed to remove tray", error);
    } finally {
      trayRef.current = null;
    }
  }, []);

  const handleCloseRequest = useCallback(() => {
    if (!hasTauri) {
      if (typeof window !== "undefined") {
        window.close();
      }
      return;
    }
    console.log("[close] user requested close via UI");
    setCloseStep("choice");
  }, [hasTauri]);

  const handleCloseDialogCancel = useCallback(() => {
    setCloseStep("none");
  }, []);

  const ensureTray = useCallback(async () => {
    if (typeof window === "undefined") {
      return null;
    }

    try {
      const { TrayIcon } = await import("@tauri-apps/api/tray");
      const { Menu } = await import("@tauri-apps/api/menu");

      if (trayRef.current) {
        const icon = await loadTrayIcon();
        if (icon) {
          await trayRef.current
            .setIcon(icon)
            .catch(() => undefined);
        }
        await trayRef.current.setVisible(true).catch(() => undefined);
        return trayRef.current;
      }

      const existing = await TrayIcon.getById("wx4-tray").catch(() => null);
      if (existing) {
        trayRef.current = existing;
        const icon = await loadTrayIcon();
        if (icon) {
          await existing.setIcon(icon).catch(() => undefined);
        }
        if ("setShowMenuOnLeftClick" in existing) {
          await (existing as { setShowMenuOnLeftClick?: (value: boolean) => Promise<void> }).setShowMenuOnLeftClick?.(true);
        } else if ((existing as { setMenuOnLeftClick?: (value: boolean) => Promise<void> }).setMenuOnLeftClick) {
          await (existing as { setMenuOnLeftClick?: (value: boolean) => Promise<void> }).setMenuOnLeftClick?.(true);
        }
        await existing.setVisible(true).catch(() => undefined);
        try {
          await existing.setTooltip("多开工具");
        } catch (_) {
          // ignore tooltip failures
        }
        return existing;
      }

      const iconMaybe = await loadTrayIcon();
      const baseMenu = await Menu.new({
        items: [
          { id: "show", text: "显示主窗口" },
          { item: "Separator" },
          { id: "float_show", text: "显示悬浮球" },
          { id: "float_hide", text: "隐藏悬浮球" },
          { item: "Separator" },
          { id: "quit", text: "退出" },
        ],
      });

      const tray = await TrayIcon.new({
        id: "wx4-tray",
        icon: iconMaybe ?? undefined,
        menu: baseMenu,
        showMenuOnLeftClick: true,
        action: (event) => {
          if (event.type === "DoubleClick") {
            showMainWindow();
          }
        },
      });

      trayRef.current = tray;
      if ("setShowMenuOnLeftClick" in tray) {
        await (tray as { setShowMenuOnLeftClick?: (value: boolean) => Promise<void> }).setShowMenuOnLeftClick?.(true);
      } else if ((tray as { setMenuOnLeftClick?: (value: boolean) => Promise<void> }).setMenuOnLeftClick) {
        await (tray as { setMenuOnLeftClick?: (value: boolean) => Promise<void> }).setMenuOnLeftClick?.(true);
      }
      if (iconMaybe) {
        await tray.setIcon(iconMaybe).catch(() => undefined);
      }
      await tray.setVisible(true).catch(() => undefined);
      try {
        await tray.setTooltip("多开工具");
      } catch (_) {
        // ignore tooltip failures
      }

      return tray;
    } catch (error) {
      console.error("Failed to initialise tray", error);
      return null;
    }
  }, [loadTrayIcon, showMainWindow]);

  const hideWindowToTray = useCallback(async () => {
    if (!hasTauri) {
      await handleMinimizeWindow();
      return;
    }
    try {
      await ensureTray();
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const current = getCurrentWindow();
      console.log("[close] hiding window to tray");
      await current.hide();
    } catch (error) {
      console.error("failed to hide window to tray", error);
      await handleMinimizeWindow();
    }
  }, [ensureTray, handleMinimizeWindow, hasTauri]);

  const handleCloseChooseMinimize = useCallback(async () => {
    setCloseStep("none");
    if (trayEnabled) {
      await hideWindowToTray();
    } else {
      await handleMinimizeWindow();
    }
    console.log("[close] minimized instead of exit");
  }, [handleMinimizeWindow, hideWindowToTray, trayEnabled]);

  const handleCloseProceedExit = useCallback(async () => {
    setCloseStep("none");
    console.log("[close] user confirmed exit");
    await quitApplication();
    console.log("[close] confirmed exit");
  }, [quitApplication]);

  const updateTrayMenu = useCallback(
    async (accountsToSync: Account[]) => {
      if (!trayEnabled) {
        return;
      }

      const tray = await ensureTray();
      if (!tray) {
        return;
      }

      const callSafe = (fn: () => Promise<unknown> | unknown) => {
        try {
          const result = fn();
          if (result instanceof Promise) {
            result.catch((error) => console.error("tray action failed", error));
          }
        } catch (error) {
          console.error("tray action failed", error);
        }
      };

      try {
        const { Menu } = await import("@tauri-apps/api/menu");

        const items: Array<MenuItemOptions | PredefinedMenuItemOptions> = [
          {
            id: "show",
            text: "显示主窗口",
            action: () => {
              callSafe(() => showMainWindow());
            },
          },
          {
            id: "refresh",
            text: "刷新账号状态",
            action: () => {
              callSafe(() => fetchLatest());
            },
          },
        ];

        if (floatingEnabled) {
          items.push(
            {
              id: "float_show",
              text: "显示悬浮球",
              action: () => {
                callSafe(() =>
                  invoke("float_set_visibility", { visible: true }).catch(() => invoke("show_float_window")),
                );
              },
            },
            {
              id: "float_hide",
              text: "隐藏悬浮球",
              action: () => {
                callSafe(() => invoke("float_set_visibility", { visible: false }));
              },
            },
          );
        }

        const ensureSeparator = () => {
          if (items.length === 0) return;
          const last = items[items.length - 1];
          if ("item" in last && last.item === "Separator") return;
          items.push({ item: "Separator" });
        };

        if (accountsToSync.length === 0) {
          ensureSeparator();
          items.push({ id: "tray-empty", text: "暂无账号", enabled: false });
        } else {
          ensureSeparator();
          items.push({ id: "accounts-section", text: "账号操作", enabled: false });
          accountsToSync.forEach((account, index) => {
            const display = account.nickname?.trim().length ? account.nickname : account.wxid;
            const status = account.online ? "在线" : "离线";
            items.push({
              id: `account-label::${account.wxid}`,
              text: `${display} · ${status}`,
              enabled: false,
            });
            items.push({
              id: `focus::${account.wxid}`,
              text: "显示并选中",
              action: () => {
                setSelectedAccountId(account.wxid);
                callSafe(() => showMainWindow());
              },
            });
            if (account.online) {
              items.push({
                id: `terminate::${account.wxid}`,
                text: "结束此账号进程",
                action: () => handleTerminate(account),
              });
            } else {
              items.push({
                id: `multi::${account.wxid}`,
                text: "离线多开该账号",
                action: () => handleOfflineMulti(account),
              });
            }
            if (index !== accountsToSync.length - 1) {
              items.push({ item: "Separator" });
            }
          });
        }

        ensureSeparator();
        items.push({
          id: "quit",
          text: "退出",
          action: () => {
            callSafe(() => quitApplication());
          },
        });

        const menu = await Menu.new({ items });
        await tray.setMenu(menu);
        if ("setShowMenuOnLeftClick" in tray) {
          await (tray as { setShowMenuOnLeftClick?: (value: boolean) => Promise<void> }).setShowMenuOnLeftClick?.(true);
        } else if ((tray as { setMenuOnLeftClick?: (value: boolean) => Promise<void> }).setMenuOnLeftClick) {
          await (tray as { setMenuOnLeftClick?: (value: boolean) => Promise<void> }).setMenuOnLeftClick?.(true);
        }
      } catch (error) {
        console.error("failed to update tray menu", error);
      }
    },
    [
      ensureTray,
      fetchLatest,
      handleOfflineMulti,
      handleTerminate,
      showMainWindow,
      quitApplication,
      trayEnabled,
      floatingEnabled,
    ],
  );

  useEffect(() => {
    if (!trayEnabled) {
      removeTray();
      return;
    }
    ensureTray();
  }, [ensureTray, trayEnabled, removeTray]);

  useEffect(() => {
    if (!trayEnabled) {
      return;
    }
    updateTrayMenu(accounts);
  }, [accounts, updateTrayMenu, trayEnabled]);

  useEffect(() => {
    if (!hasTauri) return;

    const syncFloat = async () => {
      try {
        if (floatingEnabled) {
          await invoke("float_set_visibility", { visible: true }).catch(async () => {
            await invoke("show_float_window");
          });
        } else {
          await invoke("float_set_visibility", { visible: false });
        }
      } catch (error) {
        console.error("failed to toggle float window", error);
      }
    };

    syncFloat();
  }, [floatingEnabled, hasTauri]);

  useEffect(() => {
    if (!hasTauri) return;

    const setupMenuEventListener = async () => {
      try {
        const { listen } = await import("@tauri-apps/api/event");
        const unlisten = await listen("menu", (event) => {
          const payload = (event as { payload?: { id?: string } }).payload;
          if (!payload?.id) return;
          switch (payload.id) {
            case "show":
              showMainWindow();
              break;
            case "refresh":
              fetchLatest().catch((error) => console.error("refresh from tray failed", error));
              break;
            case "float_show":
              invoke("float_set_visibility", { visible: true }).catch(() => invoke("show_float_window"));
              break;
            case "float_hide":
              invoke("float_set_visibility", { visible: false }).catch((error) =>
                console.error("hide float via tray failed", error),
              );
              break;
            case "quit":
              quitApplication();
              break;
            default:
              if (payload.id.startsWith("focus::")) {
                const wxid = payload.id.replace("focus::", "");
                setSelectedAccountId(wxid);
                showMainWindow();
              } else if (payload.id.startsWith("terminate::")) {
                const wxid = payload.id.replace("terminate::", "");
                const account = accounts.find((acc) => acc.wxid === wxid);
                if (account) {
                  handleTerminate(account);
                }
              } else if (payload.id.startsWith("multi::")) {
                const wxid = payload.id.replace("multi::", "");
                const account = accounts.find((acc) => acc.wxid === wxid);
                if (account) {
                  handleOfflineMulti(account);
                }
              }
              break;
          }
        });
        return unlisten;
      } catch (error) {
        console.error("Failed to setup menu event listener", error);
        return undefined;
      }
    };

    const cleanupPromise = setupMenuEventListener();
    return () => {
      cleanupPromise.then((unlisten) => unlisten && unlisten());
    };
  }, [hasTauri, showMainWindow, quitApplication, fetchLatest, handleTerminate, handleOfflineMulti, accounts]);

  useEffect(() => {
    if (!hasTauri) return;

    let unlisten: (() => void) | undefined;

    const registerCloseHandler = async () => {
      console.log("[close] attempting to register close handler");
      try {
        const { getCurrentWindow } = await import("@tauri-apps/api/window");
        const current = getCurrentWindow();
        unlisten = await current.onCloseRequested(async (event) => {
          if (allowCloseRef.current) {
            console.log("[close] allowing window to close");
            allowCloseRef.current = false;
            return;
          }
          console.log("[close] intercepted close request");
          await event.preventDefault();
          setCloseStep((prev) => (prev === "none" ? "choice" : prev));
        });
        console.log("[close] registered close handler");
      } catch (error) {
        console.error("[close] failed to register close handler", error);
      }
    };

    registerCloseHandler();

    return () => {
      if (unlisten) {
        unlisten();
      }
    };
  }, [hasTauri]);

  const closeDialogOpen = closeStep !== "none";
  const minimizeLabel = trayEnabled ? "隐藏到托盘" : "最小化窗口";

  return (
    <ThemeProvider theme={theme}>
      <CssBaseline />
      <Box
        sx={{
          minHeight: "100vh",
          bgcolor: (t) => t.palette.background.default,
          display: "flex",
          flexDirection: "column",
          overflowX: "hidden",
          overflowY: "hidden",
        }}
      >
        <TitleBar
          isRefreshing={isRefreshing}
          hasLoaded={hasLoaded}
          isWindowMaximized={isWindowMaximized}
          onOpenSettings={handleOpenSettings}
          onMinimize={handleMinimizeWindow}
          onToggleMaximize={handleToggleMaximizeWindow}
          onClose={handleCloseRequest}
        />
        <Stack spacing={2} sx={{ flexGrow: 1, p: 2, pt: 2 }}>
          {mmkvError ? <Alert severity="error">{mmkvError}</Alert> : null}
          <Paper
            elevation={0}
            sx={{
              p: 2,
              borderRadius: 3,
              border: "1px solid",
              borderColor: "divider",
              flexGrow: 1,
              display: "flex",
              flexDirection: "column",
              minHeight: 0,
              gap: 1.5,
              overflow: "hidden",
            }}
          >
            <Stack direction="row" alignItems="center" justifyContent="space-between">
              <Typography variant="subtitle1" fontWeight={600}>
                账号列表
              </Typography>
              <Tooltip title="无账号多开">
                <IconButton
                  size="small"
                  data-tauri-drag-region="false"
                  onClick={() => {
                    handleClearGlobalConfig();
                  }}
                >
                  <AddIcon fontSize="small" />
                </IconButton>
              </Tooltip>
            </Stack>
            <Box sx={{ flex: 1, minHeight: 0, overflow: "hidden" }}>
              <AccountList
                accounts={accounts}
                selectedAccountId={selectedAccountId}
                onSelect={setSelectedAccountId}
                hasLoaded={hasLoaded}
                isOfflineOpening={isOfflineOpening}
                terminatingWxid={terminatingWxid}
                onOfflineMulti={handleOfflineMulti}
                onTerminate={handleTerminate}
              />
            </Box>
          </Paper>
          <Paper
            elevation={0}
            sx={{
              p: 2,
              borderRadius: 3,
              border: "1px solid",
              borderColor: "divider",
              bgcolor: (theme) => theme.palette.background.paper,
            }}
          >
            <Stack spacing={1.5}>
              <Typography variant="subtitle2" fontWeight={600}>
                使用说明
              </Typography>
              <Stack spacing={0.75}>
                <Typography variant="body2" color="text.secondary">
                  · 鼠标悬停头像查看账号详情，点击右侧按钮可离线多开或结束进程。
                </Typography>
                <Typography variant="body2" color="text.secondary">
                  · “无账号多开”按钮用于清理全局配置后启动干净实例。
                </Typography>
                <Typography variant="body2" color="text.secondary">
                  · 托盘菜单支持刷新状态、聚焦窗口、离线多开与结束进程等操作。
                </Typography>
              </Stack>
            </Stack>
          </Paper>
        </Stack>
      </Box>
      <Dialog open={isSettingsOpen} onClose={handleCloseSettings} keepMounted fullWidth maxWidth="xs">
        <DialogTitle>偏好设置</DialogTitle>
        <DialogContent dividers>
          <Stack spacing={2}>
            <Box>
              <FormControlLabel
                control={<Switch checked={trayEnabled} onChange={handleTrayToggle} />}
                label="启用托盘图标"
              />
              <Typography variant="body2" color="text.secondary">
                关闭后将移除通知区域图标，仅保留主窗口操作。
              </Typography>
            </Box>
            <Divider />
            <Box>
              <FormControlLabel
                control={<Switch checked={floatingEnabled} onChange={handleFloatingToggle} />}
                label="启用悬浮球"
              />
              <Typography variant="body2" color="text.secondary">
                关闭后隐藏桌面悬浮入口，需要时可再开启。
              </Typography>
            </Box>
          </Stack>
        </DialogContent>
        <DialogActions>
          <Button onClick={handleCloseSettings} variant="contained">
            完成
          </Button>
        </DialogActions>
      </Dialog>
      <Dialog open={closeDialogOpen} onClose={handleCloseDialogCancel} keepMounted fullWidth maxWidth="xs">
        <DialogTitle>退出确认</DialogTitle>
        <DialogContent dividers>
          <Stack spacing={1.5}>
            <Typography variant="body1" fontWeight={600}>
              请选择关闭方式
            </Typography>
            <Typography variant="body2" color="text.secondary">
              如果仅需后台运行，可最小化保持托盘；点击“继续退出”将立即结束程序。
            </Typography>
          </Stack>
        </DialogContent>
        <DialogActions>
          <Button onClick={handleCloseDialogCancel}>取消</Button>
          <Button onClick={handleCloseProceedExit} color="error">
            继续退出
          </Button>
          <Button onClick={handleCloseChooseMinimize} variant="contained">
            {minimizeLabel}
          </Button>
        </DialogActions>
      </Dialog>
      <Snackbar
        open={Boolean(toast)}
        autoHideDuration={4000}
        onClose={handleToastClose}
        anchorOrigin={{ vertical: "bottom", horizontal: "center" }}
      >
        {toast ? (
          <Alert severity={toast.severity} onClose={handleToastClose} sx={{ width: "100%" }}>
            {toast.message}
          </Alert>
        ) : undefined}
      </Snackbar>
    </ThemeProvider>
  );
}

export default App;
