use crate::models::{AppUpdateInfo, AppUpdateProgress, InstallUpdateResult};
use crate::state::AppState;
use chrono::{DateTime, SecondsFormat, Utc};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;
use url::Url;

const PROGRESS_EVENT: &str = "app-update-progress";

#[derive(Debug, Clone)]
pub struct UpdateConfig {
    pub endpoint: String,
    pub public_key: String,
}

pub fn resolve_config(state: &AppState) -> Option<UpdateConfig> {
    let compiled = (
        option_env!("SCUM_UPDATE_ENDPOINT"),
        option_env!("SCUM_UPDATE_PUBLIC_KEY"),
    );
    let runtime = (
        state.secrets.update_endpoint.as_str(),
        state.secrets.update_public_key.as_str(),
    );
    let (endpoint, public_key) = channel_values(crate::edition::current(), compiled, runtime)?;
    Some(UpdateConfig { endpoint, public_key })
}

/// 手动下载页。公开版有内置默认地址（GitHub Release 列表），内部版必须编译期注入。
///
/// 这条信息不依赖「检查更新」是否成功：设置页在断网、通道未配置时也要能给出下载入口。
pub fn manual_download_url(edition: crate::edition::Edition) -> Option<String> {
    let compiled = option_env!("SCUM_UPDATE_MANUAL_URL")
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match edition {
        crate::edition::Edition::Public => Some(
            compiled
                .unwrap_or("https://github.com/LHuiMeng/SCUM-Mod-Manager-FD/releases/latest")
                .to_string(),
        ),
        crate::edition::Edition::Server => compiled.map(str::to_string),
    }
}

/// 公开版：编译期注入优先，运行时配置兜底（本地冒烟用）。
/// 内部版：只认编译期注入。它的安装包里带着 runtime.toml，若据此读 `[update]`，
/// 一份写成公开地址的配置就会把内部版用户「升级」成另一个产品。
fn channel_values(
    edition: crate::edition::Edition,
    compiled: (Option<&'static str>, Option<&'static str>),
    runtime: (&str, &str),
) -> Option<(String, String)> {
    let (endpoint, public_key) = match edition {
        crate::edition::Edition::Public => (
            compiled_or_runtime(compiled.0, runtime.0),
            compiled_or_runtime(compiled.1, runtime.1),
        ),
        crate::edition::Edition::Server => (
            compiled.0.unwrap_or_default(),
            compiled.1.unwrap_or_default(),
        ),
    };
    let endpoint = endpoint.trim();
    let public_key = public_key.trim();
    if endpoint.is_empty() || public_key.is_empty() {
        return None;
    }
    Some((endpoint.to_string(), public_key.to_string()))
}

fn compiled_or_runtime<'a>(compiled: Option<&'static str>, runtime: &'a str) -> &'a str {
    compiled
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(runtime)
}

pub async fn check(app: &AppHandle, config: Option<UpdateConfig>) -> Result<AppUpdateInfo, String> {
    let current_version = app.package_info().version.to_string();
    let Some(config) = config else {
        return Ok(AppUpdateInfo {
            configured: false,
            current_version,
            available: false,
            version: None,
            published_at: None,
            notes: None,
            size: None,
        });
    };

    let endpoint = parse_endpoint(&config.endpoint)?;
    let updater = app
        .updater_builder()
        .pubkey(config.public_key)
        .endpoints(vec![endpoint])
        .map_err(error_text)?
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(error_text)?;
    let update = updater.check().await.map_err(error_text)?;

    let Some(update) = update else {
        return Ok(AppUpdateInfo {
            configured: true,
            current_version,
            available: false,
            version: None,
            published_at: None,
            notes: None,
            size: None,
        });
    };
    ensure_https_installer(&update.download_url)?;

    Ok(AppUpdateInfo {
        configured: true,
        current_version,
        available: true,
        version: Some(update.version.clone()),
        published_at: update
            .date
            .and_then(|date| rfc3339_from_unix(date.unix_timestamp())),
        notes: update.body.clone(),
        size: manifest_size(&update.raw_json, &update.target),
    })
}

pub async fn install(
    app: &AppHandle,
    config: Option<UpdateConfig>,
) -> Result<InstallUpdateResult, String> {
    let config = config.ok_or_else(|| "更新通道尚未配置".to_string())?;
    let endpoint = parse_endpoint(&config.endpoint)?;
    let updater = app
        .updater_builder()
        .pubkey(config.public_key)
        .endpoints(vec![endpoint])
        .map_err(error_text)?
        .timeout(Duration::from_secs(60 * 10))
        .build()
        .map_err(error_text)?;
    let update = updater
        .check()
        .await
        .map_err(error_text)?
        .ok_or_else(|| "当前已是最新版本".to_string())?;
    ensure_https_installer(&update.download_url)?;

    let downloaded = Arc::new(Mutex::new(0_u64));
    let chunk_handle = app.clone();
    let finish_handle = app.clone();
    let finish_downloaded = downloaded.clone();
    update
        .download_and_install(
            move |chunk_len, total| {
                let mut downloaded = downloaded.lock().unwrap();
                *downloaded += chunk_len as u64;
                let next = *downloaded;
                let _ = chunk_handle.emit(
                    PROGRESS_EVENT,
                    AppUpdateProgress {
                        phase: "downloading".to_string(),
                        downloaded: next,
                        total,
                    },
                );
            },
            move || {
                let _ = finish_handle.emit(
                    PROGRESS_EVENT,
                    AppUpdateProgress {
                        phase: "verifying".to_string(),
                        downloaded: *finish_downloaded.lock().unwrap(),
                        total: None,
                    },
                );
            },
        )
        .await
        .map_err(error_text)?;

    Ok(InstallUpdateResult {
        message: "安装器已启动，应用即将退出并自动重启".to_string(),
    })
}

