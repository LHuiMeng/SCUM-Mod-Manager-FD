# 在线更新设计

SCUM Mod Desk 有两条**互不相通**的更新通道，共用同一套客户端逻辑，靠编译期注入的地址隔离：

| 通道 | 产品身份 | 清单地址 | 发布方式 |
| --- | --- | --- | --- |
| 公开版 | `SCUM Mod Desk Public` / `com.scummod.manager.public` | `https://github.com/LHuiMeng/SCUM-Mod-Manager-FD/releases/latest/download/latest.json` | 推 `v*` tag，GitHub Actions 自动构建、签名、发 Release |
| 内部版 | `SCUM Mod Desk` / `com.scummod.manager`（无后缀） | `https://scum-mods.huimeng.dpdns.org/update/internal/latest.json` | 本机 `scripts/release-internal.ps1` 出包，`publish_app_update.py` 推 R2 |

内部版之所以不能和公开版共用一个清单：它把 `runtime.toml` 打进安装包，若读到公开地址，NSIS 会按公开版身份装出**第二个**应用，账号配置与 `app-data` 一起丢。

客户端只接受同时满足以下条件的安装包：

- 更新清单通过 HTTPS 获取。
- 清单中的版本高于当前版本（semver）。
- 安装包签名与**该通道**内置公钥匹配。
- 签名中的版本与清单版本一致。

普通 ZIP 覆盖、无签名下载和跳版本回退都不在允许范围内。

## 链路

1. 发布机构建对应 edition，`createUpdaterArtifacts` 产出 NSIS 安装包与 `.sig`。
2. 清单生成器 `scripts/latest-json.mjs` 写入版本、说明、安装包 URL、大小与签名，
   `platforms` 同时写 `windows-x86_64-nsis` 与 `windows-x86_64`（updater 先找前者）。
3. 产物上传：公开版到 GitHub Release，内部版到 R2 的 `update/internal/`。
4. 客户端设置页调用 Rust `check_app_update`。
5. Rust 用通道对应的 endpoint + 公钥检查 semver，只返回真正更新的版本。
6. 用户确认后下载安装包到临时目录，校验签名与签名版本。
7. 校验通过后以 `/S /UPDATE /R` 静默运行安装器；旧进程退出，安装完成后自动重开。

## 清单格式

```json
{
  "version": "3.0.3",
  "notes": "接入自动更新。",
  "pub_date": "2026-12-15T03:00:00Z",
  "platforms": {
    "windows-x86_64-nsis": {
      "signature": "<安装包 .sig 文件内容>",
      "url": "https://github.com/LHuiMeng/SCUM-Mod-Manager-FD/releases/download/v3.0.3/SCUM Mod Desk Public_3.0.3_x64-setup.exe",
      "size": 89456640
    },
    "windows-x86_64": { "...": "同上" }
  }
}
```

`size` 是可选扩展字段，用于在更新弹窗里显示安装包大小。

## 身份与签名

- 内部版**不是**「Server 版」：`tauri.server.conf.json` 的 `productName` / `identifier`
  必须与基础配置一致（`SCUM Mod Desk` / `com.scummod.manager`），只多打包
  `runtime.toml`。文件名带 `Internal_<版本>` 只是命名，不影响安装身份。
- 两条通道使用**不同**的签名密钥：公开密钥进 GitHub Actions，内部私钥只留在本机。
  任一侧泄漏都不能伪造另一侧的更新。
- 私钥、口令、真实地址只在 `secrets/`（除 `README.md`、`example.toml` 外全部被忽略）。
  **`runtime.toml` 会被整份打进内部版安装包**，所以它只能放地址与公钥，
  签名口令只通过 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 环境变量传入。

首次生成签名密钥：

```powershell
npm run tauri -- signer generate -w secrets/update.key --ci            # 公开通道
npm run tauri -- signer generate -w secrets/update-internal.key --ci   # 内部通道
```

把两个公钥分别写进 `secrets/runtime.toml` 的 `[update].public_key` 与
`[update.internal].public_key`。

## 发布公开版

```bash
git tag v3.0.3
git -c credential.helper=manager push desk-v3 main --tags
```

`.github/workflows/release.yml` 会校验 tag 与三处版本号一致，跑完验证后构建
public edition、签名，并把安装包 / `.sig` / `latest.json` / `SHA256SUMS.txt`
上传到公开仓库的 Release。所需仓库设置：

| 类型 | 名称 | 说明 |
| --- | --- | --- |
| Secret | `TAURI_SIGNING_PRIVATE_KEY` | 公开通道私钥内容 |
| Secret | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 私钥口令（没有就不建） |
| Secret | `UPDATE_PUBLIC_KEY` | 公开通道公钥 |
| Secret | `RELEASE_TOKEN` | 对公开仓库有 `Contents: write` 的 PAT |
| Variable | `UPDATE_ENDPOINT` | `.../releases/latest/download/latest.json` |
| Variable | `UPDATE_DOWNLOAD_BASE` | `.../releases/download` |
| Variable | `UPDATE_MANUAL_URL` | `.../releases/latest` |

## 发布内部版

```powershell
powershell -ExecutionPolicy Bypass -File scripts/release-internal.ps1 -Notes "本次更新说明"
python W:/hermes/scum-mods-catalog/publish_app_update.py `
  "release-output/internal/SCUM Mod Desk Internal_<版本>_x64-setup.exe" `
  "release-output/internal/latest-internal.json"
```

第二步只做 PUT 与回读校验，对象键布局：

```
update/internal/latest.json                     ← 清单（no-store）
update/internal/<版本>/<安装包>.exe               ← 不可变安装包
update/internal/<版本>/<安装包>.exe.sig           ← 签名
```

Worker `scum-mods-catalog` 的 `/update/internal/` 路由匿名只读，只接受
GET/HEAD、只允许固定前缀、不做目录列表。

## 客户端行为

- 启动时静默检查一次，有更新才弹窗。
- 设置页「软件更新」可手动检查；通道未配置或检查失败时仍显示「前往下载页」，
  地址由 Rust 按通道注入（`AppInfo.updateManualUrl`），不依赖检查成功。
- 游戏运行中拒绝安装更新（先退游戏），避免静默安装撞上被占用的 `~mods`。
- portable 版没有安装项，收不到自动更新，只能走手动下载。

## 发布检查

- `latest.json` 只通过 HTTPS 提供，未登录也能下载。
- 安装包 URL 使用版本化路径。
- 私钥始终留在 `secrets/`，不进入安装包。
- `npm run secrets:check` 通过；`git check-ignore -v secrets/update.key` 命中。
- 两条通道各做一次真实的「检查 → 下载 → 验签 → 安装 → 重启」验收。
