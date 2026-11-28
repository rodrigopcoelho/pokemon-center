import { useCallback, useEffect, useMemo, useState } from "react";
import { useNavigate, useParams } from "react-router-dom";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  ArchiveRestore,
  ArrowLeft,
  ArrowLeftRight,
  CheckCircle2,
  Clock,
  Cpu,
  FileUp,
  FolderOpen,
  Heart,
  Info,
  Play,
  Save,
  ShieldCheck,
  Trash2,
  Trophy,
  Wrench,
} from "lucide-react";
import { AchievementsPanel } from "../components/achievements";
import { GameCover } from "../components/game";
import { BoxSlot, PokemonTile } from "../components/pokemon";
import { Badge, Button, Card, Dialog, EmptyState, Field, Input, Notice, Progress, Segmented, Select, Skeleton, Spinner, Switch } from "../components/ui";
import { api, errorMessage } from "../lib/api";
import { bytes, dateTime, duration, platformLabel, playTime, relativeTime, roman } from "../lib/format";
import { useAsync, useStore } from "../lib/store";
import type { BackupRecord, CatalogEntry, GameDetail as Detail, GameOverrides, RaGameProgress, SaveContents } from "../lib/types";

type Tab = "overview" | "pokemon" | "achievements" | "saves" | "setup";

