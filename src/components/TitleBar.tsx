import { AppBar, Chip, IconButton, Stack, Toolbar, Tooltip, Typography } from "@mui/material";
import RemoveIcon from "@mui/icons-material/Remove";
import CropSquareIcon from "@mui/icons-material/CropSquare";
import CloseIcon from "@mui/icons-material/Close";
import SettingsRoundedIcon from "@mui/icons-material/SettingsRounded";

interface TitleBarProps {
  isRefreshing: boolean;
  hasLoaded: boolean;
  isWindowMaximized: boolean;
  onOpenSettings: () => void;
  onMinimize: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
}

export function TitleBar({
  isRefreshing,
  hasLoaded,
  isWindowMaximized,
  onOpenSettings,
  onMinimize,
  onToggleMaximize,
  onClose,
}: TitleBarProps) {
  return (
    <AppBar
      position="static"
      elevation={0}
      color="transparent"
      data-tauri-drag-region="true"
      sx={{
        bgcolor: (theme) => theme.palette.background.paper,
        color: "text.primary",
        borderBottom: 1,
        borderColor: "divider",
        px: { xs: 1.5, md: 2.5 },
        WebkitAppRegion: "drag",
        userSelect: "none",
      }}
    >
      <Toolbar
        disableGutters
        data-tauri-drag-region="true"
        sx={{
          py: 1.25,
          minHeight: "unset",
          WebkitAppRegion: "drag",
        }}
      >
        <Stack spacing={0.25} data-tauri-drag-region="true" sx={{ pointerEvents: "none" }}>
          <Typography variant="h6" fontWeight={700}>
            多开工具
          </Typography>
          <Typography variant="body2" color="text.secondary">
            管理账号状态与多开任务
          </Typography>
        </Stack>
        <Stack
          direction="row"
          spacing={1.5}
          alignItems="center"
          sx={{ flexGrow: 1, pl: 2, WebkitAppRegion: "drag" }}
          data-tauri-drag-region="true"
        >
          {isRefreshing && hasLoaded ? (
            <Chip
              data-tauri-drag-region="false"
              label="刷新中"
              size="small"
              color="primary"
              variant="outlined"
              sx={{ WebkitAppRegion: "no-drag" }}
            />
          ) : null}
        </Stack>
        <Stack
          direction="row"
          spacing={0.75}
          alignItems="center"
          data-tauri-drag-region="false"
          sx={{ WebkitAppRegion: "no-drag" }}
        >
          <Tooltip title="设置">
            <IconButton
              size="small"
              onClick={onOpenSettings}
              data-tauri-drag-region="false"
              sx={{
                WebkitAppRegion: "no-drag",
                bgcolor: (theme) => theme.palette.primary.main,
                color: (theme) => theme.palette.primary.contrastText,
                "&:hover": {
                  bgcolor: (theme) => theme.palette.primary.dark,
                },
              }}
            >
              <SettingsRoundedIcon fontSize="inherit" />
            </IconButton>
          </Tooltip>
          <Tooltip title="最小化">
            <IconButton
              size="small"
              onClick={onMinimize}
              data-tauri-drag-region="false"
              sx={{ WebkitAppRegion: "no-drag" }}
            >
              <RemoveIcon fontSize="small" />
            </IconButton>
          </Tooltip>
          <Tooltip title={isWindowMaximized ? "还原" : "最大化"}>
            <IconButton
              size="small"
              onClick={onToggleMaximize}
              data-tauri-drag-region="false"
              sx={{ WebkitAppRegion: "no-drag" }}
            >
              <CropSquareIcon
                fontSize="inherit"
                sx={{ transform: isWindowMaximized ? "scale(0.9)" : "none" }}
              />
            </IconButton>
          </Tooltip>
          <Tooltip title="关闭">
            <IconButton
              size="small"
              color="error"
              onClick={onClose}
              data-tauri-drag-region="false"
              sx={{ WebkitAppRegion: "no-drag" }}
            >
              <CloseIcon fontSize="inherit" />
            </IconButton>
          </Tooltip>
        </Stack>
      </Toolbar>
    </AppBar>
  );
}

export default TitleBar;
