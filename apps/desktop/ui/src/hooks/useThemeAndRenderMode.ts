import { useCallback, useEffect, useState } from "react";
import type { CoreBridge, RenderMode, ThemeMode } from "../ipc/bridge";

const THEME_STORAGE_KEY = "homies-theme";
const RENDER_MODE_STORAGE_KEY = "homies-render-mode";

function parseTheme(raw: string | null | undefined): ThemeMode | null {
  if (raw === "light" || raw === "dark" || raw === "black") return raw;
  return null;
}

function parseRenderMode(raw: string | null | undefined): RenderMode | null {
  if (raw === "native" || raw === "standard") return raw;
  return null;
}

function readStoredTheme(): ThemeMode {
  const fromDom = parseTheme(document.documentElement.dataset.theme);
  if (fromDom) return fromDom;
  try {
    return parseTheme(window.localStorage.getItem(THEME_STORAGE_KEY)) ?? "dark";
  } catch {
    return "dark";
  }
}

function readStoredRenderMode(): RenderMode | null {
  const fromDom = parseRenderMode(document.documentElement.dataset.renderMode);
  if (fromDom) return fromDom;
  try {
    return parseRenderMode(window.localStorage.getItem(RENDER_MODE_STORAGE_KEY));
  } catch {
    return null;
  }
}

export function useThemeAndRenderMode(bridge: CoreBridge) {
  const [theme, setTheme] = useState<ThemeMode>(() => readStoredTheme());
  const [renderMode, setRenderMode] = useState<RenderMode>(
    () => readStoredRenderMode() ?? "standard",
  );
  const [supportsLiquidGlass, setSupportsLiquidGlass] = useState(false);
  const [glassEnv, setGlassEnv] = useState({ tint_amount: 0.35, reduce_transparency: false });
  const [isMacOs, setIsMacOs] = useState(
    () => document.documentElement.dataset.macosOverlay === "true",
  );

  useEffect(() => {
    let active = true;
    if (!bridge.getPlatformCapabilities) return;

    void bridge
      .getPlatformCapabilities()
      .then((caps) => {
        if (!active) return;
        const mac = caps.os === "macos";
        setIsMacOs(mac);
        setSupportsLiquidGlass(mac && caps.supports_liquid_glass);
        if (mac) {
          document.documentElement.dataset.macosOverlay = "true";
        } else {
          delete document.documentElement.dataset.macosOverlay;
        }
        const stored = readStoredRenderMode();
        if (!stored) {
          setRenderMode(caps.native_mode_default ? "native" : "standard");
        }
      })
      .catch(() => {
        // Non-Tauri or restricted environments remain in standard render mode.
      });

    return () => {
      active = false;
    };
  }, [bridge]);

  useEffect(() => {
    let active = true;
    if (!bridge.getGlassEnvironment) return;

    const refreshGlassEnv = () => {
      void bridge
        .getGlassEnvironment?.()
        .then((env) => {
          if (!active) return;
          setGlassEnv({
            tint_amount: env.tint_amount,
            reduce_transparency: env.reduce_transparency,
          });
          document.documentElement.style.setProperty(
            "--glass-tint-amount",
            String(env.tint_amount),
          );
          document.documentElement.dataset.reduceTransparency = String(env.reduce_transparency);
        })
        .catch(() => {});
    };

    refreshGlassEnv();
    window.addEventListener("focus", refreshGlassEnv);
    return () => {
      active = false;
      window.removeEventListener("focus", refreshGlassEnv);
    };
  }, [bridge]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, theme);
    } catch {
      // Restricted webview storage can ignore persistence.
    }
    void bridge.setWindowAppearance?.(theme).catch(() => {});
  }, [bridge, theme]);

  useEffect(() => {
    document.documentElement.dataset.renderMode = renderMode;
    try {
      window.localStorage.setItem(RENDER_MODE_STORAGE_KEY, renderMode);
    } catch {
      // Restricted webview storage can ignore persistence.
    }
  }, [renderMode]);

  const cycleTheme = useCallback(() => {
    setTheme((prev) =>
      prev === "light" ? "dark" : prev === "dark" ? "black" : "light",
    );
  }, []);

  const toggleRenderMode = useCallback(() => {
    setRenderMode((prev) => (prev === "native" ? "standard" : "native"));
  }, []);

  return {
    theme,
    setTheme,
    cycleTheme,
    renderMode,
    setRenderMode,
    toggleRenderMode,
    supportsLiquidGlass,
    isMacOs,
    glassEnvKey: `${glassEnv.tint_amount.toFixed(2)}:${String(glassEnv.reduce_transparency)}`,
  };
}
