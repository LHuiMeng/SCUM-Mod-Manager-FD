import { readFileSync, statSync, writeFileSync } from "node:fs";

const PLATFORM_KEYS = ["windows-x86_64-nsis", "windows-x86_64"];

export function buildUpdateManifest({
  version,
  notes = "",
  pubDate,
  downloadBaseUrl,
  assetPath,
  signature,
  size,
}) {
  if (!/^\d+\.\d+\.\d+$/.test(String(version))) {
    throw new Error(`版本号必须是 x.y.z：${version}`);
  }
  if (!String(downloadBaseUrl).startsWith("https://")) {
    throw new Error("downloadBaseUrl 必须是 HTTPS");
  }
  if (!assetPath || assetPath.startsWith("/") || assetPath.includes("..")) {
    throw new Error(`assetPath 不合法：${assetPath}`);
  }
  // 空格等字符会让 URL 解析失败（Tauri 更新器用 Url::parse），提前拦住。
  if (!/^[A-Za-z0-9._/-]+$/.test(assetPath)) {
    throw new Error(`assetPath 只能包含字母、数字、点、下划线、斜杠：${assetPath}`);
  }
  if (!String(assetPath).endsWith(".exe")) {
    throw new Error(`assetPath 必须以 .exe 结尾：${assetPath}`);
  }
  const trimmed = String(signature ?? "").trim();
  if (!trimmed) {
    throw new Error("缺少 updater 签名内容");
  }
  if (!Number.isInteger(size) || size <= 0) {
    throw new Error(`安装包大小无效：${size}`);
  }

  const url = `${downloadBaseUrl.replace(/\/+$/, "")}/${assetPath}`;
  const platform = { signature: trimmed, url, size };
  return {
    version,
    notes,
    pub_date: pubDate,
    platforms: Object.fromEntries(PLATFORM_KEYS.map((key) => [key, { ...platform }])),
  };
}

function parseArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const key = argv[i];
    if (!key.startsWith("--")) continue;
    args[key.slice(2)] = argv[i + 1];
    i += 1;
  }
  return args;
}

if (process.argv[1] && process.argv[1].endsWith("latest-json.mjs")) {
  const args = parseArgs(process.argv.slice(2));
  for (const required of ["version", "download-base", "asset-path", "installer", "out"]) {
    if (!args[required]) throw new Error(`缺少参数 --${required}`);
  }
  const installer = args.installer;
  const manifest = buildUpdateManifest({
    version: args.version,
    assetPath: args["asset-path"],
    notes: args["notes-file"] ? readFileSync(args["notes-file"], "utf8").trim() : "",
    pubDate: new Date().toISOString().replace(/\.\d{3}Z$/, "Z"),
    downloadBaseUrl: args["download-base"],
    signature: readFileSync(`${installer}.sig`, "utf8"),
    size: statSync(installer).size,
  });
  writeFileSync(args.out, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  process.stdout.write(`latest.json -> ${args.out}\n`);
}
