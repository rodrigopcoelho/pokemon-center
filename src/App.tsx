import { useEffect, useRef } from "react";
import { Route, Routes, useLocation, useNavigate } from "react-router-dom";
import { NAV, Sidebar } from "./components/Sidebar";
import { installNavigation } from "./lib/nav/spatial";
import { ErrorBoundary } from "./components/ErrorBoundary";
import Home from "./pages/Home";
import Games from "./pages/Games";
import GameDetail from "./pages/GameDetail";
import Pokedex from "./pages/Pokedex";
import PokemonDetail from "./pages/PokemonDetail";
import Vault from "./pages/Vault";
import Transfer from "./pages/Transfer";
import Achievements from "./pages/Achievements";
import SettingsPage from "./pages/Settings";

export default function App() {
  const location = useLocation();
  const navigate = useNavigate();
  const mainRef = useRef<HTMLElement>(null);
  const pathRef = useRef(location.pathname);
  pathRef.current = location.pathname;

  useEffect(
    () =>
      installNavigation({
        back: () => {
          if (pathRef.current !== "/") navigate(-1);
        },
        section: (delta) => {
          const idx = NAV.findIndex((n) => (n.to === "/" ? pathRef.current === "/" : pathRef.current.startsWith(n.to)));
          const next = NAV[(Math.max(idx, 0) + delta + NAV.length) % NAV.length];
          navigate(next.to);
        },
      }),
    [navigate],
  );

  useEffect(() => {
    mainRef.current?.scrollTo({ top: 0 });
  }, [location.pathname]);

  return (
    <div className="flex h-full">
      <Sidebar />
      <main ref={mainRef} className="pc-floor relative min-w-0 flex-1 overflow-y-auto overflow-x-hidden">
        {/* CSS-driven page transition: independent of requestAnimationFrame, so it
            can never leave a page invisible if the compositor throttles frames. */}
        <div key={location.pathname} className="pc-page-in mx-auto max-w-[1180px] px-8 pb-16 pt-8">
            <ErrorBoundary resetKey={location.pathname}>
            <Routes location={location}>
              <Route path="/" element={<Home />} />
              <Route path="/games" element={<Games />} />
              <Route path="/games/:id" element={<GameDetail />} />
              <Route path="/pokedex" element={<Pokedex />} />
              <Route path="/pokemon/:key" element={<PokemonDetail />} />
              <Route path="/vault" element={<Vault />} />
              <Route path="/transfer" element={<Transfer />} />
              <Route path="/achievements" element={<Achievements />} />
              <Route path="/settings" element={<SettingsPage />} />
            </Routes>
            </ErrorBoundary>
        </div>
      </main>
    </div>
  );
}
