import { useState, useEffect, useMemo, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Alert,
  Button,
  Card,
  Chip,
  CloseButton,
  Description,
  InputGroup,
  Kbd,
  Label,
  ListBox,
  ProgressBar,
  Radio,
  RadioGroup,
  SearchField,
  Select,
  Slider,
  Switch,
  Tabs,
  TextField,
  ToggleButton,
  Tooltip,
} from "@heroui/react";

import "./hero.css";
import voxlIcon from "./assets/voxl-icon.png";
import ukTranslations from "./locales/uk.json";
import enTranslations from "./locales/en.json";

const interfaceTranslations = {
  en: enTranslations,
  uk: ukTranslations,
};

const UI_LANGUAGES_LIST = Object.keys(interfaceTranslations);

const SIDEBAR_STORAGE_KEY = "voxl_sidebar_width";
const SIDEBAR_COLLAPSED_WIDTH = 64;
const SIDEBAR_DEFAULT_WIDTH = 212;
const SIDEBAR_MIN_EXPANDED = 156;
const SIDEBAR_MAX_WIDTH = 280;
const SIDEBAR_SNAP_THRESHOLD = 116;

const DEFAULT_CONFIG = {
  engine: "local",
  api_key: "",
  groq_model: "whisper-large-v3",
  language: "auto",
  ui_language: "uk",
  auto_lang_candidates: ["uk", "en"],
  local_threads: 0,
  paste_shortcut: "ctrl_v",
  tail_delay_ms: 250,
};

const CODE_TO_GTK_KEY = {
  Space: "space",
  Pause: "Pause",
  ScrollLock: "Scroll_Lock",
  PrintScreen: "Print",
  Tab: "Tab",
  Enter: "Return",
  Backspace: "BackSpace",
  Insert: "Insert",
  Delete: "Delete",
  Home: "Home",
  End: "End",
  PageUp: "Page_Up",
  PageDown: "Page_Down",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  Backquote: "grave",
  Minus: "minus",
  Equal: "equal",
  BracketLeft: "bracketleft",
  BracketRight: "bracketright",
  Backslash: "backslash",
  Semicolon: "semicolon",
  Quote: "apostrophe",
  Comma: "comma",
  Period: "period",
  Slash: "slash",
};

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
  "SuperLeft",
  "SuperRight",
  "OSLeft",
  "OSRight",
]);

function readInitialSidebarWidth() {
  try {
    const raw = Number(localStorage.getItem(SIDEBAR_STORAGE_KEY));
    if (Number.isFinite(raw)) {
      if (raw <= SIDEBAR_SNAP_THRESHOLD) return SIDEBAR_COLLAPSED_WIDTH;
      return Math.min(SIDEBAR_MAX_WIDTH, Math.max(SIDEBAR_MIN_EXPANDED, raw));
    }
  } catch {
  }
  return SIDEBAR_DEFAULT_WIDTH;
}

function formatBytes(bytes) {
  if (!bytes || bytes <= 0) return "";
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

function getModifierGroup(e) {
  if (e.code === "ControlLeft" || e.code === "ControlRight" || e.key === "Control") {
    return "ctrl";
  }
  if (e.code === "AltLeft" || e.code === "AltRight" || e.key === "Alt") {
    return "alt";
  }
  if (e.code === "ShiftLeft" || e.code === "ShiftRight" || e.key === "Shift") {
    return "shift";
  }
  if (
    e.code === "MetaLeft" ||
    e.code === "MetaRight" ||
    e.code === "SuperLeft" ||
    e.code === "SuperRight" ||
    e.code === "OSLeft" ||
    e.code === "OSRight" ||
    e.key === "Meta" ||
    e.key === "Super" ||
    e.key === "OS"
  ) {
    return "super";
  }
  return null;
}

function eventToGtkBinding(e, pressedMods) {
  if (MODIFIER_CODES.has(e.code) || getModifierGroup(e) !== null) return null;

  let key = null;
  if (e.code.startsWith("Key") && e.code.length === 4) {
    key = e.code.slice(3).toLowerCase();
  } else if (e.code.startsWith("Digit") && e.code.length === 6) {
    key = e.code.slice(5);
  } else if (/^F([1-9]|1[0-9]|2[0-4])$/.test(e.code)) {
    key = e.code;
  } else if (CODE_TO_GTK_KEY[e.code]) {
    key = CODE_TO_GTK_KEY[e.code];
  } else if (e.key && e.key.length === 1 && e.key !== " ") {
    key = e.key.toLowerCase();
  }

  if (!key) return null;

  const hasState = (name) =>
    typeof e.getModifierState === "function" && e.getModifierState(name);

  let mods = "";
  if (e.ctrlKey || hasState("Control") || pressedMods.has("ctrl")) {
    mods += "<Control>";
  }
  if (e.altKey || hasState("Alt") || pressedMods.has("alt")) {
    mods += "<Alt>";
  }
  if (e.shiftKey || hasState("Shift") || pressedMods.has("shift")) {
    mods += "<Shift>";
  }
  if (
    e.metaKey ||
    hasState("Meta") ||
    hasState("Super") ||
    hasState("OS") ||
    pressedMods.has("super")
  ) {
    mods += "<Super>";
  }
  return `${mods}${key}`;
}

function parseGtkBinding(binding) {
  const mods = {
    ctrl: /<Control>/i.test(binding),
    alt: /<Alt>/i.test(binding),
    shift: /<Shift>/i.test(binding),
    super: /<Super>/i.test(binding),
  };
  const key = binding.replace(/<[^>]+>/g, "").trim();
  return { mods, key };
}

function buildGtkBinding(mods, key) {
  if (!key) return "";
  let prefix = "";
  if (mods.ctrl) prefix += "<Control>";
  if (mods.alt) prefix += "<Alt>";
  if (mods.shift) prefix += "<Shift>";
  if (mods.super) prefix += "<Super>";
  return `${prefix}${key}`;
}

function EyeIcon({ visible }) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width="16"
      height="16"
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
}