export default function GameDetail() {
  const { id = "" } = useParams();
  const navigate = useNavigate();
  const { toast, refreshGames, runningGameId, setRunningGameId, dataVersion } = useStore();
  const { data, error, reload } = useAsync(() => api.gameDetail(id), [id, runningGameId, dataVersion]);
  const [tab, setTab] = useState<Tab>("overview");
  const [launching, setLaunching] = useState(false);

  if (error) return <EmptyState icon={<AlertTriangle size={28} />} title="Game not found">{error}</EmptyState>;
  if (!data) return <Skeleton className="h-[420px]" />;
  const g = data.game;
  const running = runningGameId === g.id;

  const play = async () => {
    setLaunching(true);
    try {
      await api.launch(g.id);
      setRunningGameId(g.id);
      toast("success", `${g.title} is starting`, "Have a great adventure! Your save is backed up first.");
    } catch (e) {
      toast("error", "Could not launch the game", errorMessage(e));
      reload();
    } finally {
      setLaunching(false);
    }
  };

  const toggle = async (what: "favorite" | "completed") => {
    try {
      if (what === "favorite") await api.setFavorite(g.id, !g.favorite);
      else await api.setCompleted(g.id, !g.completed);
      await Promise.all([reload(), refreshGames()]);
    } catch (e) {
      toast("error", "Update failed", errorMessage(e));
    }
  };

  return (
    <div>
      <Button variant="ghost" size="sm" icon={<ArrowLeft size={18} />} onClick={() => navigate(-1)} className="mb-4 -ml-2">
        Back
      </Button>

      {/* Hero */}
      <div
        className="relative mb-8 overflow-hidden rounded-[2rem] border border-[var(--line)] p-7 text-white shadow-[var(--shadow-lift)]"
        style={{ background: `linear-gradient(135deg, ${g.accent ?? "#34436b"} 0%, #141d38 85%)` }}
      >
        <div className="absolute inset-0 opacity-[0.08]" style={{ backgroundImage: "radial-gradient(circle, white 2px, transparent 2.5px)", backgroundSize: "26px 26px" }} />
        <div className="relative flex flex-wrap gap-8">
          <div className="pc-pop-in w-56 shrink-0">
            <GameCover game={g} className="aspect-square shadow-2xl" rounded="rounded-3xl" />
          </div>
          <div className="min-w-[320px] flex-1">
            <div className="flex flex-wrap gap-2">
              <Badge className="bg-white/15 text-white">{platformLabel[g.platform]}</Badge>
              {g.generation && <Badge className="bg-white/15 text-white">Generation {roman(g.generation)}</Badge>}
              {g.region && <Badge className="bg-white/15 text-white">{g.region}</Badge>}
              {g.headerCode && <Badge className="bg-white/15 text-white">{g.headerCode}</Badge>}
              {g.hack && <Badge tone="gold">ROM hack of {g.baseTitle ?? "an unknown game"}</Badge>}
              {!g.identified && <Badge tone="gold">Unidentified — fix in Setup</Badge>}
            </div>
            <h1 className="mt-3 text-[42px] font-black leading-[1.05] tracking-tight">{g.title}</h1>
            <div className="mt-2 text-[15px] font-semibold text-white/80">
              {g.releaseDate ? new Date(g.releaseDate).toLocaleDateString(undefined, { dateStyle: "long" }) : g.year ?? "Unknown release"}
              {g.developer && ` · ${g.developer}`}
            </div>
            {g.description && <p className="mt-4 max-w-2xl text-[16px] leading-relaxed text-white/90">{g.description}</p>}
            <div className="mt-6 flex flex-wrap items-center gap-3">
              {running ? (
                <Button variant="mint" size="xl" disabled icon={<Spinner className="h-5 w-5" />}>
                  PLAYING…
                </Button>
              ) : (
                <Button
                  variant="primary"
                  size="xl"
                  icon={<Play size={26} fill="currentColor" />}
                  onClick={play}
                  loading={launching}
                  disabled={!data.launch.ready || !!runningGameId}
                  data-nav-default
                  className="pc-pulse"
                >
                  PLAY GAME
                </Button>
              )}
              <Button
                size="lg"
                variant={g.favorite ? "primary" : "secondary"}
                icon={<Heart size={20} fill={g.favorite ? "currentColor" : "none"} />}
                onClick={() => toggle("favorite")}
                aria-pressed={g.favorite}
              >
                {g.favorite ? "Favorite" : "Add to favorites"}
              </Button>
              <Button size="lg" icon={<CheckCircle2 size={20} />} variant={g.completed ? "mint" : "secondary"} onClick={() => toggle("completed")} aria-pressed={g.completed}>
                {g.completed ? "Completed" : "Mark completed"}
              </Button>
            </div>
          </div>
        </div>
      </div>

      {!data.launch.ready && !running && <LaunchProblems detail={data} />}

      <Segmented
        className="mb-6"
        value={tab}
        onChange={setTab}
        options={[
          { value: "overview", label: "Overview", icon: <Info size={16} /> },
          { value: "pokemon", label: "Pokémon", icon: <ArrowLeftRight size={16} /> },
          { value: "achievements", label: "Achievements", icon: <Trophy size={16} /> },
          { value: "saves", label: "Saves & backups", icon: <Save size={16} /> },
          { value: "setup", label: "Setup", icon: <Wrench size={16} /> },
        ]}
      />

      {tab === "overview" && <Overview detail={data} />}
      {tab === "pokemon" && <SavePokemon detail={data} />}
      {tab === "achievements" && <GameAchievements gameId={g.id} />}
      {tab === "saves" && <SavesTab detail={data} onChanged={reload} />}
      {tab === "setup" && <SetupTab detail={data} onChanged={() => (reload(), refreshGames())} />}
    </div>
  );
}

function LaunchProblems({ detail }: { detail: Detail }) {
  return (
    <Notice tone="red" icon={<AlertTriangle size={20} />} className="mb-6">
      <div className="font-extrabold">This game can't be launched yet</div>
      <ul className="mt-1 list-disc space-y-0.5 pl-5 font-medium">
        {detail.launch.problems.map((p) => (
          <li key={p}>{p}</li>
        ))}
      </ul>
      {detail.launch.guidance.length > 0 && (
        <div className="mt-2 font-medium">
          <div className="font-extrabold">How to fix it</div>
          <ul className="list-disc space-y-0.5 pl-5">
            {detail.launch.guidance.map((p) => (
              <li key={p}>{p}</li>
            ))}
          </ul>
        </div>
      )}
    </Notice>
  );
}

