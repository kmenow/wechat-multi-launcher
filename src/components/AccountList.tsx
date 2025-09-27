import {
  Avatar,
  Box,
  Chip,
  IconButton,
  List,
  ListItemAvatar,
  ListItemButton,
  ListItemText,
  Stack,
  Tooltip,
  Typography,
} from "@mui/material";
import PlayArrowIcon from "@mui/icons-material/PlayArrow";
import PowerSettingsNewIcon from "@mui/icons-material/PowerSettingsNew";
import type { Account } from "../types/accounts";

interface AccountListProps {
  accounts: Account[];
  selectedAccountId: string | null;
  onSelect: (accountId: string) => void;
  hasLoaded: boolean;
  isOfflineOpening: boolean;
  terminatingWxid: string | null;
  onOfflineMulti: (account: Account) => void;
  onTerminate: (account: Account) => void;
}

export function AccountList({
  accounts,
  selectedAccountId,
  onSelect,
  hasLoaded,
  isOfflineOpening,
  terminatingWxid,
  onOfflineMulti,
  onTerminate,
}: AccountListProps) {
  return (
    <List
      disablePadding
      dense
      sx={{
        flex: 1,
        overflowY: "auto",
        overflowX: "hidden",
        display: "flex",
        flexDirection: "column",
        gap: 0.75,
        pr: 0.5,
        '&::-webkit-scrollbar': {
          width: 6,
        },
        '&::-webkit-scrollbar-thumb': {
          backgroundColor: "rgba(145, 158, 171, 0.48)",
          borderRadius: 999,
        },
      }}
    >
      {accounts.map((account) => (
        <ListItemButton
          key={account.id}
          selected={account.id === selectedAccountId}
          onClick={() => onSelect(account.id)}
          sx={{
            borderRadius: 2,
            minHeight: 60,
            '&.Mui-selected': {
              bgcolor: "primary.main",
              color: "primary.contrastText",
              '& .MuiTypography-root': { color: "inherit" },
            },
          }}
          data-tauri-drag-region="false"
        >
          <ListItemAvatar>
            <Tooltip
              placement="right-start"
              arrow
              enterDelay={120}
              leaveDelay={220}
              enterNextDelay={120}
              enterTouchDelay={0}
              disableFocusListener
              title={
                <Stack spacing={1.5} sx={{ minWidth: 220 }}>
                  <Stack direction="row" spacing={1.5} alignItems="center">
                    <Avatar src={account.avatarUrl ?? undefined}>
                      {account.nickname.charAt(0).toUpperCase()}
                    </Avatar>
                    <Box>
                      <Typography fontWeight={600}>{account.nickname}</Typography>
                      <Typography variant="body2" color="text.secondary">
                        {account.wxid}
                      </Typography>
                    </Box>
                  </Stack>
                  <Stack spacing={0.5}>
                    <Typography variant="body2">状态：{account.online ? "在线" : "离线"}</Typography>
                    {account.deviceId ? (
                      <Typography variant="body2">设备 ID：{account.deviceId}</Typography>
                    ) : null}
                    {account.devices.length > 0 ? (
                      <Typography variant="body2">关联设备：{account.devices.length}</Typography>
                    ) : null}
                  </Stack>
                </Stack>
              }
              componentsProps={{
                tooltip: {
                  sx: {
                    p: 2,
                    boxShadow: "0 12px 32px rgba(15, 23, 42, 0.18)",
                    bgcolor: (theme) => theme.palette.background.paper,
                    color: (theme) => theme.palette.text.primary,
                    maxWidth: 260,
                  },
                },
              }}
            >
              <Avatar src={account.avatarUrl ?? undefined} sx={{ cursor: "pointer" }}>
                {account.nickname.charAt(0).toUpperCase()}
              </Avatar>
            </Tooltip>
          </ListItemAvatar>
          <ListItemText
            primary={
              <Stack direction="row" spacing={1} alignItems="center">
                <Typography component="span" fontWeight={600} noWrap>
                  {account.nickname}
                </Typography>
                <Chip
                  label={account.online ? "在线" : "离线"}
                  color={account.online ? "success" : "default"}
                  size="small"
                />
              </Stack>
            }
            secondary={account.wxid}
            secondaryTypographyProps={{ noWrap: true }}
          />
          <Stack direction="row" spacing={0.5} alignItems="center">
            {account.online ? (
              <Tooltip title="结束微信进程">
                <span>
                  <IconButton
                    size="small"
                    color="error"
                    data-tauri-drag-region="false"
                    sx={{ WebkitAppRegion: "no-drag" }}
                    disabled={terminatingWxid === account.wxid}
                    onClick={(event) => {
                      event.stopPropagation();
                      onTerminate(account);
                    }}
                  >
                    <PowerSettingsNewIcon fontSize="small" />
                  </IconButton>
                </span>
              </Tooltip>
            ) : (
              <Tooltip title="离线多开">
                <span>
                  <IconButton
                    size="small"
                    data-tauri-drag-region="false"
                    sx={{ WebkitAppRegion: "no-drag" }}
                    disabled={isOfflineOpening}
                    onClick={(event) => {
                      event.stopPropagation();
                      onOfflineMulti(account);
                    }}
                  >
                    <PlayArrowIcon fontSize="small" />
                  </IconButton>
                </span>
              </Tooltip>
            )}
          </Stack>
        </ListItemButton>
      ))}
      {accounts.length === 0 && hasLoaded ? (
        <Box sx={{ p: 2 }}>
          <Typography color="text.secondary">暂无可显示的数据。</Typography>
        </Box>
      ) : null}
    </List>
  );
}

export default AccountList;
