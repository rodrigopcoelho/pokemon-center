import { useCallback, useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { ArrowLeftRight, ChevronLeft, ChevronRight, Download, FolderOpen, Move, Pencil, Plus, Trash2, Upload, X } from "lucide-react";
import { PageHeader } from "../components/Sidebar";
import { BoxSlot, GenderMark, Sprite, TypeBadge } from "../components/pokemon";
import { Badge, Button, Card, Dialog, Field, Input, Notice, Select, Skeleton } from "../components/ui";
import { api, errorMessage } from "../lib/api";
import { dexNo } from "../lib/format";
import { useStore } from "../lib/store";
import type { VaultBox, VaultPokemon } from "../lib/types";

export default function Vault() {
  const { toast, info, dataVersion, refreshCollection } = useStore();
  const navigate = useNavigate();
  const [boxes, setBoxes] = useState<VaultBox[] | null>(null);
  const [all, setAll] = useState<VaultPokemon[]>([]);
  const [boxIdx, setBoxIdx] = useState(0);
  const [selected, setSelected] = useState<VaultPokemon | null>(null);
  const [moving, setMoving] = useState<VaultPokemon | null>(null);
  const [dialog, setDialog] = useState<null | "new" | "rename" | "import">(null);
  const [name, setName] = useState("");
  const [importResult, setImportResult] = useState<{ imported: string[]; skipped: string[] } | null>(null);

  const load = useCallback(async () => {
    try {
      const [b, p] = await Promise.all([api.vaultBoxes(), api.vaultPokemon()]);
      setBoxes(b);
      setAll(p);
      setSelected((s) => (s ? p.find((x) => x.id === s.id) ?? null : null));
    } catch (e) {
      toast("error", "Could not open the Vault", errorMessage(e));
    }
  }, [toast]);
  useEffect(() => {
    load();
  }, [load, dataVersion]);

  const box = boxes?.[Math.min(boxIdx, (boxes?.length ?? 1) - 1)];
  const slots = useMemo(() => {
    const arr: (VaultPokemon | null)[] = Array(30).fill(null);
    for (const p of all) if (p.boxId === box?.id && p.slot >= 0 && p.slot < 30) arr[p.slot] = p;
    return arr;
  }, [all, box]);

  const cycle = (d: number) => boxes && setBoxIdx((i) => (i + d + boxes.length) % boxes.length);

  const clickSlot = async (i: number) => {
    const p = slots[i];
    if (moving && box) {
      try {
        await api.moveVaultPokemon(moving.id, box.id, i);
        setMoving(null);
        await load();
        refreshCollection();
      } catch (e) {
        toast("error", "Move failed", errorMessage(e));
      }
      return;
    }
    setSelected(p);
  };

  const submitBox = async () => {
    try {
      if (dialog === "new") {
        await api.createBox(name);
        await load();
        setBoxIdx((boxes?.length ?? 0));
      } else if (dialog === "rename" && box) {
        await api.renameBox(box.id, name);
        await load();
      }
      setDialog(null);
    } catch (e) {
      toast("error", "Could not save box", errorMessage(e));
    }
  };

  const deleteBox = async () => {
    if (!box) return;
    try {
      await api.deleteBox(box.id);
      setBoxIdx(0);
      await load();
    } catch (e) {
      toast("error", "Box not deleted", errorMessage(e));
    }
  };

  const runImport = async () => {
    try {
      const r = await api.importVaultPokemon();
      setImportResult(r);
      setDialog("import");
      await load();
    } catch (e) {
      toast("error", "Import failed", errorMessage(e));
    }
  };

  const exportOne = async (p: VaultPokemon) => {
    try {
      const path = await api.exportVaultPokemon(p.id);
      toast("success", "Backup copy exported", "The Pokémon stays in the Vault. Importing the file again is refused while it lives here or in a save.");
      api.revealPath(path);
    } catch (e) {
      toast("error", "Export failed", errorMessage(e));
    }
  };

  return (
    <div>
      <PageHeader
        eyebrow="Storage"
        title="Pokémon Vault"
        subtitle={`${all.length} Pokémon across ${boxes?.length ?? 0} boxes — stored safely outside your games.`}
        actions={
          <>
            <Button icon={<Upload size={18} />} onClick={runImport}>
              Import Pokémon files
            </Button>
            <Button icon={<FolderOpen size={18} />} onClick={() => info && api.openFolder(info.paths.vaultPokemon)}>
              Vault folder
            </Button>
            <Button variant="navy" icon={<ArrowLeftRight size={18} />} onClick={() => navigate("/transfer")}>
              Transfer
            </Button>
          </>
        }
      />
      {!boxes ? (
        <Skeleton className="h-[520px]" />
      ) : (
        <div className="grid gap-6 lg:grid-cols-[1fr_340px]">
          <Card className="overflow-hidden p-0">
            <div className="pc-roof flex items-center gap-3 px-4 py-3 text-white">
              <button onClick={() => cycle(-1)} className="grid h-11 w-11 place-items-center rounded-xl hover:bg-white/15" aria-label="Previous box">
                <ChevronLeft size={24} />
              </button>
              <Select
                value={boxIdx}
                onChange={(e) => setBoxIdx(Number(e.target.value))}
                className="h-11 flex-1 border-white/30 bg-white/15 text-white [&>option]:text-navy-800"
                aria-label="Box"
              >
                {boxes.map((b, i) => (
                  <option key={b.id} value={i}>
                    {b.name} — {b.count}/{b.capacity}
                  </option>
                ))}
              </Select>
              <button onClick={() => cycle(1)} className="grid h-11 w-11 place-items-center rounded-xl hover:bg-white/15" aria-label="Next box">
                <ChevronRight size={24} />
              </button>
            </div>
            {moving && (
              <div className="flex items-center justify-between bg-sky-100 px-4 py-2.5 text-sm font-bold text-navy-700 dark:bg-sky-500/20 dark:text-sky-100">
                Choose a slot for {moving.pokemon.nickname} (occupied slots swap). Switch boxes with the arrows.
                <Button size="sm" variant="ghost" icon={<X size={16} />} onClick={() => setMoving(null)}>
                  Cancel
                </Button>
              </div>
            )}
            <div className="grid grid-cols-6 gap-2.5 bg-[var(--surface-2)]/50 p-4">
              {slots.map((p, i) => (
                <BoxSlot key={i} p={p?.pokemon ?? null} selected={!!p && (selected?.id === p.id || moving?.id === p.id)} onClick={() => clickSlot(i)} label={`Slot ${i + 1}`} />
              ))}
            </div>
            <div className="flex flex-wrap gap-2 border-t border-[var(--line)] px-4 py-3">
              <Button size="sm" icon={<Plus size={16} />} onClick={() => (setName(`Box ${boxes.length + 1}`), setDialog("new"))}>
                New box
              </Button>
              <Button size="sm" icon={<Pencil size={16} />} onClick={() => (setName(box?.name ?? ""), setDialog("rename"))}>
                Rename
              </Button>
              <Button size="sm" variant="danger" icon={<Trash2 size={16} />} onClick={deleteBox} disabled={!box || box.count > 0 || boxes.length <= 1}>
                Delete empty box
              </Button>
            </div>
          </Card>

          <Card className="p-5">
            {selected ? (
              <div className="space-y-4">
                <div className="flex flex-col items-center text-center">
                  <span className="self-start text-xs font-black text-[var(--ink-faint)]">{dexNo(selected.pokemon.species)}</span>
                  <Sprite dex={selected.pokemon.species} shiny={selected.pokemon.shiny} egg={selected.pokemon.isEgg} size={150} official />
                  <div className="flex items-center gap-2 text-2xl font-black">
                    {selected.pokemon.nickname} <GenderMark g={selected.pokemon.gender} />
                  </div>
                  <div className="text-sm font-semibold text-[var(--ink-soft)]">
                    {selected.pokemon.speciesName} · Lv. {selected.pokemon.level}
                  </div>
                  <div className="mt-2 flex gap-1">
                    {selected.pokemon.types.map((t) => (
                      <TypeBadge key={t} type={t} small />
                    ))}
                    {selected.pokemon.shiny && <Badge tone="gold">Shiny</Badge>}
                  </div>
                </div>
                <div className="space-y-1.5 rounded-2xl bg-[var(--surface-2)] p-4 text-sm">
                  <KV k="OT" v={`${selected.pokemon.otName} · ${selected.pokemon.tid.toString().padStart(5, "0")}`} />
                  <KV k="Nature" v={selected.pokemon.nature} />
                  <KV k="Ability" v={selected.pokemon.ability} />
                  <KV k="Item" v={selected.pokemon.heldItem?.name ?? "None"} />
                  <KV k="Origin" v={selected.pokemon.originGame} />
                  <KV k="Came from" v={selected.sourceLabel ?? "—"} />
                </div>
                <div className="grid grid-cols-2 gap-2">
                  <Button size="sm" icon={<Move size={16} />} onClick={() => setMoving(selected)}>
                    Move
                  </Button>
                  <Button size="sm" icon={<Download size={16} />} onClick={() => exportOne(selected)}>
                    Export
                  </Button>
                  <Button size="sm" className="col-span-2" variant="primary" icon={<ArrowLeftRight size={16} />} onClick={() => navigate(`/transfer?vault=${selected.id}`)}>
                    Send to a game
                  </Button>
                  <Button size="sm" className="col-span-2" variant="ghost" onClick={() => navigate(`/pokemon/${encodeURIComponent(`vault:${selected.id}`)}`)}>
                    Full details
                  </Button>
                </div>
              </div>
            ) : (
              <div className="py-10 text-center text-[var(--ink-soft)]">
                <div className="mx-auto mb-3 grid h-16 w-16 place-items-center rounded-full bg-sky-100 text-sky-500 dark:bg-sky-500/15">
                  <Move size={28} />
                </div>
                Select a Pokémon to see its details, move it between boxes or send it to a game.
              </div>
            )}
          </Card>
        </div>
      )}

      <Dialog
        open={dialog === "new" || dialog === "rename"}
        onClose={() => setDialog(null)}
        title={dialog === "new" ? "New box" : "Rename box"}
        footer={
          <>
            <Button onClick={() => setDialog(null)}>Cancel</Button>
            <Button variant="primary" onClick={submitBox}>
              Save
            </Button>
          </>
        }
      >
        <Field label="Box name" hint="Up to 24 characters.">
          <Input value={name} onChange={(e) => setName(e.target.value)} maxLength={24} data-autofocus onKeyDown={(e) => e.key === "Enter" && submitBox()} />
        </Field>
      </Dialog>

      <Dialog open={dialog === "import"} onClose={() => setDialog(null)} title="Import results" footer={<Button onClick={() => setDialog(null)}>Done</Button>}>
        {importResult && (
          <div className="space-y-3">
            {importResult.imported.length === 0 && importResult.skipped.length === 0 && (
              <Notice>
                No .pk1–.pk7 files found. Place Pokémon files (for example exported from PKHeX) in <b>{info?.paths.vaultPokemon}</b> and import again.
              </Notice>
            )}
            {importResult.imported.length > 0 && (
              <Notice tone="mint">
                Imported: {importResult.imported.join(", ")}. The files were moved to Vault/Pokemon/Imported.
              </Notice>
            )}
            {importResult.skipped.map((s) => (
              <Notice key={s} tone="gold">
                {s}
              </Notice>
            ))}
          </div>
        )}
      </Dialog>
    </div>
  );
}

function KV({ k, v }: { k: string; v: string }) {
  return (
    <div className="flex justify-between gap-3">
      <span className="font-extrabold text-[var(--ink-soft)]">{k}</span>
      <span className="truncate text-right font-bold">{v}</span>
    </div>
  );
}
