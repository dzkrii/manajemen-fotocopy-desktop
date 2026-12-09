import { describe, expect, it, vi } from "vitest";
import {
  DEFAULT_DARK_THEME,
  DEFAULT_LIGHT_THEME,
  DEFAULT_THEME_PREFERENCE,
  getThemeDefinition,
  getThemesByKind,
  isThemeId,
  isThemePreference,
  resolveThemePreference,
  THEME_STORAGE_KEY,
  THEMES,
} from "$lib/theme/themes";
import {
  ThemeStore,
  type MediaQueryListLike,
  type StorageLike,
  type ThemeRootElementLike,
} from "$lib/stores/theme.svelte";

function createMemoryStorage(initial: Record<string, string> = {}): StorageLike {
  const data = new Map<string, string>(Object.entries(initial));
  return {
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => {
      data.set(key, value);
    },
  };
}

function createFakeRoot(): ThemeRootElementLike & {
  attributes: Record<string, string>;
  classes: Set<string>;
} {
  const attributes: Record<string, string> = {};
  const classes = new Set<string>();
  return {
    attributes,
    classes,
    style: {},
    setAttribute: (name, value) => {
      attributes[name] = value;
    },
    classList: {
      add: (token) => {
        classes.add(token);
      },
      remove: (token) => {
        classes.delete(token);
      },
    },
  };
}

function createFakeMediaQuery(initialMatches = false): MediaQueryListLike & {
  trigger: (matches: boolean) => void;
  listenerCount: () => number;
} {
  let matches = initialMatches;
  const listeners = new Set<(event: MediaQueryListEvent) => void>();

  return {
    get matches() {
      return matches;
    },
    addEventListener: (_type, listener) => {
      listeners.add(listener);
    },
    removeEventListener: (_type, listener) => {
      listeners.delete(listener);
    },
    trigger: (nextMatches) => {
      matches = nextMatches;
      const event = { matches: nextMatches } as MediaQueryListEvent;
      for (const listener of listeners) {
        listener(event);
      }
    },
    listenerCount: () => listeners.size,
  };
}

describe("theme definitions", () => {
  it("provides at least 2 light and 2 dark themes with unique Indonesian names", () => {
    expect(THEMES.length).toBeGreaterThanOrEqual(4);
    const light = getThemesByKind("light");
    const dark = getThemesByKind("dark");
    expect(light.length).toBeGreaterThanOrEqual(2);
    expect(dark.length).toBeGreaterThanOrEqual(2);

    const ids = new Set(THEMES.map((t) => t.id));
    expect(ids.size).toBe(THEMES.length);
    for (const theme of THEMES) {
      expect(theme.name.trim().length).toBeGreaterThan(0);
      expect(theme.description.trim().length).toBeGreaterThan(0);
    }
  });

  it("validates theme IDs and preferences", () => {
    expect(isThemeId("terang")).toBe(true);
    expect(isThemeId("krem")).toBe(true);
    expect(isThemeId("gelap")).toBe(true);
    expect(isThemeId("malam")).toBe(true);
    expect(isThemeId("sistem")).toBe(false);
    expect(isThemeId("unknown")).toBe(false);

    expect(isThemePreference("sistem")).toBe(true);
    expect(isThemePreference("krem")).toBe(true);
    expect(isThemePreference("unknown")).toBe(false);
    expect(isThemePreference(null)).toBe(false);
  });

  it("resolves sistem and explicit preferences cleanly", () => {
    expect(resolveThemePreference("sistem", false)).toBe(DEFAULT_LIGHT_THEME);
    expect(resolveThemePreference("sistem", true)).toBe(DEFAULT_DARK_THEME);
    expect(resolveThemePreference("krem", true)).toBe("krem");
    expect(resolveThemePreference("malam", false)).toBe("malam");
    expect(getThemeDefinition("malam").kind).toBe("dark");
    expect(getThemeDefinition("krem").kind).toBe("light");
  });
});

