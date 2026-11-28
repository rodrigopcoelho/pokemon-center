import { Component, type ReactNode } from "react";
import { TriangleAlert } from "lucide-react";

/** Keeps a rendering bug in one page from blanking the whole app. */
export class ErrorBoundary extends Component<{ children: ReactNode; resetKey: string }, { error: Error | null }> {
  state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  componentDidUpdate(prev: { resetKey: string }) {
    if (prev.resetKey !== this.props.resetKey && this.state.error) this.setState({ error: null });
  }

  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className="mx-auto mt-16 max-w-xl rounded-3xl border border-[var(--line)] bg-[var(--surface)] p-8 text-center shadow-[var(--shadow-card)]">
        <div className="mx-auto mb-4 grid h-14 w-14 place-items-center rounded-full bg-red-50 text-red-500">
          <TriangleAlert size={28} />
        </div>
        <h2 className="text-xl font-black">This screen ran into a problem</h2>
        <p className="mt-2 text-[15px] text-[var(--ink-soft)]">Your saves and Vault are not affected. Details: {this.state.error.message}</p>
        <button className="mt-6 h-12 rounded-2xl bg-red-500 px-6 font-bold text-white" onClick={() => window.location.reload()}>
          Reload Pokémon Center
        </button>
      </div>
    );
  }
}
