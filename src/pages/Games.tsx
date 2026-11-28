import { useEffect, useMemo, useState } from "react";
import { FolderOpen, Grid3x3, Heart, List, RefreshCw, Search } from "lucide-react";
import { PageHeader } from "../components/Sidebar";
import { GameCard, GameRow } from "../components/game";
import { Button, EmptyState, Input, Segmented, Select, Skeleton } from "../components/ui";
import { api, errorMessage } from "../lib/api";
import { platformLabel, roman } from "../lib/format";
import { useStore } from "../lib/store";
import type { Game, Platform, RaGameProgress } from "../lib/types";

type Sort = "chronological" | "alphabetical" | "recent";

export default function Games() {
  const { games, refreshGames, toast, info } = useStore();
  const [query, setQuery] = useState("");
  const [gen, setGen] = useState("all");
  const [platform, setPlatform] = useState("all");
  const [year, setYear] = useState("all");
  const [sort, setSort] = useState<Sort>("chronological");
  const [view, setView] = useState<"grid" | "list">("grid");
  const [favOnly, setFavOnly] = useState(false);
  const [kind, setKind] = useState<"all" | "official" | "hacks">("all");
  const [showMissing, setShowMissing] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [ra, setRa] = useState<Record<string, RaGameProgress>>({});

  useEffect(() => {
    api.cachedAchievements().then(setRa).catch(() => {});
  }, []);

  const all = games ?? [];
  const years = useMemo(() => [...new Set(all.map((g) => g.year).filter(Boolean))].sort() as number[], [all]);
  const gens = useMemo(() => [...new Set(all.map((g) => g.generation).filter(Boolean))].sort() as number[], [all]);
  const platforms = useMemo(() => [...new Set(all.map((g) => g.platform))] as Platform[], [all]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    let list = all.filter(
      (g) =>
        (showMissing || !g.missing) &&
        (!favOnly || g.favorite) &&
        (kind === "all" || (kind === "hacks" ? !!g.hack : !g.hack)) &&
        (gen === "all" || String(g.generation) === gen) &&
        (platform === "all" || g.platform === platform) &&
        (year === "all" || String(g.year) === year) &&
        (!q || g.title.toLowerCase().includes(q) || g.fileName.toLowerCase().includes(q)),
    );
    list = [...list].sort((a, b) => {
      if (sort === "alphabetical") return a.title.localeCompare(b.title);
      if (sort === "recent") return (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? "") || a.title.localeCompare(b.title);
      return (a.year ?? 9999) - (b.year ?? 9999) || (a.releaseDate ?? "").localeCompare(b.releaseDate ?? "") || a.title.localeCompare(b.title);
    });
    return list;
  }, [all, query, gen, platform, year, sort, favOnly, showMissing, kind]);

  const groups = useMemo(() => {
    if (sort !== "chronological") return [{ key: "all", label: null as string | null, games: filtered }];
    const m = new Map<string, Game[]>();
    const hacks: Game[] = [];
    for (const g of filtered) {
      if (g.hack && !g.year) {
        hacks.push(g);
        continue;
      }
      const k = g.year ? String(g.year) : "Unknown year";
      m.set(k, [...(m.get(k) ?? []), g]);
    }
    const groups = [...m.entries()].map(([k, v]) => ({ key: k, label: k as string | null, games: v }));
    if (hacks.length) groups.push({ key: "hacks", label: "ROM hacks", games: hacks });
    return groups;
  }, [filtered, sort]);

  const toggleFavorite = async (g: Game) => {
    try {
      await api.setFavorite(g.id, !g.favorite);
      await refreshGames();
    } catch (e) {
      toast("error", "Could not update favorite", errorMessage(e));
    }
  };

  const rescan = async () => {
    setScanning(true);
    try {
      const r = await api.rescan();
      await refreshGames();
      toast("success", "Library up to date", `${r.total} games · ${r.added.length} added · ${r.moved.length} organized · ${r.missing.length} missing`);
    } catch (e) {
      toast("error", "Scan failed", errorMessage(e));
    } finally {
      setScanning(false);
    }
  };

  const missingCount = all.filter((g) => g.missing).length;

  return (
    <div>
      <PageHeader
        eyebrow="Library"
        title="My Games"
        subtitle={`${all.length - missingCount} games${missingCount ? ` · ${missingCount} missing` : ""}`}
        actions={
          <>
            <Button icon={<FolderOpen size={18} />} onClick={() => info && api.openFolder(info.paths.games)}>
              Games folder
            </Button>
            <Button variant="navy" icon={<RefreshCw size={18} className={scanning ? "animate-spin" : ""} />} onClick={rescan} disabled={scanning}>
              Rescan
            </Button>
          </>
        }
      />

      <div className="mb-8 flex flex-wrap items-center gap-3">
        <Input icon={<Search size={18} />} placeholder="Search games" value={query} onChange={(e) => setQuery(e.target.value)} className="w-64" />
        <Select value={gen} onChange={(e) => setGen(e.target.value)} aria-label="Generation">
          <option value="all">All generations</option>
          {gens.map((g) => (
            <option key={g} value={g}>
              Generation {roman(g)}
            </option>
          ))}
        </Select>
        <Select value={platform} onChange={(e) => setPlatform(e.target.value)} aria-label="Console">
          <option value="all">All consoles</option>
          {platforms.map((p) => (
            <option key={p} value={p}>
              {platformLabel[p]}
            </option>
          ))}
        </Select>
        <Select value={year} onChange={(e) => setYear(e.target.value)} aria-label="Release year">
          <option value="all">Any year</option>
          {years.map((y) => (
            <option key={y} value={y}>
              {y}
            </option>
          ))}
        </Select>
        <Select value={kind} onChange={(e) => setKind(e.target.value as typeof kind)} aria-label="Official or ROM hacks">
          <option value="all">Official & hacks</option>
          <option value="official">Official games</option>
          <option value="hacks">ROM hacks</option>
        </Select>
        <Select value={sort} onChange={(e) => setSort(e.target.value as Sort)} aria-label="Sort">
          <option value="chronological">Chronological</option>
          <option value="alphabetical">A → Z</option>
          <option value="recent">Recently played</option>
        </Select>
        <Button
          variant={favOnly ? "primary" : "secondary"}
          icon={<Heart size={18} fill={favOnly ? "currentColor" : "none"} />}
          onClick={() => setFavOnly(!favOnly)}
          aria-pressed={favOnly}
        >
          Favorites
        </Button>
        {missingCount > 0 && (
          <Button variant={showMissing ? "navy" : "ghost"} onClick={() => setShowMissing(!showMissing)} aria-pressed={showMissing}>
            Show missing
          </Button>
        )}
        <Segmented
          className="ml-auto"
          value={view}
          onChange={setView}
          options={[
            { value: "grid", label: "Grid", icon: <Grid3x3 size={16} /> },
            { value: "list", label: "List", icon: <List size={16} /> },
          ]}
        />
      </div>

      {games === null ? (
        <div className="grid grid-cols-4 gap-5">
          {Array.from({ length: 8 }).map((_, i) => (
            <Skeleton key={i} className="aspect-[3/4]" />
          ))}
        </div>
      ) : filtered.length === 0 ? (
        <EmptyState icon={<Search size={28} />} title={all.length ? "No games match these filters" : "No games yet"}>
          {all.length
            ? "Try clearing the search or filters."
            : `Copy your ROM dumps into ${info?.paths.games ?? "Documents/Pokemon Center/Games"} and they will appear here.`}
        </EmptyState>
      ) : (
        <div className="space-y-10">
          {groups.map((grp) => (
            <section key={grp.key}>
              {grp.label && (
                <div className="mb-4 flex items-center gap-4">
                  <span className="rounded-2xl bg-navy-800 px-4 py-1.5 text-xl font-black text-cream-50 dark:bg-navy-600">{grp.label}</span>
                  <span className="h-[3px] flex-1 rounded-full bg-[var(--line)]" />
                </div>
              )}
              {view === "grid" ? (
                <div className="grid grid-cols-2 gap-5 md:grid-cols-3 xl:grid-cols-4">
                  {grp.games.map((g) => (
                    <GameCard key={g.id} game={g} ra={ra[g.id]} onToggleFavorite={toggleFavorite} />
                  ))}
                </div>
              ) : (
                <div className="space-y-2.5">
                  {grp.games.map((g) => (
                    <GameRow key={g.id} game={g} ra={ra[g.id]} />
                  ))}
                </div>
              )}
            </section>
          ))}
        </div>
      )}
    </div>
  );
}