fn parse_endpoint(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|error| format!("更新地址无效：{error}"))?;
    if url.scheme() != "https" {
        return Err("更新地址必须使用 HTTPS".to_string());
    }
    Ok(url)
}

fn ensure_https_installer(url: &Url) -> Result<(), String> {
    if url.scheme() != "https" {
        return Err("安装包下载地址必须使用 HTTPS".to_string());
    }
    Ok(())
}

fn manifest_size(raw_json: &serde_json::Value, target: &str) -> Option<u64> {
    let platforms = raw_json.get("platforms")?.as_object()?;
    let portable_target = target.strip_suffix("-nsis").unwrap_or(target);
    let candidates = [
        target,
        portable_target,
        "windows-x86_64-nsis",
        "windows-x86_64",
        "windows",
    ];

    candidates
        .into_iter()
        .find_map(|key| platforms.get(key))
        .or_else(|| platforms.values().find(|entry| entry.get("size").is_some()))
        .and_then(|entry| entry.get("size"))
        .and_then(serde_json::Value::as_u64)
}

fn rfc3339_from_unix(timestamp: i64) -> Option<String> {
    DateTime::<Utc>::from_timestamp(timestamp, 0)
        .map(|date| date.to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn error_text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::{
        channel_values, compiled_or_runtime, ensure_https_installer, manifest_size,
        parse_endpoint, rfc3339_from_unix,
    };
    use crate::edition::Edition;
    use serde_json::json;

    #[test]
    fn public_edition_prefers_compiled_values_and_falls_back_to_runtime() {
        let compiled = (Some("https://ci.example/latest.json"), Some("RWCI"));
        let runtime = ("https://local.example/latest.json", "RWLOCAL");
        assert_eq!(
            channel_values(Edition::Public, compiled, runtime),
            Some((
                "https://ci.example/latest.json".to_string(),
                "RWCI".to_string()
            ))
        );
        assert_eq!(
            channel_values(Edition::Public, (None, None), runtime),
            Some((
                "https://local.example/latest.json".to_string(),
                "RWLOCAL".to_string()
            ))
        );
    }

    #[test]
    fn internal_edition_never_reads_runtime_update_config() {
        // 内部版把 runtime.toml 打进安装包：绝不能据此连到公开通道
        let runtime = ("https://github.com/public/latest.json", "RWPUBLIC");
        assert_eq!(channel_values(Edition::Server, (None, None), runtime), None);
        assert_eq!(
            channel_values(
                Edition::Server,
                (Some("https://intranet.example/latest.json"), Some("RWINT")),
                runtime
            ),
            Some((
                "https://intranet.example/latest.json".to_string(),
                "RWINT".to_string()
            ))
        );
    }

    #[test]
    fn empty_endpoint_or_key_disables_the_channel() {
        assert_eq!(
            channel_values(Edition::Public, (Some("  "), Some("RWKEY")), ("", "")),
            None
        );
        assert_eq!(
            channel_values(Edition::Public, (Some("https://x.example/l"), None), ("", "")),
            None
        );
    }

    #[test]
    fn release_configuration_takes_precedence_over_runtime_values() {
        assert_eq!(
            compiled_or_runtime(
                Some(" https://release.example/latest.json "),
                "https://local"
            ),
            "https://release.example/latest.json"
        );
        assert_eq!(
            compiled_or_runtime(Some(""), "https://local/latest.json"),
            "https://local/latest.json"
        );
    }

    #[test]
    fn reads_optional_size_from_static_manifest() {
        let manifest = json!({
            "platforms": {
                "windows-x86_64-nsis": { "size": 1234 },
                "windows-x86_64": { "size": 5678 }
            }
        });
        assert_eq!(manifest_size(&manifest, "windows-x86_64-nsis"), Some(1234));
        assert_eq!(manifest_size(&manifest, "windows-x86_64"), Some(5678));
        assert_eq!(manifest_size(&manifest, "windows"), Some(1234));
    }

    #[test]
    fn falls_back_to_the_first_platform_size() {
        let manifest = json!({
            "platforms": {
                "custom-installer": { "size": 4321 }
            }
        });
        assert_eq!(manifest_size(&manifest, "windows"), Some(4321));
    }

    #[test]
    fn formats_publish_time_as_rfc3339() {
        assert_eq!(
            rfc3339_from_unix(1_793_016_000),
            Some("2026-10-26T12:00:00Z".to_string())
        );
    }

    #[test]
    fn rejects_non_https_update_endpoints_and_installers() {
        assert!(parse_endpoint("http://updates.example.test/latest.json").is_err());
        assert!(parse_endpoint("https://updates.example.test/latest.json").is_ok());
        assert!(ensure_https_installer(
            &url::Url::parse("http://downloads.example.test/setup.exe").unwrap()
        )
        .is_err());
        assert!(ensure_https_installer(
            &url::Url::parse("https://downloads.example.test/setup.exe").unwrap()
        )
        .is_ok());
    }
}
