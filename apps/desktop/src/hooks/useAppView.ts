import { useCallback, useState } from "react";
import {
  type AppNav,
  type AppView,
  goBackView,
  goHomeView,
  goToView,
  INITIAL_NAV,
} from "../lib/appView";

export type { AppView };

export function useAppView(): {
  view: AppView;
  setView: (next: AppView) => void;
  goBack: () => void;
  goHome: () => void;
} {
  const [nav, setNav] = useState<AppNav>(INITIAL_NAV);
  const setView = useCallback((next: AppView) => {
    setNav((current) => goToView(current, next));
  }, []);
  const goBack = useCallback(() => {
    setNav(goBackView);
  }, []);
  const goHome = useCallback(() => {
    setNav(goHomeView);
  }, []);
  return { view: nav.view, setView, goBack, goHome };
}
