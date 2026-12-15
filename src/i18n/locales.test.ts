import { describe, expect, it } from "vitest";
import zhCN from "./locales/zh-CN.json";
import enUS from "./locales/en-US.json";

const zh = zhCN as Record<string, string>;
const en = enUS as Record<string, string>;

describe("locale parity", () => {
  it("update.* 文案中英文都在", () => {
    const keys = Object.keys(zh).filter((key) => key.startsWith("update."));
    expect(keys.length).toBeGreaterThan(40);
    for (const key of keys) {
      expect(en[key], `缺少英文：${key}`).toBeTruthy();
    }
  });

  it("英文没有多出中文侧缺失的 update.* 键", () => {
    for (const key of Object.keys(en).filter((item) => item.startsWith("update."))) {
      expect(zh[key], `缺少中文：${key}`).toBeTruthy();
    }
  });
});