function Overview({ detail }: { detail: Detail }) {
  const g = detail.game;
  const s = detail.saveSummary;
  return (
    <div className="grid gap-5 lg:grid-cols-[1.25fr_1fr]">
      <Card className="p-6">
        <h3 className="mb-4 text-lg font-black">Your save</h3>
        {s ? (
          <div className="space-y-5">
            <div className="flex items-center gap-4">
              <div className="grid h-14 w-14 place-items-center rounded-2xl bg-red-50 text-2xl font-black text-red-500 dark:bg-red-700/20">
                {s.trainer.name.slice(0, 1) || "?"}
              </div>
              <div>
                <div className="text-xl font-black">{s.trainer.name || "Trainer"}</div>
                <div className="text-sm text-[var(--ink-soft)]">
                  ID {s.trainer.tid.toString().padStart(5, "0")} · {s.layout} · in-game time {playTime(s.trainer.playTimeMinutes)}
                </div>
              </div>
            </div>
            <div className="grid grid-cols-3 gap-3">
              <Mini label="Pokémon" value={s.pokemonCount} sub={`${s.partyCount} in party`} />
              {s.dexTotal > 0 ? (
                <>
                  <Mini label="Caught (Dex)" value={s.dexOwned} sub={`of ${s.dexTotal}`} />
                  <Mini label="Seen" value={s.dexSeen} />
                </>
              ) : (
                <>
                  <Mini label="In party" value={s.partyCount} />
                  <Mini label="In PC" value={s.boxCount} />
                </>
              )}
            </div>
            {s.dexTotal > 0 && (
              <div>
                <div className="mb-1.5 flex justify-between text-sm font-bold">
                  <span>Pokédex completion</span>
                  <span>{((s.dexOwned / s.dexTotal) * 100).toFixed(1)}%</span>
                </div>
                <Progress value={(s.dexOwned / s.dexTotal) * 100} tone="mint" className="h-3" />
              </div>
            )}
            {s.warnings.map((w) => (
              <Notice key={w} tone="gold">
                {w}
              </Notice>
            ))}
            {s.readOnly && (
              <Notice icon={<Info size={18} />}>
                <b>Read-only:</b> {s.readOnly}
              </Notice>
            )}
          </div>
        ) : detail.saveError ? (
          <Notice tone="red" icon={<AlertTriangle size={18} />}>
            The save could not be read: {detail.saveError}
          </Notice>
        ) : detail.save ? (
          <Notice icon={<Info size={18} />}>
            A save file exists ({bytes(detail.save.size)}), but reading {g.title} saves is not supported yet. See Settings → Advanced for supported formats.
          </Notice>
        ) : (
          <div className="text-[15px] text-[var(--ink-soft)]">
            No save file yet. Start the game and save in-game — RetroArch will write it to
            <div className="mt-2 break-all rounded-xl bg-[var(--surface-2)] px-3 py-2 font-mono text-xs">{detail.expectedSavePath}</div>
          </div>
        )}
      </Card>
      <Card className="p-6">
        <h3 className="mb-4 text-lg font-black">Play history</h3>
        <div className="grid grid-cols-2 gap-3">
          <Mini label="Time played" value={duration(g.playSeconds)} icon={<Clock size={16} />} />
          <Mini label="Last played" value={relativeTime(g.lastPlayed)} />
          <Mini label="Launches" value={g.launchCount} />
          <Mini label="Emulator core" value={detail.launch.core?.name ?? "—"} icon={<Cpu size={16} />} />
        </div>
        {detail.sessions.length > 0 && (
          <div className="mt-5 space-y-1.5">
            {detail.sessions.slice(0, 5).map((s) => (
              <div key={s.id} className="flex justify-between rounded-xl bg-[var(--surface-2)] px-3 py-2 text-sm">
                <span className="font-semibold">{dateTime(s.startedAt)}</span>
                <span className={s.error ? "text-red-500" : "text-[var(--ink-soft)]"}>{s.error ? "Failed" : duration(s.seconds ?? 0)}</span>
              </div>
            ))}
          </div>
        )}
        <div className="mt-5 text-xs text-[var(--ink-faint)]">
          File: {g.fileName} · {bytes(g.size)}
        </div>
      </Card>
    </div>
  );
}

function Mini({ label, value, sub, icon }: { label: string; value: React.ReactNode; sub?: string; icon?: React.ReactNode }) {
  return (
    <div className="rounded-2xl bg-[var(--surface-2)] px-4 py-3">
      <div className="flex items-center gap-1.5 text-xs font-extrabold uppercase tracking-wide text-[var(--ink-faint)]">
        {icon}
        {label}
      </div>
      <div className="truncate text-lg font-black">{value}</div>
      {sub && <div className="text-xs text-[var(--ink-soft)]">{sub}</div>}
    </div>
  );
}

