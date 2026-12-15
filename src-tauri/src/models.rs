use serde::{Deserialize, Serialize};

pub const MIN_CLOUD_DOWNLOAD_SEGMENTS: usize = 8;
pub const DEFAULT_CLOUD_DOWNLOAD_SEGMENTS: usize = 16;
pub const MAX_CLOUD_DOWNLOAD_SEGMENTS: usize = 128;

fn default_theme() -> String {
    "light".to_string()
}

fn default_language() -> String {
    "zh-CN".to_string()
}

fn default_auto_merge_conflicts() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchOptions {
    pub log: bool,
    #[serde(alias = "fileOpenLog", alias = "file_open_log")]
    pub file_open_log: bool,
    #[serde(alias = "noBattlEye", alias = "no_battl_eye")]
    pub no_battl_eye: bool,
    pub port: String,
    /// 用户自行追加的启动参数（原样拼到内置参数之后），例如 `-dx12`。
    #[serde(alias = "extra_args")]
    pub extra_args: String,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            log: false,
            // 文件打开日志是 cook 调试开关，默认关闭；有 PAK 模组也不再强制。
            file_open_log: false,
            no_battl_eye: true,
            port: "7042".to_string(),
            extra_args: String::new(),
        }
    }
}

/// 把自由文本拆成独立 argv 项：空白分隔，成对引号内的空白保留（引号本身不传给游戏）。
/// 参数直接作为 argv 交给 `Command::args`，不经过 shell，所以不做转义或黑名单。
pub fn split_extra_args(raw: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    for ch in raw.chars() {
        if ch == '\0' {
            continue;
        }
        match quote {
            Some(active) => {
                if ch == active {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                    in_token = true;
                } else if ch.is_whitespace() {
                    if in_token {
                        tokens.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                } else {
                    current.push(ch);
                    in_token = true;
                }
            }
        }
    }
    if in_token {
        tokens.push(current);
    }
    tokens
}

impl LaunchOptions {
    pub fn build_args(&self, is_server: bool, has_pak_mods: bool) -> Vec<String> {
        let mut args = Vec::new();
        if self.log {
            args.push("-log".to_string());
        }
        // 有 PAK 模组时强制文件打开日志（PAK 挂载顺序依赖）；无 PAK 时只跟随用户设置。
        if self.file_open_log || has_pak_mods {
            args.push("-fileopenlog".to_string());
        }
        // UE4SS 需要关闭 BattlEye；有 PAK 模组时同样强制。
        if self.no_battl_eye || has_pak_mods {
            args.push("-nobattleye".to_string());
        }
        if is_server {
            if let Ok(port) = self.port.parse::<u16>() {
                if port > 0 {
                    args.push(format!("-port={port}"));
                }
            }
        }
        // 自定义参数排在最后：同名参数只保留一份，避免界面开关与手填项重复。
        for arg in split_extra_args(&self.extra_args) {
            if !args
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&arg))
            {
                args.push(arg);
            }
        }
        args
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CloudSettings {
    #[serde(alias = "baseUrls", alias = "base_urls")]
    pub base_urls: Vec<String>,
    #[serde(alias = "activeBaseUrl", alias = "active_base_url")]
    pub active_base_url: String,
    #[serde(alias = "max_download_segments")]
    pub max_download_segments: usize,
}

impl Default for CloudSettings {
    fn default() -> Self {
        Self {
            base_urls: Vec::new(),
            active_base_url: String::new(),
            max_download_segments: DEFAULT_CLOUD_DOWNLOAD_SEGMENTS,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SftpAccount {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(alias = "modsPath", alias = "mods_path")]
    pub mods_path: String,
    #[serde(default)]
    pub ue4ss_path: String,
    #[serde(alias = "hasPassword", alias = "has_password")]
    pub has_password: bool,
}

impl Default for SftpAccount {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "主服务器".to_string(),
            host: String::new(),
            port: 22,
            username: String::new(),
            mods_path: String::new(),
            ue4ss_path: String::new(),
            has_password: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    #[serde(alias = "scumInstallPath", alias = "scum_install_path")]
    pub scum_install_path: String,
    #[serde(alias = "serverInstallPath", alias = "server_install_path")]
    pub server_install_path: String,
    pub theme: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(alias = "launchOptions", alias = "launch_options")]
    pub launch_options: LaunchOptions,
    #[serde(alias = "cloud", alias = "cloud_sources")]
    pub cloud: CloudSettings,
    pub keep_deployed_mods_on_exit: bool,
    /// 用 junction + 硬链接部署：游戏 ~mods 指向启动器部署目录，不复制、退出不删。
    #[serde(default)]
    pub use_deploy_links: bool,
    #[serde(default = "default_auto_merge_conflicts")]
    pub auto_merge_conflicts: bool,
    #[serde(alias = "sftpAccounts", alias = "sftp_accounts")]
    pub sftp_accounts: Vec<SftpAccount>,
    #[serde(
        alias = "activeSftpAccountId",
        alias = "active_sftp_account_id",
        alias = "sftp_active"
    )]
    pub active_sftp_account_id: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            scum_install_path: String::new(),
            server_install_path: String::new(),
            theme: default_theme(),
            language: default_language(),
            launch_options: LaunchOptions::default(),
            cloud: CloudSettings::default(),
            keep_deployed_mods_on_exit: false,
            use_deploy_links: false,
            auto_merge_conflicts: true,
            sftp_accounts: Vec::new(),
            active_sftp_account_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModEntry {
    pub id: String,
    pub name: String,
    pub author: String,
    pub file_name: String,
    pub file_path: String,
    pub file_size: u64,
    pub last_modified: String,
    pub enabled: bool,
    #[serde(rename = "type")]
    pub mod_type: String,
    pub load_order: usize,
    pub tags: Vec<String>,
    pub notes: String,
    pub sha256: String,
    pub origin_source: String,
    pub deployed: bool,
    pub description: String,
    pub conflict_count: usize,
    #[serde(default)]
    pub file_count: usize,
    #[serde(default)]
    pub overridden_file_count: usize,
    #[serde(default)]
    pub overriding_file_count: usize,
    #[serde(default)]
    pub fully_overridden: bool,
    pub update_version: Option<String>,
    pub cover_url: Option<String>,
    #[serde(default)]
    pub duplicate_count: usize,
    #[serde(default)]
    pub duplicate_aliases: Vec<String>,
}

impl Default for ModEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            author: String::new(),
            file_name: String::new(),
            file_path: String::new(),
            file_size: 0,
            last_modified: String::new(),
            enabled: false,
            mod_type: String::new(),
            load_order: 0,
            tags: Vec::new(),
            notes: String::new(),
            sha256: String::new(),
            origin_source: "local".to_string(),
            deployed: false,
            description: String::new(),
            conflict_count: 0,
            file_count: 0,
            overridden_file_count: 0,
            overriding_file_count: 0,
            fully_overridden: false,
            update_version: None,
            cover_url: None,
            duplicate_count: 0,
            duplicate_aliases: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConflictOwner {
    pub id: String,
    pub name: String,
    pub load_order: usize,
    #[serde(rename = "type")]
    pub mod_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConflictGroup {
    pub key: String,
    pub paths: Vec<String>,
    pub owners: Vec<ConflictOwner>,
    pub default_winner_id: String,
    pub winner_id: String,
    pub selected_winner_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameStatus {
    pub running: bool,
    pub mode: Option<String>,
    pub pid: Option<u32>,
    pub started_at: Option<String>,
}

impl Default for GameStatus {
    fn default() -> Self {
        Self {
            running: false,
            mode: None,
            pid: None,
            started_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySnapshot {
    pub mods: Vec<ModEntry>,
    pub conflicts: Vec<ConflictGroup>,
    pub settings: AppSettings,
    pub game_status: GameStatus,
    pub last_deployed_at: Option<String>,
    pub last_scanned_at: Option<String>,
    pub local_mods_path: String,
    pub client_mods_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameModResult {
    pub snapshot: LibrarySnapshot,
    pub previous_id: String,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeLog {
    pub id: u64,
    pub timestamp: String,
    pub level: String,
    pub target: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RemoteMod {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub file_size: u64,
    pub download_url: String,
    pub sha256: String,
    pub tags: Vec<String>,
    pub updated_at: String,
    #[serde(rename = "type")]
    pub mod_type: String,
    pub installed: bool,
    pub cover_url: Option<String>,
}

impl Default for RemoteMod {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            author: String::new(),
            version: String::new(),
            description: String::new(),
            file_size: 0,
            download_url: String::new(),
            sha256: String::new(),
            tags: Vec::new(),
            updated_at: String::new(),
            mod_type: String::new(),
            installed: false,
            cover_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudDownloadProgress {
    pub id: String,
    pub phase: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub segments: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteFile {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
    pub size: u64,
    pub modified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpAccountInput {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub mods_path: String,
    #[serde(default)]
    pub ue4ss_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpConnectionResult {
    pub ok: bool,
    pub message: String,
    pub detected_mods_path: Option<String>,
    #[serde(default)]
    pub detected_ue4ss_path: Option<String>,
    #[serde(default)]
    pub pak_mods: Vec<RemoteFile>,
    #[serde(default)]
    pub ue4ss_mods: Vec<RemoteFile>,
    #[serde(default)]
    pub scanned_directories: usize,
    #[serde(default)]
    pub home_path: Option<String>,
    #[serde(default)]
    pub managed_manifest: Option<SftpManagedManifest>,
    #[serde(default)]
    pub host_key_fingerprint: Option<String>,
    #[serde(default)]
    pub requires_trust: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpOperationResult {
    pub message: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpConflictOwner {
    pub name: String,
    pub path: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpConflictGroup {
    pub resource_path: String,
    pub owners: Vec<SftpConflictOwner>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpConflictReport {
    pub groups: Vec<SftpConflictGroup>,
    pub analyzed_mods: usize,
    pub skipped_mods: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpConflictProgress {
    pub phase: String,
    pub completed_files: usize,
    pub total_files: usize,
    pub completed_bytes: u64,
    pub total_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_file: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SftpManagedSource {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SftpManagedBackup {
    pub name: String,
    pub original_path: String,
    pub backup_path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SftpManagedRename {
    pub name: String,
    pub original_path: String,
    pub deployed_path: String,
    pub has_signature: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SftpManagedManifest {
    pub version: u32,
    pub created_at: String,
    pub merged_path: Option<String>,
    pub merged_name: Option<String>,
    pub sources: Vec<SftpManagedSource>,
    pub backups: Vec<SftpManagedBackup>,
    pub renames: Vec<SftpManagedRename>,
    pub created_paths: Vec<String>,
    pub winners: std::collections::BTreeMap<String, String>,
    /// 融合溯源文件在服务器上的路径（合并包 → 原模组）。恢复布局时不删除。
    #[serde(default)]
    pub provenance_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpPrepareResult {
    pub required: bool,
    pub has_conflicts: bool,
    pub analyzed_mods: usize,
    pub merged_sources: Vec<SftpManagedSource>,
    pub backup_count: usize,
    pub delete_count: usize,
    pub rename_count: usize,
    pub merged_bytes: u64,
    pub provenance_path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpApplyResult {
    pub message: String,
    pub manifest: SftpManagedManifest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadResult {
    pub uploaded: usize,
    pub message: String,
}

/// 服务器上传进度：按文件与字节两个维度上报，前端用它显示“正在上传 X（2/5）”。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpUploadProgress {
    pub file: String,
    pub completed_files: usize,
    pub total_files: usize,
    pub completed_bytes: u64,
    pub total_bytes: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModConfigFile {
    pub name: String,
    pub relative_path: String,
    pub size: u64,
    pub editable: bool,
    pub managed_by_app: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModConfigFileContent {
    pub relative_path: String,
    pub content: String,
    pub size: u64,
    pub modified_at: Option<String>,
    pub editable: bool,
}

/// 面向 UI 的统一「正在做什么」事件。所有长操作都会发一条，前端只订阅这一条流。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpOperationProgress {
    /// analyze | prepare | apply | upload | download | restore
    pub kind: String,
    /// starting | downloading | parsing | uploading | applying | done | error
    pub phase: String,
    pub message: String,
    pub completed: u64,
    pub total: u64,
    /// files | bytes | none
    pub unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_item: Option<String>,
    pub finished: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported: usize,
    pub skipped: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictMergeResult {
    pub required: bool,
    pub cache_hit: bool,
    pub rebuilt: bool,
    pub source_mods: usize,
    pub entries: usize,
    pub bytes: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportConflict {
    pub source_path: String,
    pub file_name: String,
    pub target_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResult {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectPathsResult {
    pub scum_install_path: String,
    pub server_install_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub data_root: String,
    pub secrets_path: String,
    pub platform: String,
    pub edition: String,
    /// 当前通道的手动下载页。断网、通道未配置时也要能给出下载入口。
    pub update_manual_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub configured: bool,
    pub current_version: String,
    pub available: bool,
    pub version: Option<String>,
    pub published_at: Option<String>,
    pub notes: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateProgress {
    pub phase: String,
    pub downloaded: u64,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallUpdateResult {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocaleBundle {
    pub language: String,
    pub messages: std::collections::BTreeMap<String, String>,
    pub source: String,
    pub locale_directory: String,
    pub warnings: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::{split_extra_args, ConflictGroup, ConflictOwner, LaunchOptions};

    #[test]
    fn client_args_include_pak_compatibility_flags() {
        let options = LaunchOptions {
            log: false,
            file_open_log: false,
            no_battl_eye: false,
            port: "7042".to_string(),
            extra_args: String::new(),
        };
        assert_eq!(
            options.build_args(false, true),
            vec!["-fileopenlog", "-nobattleye"]
        );
    }

    #[test]
    fn server_args_only_add_a_valid_port() {
        let options = LaunchOptions {
            log: true,
            file_open_log: false,
            no_battl_eye: false,
            port: "7777".to_string(),
            extra_args: String::new(),
        };
        assert_eq!(options.build_args(true, false), vec!["-log", "-port=7777"]);
    }

    #[test]
    fn empty_extra_args_leave_built_in_arguments_untouched() {
        let options = LaunchOptions::default();
        assert_eq!(
            options.build_args(false, false),
            vec!["-nobattleye"],
            "默认配置必须和加这个字段之前完全一致"
        );
    }

    #[test]
    fn extra_args_are_appended_after_built_in_flags() {
        let options = LaunchOptions {
            extra_args: "-dx12  -novsync".to_string(),
            ..LaunchOptions::default()
        };
        assert_eq!(
            options.build_args(false, true),
            vec!["-fileopenlog", "-nobattleye", "-dx12", "-novsync"]
        );
    }

    #[test]
    fn extra_args_quotes_keep_spaces_and_drop_the_quote_characters() {
        assert_eq!(
            split_extra_args(r#"-UserDir="C:\My Games\SCUM" -dx12"#),
            vec![
                r"-UserDir=C:\My Games\SCUM".to_string(),
                "-dx12".to_string()
            ]
        );
        assert_eq!(
            split_extra_args("  -a\t-b\n"),
            vec!["-a".to_string(), "-b".to_string()]
        );
        // 未闭合的引号按到文本末尾，不丢参数。
        assert_eq!(
            split_extra_args(r#"-name="unfinished"#),
            vec![r"-name=unfinished".to_string()]
        );
    }

    #[test]
    fn duplicate_extra_args_are_folded() {
        let options = LaunchOptions {
            log: true,
            extra_args: "-log -LOG -dx12 -dx12".to_string(),
            ..LaunchOptions::default()
        };
        assert_eq!(
            options.build_args(false, false),
            vec!["-log", "-nobattleye", "-dx12"]
        );
    }

    #[test]
    fn extra_args_serialize_as_camel_case() {
        let options = LaunchOptions {
            extra_args: "-dx12".to_string(),
            ..LaunchOptions::default()
        };
        let value = serde_json::to_value(&options).unwrap();
        assert_eq!(value["extraArgs"], "-dx12");
    }

    #[test]
    fn legacy_config_without_extra_args_still_loads() {
        let raw = r#"{"log":true,"fileOpenLog":true,"noBattlEye":false,"port":"7100"}"#;
        let options: LaunchOptions = serde_json::from_str(raw).unwrap();
        assert_eq!(options.extra_args, "");
        assert!(options
            .build_args(false, false)
            .contains(&"-log".to_string()));
    }

    #[test]
    fn conflict_contract_serializes_camel_case_and_type() {
        let group = ConflictGroup {
            key: "scum/content/shared".to_string(),
            paths: vec!["SCUM/Content/Shared.uasset".to_string()],
            owners: vec![ConflictOwner {
                id: "alpha".to_string(),
                name: "Alpha".to_string(),
                load_order: 0,
                mod_type: "clientPak".to_string(),
            }],
            default_winner_id: "alpha".to_string(),
            winner_id: "alpha".to_string(),
            selected_winner_id: None,
        };

        let value = serde_json::to_value(group).unwrap();

        assert_eq!(value["defaultWinnerId"], "alpha");
        assert_eq!(value["winnerId"], "alpha");
        assert_eq!(value["selectedWinnerId"], serde_json::Value::Null);
        assert_eq!(value["owners"][0]["loadOrder"], 0);
        assert_eq!(value["owners"][0]["type"], "clientPak");
    }
}
