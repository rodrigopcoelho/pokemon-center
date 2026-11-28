import { useMemo } from "react";
import { Link, useNavigate } from "react-router-dom";
import { Archive, ArrowLeftRight, BookOpen, FolderOpen, Gamepad2, Play, RefreshCw, Sparkles, Users } from "lucide-react";
import { RoofStripes } from "../components/brand";
import { GameCard, GameCover } from "../components/game";
import { PokemonTile } from "../components/pokemon";
import { Button, Card, EmptyState, Notice, Progress, SectionTitle, Skeleton, Stat } from "../components/ui";
import { api, errorMessage } from "../lib/api";
import { greeting, relativeTime } from "../lib/format";
import { useStore } from "../lib/store";

export default function Home() {
  const { games, collection, settings, info, toast, refreshGames } = useStore();
  const navigate = useNavigate();

  const trainer =
    settings?.general.trainerName ||
    collection?.saves.find((s) => s.trainer)?.trainer?.name ||
    "Trainer";

  const present = (games ?? []).filter((g) => !g.missing);
  const recent = useMemo(
    () => [...present].filter((g) => g.lastPlayed).sort((a, b) => (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? "")).slice(0, 4),
    [present],
  );
  const featured = useMemo(() => {
    const favs = present.filter((g) => g.favorite);
    return (favs.length ? favs : [...present].sort((a, b) => (a.year ?? 0) - (b.year ?? 0))).slice(0, 4);
  }, [present]);
  const recentlyCollected = useMemo(
    () =>
      [...(collection?.pokemon ?? [])]
        .filter((p) => !p.pokemon.isEgg)
        .sort((a, b) => (b.firstSeenAt ?? "").localeCompare(a.firstSeenAt ?? "") || b.pokemon.level - a.pokemon.level)
        .slice(0, 6),
    [collection],
  );
  const s = collection?.stats;
  const continueGame = recent[0];

  const rescan = async () => {
    try {
      const r = await api.rescan();
      await refreshGames();
      toast("success", "Library scanned", `${r.total} games · ${r.added.length} new`);
    } catch (e) {
      toast("error", "Scan failed", errorMessage(e));
    }
  };

  return (
    <div className="space-y-10">
      {/* Reception desk */}
      <Card className="relative overflow-hidden border-0 bg-gradient-to-br from-cream-50 to-cream-200 p-0 dark:from-navy-800 dark:to-navy-900">
        <RoofStripes />
        <div className="grid gap-6 p-8 pt-10 md:grid-cols-[1.4fr_1fr]">
          <div>
            <div className="text-sm font-extrabold uppercase tracking-[0.18em] text-red-500">{greeting()}</div>
            <h1 className="mt-1 text-[40px] font-black leading-[1.05] tracking-tight">
              Welcome back, <span className="text-red-500">{trainer}</span>!
            </h1>
            <p className="mt-3 max-w-lg text-[16px] text-[var(--ink-soft)]">
              Your Pokémon are rested and ready. Pick up where you left off, check on your collection, or visit the Vault.
            </p>
            <div className="mt-6 flex flex-wrap gap-3">
              {continueGame ? (
                <Button variant="primary" size="lg" icon={<Play size={20} fill="currentColor" />} onClick={() => navigate(`/games/${continueGame.id}`)} data-nav-default>
                  Continue {continueGame.title.replace("Pokémon ", "")}
                </Button>
              ) : (
                <Button variant="primary" size="lg" icon={<Gamepad2 size={20} />} onClick={() => navigate("/games")} data-nav-default>
                  Open my games
                </Button>
              )}
              <Button size="lg" icon={<BookOpen size={20} />} onClick={() => navigate("/pokedex")}>
                My Pokédex
              </Button>
            </div>
          </div>
          {continueGame ? (
            <Link to={`/games/${continueGame.id}`} className="relative hidden items-center justify-end md:flex">
              <div className="pc-pop-in w-52 -rotate-3">
                <GameCover game={continueGame} className="aspect-square shadow-[var(--shadow-lift)]" rounded="rounded-3xl" />
                <div className="mt-3 text-right text-sm font-bold text-[var(--ink-soft)]">Last played {relativeTime(continueGame.lastPlayed)}</div>
              </div>
            </Link>
          ) : (
            <div className="hidden md:block" />
          )}
        </div>
      </Card>

      {info?.notices && info.notices.length > 0 && (
        <div className="space-y-2">
          {info.notices.map((n) => (
            <Notice key={n} tone="gold">
              {n}
            </Notice>
          ))}
        </div>
      )}

      {/* Collection stats */}
      <section>
        <SectionTitle action={<Button size="sm" variant="ghost" onClick={() => navigate("/pokedex")}>View Pokédex</Button>}>Your collection</SectionTitle>
        {s ? (
          <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
            <Stat label="Pokémon" value={s.totalPokemon} sub={`${s.inSaves} in games · ${s.inVault} in Vault`} icon={<Users size={24} />} />
            <Stat label="Species" value={s.uniqueSpecies} sub={`${s.completionPercent.toFixed(1)}% of the National Dex`} icon={<BookOpen size={24} />} tone="sky" />
            <Stat label="Shiny" value={s.shinyPokemon} sub={`${s.shinySpecies} species`} icon={<Sparkles size={24} />} tone="gold" />
            <Stat label="Games" value={present.length} sub={`${collection?.saves.filter((x) => x.status === "ok").length ?? 0} saves read`} icon={<Gamepad2 size={24} />} tone="mint" />
          </div>
        ) : (
          <div className="grid grid-cols-4 gap-4">
            {[0, 1, 2, 3].map((i) => (
              <Skeleton key={i} className="h-[92px]" />
            ))}
          </div>
        )}
        {s && (
          <Card className="mt-4 flex items-center gap-5 p-5">
            <div className="text-sm font-extrabold uppercase tracking-wide text-[var(--ink-faint)]">National Dex</div>
            <Progress value={s.completionPercent} className="h-3.5 flex-1" />
            <div className="font-black tabular-nums">
              {s.uniqueSpecies} / {s.nationalDexSize}
            </div>
          </Card>
        )}
      </section>

      {/* Games */}
      {games === null ? (
        <div className="grid grid-cols-4 gap-5">
          {[0, 1, 2, 3].map((i) => (
            <Skeleton key={i} className="aspect-[3/4]" />
          ))}
        </div>
      ) : present.length === 0 ? (
        <EmptyState
          icon={<Gamepad2 size={30} />}
          title="Your game shelf is empty"
          action={
            <div className="flex flex-wrap justify-center gap-3">
              <Button variant="primary" icon={<FolderOpen size={18} />} onClick={() => info && api.openFolder(info.paths.games)}>
                Open Games folder
              </Button>
              <Button icon={<RefreshCw size={18} />} onClick={rescan}>
                Scan again
              </Button>
            </div>
          }
        >
          Put your own Pokémon ROM dumps into <b>{info?.paths.games ?? "Documents/Pokemon Center/Games"}</b> — any platform subfolder works.
          Pokémon Center identifies them, sorts them into the right folder and adds them here automatically.
        </EmptyState>
      ) : (
        <>
          {recent.length > 0 && (
            <section>
              <SectionTitle>Recently played</SectionTitle>
              <div className="grid grid-cols-2 gap-5 lg:grid-cols-4">
                {recent.map((g) => (
                  <GameCard key={g.id} game={g} compact />
                ))}
              </div>
            </section>
          )}
          <section>
            <SectionTitle action={<Button size="sm" variant="ghost" onClick={() => navigate("/games")}>All games</Button>}>
              {present.some((g) => g.favorite) ? "Favorites" : "Featured games"}
            </SectionTitle>
            <div className="grid grid-cols-2 gap-5 lg:grid-cols-4">
              {featured.map((g) => (
                <GameCard key={g.id} game={g} compact />
              ))}
            </div>
          </section>
        </>
      )}

      {/* Recently collected */}
      {recentlyCollected.length > 0 && (
        <section>
          <SectionTitle>Recently collected</SectionTitle>
          <div className="grid grid-cols-3 gap-4 lg:grid-cols-6">
            {recentlyCollected.map((o) => (
              <PokemonTile key={o.key} p={o.pokemon} sub={o.location.gameTitle ?? "Vault"} onClick={() => navigate(`/pokemon/${encodeURIComponent(o.key)}`)} />
            ))}
          </div>
        </section>
      )}

      {/* Quick access */}
      <section className="grid gap-5 md:grid-cols-2">
        <QuickCard
          to="/vault"
          icon={<Archive size={28} />}
          title="Pokémon Vault"
          body={`${s?.inVault ?? 0} Pokémon stored safely outside your games.`}
          tone="bg-sky-100 text-sky-500 dark:bg-sky-500/15"
        />
        <QuickCard
          to="/transfer"
          icon={<ArrowLeftRight size={28} />}
          title="Transfer Machine"
          body="Move Pokémon between your saves and the Vault — never duplicated."
          tone="bg-red-50 text-red-500 dark:bg-red-700/20"
        />
      </section>
    </div>
  );
}

function QuickCard({ to, icon, title, body, tone }: { to: string; icon: React.ReactNode; title: string; body: string; tone: string }) {
  return (
    <Link to={to} data-focus-card className="flex items-center gap-5 rounded-3xl border border-[var(--line)] bg-[var(--surface)] p-6 shadow-[var(--shadow-card)] transition hover:-translate-y-0.5 hover:shadow-[var(--shadow-lift)]">
      <div className={`grid h-16 w-16 shrink-0 place-items-center rounded-2xl ${tone}`}>{icon}</div>
      <div>
        <div className="text-xl font-black">{title}</div>
        <div className="text-[15px] text-[var(--ink-soft)]">{body}</div>
      </div>
    </Link>
  );
}
