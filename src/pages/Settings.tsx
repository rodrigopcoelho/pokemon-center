import { useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, CircleX, Cpu, Database, FolderOpen, Gauge, KeyRound, Palette, RefreshCw, Trophy, Wrench } from "lucide-react";
import { PageHeader } from "../components/Sidebar";
import { Badge, Button, Card, Field, Input, Notice, Segmented, Select, Skeleton, Switch } from "../components/ui";
import { api, errorMessage } from "../lib/api";
import { bytes, dateTime, platformLabel } from "../lib/format";
import { useAsync, useStore } from "../lib/store";
import type { EmulatorConfig, Platform, RaProfile, Settings } from "../lib/types";

type Tab = "general" | "emulators" | "ra" | "data" | "advanced";

export default function SettingsPage() {
  const [params, setParams] = useSearchParams();
  const tab = (params.get("tab") as Tab) ?? "general";
  const { settings } = useStore();
  return (
    <div>
      <PageHeader eyebrow="Preferences" title="Settings" />
      <Segmented
        className="mb-6"
        value={tab}
        onChange={(t) => setParams({ tab: t }, { replace: true })}
        options={[
          { value: "general", label: "General", icon: <Palette size={16} /> },
          { value: "emulators", label: "Emulators", icon: <Cpu size={16} /> },
          { value: "ra", label: "RetroAchievements", icon: <Trophy size={16} /> },
          { value: "data", label: "Data", icon: <Database size={16} /> },
          { value: "advanced", label: "Advanced", icon: <Wrench size={16} /> },
        ]}
      />
      {!settings ? (
        <Skeleton className="h-96" />
      ) : tab === "general" ? (
        <General />
      ) : tab === "emulators" ? (
        <Emulators />
      ) : tab === "ra" ? (
        <RetroAchievements />
      ) : tab === "data" ? (
        <DataTab />
      ) : (
        <Advanced />
      )}
    </div>
  );
}

function useSettingsDraft() {
  const { settings, saveSettings, toast } = useStore();
  const update = async (fn: (s: Settings) => void) => {
    if (!settings) return;
    const next: Settings = structuredClone(settings);
    fn(next);
    try {
      await saveSettings(next);
    } catch {
      /* toast shown by store */
    }
  };
  return { settings: settings!, update, toast };
}

function General() {
  const { settings, update, toast } = useSettingsDraft();
  const { info } = useStore();
  const [name, setName] = useState(settings.general.trainerName);
  const g = settings.general;
  const chooseLocation = async () => {
    const dir = await openDialog({ directory: true, multiple: false });
    if (!dir || Array.isArray(dir)) return;
    try {
      toast("info", "Library location", await api.setLibraryLocation(dir));
    } catch (e) {
      toast("error", "Could not change location", errorMessage(e));
    }
  };
  return (
    <div className="grid gap-5 lg:grid-cols-2">
      <Card className="space-y-4 p-6">
        <h3 className="text-lg font-black">Appearance</h3>
        <Field label="Theme">
          <Segmented
            value={g.theme}
            onChange={(v) => update((s) => (s.general.theme = v))}
            options={[
              { value: "light", label: "Light" },
              { value: "dark", label: "Dark" },
              { value: "system", label: "System" },
            ]}
          />
        </Field>
        <Field label="Language" hint="More languages are planned; all text is centralized for translation.">
          <Select value={g.language} onChange={(e) => update((s) => (s.general.language = e.target.value))}>
            <option value="en">English</option>
          </Select>
        </Field>
        <Field label="Trainer name" hint="Shown on the Home screen. Leave empty to use the name from your saves.">
          <div className="flex gap-2">
            <Input value={name} onChange={(e) => setName(e.target.value)} maxLength={20} className="flex-1" />
            <Button onClick={() => update((s) => (s.general.trainerName = name.trim()))}>Save</Button>
          </div>
        </Field>
        <Switch checked={g.reduceMotion} onChange={(v) => update((s) => (s.general.reduceMotion = v))} label="Reduce motion" description="Turns off page and card animations." />
      </Card>
      <Card className="space-y-2 p-6">
        <h3 className="mb-2 text-lg font-black">Library</h3>
        <Field label="Library location" hint="Everything personal lives here. Changing it applies after a restart; existing files are not moved.">
          <div className="flex gap-2">
            <div className="flex-1 truncate rounded-2xl bg-[var(--surface-2)] px-4 py-3 font-mono text-xs">{info?.paths.root}</div>
            <Button icon={<FolderOpen size={16} />} onClick={() => info && api.openFolder(info.paths.root)} aria-label="Open folder" />
          </div>
        </Field>
        <div className="flex gap-2 pb-2">
          <Button size="sm" onClick={chooseLocation}>
            Change location…
          </Button>
          <Button size="sm" variant="ghost" onClick={async () => toast("info", "Library location", await api.setLibraryLocation(null))}>
            Reset to Documents
          </Button>
        </div>
        <Switch checked={g.autoDetectRoms} onChange={(v) => update((s) => (s.general.autoDetectRoms = v))} label="Detect new ROMs automatically" description="Watches the Games folder and adds games as soon as they appear." />
        <Switch checked={g.autoOrganize} onChange={(v) => update((s) => (s.general.autoOrganize = v))} label="Organize files" description="Moves ROMs into the right platform folder and saves into Saves/. Files are never modified or overwritten." />
        <Switch checked={g.autoMetadata} onChange={(v) => update((s) => (s.general.autoMetadata = v))} label="Download artwork" description="Box art from libretro-thumbnails and sprites from PokéAPI, cached locally. Nothing personal is sent." />
      </Card>
    </div>
  );
}

