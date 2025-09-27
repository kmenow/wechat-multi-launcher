declare module "@tauri-apps/plugin-window-state" {
  export enum StateFlags {
    POSITION = 1,
  }

  export function restoreStateCurrent(flags: StateFlags): Promise<void>;
  export function saveWindowState(flags: StateFlags): Promise<void>;
}
