import { useCallback, useEffect, useMemo, useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { Archive, ArrowRight, CheckCircle2, CircleAlert, CircleX, History, ShieldCheck, TriangleAlert } from "lucide-react";
import { PageHeader } from "../components/Sidebar";
import { BoxSlot, Sprite } from "../components/pokemon";
import { Badge, Button, Card, Dialog, EmptyState, Notice, Select, Skeleton, cn } from "../components/ui";
import { api, errorMessage } from "../lib/api";
import { dateTime, saveReadOnlyReason } from "../lib/format";
import { useAsync, useStore } from "../lib/store";
import type { Endpoint, Pokemon, SaveContents, SlotRef, TransferOutcome, TransferPreview, VaultBox, VaultPokemon } from "../lib/types";

const VAULT = "__vault__";

interface Picked {
  pokemon: Pokemon;
  endpoint: Endpoint;
}

export default function Transfer() {
  const [params] = useSearchParams();
  const navigate = useNavigate();
  const { games, toast, dataVersion, runningGameId } = useStore();
  const eligible = useMemo(() => (games ?? []).filter((g) => g.saveFamily && !g.missing), [games]);

  const [source, setSource] = useState<string>(params.get("vault") ? VAULT : params.get("from") ?? "");
  const [dest, setDest] = useState<string>("");
  const [picked, setPicked] = useState<Picked | null>(null);
  const [destBox, setDestBox] = useState<number | null>(null);
  const [preview, setPreview] = useState<TransferPreview | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [phase, setPhase] = useState<"idle" | "review" | "running" | "done">("idle");
  const [outcome, setOutcome] = useState<TransferOutcome | null>(null);
  const history = useAsync(() => api.transfers(30), [dataVersion]);

  useEffect(() => {
    if (!source && eligible.length) setSource(eligible[0].id);
  }, [eligible, source]);
  useEffect(() => {
    if (dest === source) setDest("");
    if (!dest) setDest(source === VAULT ? eligible[0]?.id ?? "" : VAULT);
  }, [source, dest, eligible]);

  const request = picked && dest
    ? {
        source: picked.endpoint,
        destination: (dest === VAULT ? { kind: "vault", pokemonId: null, boxId: destBox } : { kind: "save", gameId: dest, slot: null }) as Endpoint,
        fingerprint: picked.pokemon.fingerprint,
      }
    : null;

  const review = async () => {
    if (!request) return;
    setPreview(null);
    setPreviewError(null);
    setPhase("review");
    try {
      setPreview(await api.previewTransfer(request));
    } catch (e) {
      setPreviewError(errorMessage(e));
    }
  };

  const execute = async () => {
    if (!request) return;
    setPhase("running");
    const started = Date.now();
    try {
      const out = await api.executeTransfer(request);
      // Let the animation breathe a little; the transfer itself is already committed.
      await new Promise((r) => setTimeout(r, Math.max(0, 1100 - (Date.now() - started))));
      setOutcome(out);
      setPhase("done");
      setPicked(null);
      history.reload();
    } catch (e) {
      setPhase("review");
      setPreviewError(errorMessage(e));
      toast("error", "Transfer not completed", errorMessage(e));
    }
  };

  if (games === null) return <Skeleton className="h-[520px]" />;
  if (eligible.length === 0)
    return (
      <div>
        <PageHeader eyebrow="Trading" title="Pokémon Transfer" />
        <EmptyState icon={<Archive size={28} />} title="No compatible saves yet">
          Transfers work between games of the same generation and the Vault (Generation I–VI; Generation VII is read-only). Add a game and save in-game, then come back.
        </EmptyState>
      </div>
    );

  return (
    <div>
      <PageHeader
        eyebrow="Trading"
        title="Pokémon Transfer"
        subtitle="Move a Pokémon between your games and the Vault. It always exists in exactly one place."
      />
      {runningGameId && (
        <Notice tone="gold" icon={<TriangleAlert size={18} />} className="mb-6">
          A game is running. Close RetroArch before transferring — the emulator would overwrite the save when it exits.
        </Notice>
      )}
      <div className="grid items-start gap-5 lg:grid-cols-[1fr_120px_1fr]">
        <Terminal title="From" tone="red">
          <Select value={source} onChange={(e) => (setSource(e.target.value), setPicked(null))} className="mb-4 w-full" aria-label="Source">
            {eligible.map((g) => (
              <option key={g.id} value={g.id}>
                {g.title}
                {saveReadOnlyReason(g) ? " (read-only)" : ""}
              </option>
            ))}
            <option value={VAULT}>Pokémon Vault</option>
          </Select>
          {(() => {
            const g = eligible.find((x) => x.id === source);
            const r = g && saveReadOnlyReason(g);
            return r ? <Notice tone="gold" className="mb-3">{r}</Notice> : null;
          })()}
          {source === VAULT ? (
            <VaultPicker picked={picked} onPick={setPicked} preselect={params.get("vault")} version={dataVersion} />
          ) : source ? (
            <SavePicker gameId={source} picked={picked} onPick={setPicked} preselectFp={params.get("fp")} version={dataVersion} />
          ) : null}
        </Terminal>

        <div className="flex flex-col items-center justify-center gap-4 pt-24">
          <div className="relative grid h-24 w-24 place-items-center rounded-full border-4 border-[var(--line)] bg-[var(--surface)] shadow-[var(--shadow-card)]">
            {picked ? <Sprite dex={picked.pokemon.species} shiny={picked.pokemon.shiny} egg={picked.pokemon.isEgg} size={72} /> : <ArrowRight size={34} className="text-[var(--ink-faint)]" />}
          </div>
          <Button variant="primary" size="lg" disabled={!request || !!runningGameId} onClick={review} className="w-full" data-nav-default>
            Review
          </Button>
        </div>

        <Terminal title="To" tone="navy">
          <Select value={dest} onChange={(e) => setDest(e.target.value)} className="mb-4 w-full" aria-label="Destination">
            {eligible
              .filter((g) => g.id !== source)
              .map((g) => (
                <option key={g.id} value={g.id}>
                  {g.title}
                  {saveReadOnlyReason(g) ? " (read-only)" : ""}
                </option>
              ))}
            {source !== VAULT && <option value={VAULT}>Pokémon Vault</option>}
          </Select>
          {(() => {
            const g = eligible.find((x) => x.id === dest);
            const r = g && saveReadOnlyReason(g);
            return r ? <Notice tone="gold" className="mb-3">{r}</Notice> : null;
          })()}
          {dest === VAULT ? <VaultBoxChooser value={destBox} onChange={setDestBox} /> : dest ? <DestSave gameId={dest} version={dataVersion} /> : null}
        </Terminal>
      </div>

      <section className="mt-10">
        <h2 className="mb-4 flex items-center gap-2 text-xl font-black">
          <History size={20} /> Transfer history
        </h2>
        <Card className="divide-y divide-[var(--line)]">
          {(history.data ?? []).length === 0 && <div className="px-5 py-6 text-[var(--ink-soft)]">No transfers yet.</div>}
          {(history.data ?? []).map((t) => (
            <div key={t.id} className="flex items-center gap-4 px-5 py-3">
              <Sprite dex={t.species} size={48} />
              <div className="min-w-0 flex-1">
                <div className="font-black">{t.nickname}</div>
                <div className="truncate text-sm text-[var(--ink-soft)]">
                  {t.sourceLabel} → {t.destLabel}
                </div>
                {t.error && <div className="truncate text-xs text-red-500">{t.error}</div>}
              </div>
              <div className="text-right">
                <Badge tone={t.status === "committed" ? "mint" : t.status === "rolled_back" ? "gold" : "red"}>
                  {t.status === "committed" ? "Completed" : t.status === "rolled_back" ? "Rolled back" : "Failed"}
                </Badge>
                <div className="mt-1 text-xs text-[var(--ink-faint)]">
                  {dateTime(t.createdAt)} · {t.id.slice(0, 8)}
                </div>
              </div>
            </div>
          ))}
        </Card>
      </section>

      <Dialog
        open={phase !== "idle"}
        onClose={() => phase !== "running" && setPhase("idle")}
        title={phase === "done" ? "Transfer complete" : phase === "running" ? "Transferring…" : "Review transfer"}
        wide
        footer={
          phase === "review" ? (
            <>
              <Button onClick={() => setPhase("idle")}>Cancel</Button>
              <Button variant="primary" disabled={!preview?.allowed} onClick={execute} data-autofocus icon={<ShieldCheck size={18} />}>
                Confirm transfer
              </Button>
            </>
          ) : phase === "done" ? (
            <>
              <Button onClick={() => setPhase("idle")}>Transfer another</Button>
              <Button variant="primary" onClick={() => navigate(dest === VAULT ? "/vault" : `/games/${dest}`)} data-autofocus>
                Go to destination
              </Button>
            </>
          ) : undefined
        }
      >
        {phase === "running" && picked && <TransferAnimation pokemon={picked.pokemon} />}
        {phase === "running" && !picked && preview && <TransferAnimation pokemon={preview.pokemon} />}
        {phase === "done" && outcome && preview && (
          <div className="flex flex-col items-center py-4 text-center">
            <div className="pc-pop-in">
              <Sprite dex={preview.pokemon.species} shiny={preview.pokemon.shiny} egg={preview.pokemon.isEgg} size={160} official />
            </div>
            <div className="mt-2 flex items-center gap-2 text-2xl font-black">
              <CheckCircle2 className="text-mint-600" /> {preview.pokemon.nickname} arrived safely!
            </div>
            <div className="mt-1 text-[var(--ink-soft)]">Now in {outcome.destLabel}</div>
            <div className="mt-3 text-xs text-[var(--ink-faint)]">Transaction {outcome.transferId} · both saves were backed up first.</div>
          </div>
        )}
        {phase === "review" && (
          <>
            {previewError && (
              <Notice tone="red" icon={<CircleX size={18} />} className="mb-4">
                {previewError}
              </Notice>
            )}
            {!preview && !previewError && <Skeleton className="h-60" />}
            {preview && <PreviewBody preview={preview} />}
          </>
        )}
      </Dialog>
    </div>
  );
}

function Terminal({ title, tone, children }: { title: string; tone: "red" | "navy"; children: React.ReactNode }) {
  return (
    <Card className="overflow-hidden p-0">
      <div className={cn("px-5 py-3 text-sm font-black uppercase tracking-[0.2em] text-white", tone === "red" ? "pc-roof" : "bg-navy-800 dark:bg-navy-600")}>{title}</div>
      <div className="p-4">{children}</div>
    </Card>
  );
}

function SavePicker({
  gameId,
  picked,
  onPick,
  preselectFp,
  version,
}: {
  gameId: string;
  picked: Picked | null;
  onPick: (p: Picked | null) => void;
  preselectFp: string | null;
  version: number;
}) {
  const [c, setC] = useState<SaveContents | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [box, setBox] = useState(0);
  useEffect(() => {
    setC(null);
    setErr(null);
    api
      .saveContents(gameId)
      .then((sc) => {
        setC(sc);
        if (preselectFp) {
          for (const b of sc.save.boxes) {
            const m = b.slots.find((s) => s?.pokemon.fingerprint === preselectFp);
            if (m) {
              setBox(b.index);
              onPick({ pokemon: m.pokemon, endpoint: { kind: "save", gameId, slot: m.location } });
            }
          }
        }
      })
      .catch((e) => setErr(errorMessage(e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [gameId, version]);
  if (err) return <Notice tone="red">{err}</Notice>;
  if (!c) return <Skeleton className="h-72" />;
  const b = c.save.boxes[box];
  const isPicked = (loc: SlotRef) => picked?.endpoint.kind === "save" && JSON.stringify(picked.endpoint.slot) === JSON.stringify(loc);
  return (
    <div className="space-y-3">
      <div className="text-sm text-[var(--ink-soft)]">
        Trainer <b>{c.save.trainer.name}</b> · {c.save.layout}
      </div>
      <Select value={box} onChange={(e) => setBox(Number(e.target.value))} className="w-full" aria-label="Box">
        {c.save.boxes.map((bx) => (
          <option key={bx.index} value={bx.index}>
            {bx.name} ({bx.slots.filter(Boolean).length}/30)
          </option>
        ))}
      </Select>
      <div className="grid grid-cols-6 gap-1.5">
        {b.slots.map((s, i) => (
          <BoxSlot
            key={i}
            p={s?.pokemon ?? null}
            selected={!!s && isPicked(s.location)}
            disabled={!s}
            onClick={() => s && onPick({ pokemon: s.pokemon, endpoint: { kind: "save", gameId, slot: s.location } })}
          />
        ))}
      </div>
      <div>
        <div className="mb-1.5 text-xs font-extrabold uppercase tracking-wide text-[var(--ink-faint)]">Party (deposit in-game to transfer)</div>
        <div className="grid grid-cols-6 gap-1.5">
          {c.save.party.map((m) => (
            <BoxSlot key={m.locationLabel} p={m.pokemon} disabled />
          ))}
        </div>
      </div>
      {c.hasSaveStates && <Notice tone="gold">This game has emulator save states. Loading an older state after transferring would bring the old save back.</Notice>}
    </div>
  );
}

function VaultPicker({ picked, onPick, preselect, version }: { picked: Picked | null; onPick: (p: Picked | null) => void; preselect: string | null; version: number }) {
  const [boxes, setBoxes] = useState<VaultBox[]>([]);
  const [mons, setMons] = useState<VaultPokemon[] | null>(null);
  const [box, setBox] = useState<number | null>(null);
  const load = useCallback(async () => {
    const [b, m] = await Promise.all([api.vaultBoxes(), api.vaultPokemon()]);
    setBoxes(b);
    setMons(m);
    const pre = preselect ? m.find((x) => x.id === preselect) : undefined;
    if (pre) {
      setBox(pre.boxId);
      onPick({ pokemon: pre.pokemon, endpoint: { kind: "vault", pokemonId: pre.id, boxId: null } });
    } else setBox((cur) => cur ?? b[0]?.id ?? null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [preselect]);
  useEffect(() => {
    load();
  }, [load, version]);
  if (!mons) return <Skeleton className="h-72" />;
  const slots: (VaultPokemon | null)[] = Array(30).fill(null);
  for (const m of mons) if (m.boxId === box) slots[m.slot] = m;
  return (
    <div className="space-y-3">
      <Select value={box ?? ""} onChange={(e) => setBox(Number(e.target.value))} className="w-full" aria-label="Vault box">
        {boxes.map((b) => (
          <option key={b.id} value={b.id}>
            {b.name} ({b.count}/30)
          </option>
        ))}
      </Select>
      <div className="grid grid-cols-6 gap-1.5">
        {slots.map((m, i) => (
          <BoxSlot
            key={i}
            p={m?.pokemon ?? null}
            disabled={!m}
            selected={!!m && picked?.endpoint.kind === "vault" && picked.endpoint.pokemonId === m.id}
            onClick={() => m && onPick({ pokemon: m.pokemon, endpoint: { kind: "vault", pokemonId: m.id, boxId: null } })}
          />
        ))}
      </div>
    </div>
  );
}

function DestSave({ gameId, version }: { gameId: string; version: number }) {
  const [c, setC] = useState<SaveContents | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    setC(null);
    setErr(null);
    api.saveContents(gameId).then(setC).catch((e) => setErr(errorMessage(e)));
  }, [gameId, version]);
  if (err) return <Notice tone="red">{err}</Notice>;
  if (!c) return <Skeleton className="h-40" />;
  const free = c.save.boxes.reduce((a, b) => a + b.slots.filter((s) => !s).length, 0);
  const firstBox = c.save.boxes.find((b) => b.slots.some((s) => !s));
  return (
    <div className="space-y-3 text-[15px]">
      <div>
        Trainer <b>{c.save.trainer.name}</b> · ID {c.save.trainer.tid.toString().padStart(5, "0")}
      </div>
      <div className="rounded-2xl bg-[var(--surface-2)] p-4">
        <div className="text-xs font-extrabold uppercase tracking-wide text-[var(--ink-faint)]">Arrives in</div>
        <div className="text-lg font-black">{firstBox ? `${firstBox.name}, first free slot` : "No free PC slot"}</div>
        <div className="text-sm text-[var(--ink-soft)]">{free} free PC slots</div>
      </div>
      {c.hasSaveStates && <Notice tone="gold">This game has emulator save states. Loading an older state after transferring would remove the Pokémon again.</Notice>}
      <div className="text-sm text-[var(--ink-soft)]">The original trainer, ID and every stat are kept exactly as they are — just like a real trade.</div>
    </div>
  );
}

function VaultBoxChooser({ value, onChange }: { value: number | null; onChange: (v: number | null) => void }) {
  const { data } = useAsync(() => api.vaultBoxes(), []);
  return (
    <div className="space-y-3">
      <Select value={value ?? ""} onChange={(e) => onChange(e.target.value ? Number(e.target.value) : null)} className="w-full" aria-label="Vault box">
        <option value="">First box with space</option>
        {(data ?? []).map((b) => (
          <option key={b.id} value={b.id} disabled={b.count >= b.capacity}>
            {b.name} ({b.count}/30)
          </option>
        ))}
      </Select>
      <div className="text-sm text-[var(--ink-soft)]">The Vault keeps the Pokémon's original game data byte-for-byte, so it can return to a compatible game later.</div>
    </div>
  );
}

function PreviewBody({ preview }: { preview: TransferPreview }) {
  const p = preview.pokemon;
  return (
    <div className="space-y-5">
      <div className="flex items-center gap-5 rounded-3xl bg-[var(--surface-2)] p-4">
        <Sprite dex={p.species} shiny={p.shiny} egg={p.isEgg} size={96} />
        <div className="min-w-0 flex-1">
          <div className="text-2xl font-black">{p.nickname}</div>
          <div className="text-sm text-[var(--ink-soft)]">
            {p.isEgg ? "Egg" : `${p.speciesName} · Lv. ${p.level}`} · OT {p.otName} ({p.tid.toString().padStart(5, "0")})
          </div>
          <div className="mt-2 flex flex-wrap items-center gap-2 text-sm font-bold">
            <span className="rounded-xl bg-[var(--surface)] px-3 py-1.5">{preview.sourceLabel}</span>
            <ArrowRight size={18} className="text-red-500" />
            <span className="rounded-xl bg-[var(--surface)] px-3 py-1.5">{preview.destLabel}</span>
          </div>
        </div>
      </div>
      <div className="grid gap-2 md:grid-cols-2">
        {preview.checks.map((c) => (
          <div key={c.label + c.detail} className="flex gap-3 rounded-2xl border border-[var(--line)] px-3.5 py-3">
            {c.ok ? (
              <CheckCircle2 size={20} className="mt-0.5 shrink-0 text-mint-600" />
            ) : c.blocking ? (
              <CircleX size={20} className="mt-0.5 shrink-0 text-red-500" />
            ) : (
              <CircleAlert size={20} className="mt-0.5 shrink-0 text-gold-600" />
            )}
            <div>
              <div className="text-sm font-black">{c.label}</div>
              <div className="text-sm text-[var(--ink-soft)]">{c.detail}</div>
            </div>
          </div>
        ))}
      </div>
      {preview.warnings.map((w) => (
        <Notice key={w} tone="gold" icon={<TriangleAlert size={18} />}>
          {w}
        </Notice>
      ))}
      {preview.blockers.length > 0 ? (
        <Notice tone="red" icon={<CircleX size={18} />}>
          <div className="font-black">This transfer can't happen</div>
          {preview.blockers.map((b) => (
            <div key={b}>{b}</div>
          ))}
        </Notice>
      ) : (
        <Notice tone="mint" icon={<ShieldCheck size={18} />}>
          Both saves are backed up and verified before anything is written. The Pokémon is removed from its source and added to the destination in one
          transaction — if anything fails, everything is restored.
        </Notice>
      )}
    </div>
  );
}

function TransferAnimation({ pokemon }: { pokemon: Pokemon }) {
  return (
    <div className="relative flex h-56 items-center justify-between px-10">
      <div className="h-24 w-24 rounded-3xl border-4 border-red-400 bg-red-50 dark:bg-red-700/20" />
      <div className="absolute inset-x-36 top-1/2 h-1.5 -translate-y-1/2 rounded-full bg-[var(--line)]" />
      <div className="pc-transfer-orb absolute left-14 top-1/2">
          <div className="grid h-20 w-20 place-items-center rounded-full bg-white shadow-[0_0_40px_10px_rgb(90_169_230/0.55)] dark:bg-navy-700">
            <Sprite dex={pokemon.species} shiny={pokemon.shiny} egg={pokemon.isEgg} size={64} />
          </div>
      </div>
      <div className="h-24 w-24 rounded-3xl border-4 border-navy-400 bg-navy-50 dark:bg-navy-700" />
    </div>
  );
}
