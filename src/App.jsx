import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

import ukTranslations from "./locales/uk.json";
import enTranslations from "./locales/en.json";

const interfaceTranslations = {
  en: enTranslations,
  uk: ukTranslations,
};

const UI_LANGUAGES_LIST = Object.keys(interfaceTranslations);

export default function App() {
  const [config, setConfig] = useState({
    api_key: "",
    language: "auto",
    ui_language: "en",
  });
  const [status, setStatus] = useState("");
  const [isSaving, setIsSaving] = useState(false);
  const [showApiKey, setShowApiKey] = useState(false);

  const t =
    interfaceTranslations[config.ui_language] || interfaceTranslations.en;

  useEffect(() => {
    invoke("load_config")
      .then((res) => {
        if (res) {
          setConfig({
            api_key: res.api_key || "",
            language: res.language || "auto",
            ui_language: res.ui_language || "uk",
          });
        }
      })
      .catch((err) =>
        console.error(
          "Failed to load application configuration via Tauri IPC:",
          err,
        ),
      );

    const style = document.createElement("style");
    style.innerHTML = `
      ::-webkit-scrollbar { display: none !important; width: 0 !important; height: 0 !important; }
      * { -ms-overflow-style: none !important; scrollbar-width: none !important; }
      body, html { margin: 0; padding: 0; overflow: hidden !important; height: 100vh; width: 100vw; }
    `;
    document.head.appendChild(style);
  }, []);

  const handleHeaderMouseDown = async (e) => {
    if (
      e.target.tagName !== "BUTTON" &&
      e.target.tagName !== "SELECT" &&
      e.target.tagName !== "INPUT" &&
      e.target.tagName !== "svg" &&
      e.target.tagName !== "path"
    ) {
      try {
        await invoke("drag_window");
      } catch (err) {
        console.error(
          "Native window dragging invocation failed via Rust command:",
          err,
        );
      }
    }
  };

  const closeSettings = async () => {
    try {
      await invoke("close_window");
    } catch (err) {
      console.error(
        "Failed to hide settings window execution via Rust command:",
        err,
      );
    }
  };

  const save = async () => {
    setIsSaving(true);
    setStatus("");
    try {
      await invoke("save_config", { config });
      setStatus(t.statusSaved);

      setTimeout(() => {
        setStatus("");
      }, 2000);
    } catch (err) {
      setStatus(t.statusError);
    } finally {
      setIsSaving(false);
    }
  };

  const EyeIcon = ({ visible }) => (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width="20"
      height="20"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {visible ? (
        <>
          <path d="M9.88 9.88a3 3 0 1 0 4.24 4.24" />
          <path d="M10.73 5.08A10.43 10.43 0 0 1 12 5c7 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68" />
          <path d="M6.61 6.61A13.52 13.52 0 0 0 2 12s3 7 10 7a9.74 9.74 0 0 0 5.39-1.61" />
          <line x1="2" y1="2" x2="22" y2="22" />
        </>
      ) : (
        <>
          <path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z" />
          <circle cx="12" cy="12" r="3" />
        </>
      )}
    </svg>
  );

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100vh",
        width: "100vw",
        fontFamily:
          'system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif',
        backgroundColor: "#1e1e1e",
        color: "#e3e3e3",
        borderRadius: "12px",
        border: "1px solid #323232",
        boxSizing: "border-box",
        overflow: "hidden",
        userSelect: "none",
      }}
    >
      <div
        onMouseDown={handleHeaderMouseDown}
        style={{
          display: "flex",
          justify: "flex-start",
          alignItems: "center",
          padding: "18px 24px",
          borderBottom: "1px solid #2d2d2d",
          background: "#1a1a1a",
          cursor: "grab",
        }}
      >
        <span
          style={{
            fontSize: "15px",
            fontWeight: "600",
            color: "#fff",
            pointerEvents: "none",
          }}
        >
          {t.title}
        </span>
      </div>

      <div
        style={{
          padding: "24px",
          flex: 1,
          overflow: "hidden",
          display: "flex",
          flexDirection: "column",
          gap: "24px",
          boxSizing: "border-box",
        }}
      >
        <div>
          <label
            style={{
              display: "block",
              fontSize: "13px",
              marginBottom: "8px",
              color: "#9c9c9c",
              fontWeight: "500",
            }}
          >
            {t.apiKeyLabel}
          </label>
          <div
            style={{
              position: "relative",
              display: "flex",
              alignItems: "center",
            }}
          >
            <input
              type={showApiKey ? "text" : "password"}
              value={config.api_key}
              onChange={(e) =>
                setConfig({ ...config, api_key: e.target.value })
              }
              placeholder={t.apiKeyPlaceholder}
              style={{
                width: "100%",
                padding: "10px 42px 10px 12px",
                borderRadius: "8px",
                border: "1px solid #3a3a3a",
                background: "#2d2d2d",
                color: "#fff",
                outline: "none",
                fontSize: "14px",
                boxSizing: "border-box",
              }}
            />
            <button
              type="button"
              onClick={() => setShowApiKey(!showApiKey)}
              style={{
                position: "absolute",
                right: "12px",
                background: "transparent",
                border: "none",
                color: "#9c9c9c",
                cursor: "pointer",
              }}
            >
              <EyeIcon visible={showApiKey} />
            </button>
          </div>
        </div>

        <div>
          <label
            style={{
              display: "block",
              fontSize: "13px",
              marginBottom: "8px",
              color: "#9c9c9c",
              fontWeight: "500",
            }}
          >
            {t.uiLangLabel}
          </label>
          <div style={{ position: "relative" }}>
            <select
              value={config.ui_language}
              onChange={(e) =>
                setConfig({ ...config, ui_language: e.target.value })
              }
              style={{
                width: "100%",
                padding: "10px 12px",
                borderRadius: "8px",
                border: "1px solid #3a3a3a",
                background: "#121214",
                color: "#fff",
                outline: "none",
                fontSize: "14px",
                boxSizing: "border-box",
                cursor: "pointer",
                appearance: "none",
                WebkitAppearance: "none",
              }}
            >
              {UI_LANGUAGES_LIST.map((code) => (
                <option key={code} value={code}>
                  {t[`lang_${code}`]}
                </option>
              ))}
            </select>
            <span
              style={{
                position: "absolute",
                right: "14px",
                top: "50%",
                transform: "translateY(-50%)",
                color: "#9c9c9c",
                pointerEvents: "none",
                fontSize: "10px",
              }}
            >
              {t.selectArrow}
            </span>
          </div>
        </div>

        <div>
          <label
            style={{
              display: "block",
              fontSize: "13px",
              marginBottom: "8px",
              color: "#9c9c9c",
              fontWeight: "500",
            }}
          >
            {t.dictLangLabel}
          </label>
          <div style={{ position: "relative" }}>
            <select
              value={config.language}
              onChange={(e) =>
                setConfig({ ...config, language: e.target.value })
              }
              style={{
                width: "100%",
                padding: "10px 12px",
                borderRadius: "8px",
                border: "1px solid #3a3a3a",
                background: "#121214",
                color: "#fff",
                outline: "none",
                fontSize: "14px",
                boxSizing: "border-box",
                cursor: "pointer",
                appearance: "none",
                WebkitAppearance: "none",
              }}
            >
              {t.dictation_languages &&
                Object.entries(t.dictation_languages).map(([code, name]) => (
                  <option key={code} value={code}>
                    {name}
                  </option>
                ))}
            </select>
            <span
              style={{
                position: "absolute",
                right: "14px",
                top: "50%",
                transform: "translateY(-50%)",
                color: "#9c9c9c",
                pointerEvents: "none",
                fontSize: "10px",
              }}
            >
              {t.selectArrow}
            </span>
          </div>
        </div>

        <div
          style={{
            padding: "16px",
            background: "#252525",
            borderRadius: "8px",
            border: "1px solid #323232",
            fontSize: "13px",
            lineHeight: "1.5",
            boxSizing: "border-box",
          }}
        >
          <div
            style={{ color: "#ffffff", marginBottom: "6px", fontWeight: "500" }}
          >
            {t.hintTitle}
          </div>
          <code
            style={{
              background: "#141414",
              padding: "4px 8px",
              borderRadius: "4px",
              color: "#4ade80",
              fontFamily: "monospace",
              display: "inline-block",
              marginBottom: "6px",
            }}
          >
            touch /tmp/voice_trigger
          </code>
          <div style={{ color: "#9c9c9c" }}>{t.hintDesc}</div>
        </div>
      </div>

      <div
        style={{
          padding: "16px 24px",
          borderTop: "1px solid #2d2d2d",
          background: "#1a1a1a",
          display: "flex",
          justify: "flex-start",
          gap: "15px",
          alignItems: "center",
          boxSizing: "border-box",
        }}
      >
        <button
          onClick={closeSettings}
          style={{
            padding: "10px 18px",
            background: "#2d2d2d",
            color: "#e3e3e3",
            border: "1px solid #3a3a3a",
            borderRadius: "8px",
            cursor: "pointer",
            fontSize: "13px",
            fontWeight: "500",
            transition: "background 0.2s",
          }}
          onMouseOver={(e) => (e.target.style.background = "#3a3a3a")}
          onMouseOut={(e) => (e.target.style.background = "#2d2d2d")}
        >
          {t.btnExit}
        </button>

        <div style={{ display: "flex", alignItems: "center", gap: "16px" }}>
          <button
            onClick={save}
            disabled={isSaving}
            style={{
              padding: "10px 22px",
              background: "#3574f2",
              color: "white",
              border: "none",
              borderRadius: "8px",
              cursor: "pointer",
              fontWeight: "500",
              fontSize: "13px",
              transition: "background 0.2s",
              opacity: isSaving ? 0.7 : 1,
            }}
            onMouseOver={(e) =>
              !isSaving && (e.target.style.background = "#2563eb")
            }
            onMouseOut={(e) =>
              !isSaving && (e.target.style.background = "#3574f2")
            }
          >
            {isSaving ? t.btnSavingStatus : t.btnSave}
          </button>
          <span
            style={{
              fontSize: "13px",
              color: "#4ade80",
              fontWeight: "500",
              minWidth: "90px",
              display: "inline-block",
            }}
          >
            {status}
          </span>
        </div>
      </div>
    </div>
  );
}