describe("ThemeStore", () => {
  it("defaults to sistem and resolves to terang when system is light", () => {
    const storage = createMemoryStorage();
    const root = createFakeRoot();
    const mql = createFakeMediaQuery(false);

    const store = new ThemeStore({
      getStorage: () => storage,
      getRootElement: () => root,
      matchMedia: () => mql,
    });

    expect(store.preference).toBe(DEFAULT_THEME_PREFERENCE);
    expect(store.resolvedTheme).toBe("terang");

    store.load();
    expect(store.loaded).toBe(true);
    expect(store.preference).toBe("sistem");
    expect(store.resolvedTheme).toBe("terang");
    expect(root.attributes["data-theme"]).toBe("terang");
    expect(root.style?.colorScheme).toBe("light");
    expect(root.classes.has("theme-transitioning")).toBe(false);
  });

  it("resolves sistem to gelap on load when system prefers dark", () => {
    const storage = createMemoryStorage();
    const root = createFakeRoot();
    const mql = createFakeMediaQuery(true);

    const store = new ThemeStore({
      getStorage: () => storage,
      getRootElement: () => root,
      matchMedia: () => mql,
    });

    store.load();
    expect(store.preference).toBe("sistem");
    expect(store.resolvedTheme).toBe("gelap");
    expect(store.activeDefinition.kind).toBe("dark");
    expect(root.attributes["data-theme"]).toBe("gelap");
    expect(root.style?.colorScheme).toBe("dark");
  });

  it("persists selection to localStorage and restores it on reload", () => {
    vi.useFakeTimers();
    const storage = createMemoryStorage();
    const root = createFakeRoot();
    const mql = createFakeMediaQuery(false);

    const first = new ThemeStore({
      getStorage: () => storage,
      getRootElement: () => root,
      matchMedia: () => mql,
    });

    first.load();
    first.setPreference("malam");

    expect(first.preference).toBe("malam");
    expect(first.resolvedTheme).toBe("malam");
    expect(storage.getItem(THEME_STORAGE_KEY)).toBe("malam");
    expect(root.attributes["data-theme"]).toBe("malam");
    expect(root.style?.colorScheme).toBe("dark");
    expect(root.classes.has("theme-transitioning")).toBe(true);

    vi.advanceTimersByTime(200);
    expect(root.classes.has("theme-transitioning")).toBe(false);

    // New instance simulating app restart
    const secondRoot = createFakeRoot();
    const second = new ThemeStore({
      getStorage: () => storage,
      getRootElement: () => secondRoot,
      matchMedia: () => mql,
    });

    second.load();
    expect(second.preference).toBe("malam");
    expect(second.resolvedTheme).toBe("malam");
    expect(secondRoot.attributes["data-theme"]).toBe("malam");
    expect(secondRoot.style?.colorScheme).toBe("dark");

    vi.useRealTimers();
  });

  it("falls back safely when localStorage throws or contains invalid data", () => {
    const root = createFakeRoot();
    const mql = createFakeMediaQuery(false);

    // Throwing storage
    const failingStorage: StorageLike = {
      getItem: () => {
        throw new Error("SecurityError: storage disabled");
      },
      setItem: () => {
        throw new Error("QuotaExceededError");
      },
    };

    const store = new ThemeStore({
      getStorage: () => failingStorage,
      getRootElement: () => root,
      matchMedia: () => mql,
    });

    expect(() => store.load()).not.toThrow();
    expect(store.preference).toBe("sistem");
    expect(store.resolvedTheme).toBe("terang");
    expect(root.attributes["data-theme"]).toBe("terang");

    expect(() => store.setPreference("krem")).not.toThrow();
    expect(store.preference).toBe("krem");
    expect(store.resolvedTheme).toBe("krem");
    expect(root.attributes["data-theme"]).toBe("krem");

    // Invalid stored value falls back to default
    const invalidStorage = createMemoryStorage({
      [THEME_STORAGE_KEY]: "tema-tidak-valid",
    });
    const store2 = new ThemeStore({
      getStorage: () => invalidStorage,
      getRootElement: () => root,
      matchMedia: () => mql,
    });
    store2.load();
    expect(store2.preference).toBe("sistem");
    expect(store2.resolvedTheme).toBe("terang");
  });

  it("updates resolved theme live when system preference changes only in sistem mode", () => {
    const storage = createMemoryStorage();
    const root = createFakeRoot();
    const mql = createFakeMediaQuery(false);

    const store = new ThemeStore({
      getStorage: () => storage,
      getRootElement: () => root,
      matchMedia: () => mql,
      addWindowStorageListener: () => () => {},
    });

    store.load();
    const stop = store.startListening();
    expect(mql.listenerCount()).toBe(1);
    expect(store.resolvedTheme).toBe("terang");

    // OS switches to dark -> app follows because preference is "sistem"
    mql.trigger(true);
    expect(store.systemPrefersDark).toBe(true);
    expect(store.resolvedTheme).toBe("gelap");
    expect(root.attributes["data-theme"]).toBe("gelap");

    // User pins explicit light theme "krem" -> OS change does not override it
    store.setPreference("krem");
    expect(store.resolvedTheme).toBe("krem");
    mql.trigger(false);
    expect(store.resolvedTheme).toBe("krem");
    expect(root.attributes["data-theme"]).toBe("krem");

    // User switches back to "sistem" -> picks up current OS state (false => terang)
    store.setPreference("sistem");
    expect(store.resolvedTheme).toBe("terang");
    expect(root.attributes["data-theme"]).toBe("terang");

    stop();
    expect(mql.listenerCount()).toBe(0);
  });

  it("syncs across tabs on storage event", () => {
    const storage = createMemoryStorage();
    const root = createFakeRoot();
    const mql = createFakeMediaQuery(false);
    const listeners = new Set<(event: StorageEvent) => void>();

    const store = new ThemeStore({
      getStorage: () => storage,
      getRootElement: () => root,
      matchMedia: () => mql,
      addWindowStorageListener: (listener) => {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      },
    });

    store.load();
    const stop = store.startListening();
    expect(listeners.size).toBe(1);

    const dispatchStorage = (key: string, newValue: string | null) => {
      for (const listener of listeners) {
        listener({ key, newValue } as StorageEvent);
      }
    };

    dispatchStorage(THEME_STORAGE_KEY, "gelap");

    expect(store.preference).toBe("gelap");
    expect(store.resolvedTheme).toBe("gelap");
    expect(root.attributes["data-theme"]).toBe("gelap");

    // Unrelated key is ignored
    dispatchStorage("other-key", "krem");
    expect(store.preference).toBe("gelap");

    stop();
    expect(listeners.size).toBe(0);
  });
});
