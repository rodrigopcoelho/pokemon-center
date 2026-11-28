import { useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { RefreshCw, Settings as SettingsIcon, Trophy } from "lucide-react";
import { PageHeader } from "../components/Sidebar";
import { GameCover } from "../components/game";
import { Button, Card, EmptyState, Progress, Stat } from "../components/ui";
import { api, errorMessage } from "../lib/api";
import { relativeTime } from "../lib/format";
import { useStore } from "../lib/store";
import type { RaGameProgress, RaProfile } from "../lib/types";

export default function Achievements() {
  const { settings, games, toast } = useStore();
  const navigate = useNavigate();
  const [cache, setCache] = useState<Record<string, RaGameProgress>>({});
  const [profile, setProfile] = useState<RaProfile | null>(null);
  const [profileErr, setProfileErr] = useState<string | null>(null);
  const [syncing, setSyncing] = useState<string | null>(null);
  const configured = !!settings?.retroachievements.username && !!settings?.retroachievements.apiKey;
  const eligible = useMemo(() => (games ?? []).filter((g) => !g.missing && g.platform !== "nintendoSwitch" && g.platform !== "other"), [games]);

  useEffect(() => {
    api.cachedAchievements().then(setCache).catch(() => {});
    if (configured) api.raTest().then(setProfile).catch((e) => setProfileErr(errorMessage(e)));
  }, [configured]);

  const syncAll = async () => {
    for (const g of eligible) {
      setSyncing(g.id);
      try {
        const p = await api.gameAchievements(g.id, true);
        if (p) setCache((c) => ({ ...c, [g.id]: p }));
      } catch (e) {
        toast("error", `${g.title}`, errorMessage(e));
        if (errorMessage(e).includes("rate")) break;
      }
      // Be gentle with the RetroAchievements API.
      await new Promise((r) => setTimeout(r, 600));
    }
    setSyncing(null);
  };

  if (!configured)
    return (
      <div>
        <PageHeader eyebrow="RetroAchievements" title="Achievements" />
        <EmptyState
          icon={<Trophy size={30} />}
          title="Connect your RetroAchievements account"
          action={
            <Button variant="primary" icon={<SettingsIcon size={18} />} onClick={() => navigate("/settings?tab=ra")}>
              Open settings
            </Button>
          }
        >
          Pokémon Center reads your progress with the official RetroAchievements Web API. Your key stays on this device and is only sent to
          retroachievements.org. Earning achievements requires RetroArch to be logged in to the same account.
        </EmptyState>
      </div>
    );

  const tracked = eligible.filter((g) => cache[g.id]);
  const totals = tracked.reduce(
    (a, g) => ({ earned: a.earned + cache[g.id].earned, total: a.total + cache[g.id].total, points: a.points + cache[g.id].pointsEarned }),
    { earned: 0, total: 0, points: 0 },
  );

  return (
    <div>
      <PageHeader
        eyebrow="RetroAchievements"
        title="Achievements"
        subtitle={profile ? `Signed in as ${profile.user}` : profileErr ?? "Connecting…"}
        actions={
          <Button variant="navy" icon={<RefreshCw size={18} className={syncing ? "animate-spin" : ""} />} onClick={syncAll} disabled={!!syncing}>
            {syncing ? "Syncing…" : "Sync all games"}
          </Button>
        }
      />
      <div className="mb-8 grid grid-cols-3 gap-4">
        <Stat label="Account points" value={profile?.totalPoints ?? "—"} icon={<Trophy size={24} />} tone="gold" />
        <Stat label="Unlocked in library" value={`${totals.earned} / ${totals.total}`} sub={`${totals.points} points`} icon={<Trophy size={24} />} />
        <Stat label="Games tracked" value={`${tracked.length} / ${eligible.length}`} icon={<Trophy size={24} />} tone="sky" />
      </div>
      <div className="grid gap-4 md:grid-cols-2">
        {eligible.map((g) => {
          const p = cache[g.id];
          return (
            <button
              key={g.id}
              onClick={() => navigate(`/games/${g.id}`)}
              data-focus-card
              className="flex items-center gap-4 rounded-3xl border border-[var(--line)] bg-[var(--surface)] p-4 text-left shadow-[var(--shadow-card)] transition hover:-translate-y-0.5"
            >
              <GameCover game={g} className="h-20 w-20 shrink-0" rounded="rounded-2xl" />
              <div className="min-w-0 flex-1">
                <div className="truncate text-lg font-black">{g.title}</div>
                {p ? (
                  <>
                    <Progress value={p.completion} tone="gold" className="my-2 h-3" />
                    <div className="text-sm text-[var(--ink-soft)]">
                      {p.earned}/{p.total} · {p.completion.toFixed(0)}% · updated {relativeTime(p.fetchedAt)}
                    </div>
                  </>
                ) : (
                  <div className="text-sm text-[var(--ink-soft)]">{syncing === g.id ? "Syncing…" : "Not synced yet"}</div>
                )}
              </div>
            </button>
          );
        })}
      </div>
      {eligible.length === 0 && (
        <Card className="p-6 text-[var(--ink-soft)]">Add games to your library to track their achievements.</Card>
      )}
    </div>
  );
}