function Emulators() {
  const { toast } = useStore();
  const status = useAsync(() => api.emulatorStatus(), []);
  const [cfg, setCfg] = useState<EmulatorConfig | null>(null);
  useEffect(() => {
    api.emulatorConfig().then(setCfg).catch(() => {});
  }, []);
  const save = async (next: EmulatorConfig) => {
    try {
      setCfg(await api.saveEmulatorConfig(next));
      status.reload();
      toast("success", "Emulator settings saved");
    } catch (e) {
      toast("error", "Not saved", errorMessage(e));
    }
  };
  if (!cfg || !status.data) return <Skeleton className="h-96" />;
  const st = status.data;
  const pickExe = async () => {
    const f = await openDialog({ multiple: false });
    if (f && !Array.isArray(f)) save({ ...cfg, retroarchPath: f });
  };
  const pickCores = async () => {
    const d = await openDialog({ directory: true, multiple: false });
    if (d && !Array.isArray(d)) save({ ...cfg, coresDir: d });
  };
  const platforms: Platform[] = ["gameBoy", "gameBoyColor", "gameBoyAdvance", "nintendoDs", "nintendo3ds"];
  return (
    <div className="grid gap-5 lg:grid-cols-2">
      <Card className="space-y-4 p-6">
        <div className="flex items-center justify-between">
          <h3 className="text-lg font-black">RetroArch</h3>
          <Button size="sm" variant="ghost" icon={<RefreshCw size={16} />} onClick={status.reload}>
            Detect again
          </Button>
        </div>
        {st.active ? (
          <Notice tone="mint" icon={<CheckCircle2 size={18} />}>
            Using {st.active.label}
          </Notice>
        ) : (
          <Notice tone="red" icon={<CircleX size={18} />}>
            <div className="font-black">RetroArch not found</div>
            {st.guidance.map((g) => (
              <div key={g}>• {g}</div>
            ))}
          </Notice>
        )}
        <Field label="Installation">
          <Select value={cfg.retroarchPath ?? ""} onChange={(e) => save({ ...cfg, retroarchPath: e.target.value || null })} className="w-full">
            <option value="">Automatic{st.installs[0] ? ` (${st.installs[0].label})` : ""}</option>
            {st.installs.map((i) => (
              <option key={i.selector} value={i.selector}>
                {i.label}
              </option>
            ))}
            {cfg.retroarchPath && !st.installs.some((i) => i.selector === cfg.retroarchPath) && <option value={cfg.retroarchPath}>{cfg.retroarchPath}</option>}
          </Select>
        </Field>
        <Button size="sm" onClick={pickExe}>
          Choose executable…
        </Button>
        <Field label="Core directory" hint={st.active?.coresDir ?? "Not set"}>
          <div className="flex gap-2">
            <Button size="sm" onClick={pickCores}>
              Choose folder…
            </Button>
            {cfg.coresDir && (
              <Button size="sm" variant="ghost" onClick={() => save({ ...cfg, coresDir: null })}>
                Use automatic
              </Button>
            )}
          </div>
        </Field>
        <Switch
          checked={cfg.centralizeSaves}
          onChange={(v) => save({ ...cfg, centralizeSaves: v })}
          label="Keep saves in Pokémon Center"
          description="Points RetroArch's save and state folders at Documents/Pokemon Center/Saves for games launched from here."
        />
        <Switch checked={cfg.fullscreen} onChange={(v) => save({ ...cfg, fullscreen: v })} label="Launch fullscreen" />
      </Card>
      <Card className="space-y-4 p-6">
        <h3 className="text-lg font-black">Cores ({st.cores.length} installed)</h3>
        {platforms.map((p) => {
          const options = st.cores.filter((c) => c.platforms.includes(p) || c.platforms.length === 0);
          const recommended = st.knownCores.filter((k) => k.platforms.includes(p)).map((k) => k.name);
          return (
            <Field key={p} label={platformLabel[p]} hint={`Recommended: ${recommended.join(", ")}`}>
              <Select
                value={cfg.coreByPlatform[p] ?? ""}
                onChange={(e) => save({ ...cfg, coreByPlatform: { ...cfg.coreByPlatform, [p]: e.target.value } })}
                className="w-full"
              >
                <option value="">Automatic</option>
                {options.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </Select>
            </Field>
          );
        })}
        <Notice>Install cores in RetroArch: Main Menu → Online Updater → Core Downloader. On Steam Deck, mGBA (GBA), Gambatte (GB/GBC) and melonDS DS (DS) work great.</Notice>
      </Card>
    </div>
  );
}

function RetroAchievements() {
  const { settings, update, toast } = useSettingsDraft();
  const [user, setUser] = useState(settings.retroachievements.username);
  const [key, setKey] = useState(settings.retroachievements.apiKey);
  const [profile, setProfile] = useState<RaProfile | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const saveAndTest = async () => {
    setBusy(true);
    setErr(null);
    await update((s) => {
      s.retroachievements.username = user.trim();
      s.retroachievements.apiKey = key.trim();
    });
    try {
      setProfile(await api.raTest());
      toast("success", "Connected to RetroAchievements");
    } catch (e) {
      setProfile(null);
      setErr(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card className="max-w-2xl space-y-4 p-6">
      <h3 className="text-lg font-black">Account</h3>
      <p className="text-sm text-[var(--ink-soft)]">
        Your Web API key is on retroachievements.org under Settings → Keys. It is stored only in your local settings file and is sent only to
        retroachievements.org.
      </p>
      <Field label="Username">
        <Input value={user} onChange={(e) => setUser(e.target.value)} autoComplete="off" />
      </Field>
      <Field label="Web API key">
        <Input value={key} onChange={(e) => setKey(e.target.value)} type="password" icon={<KeyRound size={18} />} autoComplete="off" />
      </Field>
      <div className="flex gap-2">
        <Button variant="primary" loading={busy} onClick={saveAndTest}>
          Save & test connection
        </Button>
        <Button variant="ghost" onClick={() => api.openExternal("https://retroachievements.org/settings")}>
          Get my key
        </Button>
      </div>
      {profile && (
        <Notice tone="mint" icon={<CheckCircle2 size={18} />}>
          Connected as <b>{profile.user}</b> · {profile.totalPoints} points{profile.memberSince ? ` · member since ${profile.memberSince.slice(0, 10)}` : ""}
        </Notice>
      )}
      {err && (
        <Notice tone="red" icon={<CircleX size={18} />}>
          {err}
        </Notice>
      )}
    </Card>
  );
}

function DataTab() {
  const { toast, info, settings } = useStore();
  const { update } = useSettingsDraft();
  const diag = useAsync(() => api.diagnostics(), []);
  const backups = useAsync(() => api.backups(null), []);
  const { games } = useStore();
  const title = (id: string | null) => games?.find((g) => g.id === id)?.title ?? id ?? "—";
  return (
    <div className="space-y-5">
      <div className="grid gap-5 lg:grid-cols-2">
        <Card className="space-y-3 p-6">
          <h3 className="text-lg font-black">Backups</h3>
          <Switch
            checked={settings!.data.backupBeforeLaunch}
            onChange={(v) => update((s) => (s.data.backupBeforeLaunch = v))}
            label="Back up saves before every launch"
          />
          <Field label="Automatic backups kept per game" hint="Manual and transfer backups are never deleted automatically.">
            <Select value={settings!.data.automaticBackupsPerGame} onChange={(e) => update((s) => (s.data.automaticBackupsPerGame = Number(e.target.value)))}>
              {[5, 10, 20, 50, 100].map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </Select>
          </Field>
          <Button icon={<FolderOpen size={16} />} onClick={() => info && api.openFolder(info.paths.backups)}>
            Open backups folder
          </Button>
        </Card>
        <Card className="space-y-3 p-6">
          <h3 className="text-lg font-black">Database</h3>
          <div className="text-sm text-[var(--ink-soft)]">Schema v{diag.data?.databaseVersion ?? "…"} · {info?.paths.db}</div>
          <div className="flex flex-wrap gap-2">
            <Button
              onClick={async () => {
                try {
                  toast("success", "Integrity check", await api.checkDatabase());
                } catch (e) {
                  toast("error", "Check failed", errorMessage(e));
                }
              }}
            >
              Check integrity
            </Button>
            <Button
              onClick={async () => {
                try {
                  const p = await api.backupDatabase();
                  toast("success", "Database backed up", p);
                } catch (e) {
                  toast("error", "Backup failed", errorMessage(e));
                }
              }}
            >
              Back up database
            </Button>
          </div>
          <h3 className="pt-2 text-lg font-black">Pokémon import / export</h3>
          <p className="text-sm text-[var(--ink-soft)]">
            Export a Vault Pokémon (.pk1–.pk7, PKHeX-compatible for Gen III+) from the Vault screen. To import, place .pk1–.pk7 files in the Vault folder and press Import there. Imports that
            would duplicate a Pokémon already in a save or the Vault are refused.
          </p>
          <Button icon={<FolderOpen size={16} />} onClick={() => info && api.openFolder(info.paths.vaultPokemon)}>
            Open Vault folder
          </Button>
        </Card>
      </div>
      <Card className="p-6">
        <h3 className="mb-4 text-lg font-black">Storage</h3>
        {!diag.data ? (
          <Skeleton className="h-24" />
        ) : (
          <div className="grid grid-cols-2 gap-3 md:grid-cols-3">
            {diag.data.storage.map((s) => (
              <button key={s.label} onClick={() => api.openFolder(s.path)} className="rounded-2xl bg-[var(--surface-2)] px-4 py-3 text-left">
                <div className="text-xs font-extrabold uppercase tracking-wide text-[var(--ink-faint)]">{s.label}</div>
                <div className="text-lg font-black">{bytes(s.bytes)}</div>
                <div className="text-xs text-[var(--ink-soft)]">{s.files} files</div>
              </button>
            ))}
          </div>
        )}
      </Card>
      <Card className="divide-y divide-[var(--line)]">
        <div className="px-5 py-4 font-black">All backups ({backups.data?.length ?? 0})</div>
        {(backups.data ?? []).slice(0, 50).map((b) => (
          <div key={b.id} className="flex items-center gap-3 px-5 py-3 text-sm">
            <div className="min-w-0 flex-1">
              <div className="font-bold">{title(b.gameId)}</div>
              <div className="text-[var(--ink-soft)]">
                {dateTime(b.createdAt)} · {bytes(b.size)}
              </div>
            </div>
            <Badge tone={b.reason === "pre-transfer" ? "red" : b.reason === "manual" ? "mint" : "neutral"}>{b.reason}</Badge>
            <Button size="sm" variant="ghost" onClick={() => api.revealPath(b.backupPath)} disabled={!b.exists} aria-label="Show file">
              <FolderOpen size={16} />
            </Button>
          </div>
        ))}
        {(backups.data?.length ?? 0) > 50 && <div className="px-5 py-3 text-sm text-[var(--ink-soft)]">Restore individual backups from each game's Saves tab.</div>}
      </Card>
    </div>
  );
}

function Advanced() {
  const { update, settings } = useSettingsDraft();
  const { info } = useStore();
  const diag = useAsync(() => api.diagnostics(), []);
  return (
    <div className="space-y-5">
      <Card className="p-6">
        <h3 className="mb-1 text-lg font-black">Supported game formats</h3>
        <p className="mb-4 text-sm text-[var(--ink-soft)]">Only formats whose parsing, writing and transfers are implemented and tested are marked as supported.</p>
        <div className="overflow-hidden rounded-2xl border border-[var(--line)]">
          <table className="w-full text-sm">
            <thead className="bg-[var(--surface-2)] text-left text-xs uppercase tracking-wide text-[var(--ink-faint)]">
              <tr>
                <th className="px-4 py-2.5">Gen</th>
                <th className="px-4 py-2.5">Games</th>
                <th className="px-4 py-2.5">Read</th>
                <th className="px-4 py-2.5">Write</th>
                <th className="px-4 py-2.5">Transfer</th>
                <th className="px-4 py-2.5">Notes</th>
              </tr>
            </thead>
            <tbody>
              {(diag.data?.capabilities ?? []).map((c) => (
                <tr key={c.generation} className="border-t border-[var(--line)]">
                  <td className="px-4 py-2.5 font-black">{c.generation}</td>
                  <td className="px-4 py-2.5">
                    <div className="font-bold">{c.games}</div>
                    <div className="text-xs text-[var(--ink-faint)]">{c.platform}</div>
                  </td>
                  {[c.read, c.write, c.transfer].map((v, i) => (
                    <td key={i} className="px-4 py-2.5">
                      {v ? <CheckCircle2 size={18} className="text-mint-600" /> : <CircleX size={18} className="text-[var(--ink-faint)]" />}
                    </td>
                  ))}
                  <td className="px-4 py-2.5 text-[var(--ink-soft)]">{c.notes}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Card>
      <div className="grid gap-5 lg:grid-cols-2">
        <Card className="space-y-2 p-6">
          <h3 className="mb-2 text-lg font-black">Options</h3>
          <Switch checked={settings.advanced.verboseLogs} onChange={(v) => update((s) => (s.advanced.verboseLogs = v))} label="Verbose logging" description="Applies after restart." />
          <Switch
            checked={settings.advanced.experimental}
            onChange={(v) => update((s) => (s.advanced.experimental = v))}
            label="Experimental features"
            description="Reserved for features still being tested. Nothing experimental touches your saves."
          />
        </Card>
        <Card className="space-y-2 p-6">
          <h3 className="mb-2 flex items-center gap-2 text-lg font-black">
            <Gauge size={20} /> Diagnostics
          </h3>
          {diag.data ? (
            <div className="grid grid-cols-2 gap-2 text-sm">
              {Object.entries(diag.data.counts).map(([k, v]) => (
                <div key={k} className="flex justify-between rounded-xl bg-[var(--surface-2)] px-3 py-2">
                  <span className="text-[var(--ink-soft)]">{k}</span>
                  <b>{v}</b>
                </div>
              ))}
              <div className="col-span-2 flex justify-between rounded-xl bg-[var(--surface-2)] px-3 py-2">
                <span className="text-[var(--ink-soft)]">RetroArch running</span>
                <b>{diag.data.retroarchRunning ? "yes" : "no"}</b>
              </div>
              <div className="col-span-2 flex justify-between rounded-xl bg-[var(--surface-2)] px-3 py-2">
                <span className="text-[var(--ink-soft)]">Version / OS</span>
                <b>
                  {info?.version} / {info?.os}
                </b>
              </div>
            </div>
          ) : (
            <Skeleton className="h-24" />
          )}
          <Button size="sm" icon={<FolderOpen size={16} />} onClick={() => info && api.openFolder(info.paths.logs)}>
            Open logs folder
          </Button>
        </Card>
      </div>
      <Card className="p-6">
        <div className="mb-3 flex items-center justify-between">
          <h3 className="text-lg font-black">Recent log</h3>
          <Button size="sm" variant="ghost" icon={<RefreshCw size={16} />} onClick={diag.reload}>
            Refresh
          </Button>
        </div>
        <pre className="max-h-80 overflow-auto rounded-2xl bg-navy-900 p-4 font-mono text-xs leading-relaxed text-cream-100 select-text">
          {(diag.data?.logTail ?? []).join("\n") || "No log entries yet."}
        </pre>
      </Card>
    </div>
  );
}
