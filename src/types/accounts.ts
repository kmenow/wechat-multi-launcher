export interface DeviceInfo {
  wxid: string;
  name: string;
}

export interface BaseAccount {
  id: string;
  nickname: string;
  wxid: string;
  avatarUrl?: string;
  deviceId?: string;
  devices: DeviceInfo[];
  raw: Record<string, unknown>;
}

export interface Account extends BaseAccount {
  online: boolean;
}

export interface AccountStatus {
  wxid: string;
  online: boolean;
}

export interface CachedAccountResponse {
  wxid: string;
  nickname?: string;
  avatar_url?: string;
  raw?: Record<string, unknown> | null;
}
