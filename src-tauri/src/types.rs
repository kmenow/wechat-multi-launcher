use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone)]
pub struct WeChatHandleInfo {
    pub process_id: u32,
    pub handle_value: usize,
    pub object_name: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct WeChatHandleSummary {
    pub pid: u32,
    pub handles: Vec<WeChatHandleInfo>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AccountStatus {
    pub wxid: String,
    pub online: bool,
}

#[derive(Serialize)]
pub struct ProfileEntry {
    pub name: String,
    pub path: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct CachedAccountInfo {
    pub wxid: String,
    #[serde(default)]
    pub nickname: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub raw: Option<Value>,
}