function NavIcon({ name }) {
  const common = {
    className: "h-4 w-4 shrink-0",
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: "2",
    strokeLinecap: "round",
    strokeLinejoin: "round",
  };
  if (name === "recognition") {
    return (
      <svg {...common}>
        <path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" />
        <path d="M19 10v2a7 7 0 0 1-14 0v-2" />
        <line x1="12" x2="12" y1="19" y2="22" />
      </svg>
    );
  }
  if (name === "hotkey") {
    return (
      <svg {...common}>
        <rect width="20" height="16" x="2" y="4" rx="2" />
        <path d="M6 8h.01M10 8h.01M14 8h.01M18 8h.01M8 12h.01M12 12h.01M16 12h.01M7 16h10" />
      </svg>
    );
  }
  if (name === "system") {
    return (
      <svg {...common}>
        <line x1="4" x2="20" y1="6" y2="6" />
        <line x1="4" x2="20" y1="12" y2="12" />
        <line x1="4" x2="20" y1="18" y2="18" />
        <circle cx="9" cy="6" r="2" fill="currentColor" />
        <circle cx="15" cy="12" r="2" fill="currentColor" />
        <circle cx="11" cy="18" r="2" fill="currentColor" />
      </svg>
    );
  }
  return (
    <svg {...common}>
      <circle cx="12" cy="12" r="10" />
      <path d="M12 16v-4M12 8h.01" />
    </svg>
  );
}

