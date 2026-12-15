param(
  [string]$Notes = "内部版更新",
  [switch]$SkipVerification
)

# 内部版发布：沿用真实身份 SCUM Mod Desk / com.scummod.manager + 包内 runtime.toml。
# 更新通道只走编译期注入（内部版不读 runtime.toml 的 [update]），
# 因此 endpoint / 公钥 / 下载页都必须在这里注入。
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Split-Path -Parent $PSScriptRoot)).Path.TrimEnd("\")
Set-Location $root

$runtimePath = Join-Path $root "secrets\runtime.toml"
if (-not (Test-Path -LiteralPath $runtimePath)) {
  throw "缺少 secrets/runtime.toml"
}
git check-ignore --quiet -- "secrets/runtime.toml"
if ($LASTEXITCODE -ne 0) { throw "secrets/runtime.toml 未被 Git 忽略" }

function Read-TomlString([string]$section, [string]$key) {
  $text = [IO.File]::ReadAllText($runtimePath)
  $block = [regex]::Match($text, "(?ms)^\[$([regex]::Escape($section))\]\s*(.*?)(?=^\[|\z)")
  if (-not $block.Success) { return "" }
  $value = [regex]::Match($block.Groups[1].Value, "(?m)^\s*$([regex]::Escape($key))\s*=\s*`"((?:\\.|[^`"])*)`"")
  if (-not $value.Success) { return "" }
  return [regex]::Unescape($value.Groups[1].Value)
}

$endpoint = Read-TomlString "update.internal" "endpoint"
$publicKey = Read-TomlString "update.internal" "public_key"
$downloadBase = Read-TomlString "update.internal" "download_base_url"
$manualUrl = Read-TomlString "update.internal" "manual_url"

if (-not $endpoint.StartsWith("https://")) { throw "[update.internal].endpoint 必须是 HTTPS" }
if (-not $downloadBase.StartsWith("https://")) { throw "[update.internal].download_base_url 必须是 HTTPS" }
if ([string]::IsNullOrWhiteSpace($publicKey)) { throw "[update.internal].public_key 为空" }

# 内部版用独立的签名密钥：公开通道的私钥要放进 GitHub Actions，
# 两者分开后 CI 侧泄漏也伪造不了内部版更新。
$keyFile = Join-Path $root "secrets\update-internal.key"
if (-not (Test-Path -LiteralPath $keyFile)) { throw "找不到内部版签名私钥：$keyFile" }
git check-ignore --quiet -- $keyFile
if ($LASTEXITCODE -ne 0) { throw "签名私钥未被 Git 忽略" }

$env:SCUM_EDITION = "server"
$env:SCUM_UPDATE_ENDPOINT = $endpoint
$env:SCUM_UPDATE_PUBLIC_KEY = $publicKey
$env:SCUM_UPDATE_MANUAL_URL = $manualUrl
# 私钥密码只从外部环境变量读，绝不从 runtime.toml 读（那文件会被打进安装包）。
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
# build/bundle 允许这里给文件路径或密钥内容（`npm run tauri signer generate --help` 原文）。
$env:TAURI_SIGNING_PRIVATE_KEY = $keyFile

try {
  # bundler 会用配置里的 pubkey 校验刚生成的 .sig：内部版必须注入自己的公钥，
  # 否则拿公开通道的公钥去验内部签名，构建直接失败。
  # 用临时文件而不是改仓库里的 tauri.conf.json，避免把通道写死。
  $overlay = Join-Path ([IO.Path]::GetTempPath()) ("scum-updater-" + [guid]::NewGuid().ToString("N") + ".json")
  $overlayJson = @{ plugins = @{ updater = @{ pubkey = $publicKey } } } | ConvertTo-Json -Depth 5
  [IO.File]::WriteAllText($overlay, $overlayJson, [Text.UTF8Encoding]::new($false))

  if (-not $SkipVerification) {
    npm run typecheck; if ($LASTEXITCODE -ne 0) { throw "typecheck 失败" }
    npm run test;      if ($LASTEXITCODE -ne 0) { throw "前端测试失败" }
    npm run build;     if ($LASTEXITCODE -ne 0) { throw "前端构建失败" }
    cargo test --manifest-path src-tauri/Cargo.toml; if ($LASTEXITCODE -ne 0) { throw "Rust 测试失败" }
  }

  npm run tauri build -- --config src-tauri/tauri.server.conf.json --config src-tauri/tauri.release.conf.json --config $overlay
  if ($LASTEXITCODE -ne 0) { throw "Tauri 内部版构建失败" }

  $package = Get-Content (Join-Path $root "package.json") -Raw | ConvertFrom-Json
  $version = [string]$package.version
  $bundleDir = Join-Path $root "src-tauri\target\release\bundle\nsis"
  $built = Get-ChildItem -LiteralPath $bundleDir -Filter "*_${version}_x64-setup.exe" -File |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
  if (-not $built) { throw "未找到 $version 的内部版安装包" }
  if (-not (Test-Path "$($built.FullName).sig")) { throw "未生成 .sig（检查 createUpdaterArtifacts 与签名密钥）" }

  $outputDir = Join-Path $root "release-output\internal"
  New-Item -ItemType Directory -Force -Path $outputDir | Out-Null
  $name = "SCUM-Mod-Desk-Internal_${version}_x64-setup.exe"
  $target = Join-Path $outputDir $name
  Copy-Item -LiteralPath $built.FullName -Destination $target -Force
  Copy-Item -LiteralPath "$($built.FullName).sig" -Destination "$target.sig" -Force
  Set-Content -Encoding utf8 -LiteralPath (Join-Path $outputDir "notes.md") -Value $Notes

  node scripts/latest-json.mjs `
    --version $version `
    --download-base $downloadBase `
    --asset-path "$version/$name" `
    --notes-file (Join-Path $outputDir "notes.md") `
    --installer $target `
    --out (Join-Path $outputDir "latest-internal.json")
  if ($LASTEXITCODE -ne 0) { throw "latest.json 生成失败" }

  Write-Host ""
  Write-Host "内部版产物已就绪：$outputDir"
  Write-Host "  安装包： $name"
  Write-Host "  清单：   latest-internal.json"
  Write-Host "发布到 R2："
  Write-Host "  python W:/hermes/scum-mods-catalog/publish_app_update.py `"$target`" `"$(Join-Path $outputDir 'latest-internal.json')`""
} finally {
  Remove-Item Env:SCUM_EDITION, Env:SCUM_UPDATE_ENDPOINT, Env:SCUM_UPDATE_PUBLIC_KEY,
    Env:SCUM_UPDATE_MANUAL_URL, Env:TAURI_SIGNING_PRIVATE_KEY -ErrorAction SilentlyContinue
}
