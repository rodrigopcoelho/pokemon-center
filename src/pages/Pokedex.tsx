import { useMemo, useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { BarChart3, BookOpen, Search, Sparkles, Users } from "lucide-react";
import { PageHeader } from "../components/Sidebar";
import { PokemonTile, ShinyMark, Sprite, TypeBadge } from "../components/pokemon";
import { Badge, Card, EmptyState, Input, Notice, Progress, Segmented, Select, Skeleton, Stat, cn } from "../components/ui";
import { ALL_TYPES, dexNo, roman } from "../lib/format";
import { useStore } from "../lib/store";

type Tab = "national" | "mine" | "stats";

export default function Pokedex() {
  const [params, setParams] = useSearchParams();
  const tab = (params.get("tab") as Tab) ?? "mine";
  const setTab = (t: Tab) => setParams({ tab: t }, { replace: true });
  const { collection, collectionError } = useStore();

  return (
    <div>
      <PageHeader
        eyebrow="My Pokédex"
        title="Pokédex"
        subtitle={
          collection
            ? `${collection.stats.totalPokemon} Pokémon · ${collection.stats.uniqueSpecies} species collected · ${collection.stats.shinyPokemon} shiny`
            : "Reading your saves…"
        }
        actions={
          <Segmented
            value={tab}
            onChange={setTab}
            options={[
              { value: "mine", label: "My Pokémon", icon: <Users size={16} /> },
              { value: "national", label: "National Dex", icon: <BookOpen size={16} /> },
              { value: "stats", label: "Statistics", icon: <BarChart3 size={16} /> },
            ]}
          />
        }
      />
      {collectionError && <Notice tone="red" className="mb-6">{collectionError}</Notice>}
      {collection?.saves
        .filter((s) => s.status === "error")
        .map((s) => (
          <Notice key={s.gameId} tone="red" className="mb-3">
            {s.title}: {s.message}
          </Notice>
        ))}
      {!collection ? (
        <div className="grid grid-cols-6 gap-4">
          {Array.from({ length: 18 }).map((_, i) => (
            <Skeleton key={i} className="h-40" />
          ))}
        </div>
      ) : tab === "mine" ? (
        <MyPokemon />
      ) : tab === "national" ? (
        <National />
      ) : (
        <Statistics />
      )}
    </div>
  );
}

function MyPokemon() {
  const { collection, species } = useStore();
  const navigate = useNavigate();
  const [q, setQ] = useState("");
  const [loc, setLoc] = useState("all");
  const [gen, setGen] = useState("all");
  const [type, setType] = useState("all");
  const [shiny, setShiny] = useState("all");
  const [sort, setSort] = useState("dex");
  const list = collection!.pokemon;
  const genOf = useMemo(() => new Map(species.map((s) => [s.dex, s.gen])), [species]);
  const locations = useMemo(() => [...new Set(list.map((p) => p.location.gameTitle ?? "Pokémon Vault"))].sort(), [list]);
  const filtered = useMemo(() => {
    const qq = q.trim().toLowerCase();
    return list
      .filter(
        (o) =>
          (loc === "all" || (o.location.gameTitle ?? "Pokémon Vault") === loc) &&
          (gen === "all" || String(genOf.get(o.pokemon.species)) === gen) &&
          (type === "all" || o.pokemon.types.includes(type)) &&
          (shiny === "all" || (shiny === "shiny" ? o.pokemon.shiny : !o.pokemon.shiny)) &&
          (!qq ||
            o.pokemon.nickname.toLowerCase().includes(qq) ||
            o.pokemon.speciesName.toLowerCase().includes(qq) ||
            o.pokemon.otName.toLowerCase().includes(qq)),
      )
      .sort((a, b) =>
        sort === "level"
          ? b.pokemon.level - a.pokemon.level
          : sort === "name"
            ? a.pokemon.nickname.localeCompare(b.pokemon.nickname)
            : sort === "recent"
              ? (b.firstSeenAt ?? "").localeCompare(a.firstSeenAt ?? "")
              : a.pokemon.species - b.pokemon.species || b.pokemon.level - a.pokemon.level,
      );
  }, [list, q, loc, gen, type, shiny, sort, genOf]);

  if (list.length === 0)
    return (
      <EmptyState icon={<Users size={28} />} title="No Pokémon found yet">
        Pokémon from your game saves (Generation I to VII) and your Vault appear here automatically.
        {collection!.saves.length > 0 && (
          <div className="mt-3 space-y-1 text-left">
            {collection!.saves.map((s) => (
              <div key={s.gameId}>
                <b>{s.title}</b>: {s.message ?? s.status}
              </div>
            ))}
          </div>
        )}
      </EmptyState>
    );

  return (
    <>
      <div className="mb-6 flex flex-wrap gap-3">
        <Input icon={<Search size={18} />} placeholder="Name, species or OT" value={q} onChange={(e) => setQ(e.target.value)} className="w-60" />
        <Select value={loc} onChange={(e) => setLoc(e.target.value)} aria-label="Location">
          <option value="all">All locations</option>
          {locations.map((l) => (
            <option key={l}>{l}</option>
          ))}
        </Select>
        <Select value={gen} onChange={(e) => setGen(e.target.value)} aria-label="Generation">
          <option value="all">All generations</option>
          {[1, 2, 3, 4, 5, 6, 7, 8, 9].map((g) => (
            <option key={g} value={g}>
              Gen {roman(g)}
            </option>
          ))}
        </Select>
        <Select value={type} onChange={(e) => setType(e.target.value)} aria-label="Type">
          <option value="all">All types</option>
          {ALL_TYPES.map((t) => (
            <option key={t}>{t}</option>
          ))}
        </Select>
        <Select value={shiny} onChange={(e) => setShiny(e.target.value)} aria-label="Shiny">
          <option value="all">Shiny & regular</option>
          <option value="shiny">Shiny only</option>
          <option value="regular">Regular only</option>
        </Select>
        <Select value={sort} onChange={(e) => setSort(e.target.value)} aria-label="Sort">
          <option value="dex">Dex number</option>
          <option value="level">Level</option>
          <option value="name">Name</option>
          <option value="recent">Recently collected</option>
        </Select>
      </div>
      <div className="mb-3 text-sm font-bold text-[var(--ink-soft)]">{filtered.length} Pokémon</div>
      <div className="grid grid-cols-3 gap-4 md:grid-cols-4 xl:grid-cols-6">
        {filtered.map((o) => (
          <PokemonTile key={o.key} p={o.pokemon} sub={o.location.gameTitle ?? "Vault"} onClick={() => navigate(`/pokemon/${encodeURIComponent(o.key)}`)} />
        ))}
      </div>
    </>
  );
}

function National() {
  const { collection, species } = useStore();
  const [gen, setGen] = useState("1");
  const [show, setShow] = useState<"all" | "collected" | "missing" | "shiny">("all");
  const [q, setQ] = useState("");
  const collected = useMemo(() => new Set(collection!.collectedSpecies), [collection]);
  const shinySet = useMemo(() => new Set(collection!.shinySpecies), [collection]);
  const counts = useMemo(() => {
    const m = new Map<number, number>();
    for (const o of collection!.pokemon) if (!o.pokemon.isEgg) m.set(o.pokemon.species, (m.get(o.pokemon.species) ?? 0) + 1);
    return m;
  }, [collection]);
  const list = species.filter(
    (s) =>
      (gen === "all" || String(s.gen) === gen) &&
      (!q || s.name.toLowerCase().includes(q.toLowerCase()) || String(s.dex) === q) &&
      (show === "all" || (show === "collected" ? collected.has(s.dex) : show === "missing" ? !collected.has(s.dex) : shinySet.has(s.dex))),
  );
  const inGen = species.filter((s) => gen === "all" || String(s.gen) === gen);
  const have = inGen.filter((s) => collected.has(s.dex)).length;
  return (
    <>
      <div className="mb-6 flex flex-wrap items-center gap-3">
        <Input icon={<Search size={18} />} placeholder="Name or number" value={q} onChange={(e) => setQ(e.target.value)} className="w-56" />
        <Select value={gen} onChange={(e) => setGen(e.target.value)} aria-label="Generation">
          <option value="all">All generations</option>
          {[1, 2, 3, 4, 5, 6, 7, 8, 9].map((g) => (
            <option key={g} value={g}>
              Generation {roman(g)}
            </option>
          ))}
        </Select>
        <Segmented
          value={show}
          onChange={setShow}
          options={[
            { value: "all", label: "All" },
            { value: "collected", label: "Collected" },
            { value: "missing", label: "Missing" },
            { value: "shiny", label: "Shiny", icon: <Sparkles size={14} /> },
          ]}
        />
        <div className="ml-auto flex min-w-[220px] items-center gap-3">
          <Progress value={(have / Math.max(inGen.length, 1)) * 100} tone="mint" className="h-3" />
          <span className="whitespace-nowrap font-black tabular-nums">
            {have}/{inGen.length}
          </span>
        </div>
      </div>
      <div className="grid grid-cols-4 gap-3 md:grid-cols-6 xl:grid-cols-8">
        {list.map((s) => {
          const has = collected.has(s.dex);
          return (
            <div
              key={s.dex}
              tabIndex={0}
              className={cn(
                "relative flex flex-col items-center rounded-2xl border px-2 pb-2.5 pt-1.5 text-center",
                has ? "border-[var(--line)] bg-[var(--surface)] shadow-[var(--shadow-card)]" : "border-dashed border-[var(--line)] bg-transparent",
              )}
            >
              <span className="self-start text-[10px] font-extrabold text-[var(--ink-faint)]">{dexNo(s.dex)}</span>
              {shinySet.has(s.dex) && <ShinyMark className="absolute right-2 top-2" />}
              <Sprite dex={s.dex} size={64} silhouette={!has} />
              <div className={cn("w-full truncate text-[13px] font-black", !has && "text-[var(--ink-faint)]")}>{has ? s.name : s.name}</div>
              {has ? (
                <div className="mt-1 flex flex-wrap justify-center gap-1">
                  {s.types.map((t) => (
                    <TypeBadge key={t} type={t} small />
                  ))}
                </div>
              ) : (
                <div className="mt-1 text-[10px] font-bold uppercase text-[var(--ink-faint)]">Missing</div>
              )}
              {(counts.get(s.dex) ?? 0) > 1 && <Badge className="absolute -right-1 -top-2 bg-navy-800 text-white">×{counts.get(s.dex)}</Badge>}
            </div>
          );
        })}
      </div>
    </>
  );
}

function Statistics() {
  const { collection } = useStore();
  const s = collection!.stats;
  return (
    <div className="space-y-6">
      <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
        <Stat label="Individual Pokémon" value={s.totalPokemon} sub={`${s.eggs} eggs`} icon={<Users size={24} />} />
        <Stat label="Unique species" value={s.uniqueSpecies} sub={`of ${s.nationalDexSize}`} icon={<BookOpen size={24} />} tone="sky" />
        <Stat label="Shiny Pokémon" value={s.shinyPokemon} sub={`${s.shinySpecies} species`} icon={<Sparkles size={24} />} tone="gold" />
        <Stat label="Dex completion" value={`${s.completionPercent.toFixed(1)}%`} icon={<BarChart3 size={24} />} tone="mint" />
      </div>
      <Notice>
        Individuals and species are counted separately: three Pikachu are three Pokémon but one collected species. Eggs count as Pokémon,
        not as species, until they hatch.
      </Notice>
      <div className="grid gap-5 lg:grid-cols-2">
        <Card className="p-6">
          <h3 className="mb-4 text-lg font-black">By generation</h3>
          <div className="space-y-3.5">
            {Object.entries(s.byGeneration).map(([g, v]) => (
              <div key={g}>
                <div className="mb-1 flex justify-between text-sm font-bold">
                  <span>Generation {roman(Number(g))}</span>
                  <span className="tabular-nums text-[var(--ink-soft)]">
                    {v.species}/{v.speciesTotal} species · {v.pokemon} Pokémon
                  </span>
                </div>
                <Progress value={(v.species / v.speciesTotal) * 100} tone="sky" className="h-3" />
              </div>
            ))}
          </div>
        </Card>
        <Card className="p-6">
          <h3 className="mb-4 text-lg font-black">By location</h3>
          {s.byGame.length === 0 && <div className="text-[var(--ink-soft)]">Nothing yet.</div>}
          <div className="space-y-3.5">
            {s.byGame.map((g) => (
              <div key={g.label}>
                <div className="mb-1 flex justify-between text-sm font-bold">
                  <span>{g.label}</span>
                  <span className="tabular-nums text-[var(--ink-soft)]">{g.count}</span>
                </div>
                <Progress value={(g.count / Math.max(s.totalPokemon, 1)) * 100} tone="red" className="h-3" />
              </div>
            ))}
          </div>
        </Card>
      </div>
      <Card className="p-6">
        <h3 className="mb-4 text-lg font-black">Saves</h3>
        <div className="grid gap-2 md:grid-cols-2">
          {collection!.saves.map((sv) => (
            <div key={sv.gameId} className="flex items-center justify-between rounded-2xl bg-[var(--surface-2)] px-4 py-3">
              <div>
                <div className="font-bold">{sv.title}</div>
                <div className="text-xs text-[var(--ink-soft)]">{sv.status === "ok"
                    ? [sv.trainer?.name, sv.dexOwned > 0 ? `${sv.dexOwned} caught in-game` : null].filter(Boolean).join(" · ")
                    : sv.message}</div>
              </div>
              <Badge tone={sv.status === "ok" ? "mint" : sv.status === "error" ? "red" : "neutral"}>{sv.status === "ok" ? `${sv.count} Pokémon` : sv.status}</Badge>
            </div>
          ))}
        </div>
      </Card>
    </div>
  );
}