export default function HeroApp() {
  const [activeTab, setActiveTab] = useState("recognition");
  const [sidebarWidth, setSidebarWidth] = useState(readInitialSidebarWidth);
  const [isDraggingSidebar, setIsDraggingSidebar] = useState(false);
  const dragStartRef = useRef({ startX: 0, startWidth: SIDEBAR_DEFAULT_WIDTH });

  const [config, setConfig] = useState(DEFAULT_CONFIG);
  const [autostart, setAutostart] = useState(false);
  const [appInfo, setAppInfo] = useState({
    version: "0.2.0",
    tinyasr_version: 10,
    socket_path: "",
    uinput_ready: false,
  });
  const [status, setStatus] = useState({ text: "", isError: false });
  const [isSaving, setIsSaving] = useState(false);
  const [showApiKey, setShowApiKey] = useState(false);
  const [copied, setCopied] = useState(false);
  const [shortcut, setShortcut] = useState({
    supported: false,
    desktop: "",
    binding: "",
    command: "",
    trigger_command: "voxl --toggle",
  });
  const [recordingHotkey, setRecordingHotkey] = useState(false);
  const [hotkeyMsg, setHotkeyMsg] = useState({ text: "", isError: false });

  const [packs, setPacks] = useState([]);
  const [packsLoading, setPacksLoading] = useState(false);
  const [packsError, setPacksError] = useState("");
  const [packSearch, setPackSearch] = useState("");
  const [activeDownloads, setActiveDownloads] = useState({});

  const t =
    interfaceTranslations[config.ui_language] || interfaceTranslations.uk;

  const isCollapsed = sidebarWidth <= SIDEBAR_SNAP_THRESHOLD;

  const navItems = useMemo(
    () => [
      { id: "recognition", label: t.navRecognition, desc: t.navRecognitionDesc },
      { id: "hotkey", label: t.navHotkey, desc: t.navHotkeyDesc },
      { id: "system", label: t.navSystem, desc: t.navSystemDesc },
      { id: "about", label: t.navAbout, desc: t.navAboutDesc },
    ],
    [t],
  );

  const currentNav =
    navItems.find((item) => item.id === activeTab) || navItems[0];

  useEffect(() => {
    document.documentElement.classList.add("dark");
    document.documentElement.setAttribute("data-theme", "dark");
    return () => {
      document.documentElement.classList.remove("dark");
      document.documentElement.removeAttribute("data-theme");
    };
  }, []);

  useEffect(() => {
    try {
      localStorage.setItem(SIDEBAR_STORAGE_KEY, String(sidebarWidth));
    } catch {
    }
  }, [sidebarWidth]);

  const loadPacks = useCallback(async (forceRefresh = false) => {
    setPacksLoading(true);
    setPacksError("");
    try {
      const list = await invoke("list_model_packs", { forceRefresh });
      setPacks(Array.isArray(list) ? list : []);
    } catch (err) {
      setPacksError(String(err || "Failed to load model packs"));
    } finally {
      setPacksLoading(false);
    }
  }, []);

  useEffect(() => {
    invoke("load_config")
      .then((res) => {
        if (res) setConfig({ ...DEFAULT_CONFIG, ...res });
      })
      .catch((err) => console.error("Failed to load config:", err));

    invoke("get_autostart")
      .then((enabled) => setAutostart(Boolean(enabled)))
      .catch((err) => console.error("Failed to read autostart:", err));

    invoke("get_app_info")
      .then((info) => {
        if (info) setAppInfo(info);
      })
      .catch((err) => console.error("Failed to load app info:", err));

    invoke("get_shortcut_status")
      .then((info) => {
        if (info) setShortcut(info);
      })
      .catch((err) => console.error("Failed to read shortcut status:", err));

    loadPacks(false);
    // Run strictly once on mount so changing UI language never resets unsaved state.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!recordingHotkey) return;

    const pressedMods = new Set();

    const onKeyDown = async (e) => {
      e.preventDefault();
      e.stopPropagation();

      if (e.code === "Escape") {
        setRecordingHotkey(false);
        return;
      }

      const modGroup = getModifierGroup(e);
      if (modGroup) {
        pressedMods.add(modGroup);
        return;
      }

      const binding = eventToGtkBinding(e, pressedMods);
      if (!binding) return;

      setRecordingHotkey(false);
      setHotkeyMsg({ text: "", isError: false });
      try {
        const updated = await invoke("set_shortcut", { binding });
        setShortcut(updated);
        setHotkeyMsg({ text: t.hotkeySaved, isError: false });
      } catch (err) {
        setHotkeyMsg({ text: String(err), isError: true });
      }
    };

    const onKeyUp = (e) => {
      const modGroup = getModifierGroup(e);
      if (modGroup) pressedMods.delete(modGroup);
    };

    const onBlur = () => pressedMods.clear();

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
      window.removeEventListener("blur", onBlur);
    };
  }, [recordingHotkey, t.hotkeySaved]);

  useEffect(() => {
    let unlisten;
    listen("model-download-progress", (event) => {
      const p = event.payload;
      if (!p || !p.pack_id) return;
      setActiveDownloads((prev) => {
        if (p.phase === "done") {
          const next = { ...prev };
          delete next[p.pack_id];
          return next;
        }
        return { ...prev, [p.pack_id]: p };
      });
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const installedLanguages = useMemo(() => {
    const seen = new Set();
    const list = [];
    for (const pack of packs) {
      if (!pack.installed) continue;
      for (const lang of pack.languages) {
        const key = lang.toLowerCase();
        if (!seen.has(key)) {
          seen.add(key);
          list.push(lang);
        }
      }
    }
    return list;
  }, [packs]);

  const filteredPacks = useMemo(() => {
    const q = packSearch.trim().toLowerCase();
    if (!q) return packs;
    return packs.filter(
      (p) =>
        p.id.toLowerCase().includes(q) ||
        p.languages.some((l) => l.toLowerCase().includes(q)),
    );
  }, [packs, packSearch]);

  const isBusyDownloading = Object.values(activeDownloads).some(
    (d) => d.phase === "downloading" || d.phase === "extracting",
  );

  const localDictLangOptions = useMemo(() => {
    const options = [
      { code: "auto", label: t.dictation_languages?.auto || "Auto" },
    ];
    for (const code of installedLanguages) {
      options.push({
        code,
        label: t.dictation_languages?.[code]
          ? `${t.dictation_languages[code]} (${code})`
          : code,
      });
    }
    return options;
  }, [installedLanguages, t.dictation_languages]);

  const handleHeaderMouseDown = async (e) => {
    if (e.target.closest("button")) return;
    try {
      await invoke("drag_window");
    } catch (err) {
      console.error("drag_window failed:", err);
    }
  };

  const handleResizePointerDown = (e) => {
    e.preventDefault();
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    dragStartRef.current = {
      startX: e.clientX,
      startWidth: sidebarWidth,
    };
    setIsDraggingSidebar(true);
  };

  const handleResizePointerMove = (e) => {
    if (!isDraggingSidebar) return;
    const raw =
      dragStartRef.current.startWidth +
      (e.clientX - dragStartRef.current.startX);
    if (raw < SIDEBAR_SNAP_THRESHOLD) {
      setSidebarWidth(SIDEBAR_COLLAPSED_WIDTH);
    } else {
      setSidebarWidth(
        Math.min(SIDEBAR_MAX_WIDTH, Math.max(SIDEBAR_MIN_EXPANDED, raw)),
      );
    }
  };

  const handleResizePointerUp = (e) => {
    if (!isDraggingSidebar) return;
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch {
    }
    setIsDraggingSidebar(false);
  };

  const handleResizeDoubleClick = () => {
    setSidebarWidth(
      isCollapsed ? SIDEBAR_DEFAULT_WIDTH : SIDEBAR_COLLAPSED_WIDTH,
    );
  };

  const closeSettings = async () => {
    try {
      await invoke("close_window");
    } catch (err) {
      console.error("close_window failed:", err);
    }
  };

  const save = async () => {
    setIsSaving(true);
    setStatus({ text: "", isError: false });
    try {
      await invoke("save_config", { config });
      setStatus({ text: t.statusSaved, isError: false });
      setTimeout(() => setStatus({ text: "", isError: false }), 2200);
    } catch (err) {
      setStatus({ text: String(err || t.statusError), isError: true });
    } finally {
      setIsSaving(false);
    }
  };

  const toggleAutostart = async (checked) => {
    setAutostart(checked);
    try {
      await invoke("set_autostart", { enabled: checked });
    } catch (err) {
      setAutostart(!checked);
      setStatus({ text: String(err), isError: true });
    }
  };

  const handleDownloadPack = async (packId) => {
    setPacksError("");
    setActiveDownloads((prev) => ({
      ...prev,
      [packId]: {
        pack_id: packId,
        downloaded_bytes: 0,
        total_bytes: 0,
        phase: "downloading",
      },
    }));
    try {
      await invoke("download_model_pack", { packId });
      await loadPacks(false);
    } catch (err) {
      setPacksError(String(err));
      setActiveDownloads((prev) => {
        const next = { ...prev };
        delete next[packId];
        return next;
      });
    }
  };

  const handleDeletePack = async (packId) => {
    setPacksError("");
    try {
      await invoke("delete_model_pack", { packId });
      await loadPacks(false);
    } catch (err) {
      setPacksError(String(err));
    }
  };

  const toggleAutoCandidate = (lang) => {
    setConfig((prev) => {
      const current = prev.auto_lang_candidates || [];
      const exists = current.includes(lang);
      const next = exists
        ? current.filter((c) => c !== lang)
        : [...current, lang];
      return { ...prev, auto_lang_candidates: next };
    });
  };

  const copyTriggerCommand = async () => {
    try {
      await invoke("copy_text", {
        text: shortcut.trigger_command || "voxl --toggle",
      });
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch (err) {
      console.error("Failed to copy trigger command:", err);
    }
  };

  const handleRemoveHotkey = async () => {
    setHotkeyMsg({ text: "", isError: false });
    try {
      const updated = await invoke("remove_shortcut");
      setShortcut(updated);
      setHotkeyMsg({ text: t.hotkeyRemoved, isError: false });
    } catch (err) {
      setHotkeyMsg({ text: String(err), isError: true });
    }
  };

  const handleToggleHotkeyMod = async (modKey) => {
    if (!shortcut.binding) return;
    const { mods, key } = parseGtkBinding(shortcut.binding);
    const nextBinding = buildGtkBinding(
      { ...mods, [modKey]: !mods[modKey] },
      key,
    );
    if (!nextBinding) return;

    setHotkeyMsg({ text: "", isError: false });
    try {
      const updated = await invoke("set_shortcut", { binding: nextBinding });
      setShortcut(updated);
      setHotkeyMsg({ text: t.hotkeySaved, isError: false });
    } catch (err) {
      setHotkeyMsg({ text: String(err), isError: true });
    }
  };

  const activeLocalLang = localDictLangOptions.some(
    (o) => o.code === config.language,
  )
    ? config.language
    : "auto";

  const renderRecognition = () => (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1.5">
        <Label>{t.engineLabel}</Label>
        <Tabs
          selectedKey={config.engine}
          onSelectionChange={(key) =>
            setConfig({ ...config, engine: String(key) })
          }
        >
          <Tabs.ListContainer>
            <Tabs.List
              aria-label={t.engineLabel}
              className="w-full border border-default/60 bg-[var(--field-background)] p-1"
            >
              <Tabs.Tab
                id="local"
                className="flex-1 text-muted data-[selected=true]:text-accent-foreground"
              >
                {t.engineLocal}
                <Tabs.Indicator className="bg-accent shadow-none" />
              </Tabs.Tab>
              <Tabs.Tab
                id="groq"
                className="flex-1 text-muted data-[selected=true]:text-accent-foreground"
              >
                {t.engineGroq}
                <Tabs.Indicator className="bg-accent shadow-none" />
              </Tabs.Tab>
            </Tabs.List>
          </Tabs.ListContainer>
        </Tabs>
      </div>

      {config.engine === "local" ? (
        <>
          <div className="grid grid-cols-2 gap-3">
            <Select
              selectedKey={activeLocalLang}
              onSelectionChange={(key) =>
                setConfig({ ...config, language: String(key) })
              }
              fullWidth
            >
              <Label>{t.dictLangLabel}</Label>
              <Select.Trigger>
                <Select.Value />
                <Select.Indicator />
              </Select.Trigger>
              <Select.Popover>
                <ListBox>
                  {localDictLangOptions.map((opt) => (
                    <ListBox.Item
                      key={opt.code}
                      id={opt.code}
                      textValue={opt.label}
                    >
                      {opt.label}
                      <ListBox.ItemIndicator />
                    </ListBox.Item>
                  ))}
                </ListBox>
              </Select.Popover>
            </Select>

            <Select
              selectedKey={String(config.local_threads)}
              onSelectionChange={(key) =>
                setConfig({ ...config, local_threads: Number(key) })
              }
              fullWidth
            >
              <Label>{t.localThreadsLabel}</Label>
              <Select.Trigger>
                <Select.Value />
                <Select.Indicator />
              </Select.Trigger>
              <Select.Popover>
                <ListBox>
                  {[
                    { id: "0", label: t.threadsAuto },
                    { id: "1", label: "1" },
                    { id: "2", label: "2" },
                    { id: "4", label: "4" },
                    { id: "8", label: "8" },
                  ].map((item) => (
                    <ListBox.Item
                      key={item.id}
                      id={item.id}
                      textValue={item.label}
                    >
                      {item.label}
                      <ListBox.ItemIndicator />
                    </ListBox.Item>
                  ))}
                </ListBox>
              </Select.Popover>
            </Select>
          </div>

          {config.language === "auto" && installedLanguages.length > 1 && (
            <Card>
              <Card.Content className="flex flex-col gap-2 p-3">
                <Label>{t.autoCandidatesLabel}</Label>
                <div className="flex flex-wrap gap-1.5">
                  {installedLanguages.map((lang) => {
                    const active = (config.auto_lang_candidates || []).includes(
                      lang,
                    );
                    return (
                      <ToggleButton
                        key={lang}
                        size="sm"
                        isSelected={active}
                        onChange={() => toggleAutoCandidate(lang)}
                      >
                        {lang}
                      </ToggleButton>
                    );
                  })}
                </div>
                <Description>{t.autoCandidatesHint}</Description>
              </Card.Content>
            </Card>
          )}

          <Card>
            <Card.Header className="flex flex-row items-center justify-between px-3 pt-3 pb-1">
              <Card.Title className="text-xs font-semibold">
                {t.packsTitle}
              </Card.Title>
              <Button
                size="sm"
                variant="ghost"
                isDisabled={packsLoading}
                onPress={() => loadPacks(true)}
              >
                {t.packsRefresh}
              </Button>
            </Card.Header>
            <Card.Content className="flex flex-col gap-2.5 px-3 pt-1 pb-3">
              {installedLanguages.length === 0 && !packsLoading && (
                <Alert status="warning">
                  <Alert.Indicator />
                  <Alert.Content>
                    <Alert.Description>{t.packsEmpty}</Alert.Description>
                  </Alert.Content>
                </Alert>
              )}

              <SearchField
                aria-label={t.packsSearchPlaceholder}
                value={packSearch}
                onChange={setPackSearch}
                fullWidth
              >
                <SearchField.Group>
                  <SearchField.SearchIcon />
                  <SearchField.Input placeholder={t.packsSearchPlaceholder} />
                  <SearchField.ClearButton />
                </SearchField.Group>
              </SearchField>

              {packsError && (
                <Alert status="danger">
                  <Alert.Indicator />
                  <Alert.Content>
                    <Alert.Description>{packsError}</Alert.Description>
                  </Alert.Content>
                </Alert>
              )}

              <div className="flex flex-col gap-2">
                {packsLoading && packs.length === 0 ? (
                  <Description>{t.packsLoading}</Description>
                ) : (
                  filteredPacks.map((pack) => {
                    const dl = activeDownloads[pack.id];
                    const percent =
                      dl && dl.total_bytes > 0
                        ? Math.min(
                            100,
                            Math.round(
                              (dl.downloaded_bytes / dl.total_bytes) * 100,
                            ),
                          )
                        : 0;

                    return (
                      <div
                        key={pack.id}
                        className="flex flex-col gap-2 rounded-lg border border-default/40 bg-background/60 px-3 py-2"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <div className="min-w-0 flex-1">
                            <div className="truncate text-xs font-medium">
                              {pack.languages.join(", ")}
                            </div>
                            <div className="mt-0.5 flex items-center gap-1.5">
                              {pack.installed ? (
                                <Chip size="sm" color="success" variant="soft">
                                  <Chip.Label>
                                    {t.packsInstalled}
                                    {pack.size_bytes
                                      ? ` · ${formatBytes(pack.size_bytes)}`
                                      : ""}
                                  </Chip.Label>
                                </Chip>
                              ) : (
                                <Description>
                                  {pack.id} · v{pack.version}
                                </Description>
                              )}
                            </div>
                          </div>

                          <div className="flex shrink-0 items-center gap-1.5">
                            {(!pack.installed || pack.update_available) && (
                              <Button
                                size="sm"
                                variant="primary"
                                isDisabled={Boolean(dl) || isBusyDownloading}
                                onPress={() => handleDownloadPack(pack.id)}
                              >
                                {pack.update_available
                                  ? t.packsUpdate
                                  : t.packsDownload}
                              </Button>
                            )}
                            {pack.installed && (
                              <Button
                                size="sm"
                                variant="danger-soft"
                                isDisabled={Boolean(dl)}
                                onPress={() => handleDeletePack(pack.id)}
                              >
                                {t.packsDelete}
                              </Button>
                            )}
                          </div>
                        </div>

                        {dl && (
                          <ProgressBar
                            value={dl.phase === "extracting" ? 100 : percent}
                            isIndeterminate={
                              dl.phase === "downloading" && dl.total_bytes === 0
                            }
                            size="sm"
                            aria-label={pack.id}
                          >
                            <Label className="text-[11px]">
                              {dl.phase === "extracting"
                                ? t.packsExtracting
                                : t.packsDownloading}
                            </Label>
                            <ProgressBar.Output className="text-[11px]" />
                            <ProgressBar.Track>
                              <ProgressBar.Fill />
                            </ProgressBar.Track>
                          </ProgressBar>
                        )}
                      </div>
                    );
                  })
                )}
              </div>
            </Card.Content>
          </Card>
        </>
      ) : (
        <>
          <Card>
            <Card.Content className="flex flex-col gap-3 p-3.5">
              <TextField
                value={config.api_key}
                onChange={(val) => setConfig({ ...config, api_key: val })}
                fullWidth
              >
                <Label>{t.apiKeyLabel}</Label>
                <InputGroup>
                  <InputGroup.Input
                    type={showApiKey ? "text" : "password"}
                    placeholder={t.apiKeyPlaceholder}
                  />
                  <InputGroup.Suffix>
                    <Button
                      isIconOnly
                      size="sm"
                      variant="ghost"
                      aria-label="Toggle API key visibility"
                      onPress={() => setShowApiKey((v) => !v)}
                    >
                      <EyeIcon visible={showApiKey} />
                    </Button>
                  </InputGroup.Suffix>
                </InputGroup>
              </TextField>

              <Select
                selectedKey={config.language}
                onSelectionChange={(key) =>
                  setConfig({ ...config, language: String(key) })
                }
                fullWidth
              >
                <Label>{t.dictLangLabel}</Label>
                <Select.Trigger>
                  <Select.Value />
                  <Select.Indicator />
                </Select.Trigger>
                <Select.Popover>
                  <ListBox>
                    {t.dictation_languages &&
                      Object.entries(t.dictation_languages).map(
                        ([code, name]) => (
                          <ListBox.Item key={code} id={code} textValue={name}>
                            {name}
                            <ListBox.ItemIndicator />
                          </ListBox.Item>
                        ),
                      )}
                  </ListBox>
                </Select.Popover>
              </Select>
            </Card.Content>
          </Card>

          <Card>
            <Card.Content className="p-3.5">
              <RadioGroup
                value={config.groq_model}
                onChange={(val) => setConfig({ ...config, groq_model: val })}
                className="flex flex-col gap-2.5"
              >
                <Label>{t.groqModelsTitle}</Label>
                <Radio
                  value="whisper-large-v3"
                  className="w-full rounded-xl border border-default/60 bg-[var(--field-background)] px-3.5 py-3 transition-colors hover:border-default data-[selected=true]:border-accent data-[selected=true]:bg-accent/10"
                >
                  <Radio.Content className="flex w-full items-center justify-between gap-3">
                    <div className="min-w-0 flex-1">
                      <Label className="block font-mono text-xs font-semibold">
                        whisper-large-v3
                      </Label>
                      <Description className="mt-0.5 block text-xs text-muted">
                        {t.groqV3Desc}
                      </Description>
                    </div>
                    <Radio.Control className="shrink-0 self-center">
                      <Radio.Indicator />
                    </Radio.Control>
                  </Radio.Content>
                </Radio>
                <Radio
                  value="whisper-large-v3-turbo"
                  className="w-full rounded-xl border border-default/60 bg-[var(--field-background)] px-3.5 py-3 transition-colors hover:border-default data-[selected=true]:border-accent data-[selected=true]:bg-accent/10"
                >
                  <Radio.Content className="flex w-full items-center justify-between gap-3">
                    <div className="min-w-0 flex-1">
                      <Label className="block font-mono text-xs font-semibold">
                        whisper-large-v3-turbo
                      </Label>
                      <Description className="mt-0.5 block text-xs text-muted">
                        {t.groqTurboDesc}
                      </Description>
                    </div>
                    <Radio.Control className="shrink-0 self-center">
                      <Radio.Indicator />
                    </Radio.Control>
                  </Radio.Content>
                </Radio>
              </RadioGroup>
            </Card.Content>
          </Card>
        </>
      )}
    </div>
  );

  const renderHotkey = () => (
    <div className="flex flex-col gap-4">
      <Card>
        <Card.Content className="flex flex-col gap-3 p-3.5">
          <Label>{t.hintTitle}</Label>

          {shortcut.supported && (
            <>
              <div className="flex items-center gap-2">
                <div className="flex flex-1 items-center">
                  <Kbd className="w-full justify-start px-2.5 py-1.5 text-xs">
                    <Kbd.Content>
                      {recordingHotkey
                        ? t.hotkeyListening
                        : shortcut.binding || t.hotkeyNotSet}
                    </Kbd.Content>
                  </Kbd>
                </div>
                <Button
                  size="sm"
                  variant={recordingHotkey ? "secondary" : "primary"}
                  onPress={() => setRecordingHotkey((v) => !v)}
                >
                  {recordingHotkey ? t.hotkeyCancel : t.hotkeyRecord}
                </Button>
                {shortcut.binding && !recordingHotkey && (
                  <Button
                    size="sm"
                    variant="danger-soft"
                    onPress={handleRemoveHotkey}
                  >
                    {t.hotkeyRemove}
                  </Button>
                )}
              </div>

              {shortcut.binding && !recordingHotkey && (
                <div className="flex flex-wrap gap-1.5">
                  {[
                    ["ctrl", "Ctrl"],
                    ["alt", "Alt"],
                    ["shift", "Shift"],
                    ["super", "Super"],
                  ].map(([modKey, label]) => {
                    const active = parseGtkBinding(shortcut.binding).mods[
                      modKey
                    ];
                    return (
                      <ToggleButton
                        key={modKey}
                        size="sm"
                        isSelected={active}
                        onChange={() => handleToggleHotkeyMod(modKey)}
                      >
                        {label}
                      </ToggleButton>
                    );
                  })}
                </div>
              )}

              {hotkeyMsg.text ? (
                <Description
                  className={hotkeyMsg.isError ? "text-danger" : "text-success"}
                >
                  {hotkeyMsg.text}
                </Description>
              ) : (
                <Description>{t.hotkeyGnomeHint}</Description>
              )}
            </>
          )}

          <div className="flex items-center gap-2">
            <Kbd className="min-w-0 flex-1 justify-start overflow-hidden px-2.5 py-1 text-[11px]">
              <Kbd.Content className="truncate font-mono">
                {shortcut.trigger_command || "voxl --toggle"}
              </Kbd.Content>
            </Kbd>
            <Button size="sm" variant="secondary" onPress={copyTriggerCommand}>
              {copied ? t.btnCopied : t.btnCopy}
            </Button>
          </div>
          {!shortcut.supported && <Description>{t.hintDesc}</Description>}
        </Card.Content>
      </Card>

      <Card>
        <Card.Content className="flex flex-col gap-4 p-3.5">
          <Select
            selectedKey={config.paste_shortcut}
            onSelectionChange={(key) =>
              setConfig({ ...config, paste_shortcut: String(key) })
            }
            fullWidth
          >
            <Label>{t.pasteShortcutLabel}</Label>
            <Select.Trigger>
              <Select.Value />
              <Select.Indicator />
            </Select.Trigger>
            <Select.Popover>
              <ListBox>
                <ListBox.Item id="ctrl_v" textValue={t.pasteCtrlV}>
                  {t.pasteCtrlV}
                  <ListBox.ItemIndicator />
                </ListBox.Item>
                <ListBox.Item id="ctrl_shift_v" textValue={t.pasteCtrlShiftV}>
                  {t.pasteCtrlShiftV}
                  <ListBox.ItemIndicator />
                </ListBox.Item>
              </ListBox>
            </Select.Popover>
          </Select>

          <div className="flex flex-col gap-1.5">
            <Slider
              minValue={0}
              maxValue={600}
              step={50}
              value={config.tail_delay_ms}
              onChange={(val) =>
                setConfig({
                  ...config,
                  tail_delay_ms: Array.isArray(val) ? val[0] : val,
                })
              }
              className="w-full"
            >
              <Label>{t.tailDelayLabel}</Label>
              <Slider.Output>{`${config.tail_delay_ms} ms`}</Slider.Output>
              <Slider.Track>
                <Slider.Fill />
                <Slider.Thumb />
              </Slider.Track>
            </Slider>
            <Description>{t.tailDelayHint}</Description>
          </div>
        </Card.Content>
      </Card>
    </div>
  );

  const renderSystem = () => (
    <div className="flex flex-col gap-4">
      <Card>
        <Card.Content className="p-3.5">
          <Select
            selectedKey={config.ui_language}
            onSelectionChange={(key) =>
              setConfig({ ...config, ui_language: String(key) })
            }
            fullWidth
          >
            <Label>{t.uiLangLabel}</Label>
            <Select.Trigger>
              <Select.Value />
              <Select.Indicator />
            </Select.Trigger>
            <Select.Popover>
              <ListBox>
                {UI_LANGUAGES_LIST.map((code) => (
                  <ListBox.Item
                    key={code}
                    id={code}
                    textValue={t[`lang_${code}`]}
                  >
                    {t[`lang_${code}`]}
                    <ListBox.ItemIndicator />
                  </ListBox.Item>
                ))}
              </ListBox>
            </Select.Popover>
          </Select>
        </Card.Content>
      </Card>

      <Card>
        <Card.Content className="p-3.5">
          <div className="flex w-full items-center justify-between gap-4">
            <div className="flex min-w-0 flex-col gap-0.5">
              <Label>{t.autostartLabel}</Label>
              <Description>{t.autostartDesc}</Description>
            </div>
            <Switch
              isSelected={autostart}
              onChange={toggleAutostart}
              aria-label={t.autostartLabel}
              className="shrink-0"
            >
              <Switch.Content>
                <Switch.Control>
                  <Switch.Thumb />
                </Switch.Control>
              </Switch.Content>
            </Switch>
          </div>
        </Card.Content>
      </Card>
    </div>
  );

  const renderAbout = () => (
    <div className="flex flex-col gap-4">
      <Card>
        <Card.Content className="flex flex-row items-center gap-4 p-4">
          <img
            src={voxlIcon}
            alt="VoxL"
            className="h-14 w-14 shrink-0 rounded-xl shadow-md"
          />
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2.5">
              <span className="text-lg font-semibold tracking-tight">VoxL</span>
              <Chip size="sm" variant="soft" color="accent">
                <Chip.Label>{`v${appInfo.version}`}</Chip.Label>
              </Chip>
            </div>
            <Description className="mt-1">{t.aboutTagline}</Description>
          </div>
        </Card.Content>
      </Card>

      <div className="grid grid-cols-2 gap-3">
        <Card>
          <Card.Content className="flex flex-col gap-1 p-3.5">
            <Description>{t.aboutTinyasrFormat}</Description>
            <span className="font-mono text-sm font-semibold">
              {`v${appInfo.tinyasr_version}`}
            </span>
          </Card.Content>
        </Card>

        <Card>
          <Card.Content className="flex flex-col gap-1 p-3.5">
            <Description>{t.aboutUinput}</Description>
            <Chip
              size="sm"
              variant="soft"
              color={appInfo.uinput_ready ? "success" : "danger"}
              className="w-fit"
            >
              <Chip.Label>
                {appInfo.uinput_ready ? t.aboutUinputOk : t.aboutUinputMissing}
              </Chip.Label>
            </Chip>
          </Card.Content>
        </Card>

        <Card>
          <Card.Content className="flex flex-col gap-1 p-3.5">
            <Description>{t.aboutSocket}</Description>
            <span
              className="truncate font-mono text-xs"
              title={appInfo.socket_path}
            >
              {appInfo.socket_path || "voxl.sock"}
            </span>
          </Card.Content>
        </Card>

        <Card>
          <Card.Content className="flex flex-col gap-1 p-3.5">
            <Description>{t.aboutLicenses}</Description>
            <span className="text-xs font-medium">
              MIT · Apache-2.0
            </span>
          </Card.Content>
        </Card>
      </div>
    </div>
  );

  const startWindowResize = (direction) => (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    getCurrentWindow()
      .startResizeDragging(direction)
      .catch((err) => console.error("startResizeDragging failed:", err));
  };

  return (
    <div className="dark relative flex h-screen w-screen overflow-hidden rounded-xl border border-default/60 bg-background text-foreground select-none">
      {/* Frameless window resize handles (edges + corners) */}
      <div
        onMouseDown={startWindowResize("North")}
        className="absolute inset-x-3 top-0 z-50 h-1.5 cursor-ns-resize"
      />
      <div
        onMouseDown={startWindowResize("South")}
        className="absolute inset-x-3 bottom-0 z-50 h-1.5 cursor-ns-resize"
      />
      <div
        onMouseDown={startWindowResize("West")}
        className="absolute inset-y-3 left-0 z-50 w-1.5 cursor-ew-resize"
      />
      <div
        onMouseDown={startWindowResize("East")}
        className="absolute inset-y-3 right-0 z-50 w-1.5 cursor-ew-resize"
      />
      <div
        onMouseDown={startWindowResize("NorthWest")}
        className="absolute top-0 left-0 z-50 h-3 w-3 cursor-nwse-resize"
      />
      <div
        onMouseDown={startWindowResize("NorthEast")}
        className="absolute top-0 right-0 z-50 h-3 w-3 cursor-nesw-resize"
      />
      <div
        onMouseDown={startWindowResize("SouthWest")}
        className="absolute bottom-0 left-0 z-50 h-3 w-3 cursor-nesw-resize"
      />
      <div
        onMouseDown={startWindowResize("SouthEast")}
        className="absolute right-0 bottom-0 z-50 h-3 w-3 cursor-nwse-resize"
      />
      {/* Sidebar */}
      <aside
        style={{
          width: `${sidebarWidth}px`,
          backgroundColor: "var(--sidebar-bg)",
        }}
        className={`relative flex shrink-0 flex-col justify-between border-r border-default/50 px-2 py-2.5 ${
          isDraggingSidebar ? "" : "transition-[width] duration-150 ease-out"
        }`}
      >
        <div className="flex flex-col gap-4">
          <div
            onMouseDown={handleHeaderMouseDown}
            className="flex cursor-grab items-center gap-2.5 px-2 pt-1"
          >
            <img
              src={voxlIcon}
              alt="VoxL"
              className="pointer-events-none h-8 w-8 shrink-0 rounded-lg shadow-sm"
            />
            {!isCollapsed && (
              <span className="pointer-events-none truncate text-sm font-semibold tracking-tight">
                VoxL
              </span>
            )}
          </div>

          <nav className="flex flex-col gap-1">
            {navItems.map((item) => {
              const active = activeTab === item.id;
              const btn = (
                <Button
                  key={item.id}
                  variant={active ? "secondary" : "ghost"}
                  fullWidth
                  size="sm"
                  aria-label={item.label}
                  onPress={() => setActiveTab(item.id)}
                  style={{
                    minWidth: 0,
                    justifyContent: isCollapsed ? "center" : "flex-start",
                    paddingLeft: isCollapsed ? 0 : 16,
                    paddingRight: isCollapsed ? 0 : 12,
                  }}
                  className="h-9 gap-2.5 font-medium"
                >
                  <NavIcon name={item.id} />
                  {!isCollapsed && (
                    <span className="truncate">{item.label}</span>
                  )}
                </Button>
              );

              if (!isCollapsed) return btn;

              return (
                <Tooltip key={item.id} delay={150}>
                  <Tooltip.Trigger className="w-full">{btn}</Tooltip.Trigger>
                  <Tooltip.Content placement="right">
                    <Tooltip.Arrow />
                    {item.label}
                  </Tooltip.Content>
                </Tooltip>
              );
            })}
          </nav>
        </div>

        <div
          style={{
            justifyContent: isCollapsed ? "center" : "flex-start",
            paddingLeft: isCollapsed ? 0 : 20,
            paddingRight: isCollapsed ? 0 : 12,
          }}
          className="flex items-center gap-2.5 rounded-lg border border-default/40 bg-background/50 py-2 text-xs"
          title={
            config.engine === "local"
              ? `tinyasr · ${t.statusReady}`
              : `Groq · ${t.statusReady}`
          }
        >
          <span className="h-2 w-2 shrink-0 rounded-full bg-success" />
          {!isCollapsed && (
            <span className="truncate text-muted">
              {config.engine === "local"
                ? `tinyasr · ${t.statusReady}`
                : `Groq · ${t.statusReady}`}
            </span>
          )}
        </div>

        {/* Draggable resize handle overlaid cleanly on the sidebar border */}
        <div
          role="separator"
          aria-orientation="vertical"
          title={t.sidebarResizeHint}
          onPointerDown={handleResizePointerDown}
          onPointerMove={handleResizePointerMove}
          onPointerUp={handleResizePointerUp}
          onPointerCancel={handleResizePointerUp}
          onDoubleClick={handleResizeDoubleClick}
          className="group absolute inset-y-0 -right-1 z-20 flex w-2 cursor-col-resize items-stretch justify-center"
        >
          <div
            className={`w-px transition-colors ${
              isDraggingSidebar
                ? "bg-foreground/50"
                : "bg-transparent group-hover:bg-foreground/35"
            }`}
          />
        </div>
      </aside>

      {/* Main Content */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header
          onMouseDown={handleHeaderMouseDown}
          className="flex shrink-0 cursor-grab items-start justify-between border-b border-default/50 px-5 py-3.5"
        >
          <div className="pointer-events-none min-w-0">
            <h1 className="text-sm font-semibold leading-tight">
              {currentNav.label}
            </h1>
            <p className="mt-0.5 truncate text-xs text-muted">
              {currentNav.desc}
            </p>
          </div>
          <CloseButton aria-label={t.btnClose} onPress={closeSettings} />
        </header>

        <main className="flex-1 overflow-y-auto p-5">
          {activeTab === "recognition"
            ? renderRecognition()
            : activeTab === "hotkey"
            ? renderHotkey()
            : activeTab === "system"
            ? renderSystem()
            : renderAbout()}
        </main>

        <footer className="flex shrink-0 items-center justify-between gap-3 border-t border-default/50 bg-[var(--sidebar-bg)]/60 px-5 py-3">
          <div className="min-w-0">
            {status.text && (
              <Chip
                size="sm"
                variant="soft"
                color={status.isError ? "danger" : "success"}
              >
                <Chip.Label>{status.text}</Chip.Label>
              </Chip>
            )}
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <Button variant="secondary" onPress={closeSettings}>
              {t.btnClose}
            </Button>
            <Button variant="primary" isDisabled={isSaving} onPress={save}>
              {isSaving ? t.btnSavingStatus : t.btnSave}
            </Button>
          </div>
        </footer>
      </div>
    </div>
  );
}
