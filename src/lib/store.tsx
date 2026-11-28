// App-wide data: settings, library, collection and backend events.
import { listen } from "@tauri-apps/api/event";
import { CheckCircle2, Info, TriangleAlert, X } from "lucide-react";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, errorMessage } from "./api";
import type { AppInfo, Collection, Game, ScanReport, Settings, SpeciesInfo } from "./types";

type ToastTone = "success" | "error" | "info";
interface Toast {
  id: number;
  tone: ToastTone;
  title: string;
  body?: string;
}

interface Store {
  info: AppInfo | null;
  settings: Settings | null;
  saveSettings: (s: Settings) => Promise<void>;
  games: Game[] | null;
  refreshGames: () => Promise<void>;
  collection: Collection | null;
  collectionError: string | null;
  refreshCollection: () => Promise<void>;
  species: SpeciesInfo[];
  runningGameId: string | null;
  setRunningGameId: (id: string | null) => void;
  lastScan: ScanReport | null;
  toast: (tone: ToastTone, title: string, body?: string) => void;
  /** Bumps whenever saves / vault change; pages can depend on it to reload. */
  dataVersion: number;
}

const Ctx = createContext<Store | null>(null);

export function useStore(): Store {
  const s = useContext(Ctx);
  if (!s) throw new Error("useStore outside provider");
  return s;
}

function applyTheme(settings: Settings | null) {
  const theme = settings?.general.theme ?? "light";
  const dark = theme === "dark" || (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.classList.toggle("dark", dark);
  document.documentElement.classList.toggle("reduce-motion", !!settings?.general.reduceMotion);
}

export function StoreProvider({ children }: { children: ReactNode }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [games, setGames] = useState<Game[] | null>(null);
  const [collection, setCollection] = useState<Collection | null>(null);
  const [collectionError, setCollectionError] = useState<string | null>(null);
  const [species, setSpecies] = useState<SpeciesInfo[]>([]);
  const [runningGameId, setRunningGameId] = useState<string | null>(null);
  const [lastScan, setLastScan] = useState<ScanReport | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [dataVersion, setDataVersion] = useState(0);
  const toastId = useRef(0);

  const toast = useCallback((tone: ToastTone, title: string, body?: string) => {
    const id = ++toastId.current;
    setToasts((t) => [...t.slice(-3), { id, tone, title, body }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), tone === "error" ? 9000 : 5000);
  }, []);

  const refreshGames = useCallback(async () => {
    try {
      setGames(await api.games());
    } catch (e) {
      toast("error", "Could not load the library", errorMessage(e));
    }
  }, [toast]);

  const refreshCollection = useCallback(async () => {
    try {
      setCollection(await api.collection());
      setCollectionError(null);
    } catch (e) {
      setCollectionError(errorMessage(e));
    }
  }, []);

  const saveSettings = useCallback(
    async (s: Settings) => {
      try {
        const saved = await api.saveSettings(s);
        setSettings(saved);
        applyTheme(saved);
      } catch (e) {
        toast("error", "Settings were not saved", errorMessage(e));
        throw e;
      }
    },
    [toast],
  );

  useEffect(() => {
    (async () => {
      try {
        const [i, s] = await Promise.all([api.appInfo(), api.settings()]);
        setInfo(i);
        setSettings(s);
        applyTheme(s);
        for (const n of i.notices) toast("info", "Recovery", n);
      } catch (e) {
        toast("error", "Pokémon Center failed to start", errorMessage(e));
      }
      refreshGames();
      refreshCollection();
      api.species().then(setSpecies).catch(() => {});
      api.runningGame().then((r) => setRunningGameId(r?.gameId ?? null)).catch(() => {});
    })();
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onScheme = () => setSettings((s) => (applyTheme(s), s));
    mq.addEventListener("change", onScheme);
    return () => mq.removeEventListener("change", onScheme);
  }, [refreshGames, refreshCollection, toast]);

  useEffect(() => {
    // Any failed fire-and-forget action (open folder, link…) becomes a visible message.
    const onRejection = (e: PromiseRejectionEvent) => {
      e.preventDefault();
      toast("error", "Something went wrong", errorMessage(e.reason));
    };
    window.addEventListener("unhandledrejection", onRejection);
    return () => window.removeEventListener("unhandledrejection", onRejection);
  }, [toast]);

  useEffect(() => {
    const unsubs = [
      listen<ScanReport>("library-changed", (e) => {
        setLastScan(e.payload);
        refreshGames();
        refreshCollection();
        if (e.payload.added.length) toast("success", `${e.payload.added.length} new game${e.payload.added.length > 1 ? "s" : ""} added`, e.payload.added.join(", "));
        for (const n of e.payload.notices) toast("info", "Library", n);
      }),
      listen("saves-changed", () => {
        refreshCollection();
        setDataVersion((v) => v + 1);
      }),
      listen("collection-changed", () => {
        refreshCollection();
        setDataVersion((v) => v + 1);
      }),
      listen<string>("game-started", (e) => setRunningGameId(e.payload)),
      listen<{ gameId: string; seconds: number; error: string | null }>("game-exited", (e) => {
        setRunningGameId(null);
        refreshGames();
        refreshCollection();
        setDataVersion((v) => v + 1);
        if (e.payload.error) toast("error", "The game closed with an error", e.payload.error);
        else toast("success", "Welcome back!", `Session saved (${Math.round(e.payload.seconds / 60)} min).`);
      }),
    ];
    return () => unsubs.forEach((p) => p.then((f) => f()));
  }, [refreshGames, refreshCollection, toast]);

  const value = useMemo<Store>(
    () => ({
      info,
      settings,
      saveSettings,
      games,
      refreshGames,
      collection,
      collectionError,
      refreshCollection,
      species,
      runningGameId,
      setRunningGameId,
      lastScan,
      toast,
      dataVersion,
    }),
    [info, settings, saveSettings, games, refreshGames, collection, collectionError, refreshCollection, species, runningGameId, lastScan, toast, dataVersion],
  );

  return (
    <Ctx.Provider value={value}>
      {children}
      <div className="pointer-events-none fixed bottom-6 right-6 z-[60] flex w-[380px] flex-col gap-3">
        {toasts.map((t) => (
            <div
              key={t.id}
              className="pc-pop-in pointer-events-auto flex gap-3 rounded-2xl border border-[var(--line)] bg-[var(--surface)] p-4 shadow-[var(--shadow-lift)]"
              role="status"
            >
              <span className={t.tone === "error" ? "text-red-500" : t.tone === "success" ? "text-mint-600" : "text-sky-500"}>
                {t.tone === "error" ? <TriangleAlert size={22} /> : t.tone === "success" ? <CheckCircle2 size={22} /> : <Info size={22} />}
              </span>
              <div className="min-w-0 flex-1">
                <div className="font-extrabold">{t.title}</div>
                {t.body && <div className="mt-0.5 line-clamp-4 text-sm text-[var(--ink-soft)]">{t.body}</div>}
              </div>
              <button tabIndex={-1} onClick={() => setToasts((x) => x.filter((y) => y.id !== t.id))} className="text-[var(--ink-faint)]" aria-label="Dismiss">
                <X size={18} />
              </button>
            </div>
          ))}
      </div>
    </Ctx.Provider>
  );
}

/** Small async helper for page-level loads. */
export function useAsync<T>(fn: () => Promise<T>, deps: unknown[]) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const reload = useCallback(async () => {
    setLoading(true);
    try {
      setData(await fn());
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoading(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  useEffect(() => {
    reload();
  }, [reload]);
  return { data, error, loading, reload, setData };
}
