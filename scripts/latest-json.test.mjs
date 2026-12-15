import { describe, expect, it } from "vitest";
import { buildUpdateManifest } from "./latest-json.mjs";

const base = {
  version: "3.0.3",
  notes: "修复若干问题",
  pubDate: "2026-12-15T03:00:00Z",
  downloadBaseUrl: "https://github.com/LHuiMeng/SCUM-Mod-Manager-FD/releases/download",
  assetPath: "v3.0.3/SCUM.Mod.Desk.Public_3.0.3_x64-setup.exe",
  signature: "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQ==\n",
  size: 94_371_840,
};

describe("buildUpdateManifest", () => {
  it("同时写 windows-x86_64-nsis 与 windows-x86_64 两个键", () => {
    const manifest = buildUpdateManifest(base);
    expect(manifest.version).toBe("3.0.3");
    expect(manifest.platforms["windows-x86_64-nsis"].url).toBe(
      "https://github.com/LHuiMeng/SCUM-Mod-Manager-FD/releases/download/v3.0.3/SCUM.Mod.Desk.Public_3.0.3_x64-setup.exe",
    );
    expect(manifest.platforms["windows-x86_64"]).toEqual(
      manifest.platforms["windows-x86_64-nsis"],
    );
    expect(manifest.platforms["windows-x86_64-nsis"].signature).toBe(
      "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQ==",
    );
    expect(manifest.platforms["windows-x86_64-nsis"].size).toBe(94_371_840);
  });

  it("downloadBaseUrl 末尾带斜杠时不会拼出双斜杠", () => {
    const manifest = buildUpdateManifest({
      ...base,
      downloadBaseUrl: "https://example.test/download/",
    });
    expect(manifest.platforms["windows-x86_64"].url).toBe(
      "https://example.test/download/v3.0.3/SCUM.Mod.Desk.Public_3.0.3_x64-setup.exe",
    );
  });

  it("assetPath 以斜杠开头或含 .. 时抛错", () => {
    expect(() => buildUpdateManifest({ ...base, assetPath: "/v3.0.3/a.exe" })).toThrow(
      /assetPath/,
    );
    expect(() => buildUpdateManifest({ ...base, assetPath: "../a.exe" })).toThrow(/assetPath/);
  });

  it("非 HTTPS 下载基址抛错", () => {
    expect(() =>
      buildUpdateManifest({ ...base, downloadBaseUrl: "http://example.test" }),
    ).toThrow(/HTTPS/);
  });

  it("签名为空时抛错", () => {
    expect(() => buildUpdateManifest({ ...base, signature: "   " })).toThrow(/签名/);
  });

  it("安装包不是 .exe 时抛错", () => {
    expect(() =>
      buildUpdateManifest({ ...base, assetPath: "v3.0.3/setup.zip" }),
    ).toThrow(/\.exe/);
  });

  it("assetPath 含空格时抛错（否则清单 URL 无法解析）", () => {
    expect(() =>
      buildUpdateManifest({ ...base, assetPath: "v3.0.3/SCUM Mod Desk_3.0.3_x64-setup.exe" }),
    ).toThrow(/assetPath/);
  });
});
