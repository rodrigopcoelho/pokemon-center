import { useParams, useNavigate } from "react-router-dom";
import { ArrowLeft, ArrowLeftRight, Award, MapPin, ShieldAlert, Sparkles, User } from "lucide-react";
import { GenderMark, Sprite, TypeBadge } from "../components/pokemon";
import { Badge, Button, Card, EmptyState, Notice, Skeleton } from "../components/ui";
import { dexNo, typeColor } from "../lib/format";
import { useStore } from "../lib/store";
import type { Stats } from "../lib/types";

const STAT_LABELS: [keyof Stats, string][] = [
  ["hp", "HP"],
  ["atk", "Attack"],
  ["def", "Defense"],
  ["spa", "Sp. Atk"],
  ["spd", "Sp. Def"],
  ["spe", "Speed"],
];

export default function PokemonDetail() {
  const { key = "" } = useParams();
  const navigate = useNavigate();
  const { collection } = useStore();
  if (!collection) return <Skeleton className="h-[500px]" />;
  const o = collection.pokemon.find((x) => x.key === decodeURIComponent(key));
  if (!o)
    return (
      <EmptyState icon={<ShieldAlert size={28} />} title="This Pokémon has moved" action={<Button onClick={() => navigate("/pokedex")}>Back to Pokédex</Button>}>
        It is no longer in that location — it may have been transferred.
      </EmptyState>
    );
  const p = o.pokemon;
  const main = typeColor[p.types[0]] ?? "#6b7899";

  const transfer = () => {
    if (o.location.kind === "vault") navigate(`/transfer?vault=${o.location.vaultId}`);
    else navigate(`/transfer?from=${o.location.gameId}&fp=${encodeURIComponent(p.fingerprint)}`);
  };

  return (
    <div>
      <Button variant="ghost" size="sm" icon={<ArrowLeft size={18} />} onClick={() => navigate(-1)} className="-ml-2 mb-4">
        Back
      </Button>
      <div className="grid gap-6 lg:grid-cols-[380px_1fr]">
        <div className="space-y-4">
          <Card className="relative overflow-hidden p-0">
            <div className="relative grid h-[300px] place-items-center" style={{ background: `radial-gradient(circle at 50% 60%, ${main}55, transparent 70%)` }}>
              <span className="absolute left-5 top-4 text-sm font-black text-[var(--ink-faint)]">{dexNo(p.species)}</span>
              {p.shiny && (
                <Badge tone="gold" className="absolute right-4 top-4">
                  <Sparkles size={12} /> Shiny
                </Badge>
              )}
              <div className="pc-pop-in">
                <Sprite dex={p.species} shiny={p.shiny} egg={p.isEgg} size={240} official />
              </div>
            </div>
            <div className="p-6 pt-2 text-center">
              <div className="flex items-center justify-center gap-2 text-3xl font-black">
                {p.nickname} {!p.isEgg && <GenderMark g={p.gender} />}
              </div>
              <div className="text-[15px] font-semibold text-[var(--ink-soft)]">
                {p.isEgg ? "Egg" : `${p.speciesName}${p.form ? ` (${p.form})` : ""} · Lv. ${p.level}`}
              </div>
              <div className="mt-3 flex justify-center gap-1.5">
                {p.types.map((t) => (
                  <TypeBadge key={t} type={t} />
                ))}
              </div>
            </div>
          </Card>
          <Card className="space-y-3 p-5">
            <Row icon={<MapPin size={16} />} label="Stored in" value={o.location.label} />
            {o.location.gameTitle && <Row label="Game" value={o.location.gameTitle} />}
            <Row icon={<User size={16} />} label="Original Trainer" value={`${p.otName} (${p.otGender === "female" ? "♀" : "♂"}) · ID ${p.tid.toString().padStart(5, "0")}`} />
            <Row label="Origin" value={`Pokémon ${p.originGame} · Gen ${p.originGeneration}`} />
            <Button variant="primary" className="mt-2 w-full" icon={<ArrowLeftRight size={18} />} onClick={transfer} disabled={o.location.slot?.kind === "party"}>
              Transfer this Pokémon
            </Button>
            {o.location.slot?.kind === "party" && <div className="text-center text-xs text-[var(--ink-soft)]">Deposit it in a PC box in-game to transfer it.</div>}
          </Card>
        </div>

        <div className="space-y-5">
          {!p.checksumValid && <Notice tone="red">This Pokémon's data checksum is invalid. It cannot be transferred.</Notice>}
          <Card className="grid grid-cols-2 gap-x-8 gap-y-3 p-6 md:grid-cols-3">
            <Info label="Nature" value={p.nature} />
            <Info label="Ability" value={p.ability} />
            <Info label="Held item" value={p.heldItem?.name ?? "None"} />
            <Info label="Poké Ball" value={p.ball} />
            <Info label="Met at" value={`${p.metLocation}${p.metLevel ? ` (Lv. ${p.metLevel})` : " (hatched)"}`} />
            <Info label="Language" value={p.language} />
            <Info label="Friendship" value={p.friendship} />
            <Info label="Experience" value={p.exp.toLocaleString()} />
            <Info label="Pokérus" value={p.pokerus ? (p.pokerus & 0xf ? "Infected" : "Cured") : "None"} />
          </Card>
          <Card className="p-6">
            <h3 className="mb-4 text-lg font-black">Moves</h3>
            <div className="grid gap-3 md:grid-cols-2">
              {p.moves.map((m) => (
                <div key={m.id} className="flex items-center justify-between rounded-2xl px-4 py-3 text-white" style={{ background: typeColor[m.moveType] ?? "#6b7899" }}>
                  <span className="font-black drop-shadow-sm">{m.name}</span>
                  <span className="text-xs font-extrabold uppercase opacity-90">
                    {m.moveType} · PP {m.pp}
                    {m.ppUps ? ` (+${m.ppUps})` : ""}
                  </span>
                </div>
              ))}
            </div>
          </Card>
          <Card className="p-6">
            <div className="mb-4 flex items-baseline justify-between">
              <h3 className="text-lg font-black">Stats</h3>
              <span className="text-sm text-[var(--ink-soft)]">
                IV total {Object.values(p.ivs).reduce((a, b) => a + b, 0)} · EV total {Object.values(p.evs).reduce((a, b) => a + b, 0)}
              </span>
            </div>
            <div className="space-y-2.5">
              {STAT_LABELS.map(([k, label]) => (
                <div key={k} className="grid grid-cols-[90px_1fr_56px_56px_56px] items-center gap-3 text-sm">
                  <span className="font-extrabold text-[var(--ink-soft)]">{label}</span>
                  <div className="h-2.5 overflow-hidden rounded-full bg-[var(--surface-2)]">
                    <div className="h-full rounded-full bg-red-500" style={{ width: `${(p.ivs[k] / 31) * 100}%` }} />
                  </div>
                  <span className="text-right tabular-nums" title="Individual value">
                    IV {p.ivs[k]}
                  </span>
                  <span className="text-right tabular-nums" title="Effort value">
                    EV {p.evs[k]}
                  </span>
                  <span className="text-right font-black tabular-nums">{p.stats ? p.stats[k] : "—"}</span>
                </div>
              ))}
            </div>
            {!p.stats && <div className="mt-3 text-xs text-[var(--ink-faint)]">Battle stats are only stored for party Pokémon.</div>}
          </Card>
          <Card className="p-6">
            <h3 className="mb-3 flex items-center gap-2 text-lg font-black">
              <Award size={20} /> Ribbons & contest
            </h3>
            <div className="flex flex-wrap gap-2">
              {p.ribbons.length ? p.ribbons.map((r) => <Badge key={r} tone="gold">{r}</Badge>) : <span className="text-[var(--ink-soft)]">No ribbons yet.</span>}
              {p.fatefulEncounter && <Badge tone="sky">Fateful encounter</Badge>}
            </div>
            <div className="mt-4 grid grid-cols-6 gap-2 text-center text-xs">
              {(["cool", "beauty", "cute", "smart", "tough", "sheen"] as const).map((c) => (
                <div key={c} className="rounded-xl bg-[var(--surface-2)] py-2">
                  <div className="font-extrabold capitalize text-[var(--ink-soft)]">{c}</div>
                  <div className="text-base font-black">{p.contest[c]}</div>
                </div>
              ))}
            </div>
          </Card>
          <div className="text-xs text-[var(--ink-faint)]">
            PID {p.pid.toString(16).toUpperCase().padStart(8, "0")} · SID {p.sid.toString().padStart(5, "0")} · {p.fingerprint}
          </div>
        </div>
      </div>
    </div>
  );
}

function Row({ label, value, icon }: { label: string; value: string; icon?: React.ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-4 text-sm">
      <span className="flex items-center gap-1.5 font-extrabold text-[var(--ink-soft)]">
        {icon}
        {label}
      </span>
      <span className="text-right font-bold">{value}</span>
    </div>
  );
}

function Info({ label, value }: { label: string; value: React.ReactNode }) {
  return (
    <div>
      <div className="text-xs font-extrabold uppercase tracking-wide text-[var(--ink-faint)]">{label}</div>
      <div className="font-bold">{value}</div>
    </div>
  );
}