function SavePokemon({ detail }: { detail: Detail }) {
  const navigate = useNavigate();
  const { dataVersion } = useStore();
  const [contents, setContents] = useState<SaveContents | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [box, setBox] = useState(0);
  useEffect(() => {
    if (!detail.save || detail.saveSupport !== "supported") return;
    api.saveContents(detail.game.id).then(setContents).catch((e) => setErr(errorMessage(e)));
  }, [detail.game.id, detail.save, detail.saveSupport, dataVersion]);

  if (detail.saveSupport !== "supported")
    return <EmptyState icon={<Info size={28} />} title="Not supported yet">Reading Pokémon from {detail.game.title} saves is not implemented yet.</EmptyState>;
  if (!detail.save) return <EmptyState icon={<Save size={28} />} title="No save yet">Play and save in-game first.</EmptyState>;
  if (err) return <Notice tone="red">{err}</Notice>;
  if (!contents) return <Skeleton className="h-80" />;
  const b = contents.save.boxes[box];
  const open = (key: string) => navigate(`/pokemon/${encodeURIComponent(key)}`);
  const slotKey = (loc: { kind: string; index?: number; boxIndex?: number; slot?: number }) =>
    `save:${detail.game.id}:${loc.kind === "party" ? `p${loc.index}` : `b${loc.boxIndex}s${loc.slot}`}`;
  return (
    <div className="space-y-6">
      <section>
        <h3 className="mb-3 text-lg font-black">Party</h3>
        <div className="grid grid-cols-3 gap-4 lg:grid-cols-6">
          {contents.save.party.map((m) => (
            <PokemonTile key={m.locationLabel} p={m.pokemon} onClick={() => open(slotKey(m.location as never))} />
          ))}
        </div>
      </section>
      <section>
        <div className="mb-3 flex flex-wrap items-center gap-3">
          <h3 className="text-lg font-black">PC boxes</h3>
          <Select value={box} onChange={(e) => setBox(Number(e.target.value))} aria-label="Box">
            {contents.save.boxes.map((bx) => (
              <option key={bx.index} value={bx.index}>
                {bx.name} ({bx.slots.filter(Boolean).length}/30)
              </option>
            ))}
          </Select>
          <Button size="sm" variant="ghost" icon={<ArrowLeftRight size={16} />} onClick={() => navigate(`/transfer?from=${detail.game.id}`)} className="ml-auto">
            Transfer from this game
          </Button>
        </div>
        <Card className="p-4">
          <div className="grid grid-cols-6 gap-2.5">
            {b.slots.map((s, i) => (
              <BoxSlot key={i} p={s?.pokemon ?? null} onClick={s ? () => open(slotKey(s.location as never)) : undefined} />
            ))}
          </div>
        </Card>
      </section>
    </div>
  );
}

export function GameAchievements({ gameId }: { gameId: string }) {
  const { settings } = useStore();
  const [p, setP] = useState<RaGameProgress | null | undefined>(undefined);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const configured = !!settings?.retroachievements.username && !!settings?.retroachievements.apiKey;
  const load = useCallback(
    async (refresh: boolean) => {
      setBusy(true);
      try {
        setP(await api.gameAchievements(gameId, refresh));
        setErr(null);
      } catch (e) {
        setErr(errorMessage(e));
      } finally {
        setBusy(false);
      }
    },
    [gameId],
  );
  useEffect(() => {
    if (configured) load(false);
  }, [configured, load]);
  if (!configured)
    return (
      <EmptyState icon={<Trophy size={28} />} title="Connect RetroAchievements">
        Add your RetroAchievements username and Web API key in Settings → RetroAchievements to see your progress here.
      </EmptyState>
    );
  if (err) return <Notice tone="red">{err}</Notice>;
  if (p === undefined) return <Skeleton className="h-64" />;
  if (p === null)
    return (
      <EmptyState icon={<Trophy size={28} />} title="No achievement set found">
        RetroAchievements has no set matching this ROM. If you know the game ID, enter it in the Setup tab.
      </EmptyState>
    );
  return <AchievementsPanel progress={p} onRefresh={() => load(true)} refreshing={busy} />;
}

