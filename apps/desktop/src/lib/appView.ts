export type AppView = "workspace" | "settings" | "welcome" | "templates" | "flows" | "queue";

export type AppNav = {
  view: AppView;
  history: AppView[];
};

export const INITIAL_NAV: AppNav = { view: "workspace", history: [] };

export function goToView(nav: AppNav, next: AppView): AppNav {
  if (nav.view === next) {
    return nav;
  }
  return { view: next, history: [...nav.history, nav.view] };
}

export function goBackView(nav: AppNav): AppNav {
  const previous = nav.history[nav.history.length - 1];
  if (previous === undefined) {
    return INITIAL_NAV;
  }
  return { view: previous, history: nav.history.slice(0, -1) };
}

export function goHomeView(): AppNav {
  return INITIAL_NAV;
}
