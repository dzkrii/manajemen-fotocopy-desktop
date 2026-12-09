import {
  DEFAULT_THEME_PREFERENCE,
  getThemeDefinition,
  isThemePreference,
  resolveThemePreference,
  THEME_STORAGE_KEY,
  type ThemeDefinition,
  type ThemeId,
  type ThemePreference,
} from "$lib/theme/themes";

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

export interface MediaQueryListLike {
  matches: boolean;
  addEventListener?: (
    type: "change",
    listener: (event: MediaQueryListEvent) => void,
  ) => void;
  removeEventListener?: (
    type: "change",
    listener: (event: MediaQueryListEvent) => void,
  ) => void;
  addListener?: (listener: (event: MediaQueryListEvent) => void) => void;
  removeListener?: (listener: (event: MediaQueryListEvent) => void) => void;
}

export interface ThemeRootElementLike {
  setAttribute(name: string, value: string): void;
  style?: { colorScheme?: string };
  classList?: {
    add(token: string): void;
    remove(token: string): void;
  };
}

export interface ThemeStoreEnvironment {
  getStorage?: () => StorageLike | null;
  getRootElement?: () => ThemeRootElementLike | null;
  matchMedia?: (query: string) => MediaQueryListLike | null;
  addWindowStorageListener?: (
    listener: (event: StorageEvent) => void,
  ) => () => void;
  scheduleTimer?: (fn: () => void, ms: number) => ReturnType<typeof setTimeout>;
  clearTimer?: (id: ReturnType<typeof setTimeout>) => void;
}

const TRANSITION_CLASS = "theme-transitioning";
const TRANSITION_DURATION_MS = 180;

function defaultEnvironment(): Required<ThemeStoreEnvironment> {
  return {
    getStorage: () => {
      if (typeof window === "undefined") return null;
      try {
        return window.localStorage ?? null;
      } catch {
        return null;
      }
    },
    getRootElement: () => {
      if (typeof document === "undefined") return null;
      return document.documentElement ?? null;
    },
    matchMedia: (query: string) => {
      if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
        return null;
      }
      try {
        return window.matchMedia(query);
      } catch {
        return null;
      }
    },
    addWindowStorageListener: (listener) => {
      if (typeof window === "undefined") return () => {};
      window.addEventListener("storage", listener);
      return () => window.removeEventListener("storage", listener);
    },
    scheduleTimer: (fn, ms) => setTimeout(fn, ms),
    clearTimer: (id) => clearTimeout(id),
  };
}

export class ThemeStore {
  preference = $state<ThemePreference>(DEFAULT_THEME_PREFERENCE);
  systemPrefersDark = $state<boolean>(false);
  loaded = $state<boolean>(false);

  resolvedTheme = $derived<ThemeId>(
    resolveThemePreference(this.preference, this.systemPrefersDark),
  );

  activeDefinition = $derived<ThemeDefinition>(
    getThemeDefinition(this.resolvedTheme),
  );

  private readonly env: Required<ThemeStoreEnvironment>;
  private transitionTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(environment: ThemeStoreEnvironment = {}) {
    this.env = { ...defaultEnvironment(), ...environment };
  }

  private readSystemPrefersDark(): boolean {
    try {
      const mql = this.env.matchMedia("(prefers-color-scheme: dark)");
      return Boolean(mql?.matches);
    } catch {
      return false;
    }
  }

  private readStoredPreference(): ThemePreference {
    try {
      const storage = this.env.getStorage();
      const raw = storage?.getItem(THEME_STORAGE_KEY);
      return isThemePreference(raw) ? raw : DEFAULT_THEME_PREFERENCE;
    } catch {
      return DEFAULT_THEME_PREFERENCE;
    }
  }

  private writeStoredPreference(preference: ThemePreference): boolean {
    try {
      const storage = this.env.getStorage();
      if (!storage) return false;
      storage.setItem(THEME_STORAGE_KEY, preference);
      return true;
    } catch {
      return false;
    }
  }

  private applyToDocument(animateTransition: boolean): void {
    const root = this.env.getRootElement();
    if (!root) return;

    const themeId = this.resolvedTheme;
    const def = getThemeDefinition(themeId);

    if (animateTransition && root.classList) {
      if (this.transitionTimer !== null) {
        this.env.clearTimer(this.transitionTimer);
        this.transitionTimer = null;
      }
      root.classList.add(TRANSITION_CLASS);
      this.transitionTimer = this.env.scheduleTimer(() => {
        root.classList?.remove(TRANSITION_CLASS);
        this.transitionTimer = null;
      }, TRANSITION_DURATION_MS);
    }

    root.setAttribute("data-theme", themeId);
    if (root.style) {
      root.style.colorScheme = def.kind;
    }
  }

  load(): ThemePreference {
    this.systemPrefersDark = this.readSystemPrefersDark();
    this.preference = this.readStoredPreference();
    this.loaded = true;
    this.applyToDocument(false);
    return this.preference;
  }

  setPreference(next: ThemePreference): ThemePreference {
    const safeNext = isThemePreference(next) ? next : DEFAULT_THEME_PREFERENCE;
    const prevResolved = this.resolvedTheme;

    if (safeNext === "sistem") {
      this.systemPrefersDark = this.readSystemPrefersDark();
    }

    this.preference = safeNext;
    this.loaded = true;
    this.writeStoredPreference(safeNext);

    const nextResolved = this.resolvedTheme;
    this.applyToDocument(prevResolved !== nextResolved);
    return safeNext;
  }

  syncSystemTheme(prefersDark?: boolean): void {
    const prevResolved = this.resolvedTheme;
    this.systemPrefersDark =
      typeof prefersDark === "boolean" ? prefersDark : this.readSystemPrefersDark();

    if (this.preference === "sistem") {
      this.applyToDocument(prevResolved !== this.resolvedTheme);
    }
  }

  startListening(): () => void {
    let mql: MediaQueryListLike | null = null;
    try {
      mql = this.env.matchMedia("(prefers-color-scheme: dark)");
    } catch {
      mql = null;
    }

    const handleMediaChange = (event: MediaQueryListEvent) => {
      this.syncSystemTheme(event.matches);
    };

    if (mql) {
      try {
        if (typeof mql.addEventListener === "function") {
          mql.addEventListener("change", handleMediaChange);
        } else if (typeof mql.addListener === "function") {
          mql.addListener(handleMediaChange);
        }
      } catch {
        // Ignore listener registration errors in restricted runtimes
      }
    }

    const stopStorageListener = this.env.addWindowStorageListener((event) => {
      if (event.key !== THEME_STORAGE_KEY) return;
      const next = isThemePreference(event.newValue)
        ? event.newValue
        : DEFAULT_THEME_PREFERENCE;
      const prevResolved = this.resolvedTheme;
      this.preference = next;
      this.applyToDocument(prevResolved !== this.resolvedTheme);
    });

    return () => {
      if (mql) {
        try {
          if (typeof mql.removeEventListener === "function") {
            mql.removeEventListener("change", handleMediaChange);
          } else if (typeof mql.removeListener === "function") {
            mql.removeListener(handleMediaChange);
          }
        } catch {
          // Ignore cleanup errors
        }
      }
      stopStorageListener();
      if (this.transitionTimer !== null) {
        this.env.clearTimer(this.transitionTimer);
        this.transitionTimer = null;
      }
    };
  }
}

export const themeStore = new ThemeStore();