function SavesTab({ detail, onChanged }: { detail: Detail; onChanged: () => void }) {
  const { toast } = useStore();
  const { data: backups, reload } = useAsync(() => api.backups(detail.game.id), [detail.game.id, detail.save?.modified]);
  const [confirm, setConfirm] = useState<BackupRecord | null>(null);
  const [busy, setBusy] = useState(false);

  const backupNow = async () => {
    try {
      await api.createBackup(detail.game.id);
      toast("success", "Backup created");
      reload();
    } catch (e) {
      toast("error", "Backup failed", errorMessage(e));
    }
  };
  const restore = async (b: BackupRecord) => {
    setBusy(true);
    try {
      await api.restoreBackup(b.id);
      toast("success", "Save restored", "Your previous save was backed up first, so this can be undone.");
      setConfirm(null);
      reload();
      onChanged();
    } catch (e) {
      toast("error", "Restore failed", errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  const importSave = async () => {
    const file = await openDialog({ multiple: false, filters: [{ name: "Save files", extensions: ["sav", "srm", "dsv"] }] });
    if (!file || Array.isArray(file)) return;
    try {
      await api.importSave(detail.game.id, file);
      toast("success", "Save imported", detail.save ? "The previous save was backed up first." : undefined);
      reload();
      onChanged();
    } catch (e) {
      toast("error", "Import failed", errorMessage(e));
    }
  };

  return (
    <div className="space-y-5">
      <Card className="flex flex-wrap items-center gap-4 p-5">
        <div className="grid h-12 w-12 place-items-center rounded-2xl bg-mint-100 text-mint-600 dark:bg-mint-600/20">
          <ShieldCheck size={24} />
        </div>
        <div className="min-w-[260px] flex-1">
          <div className="font-black">{detail.save ? detail.save.fileName : "No save file yet"}</div>
          <div className="text-sm text-[var(--ink-soft)]">
            {detail.save ? `${bytes(detail.save.size)} · modified ${relativeTime(detail.save.modified)}` : detail.expectedSavePath}
          </div>
        </div>
        {detail.save && (
          <Button icon={<FolderOpen size={18} />} onClick={() => api.revealPath(detail.save!.path)}>
            Show file
          </Button>
        )}
        <Button icon={<FileUp size={18} />} onClick={importSave}>
          Import save…
        </Button>
        <Button variant="navy" icon={<Save size={18} />} onClick={backupNow} disabled={!detail.save}>
          Back up now
        </Button>
      </Card>

      {detail.states.length > 0 && (
        <Notice tone="gold" icon={<AlertTriangle size={18} />}>
          {detail.states.length} emulator save state{detail.states.length > 1 ? "s" : ""} found. Save states contain a full copy of the
          game's memory: loading one made before a transfer or restore brings back the old save.
        </Notice>
      )}

      <Card className="divide-y divide-[var(--line)]">
        <div className="px-5 py-4 font-black">Backups ({backups?.length ?? 0})</div>
        {(backups ?? []).length === 0 && <div className="px-5 py-6 text-[var(--ink-soft)]">No backups yet. One is made automatically before every launch and transfer.</div>}
        {(backups ?? []).map((b) => (
          <div key={b.id} className="flex flex-wrap items-center gap-4 px-5 py-3.5">
            <div className="min-w-[240px] flex-1">
              <div className="font-bold">{dateTime(b.createdAt)}</div>
              <div className="text-sm text-[var(--ink-soft)]">
                <Badge tone={b.reason === "pre-transfer" ? "red" : b.reason === "manual" ? "mint" : "neutral"}>{b.reason}</Badge>{" "}
                {bytes(b.size)} · sha256 {b.sha256.slice(0, 10)}…{!b.exists && " · file missing"}
              </div>
            </div>
            <Button size="sm" icon={<ArchiveRestore size={16} />} disabled={!b.exists} onClick={() => setConfirm(b)}>
              Restore
            </Button>
            <Button size="sm" variant="ghost" onClick={() => api.revealPath(b.backupPath)} disabled={!b.exists} aria-label="Show backup file">
              <FolderOpen size={16} />
            </Button>
          </div>
        ))}
      </Card>

      <Dialog
        open={!!confirm}
        onClose={() => setConfirm(null)}
        title="Restore this backup?"
        footer={
          <>
            <Button onClick={() => setConfirm(null)}>Cancel</Button>
            <Button variant="primary" loading={busy} onClick={() => confirm && restore(confirm)}>
              Restore save
            </Button>
          </>
        }
      >
        <p className="text-[15px]">
          The current save will be replaced with the backup from <b>{confirm && dateTime(confirm.createdAt)}</b>. Before that, the current save is
          backed up, so you can undo this. Make sure the game is closed.
        </p>
      </Dialog>
    </div>
  );
}

function SetupTab({ detail, onChanged }: { detail: Detail; onChanged: () => void }) {
  const { toast } = useStore();
  const g = detail.game;
  const { data: catalog } = useAsync(() => api.catalog(), []);
  const [o, setO] = useState<GameOverrides>({ catalogKey: g.catalogKey, raGameId: g.raGameId });
  const [title, setTitle] = useState("");
  const [year, setYear] = useState("");
  const [region, setRegion] = useState("");
  const [ra, setRa] = useState(g.raGameId ? String(g.raGameId) : "");
  const cores = useMemo(
    () => detail.launch.installedCores.filter((c) => c.platforms.includes(g.platform) || c.platforms.length === 0),
    [detail, g.platform],
  );

  const save = async () => {
    try {
      const overrides: GameOverrides = {
        catalogKey: o.catalogKey || null,
        title: title.trim() || null,
        year: year ? Number(year) : null,
        region: region.trim() || null,
      };
      await api.setOverrides(g.id, overrides);
      await api.setRaGameId(g.id, ra ? Number(ra) : null);
      toast("success", "Game details saved");
      onChanged();
    } catch (e) {
      toast("error", "Could not save", errorMessage(e));
    }
  };
  const reset = async () => {
    await api.setOverrides(g.id, {});
    setTitle("");
    setYear("");
    setRegion("");
    toast("success", "Automatic identification restored");
    onChanged();
  };
  const setCore = async (core: string) => {
    try {
      await api.setGameCore(g.id, core || null);
      toast("success", "Emulator core updated");
      onChanged();
    } catch (e) {
      toast("error", "Could not set core", errorMessage(e));
    }
  };

  return (
    <div className="grid gap-5 lg:grid-cols-2">
      <Card className="space-y-4 p-6">
        <h3 className="text-lg font-black">Game identification</h3>
        <p className="text-sm text-[var(--ink-soft)]">
          Detected from {g.headerCode ? `cartridge header ${g.headerCode}` : g.headerTitle ? `header title "${g.headerTitle}"` : "the file name"}. Correct
          it here if it is wrong — the ROM file itself is never modified.
        </p>
        <Field label="Game">
          <Select value={o.catalogKey ?? ""} onChange={(e) => setO({ ...o, catalogKey: e.target.value || null })} className="w-full">
            <option value="">Unidentified</option>
            {(catalog ?? []).map((c: CatalogEntry) => (
              <option key={c.key} value={c.key}>
                {c.title} ({c.releaseDate.slice(0, 4)}, {platformLabel[c.platform]})
              </option>
            ))}
          </Select>
        </Field>
        <div className="grid grid-cols-2 gap-3">
          <Field label="Custom title (optional)">
            <Input value={title} onChange={(e) => setTitle(e.target.value)} placeholder={g.title} />
          </Field>
          <Field label="Release year (optional)">
            <Input value={year} onChange={(e) => setYear(e.target.value.replace(/\D/g, "").slice(0, 4))} placeholder={String(g.year ?? "")} inputMode="numeric" />
          </Field>
          <Field label="Region (optional)">
            <Input value={region} onChange={(e) => setRegion(e.target.value)} placeholder={g.region ?? "USA"} />
          </Field>
          <Field label="RetroAchievements game ID" hint="Leave empty to detect automatically.">
            <Input value={ra} onChange={(e) => setRa(e.target.value.replace(/\D/g, ""))} inputMode="numeric" placeholder="auto" />
          </Field>
        </div>
        <div className="flex gap-3">
          <Button variant="primary" onClick={save}>
            Save details
          </Button>
          {g.hasOverrides && (
            <Button variant="ghost" icon={<Trash2 size={16} />} onClick={reset}>
              Reset to automatic
            </Button>
          )}
        </div>
      </Card>
      <Card className="space-y-4 p-6">
        <h3 className="text-lg font-black">Emulator</h3>
        <Field label="RetroArch">
          <div className="rounded-2xl bg-[var(--surface-2)] px-4 py-3 text-sm font-semibold">{detail.launch.retroarch?.label ?? "Not found"}</div>
        </Field>
        <Field label="Core for this game" hint={`Recommended: ${detail.launch.recommendedCores.map((c) => c.name).join(", ") || "none available"}`}>
          <Select value={g.coreOverride ?? ""} onChange={(e) => setCore(e.target.value)} className="w-full">
            <option value="">Automatic ({detail.launch.core?.name ?? "none installed"})</option>
            {cores.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </Select>
        </Field>
        <Field label="ROM">
          <div className="break-all rounded-2xl bg-[var(--surface-2)] px-4 py-3 font-mono text-xs">{detail.launch.romPath}</div>
        </Field>
        <Button icon={<FolderOpen size={18} />} onClick={() => api.revealPath(detail.launch.romPath)}>
          Show ROM in folder
        </Button>
      </Card>
      <HackCard detail={detail} onChanged={onChanged} />
    </div>
  );
}

function HackCard({ detail, onChanged }: { detail: Detail; onChanged: () => void }) {
  const { toast } = useStore();
  const g = detail.game;
  const [isHack, setIsHack] = useState(!!g.hack);
  const [name, setName] = useState(g.hack ?? "");
  const [busy, setBusy] = useState(false);
  const check = detail.hackCheck;
  const save = async (hackTransfers: boolean, hack = isHack) => {
    setBusy(true);
    try {
      await api.setHackOptions(g.id, hack, hack ? name.trim() || null : null, hack && hackTransfers);
      toast("success", hack ? "ROM hack settings saved" : "Marked as an official game");
      onChanged();
    } catch (e) {
      toast("error", "Not saved", errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card className="space-y-4 p-6 lg:col-span-2">
      <h3 className="text-lg font-black">ROM hack</h3>
      <p className="text-sm text-[var(--ink-soft)]">
        ROM hacks launch with their base game's emulator core. Many hacks change the save format, so Pokémon Center only reads their saves unless
        a save matches the base game exactly and you allow transfers below.
      </p>
      <Switch
        checked={isHack}
        onChange={(v) => {
          setIsHack(v);
          if (!v) save(false, false);
        }}
        label="This game is a ROM hack"
        description={g.baseTitle ? `Base game: ${g.baseTitle} (change it under Game identification).` : "Pick the base game under Game identification."}
      />
      {isHack && (
        <>
          <Field label="Hack name">
            <div className="flex gap-2">
              <Input value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g. Pokémon Crystal Clear" className="flex-1" />
              <Button onClick={() => save(g.hackTransfers)} loading={busy}>
                Save
              </Button>
            </div>
          </Field>
          {g.hackSaveFormat === "modified" ? (
            <Notice tone="gold" icon={<AlertTriangle size={18} />}>
              This hack is known to change the save format. Its Pokémon are shown in your Pokédex, but its save is never written.
            </Notice>
          ) : !detail.save ? (
            <Notice>Save in-game first. Transfers can be enabled once the save is checked against the base game's format.</Notice>
          ) : check ? (
            <Notice tone={check.matchesBaseFormat ? "mint" : "gold"} icon={check.matchesBaseFormat ? <CheckCircle2 size={18} /> : <AlertTriangle size={18} />}>
              {check.detail}
            </Notice>
          ) : null}
          <Switch
            checked={g.hackTransfers}
            disabled={busy || g.hackSaveFormat === "modified" || !check?.matchesBaseFormat}
            onChange={(v) => save(v)}
            label="Allow transfers with this hack's save"
            description="Pokémon from hacks may have data the official games never produce. Backups are still made before every transfer."
          />
        </>
      )}
    </Card>
  );
}

