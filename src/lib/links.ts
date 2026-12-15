import { openUrl } from "@tauri-apps/plugin-opener";

/**
 * 打开外部链接：Tauri 壳里交给系统浏览器，浏览器预览里退化为新标签页。
 *
 * 不要用 `window.open` 顶替壳内行为——在 Tauri 里它会把当前 WebView 导航走，
 * 等于把应用界面替换成网页。
 */
export async function openExternalUrl(url: string): Promise<void> {
  const inTauri =
    typeof window !== "undefined" &&
    typeof (window as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== "undefined";
  if (inTauri) {
    await openUrl(url);
    return;
  }
  window.open(url, "_blank", "noopener,noreferrer");
}
