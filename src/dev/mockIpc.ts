// Browser preview mode (dev only): when the UI runs in a normal browser
// instead of the Tauri shell, answer IPC calls from `src/dev/fixtures.json`,
// a snapshot of real backend responses produced by
// `cargo run --example dump_fixtures --features testkit`. Never bundled in
// production builds and never used inside the app.
import { mockIPC } from "@tauri-apps/api/mocks";

export async function install() {
  const files = import.meta.glob("./fixtures.json", { import: "default" });
  const load = files["./fixtures.json"];
  const fx = (load ? ((await load()) as Record<string, unknown>) : {}) as Record<string, unknown>;
  mockIPC((cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    if (cmd.startsWith("plugin:")) return 0;
    if (cmd === "get_game_detail") return fx[`get_game_detail:${a.id}`];
    if (cmd === "get_save_contents") {
      const v = fx[`get_save_contents:${a.gameId}`];
      if (!v) throw { code: "missing", message: "No save file yet. Play the game and save in-game." };
      return v;
    }
    if (cmd === "preview_transfer") {
      const req = a.request as { fingerprint: string };
      const v = fx[`preview_transfer:${req.fingerprint}`];
      if (!v) throw { code: "preview", message: "Browser preview has no fixture for this transfer." };
      return v;
    }
    if (cmd in fx) return fx[cmd];
    throw { code: "preview", message: `"${cmd}" is not available in browser preview.` };
  });
  const internals = (window as unknown as { __TAURI_INTERNALS__: Record<string, unknown> }).__TAURI_INTERNALS__;
  internals.convertFileSrc = (path: string) => {
    const m = /^(sprite|art)\/(\d+)(\/shiny)?$/.exec(path);
    if (!m) return "data:,"; // covers fall back to generated artwork
    const base = "https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon";
    return m[1] === "sprite" ? `${base}${m[3] ? "/shiny" : ""}/${m[2]}.png` : `${base}/other/official-artwork${m[3] ? "/shiny" : ""}/${m[2]}.png`;
  };
  console.info("[pokemon-center] browser preview mode with fixture data");
}
