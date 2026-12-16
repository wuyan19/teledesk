(function () {
  try {
    var stored = window.localStorage.getItem("teledesk-theme");
    var mode = stored === "light" || stored === "dark" ? stored : "system";
    var resolved =
      mode === "system"
        ? window.matchMedia &&
          window.matchMedia("(prefers-color-scheme: dark)").matches
          ? "dark"
          : "light"
        : mode;
    var root = document.documentElement;
    root.dataset.theme = resolved;
    root.style.colorScheme = resolved;
    // 与 index.css 的 Background Token 保持一致，避免样式加载前闪烁。
    root.style.backgroundColor = resolved === "dark" ? "#17212b" : "#ffffff";
    var themeColor = document.querySelector('meta[name="theme-color"]');
    if (themeColor) {
      themeColor.setAttribute("content", resolved === "dark" ? "#17212b" : "#ffffff");
    }
  } catch (error) {
    // 主题初始化失败时保留 HTML 的默认浅色渲染。
  }
})();
