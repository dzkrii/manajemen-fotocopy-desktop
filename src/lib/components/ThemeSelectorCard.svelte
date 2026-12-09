<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import { themeStore } from "$lib/stores/theme.svelte";
  import {
    DEFAULT_DARK_THEME,
    DEFAULT_LIGHT_THEME,
    getThemeDefinition,
    getThemesByKind,
    type ThemePreference,
  } from "$lib/theme/themes";

  const lightThemes = getThemesByKind("light");
  const darkThemes = getThemesByKind("dark");

  const terangPreview = getThemeDefinition(DEFAULT_LIGHT_THEME).preview;
  const gelapPreview = getThemeDefinition(DEFAULT_DARK_THEME).preview;

  const systemTargetName = $derived(
    themeStore.systemPrefersDark
      ? getThemeDefinition(DEFAULT_DARK_THEME).name
      : getThemeDefinition(DEFAULT_LIGHT_THEME).name,
  );

  function handleSelect(next: ThemePreference) {
    themeStore.setPreference(next);
  }
</script>

<section class="card section-card theme-selector-card" aria-labelledby="appearance-title">
  <div class="section-head">
    <div class="head-text">
      <h2 id="appearance-title" class="section-title">Tampilan</h2>
      <p class="section-desc">
        Pilih tema tampilan aplikasi. Perubahan langsung aktif tanpa memuat ulang.
      </p>
    </div>
    <span class="badge tactile-badge badge-accent">
      {themeStore.activeDefinition.name}
      {#if themeStore.preference === "sistem"}
        (Sistem)
      {/if}
    </span>
  </div>

  <div class="theme-radiogroup" role="radiogroup" aria-labelledby="appearance-title">
    <!-- Ikuti Sistem -->
    <label class={["theme-option", "theme-option-system", themeStore.preference === "sistem" && "selected"]}>
      <input
        type="radio"
        class="sr-only theme-radio"
        name="app-theme"
        value="sistem"
        checked={themeStore.preference === "sistem"}
        onchange={() => handleSelect("sistem")}
      />

      <div class="system-swatch" aria-hidden="true">
        <div
          class="swatch-half"
          style:--sw-app={terangPreview.bgApp}
          style:--sw-surface={terangPreview.bgSurface}
          style:--sw-border={terangPreview.border}
          style:--sw-text={terangPreview.textPrimary}
          style:--sw-muted={terangPreview.textMuted}
          style:--sw-accent={terangPreview.accent}
        >
          <div class="mini-card">
            <span class="mini-line strong"></span>
            <span class="mini-line short"></span>
            <span class="mini-pill"></span>
          </div>
        </div>
        <div
          class="swatch-half"
          style:--sw-app={gelapPreview.bgApp}
          style:--sw-surface={gelapPreview.bgSurface}
          style:--sw-border={gelapPreview.border}
          style:--sw-text={gelapPreview.textPrimary}
          style:--sw-muted={gelapPreview.textMuted}
          style:--sw-accent={gelapPreview.accent}
        >
          <div class="mini-card">
            <span class="mini-line strong"></span>
            <span class="mini-line short"></span>
            <span class="mini-pill"></span>
          </div>
        </div>
      </div>

      <div class="system-info">
        <div class="option-head">
          <span class="option-title-row">
            <Icon name="monitor" size={14} />
            <span class="option-name">Ikuti sistem</span>
          </span>
          <span class={["radio-mark", themeStore.preference === "sistem" && "checked"]} aria-hidden="true">
            <span class="radio-dot"></span>
          </span>
        </div>
        <p class="option-desc">
          Otomatis menyesuaikan mode perangkat (saat ini: <span class="target-name">{systemTargetName}</span>).
        </p>
      </div>
    </label>

    <!-- Tema Terang -->
    <div class="theme-group" role="group" aria-labelledby="theme-group-light">
      <div id="theme-group-light" class="group-label">
        <Icon name="sun" size={14} />
        <span>Terang</span>
      </div>
      <div class="theme-grid">
        {#each lightThemes as theme (theme.id)}
          {@const selected = themeStore.preference === theme.id}
          <label class={["theme-option", selected && "selected"]}>
            <input
              type="radio"
              class="sr-only theme-radio"
              name="app-theme"
              value={theme.id}
              checked={selected}
              onchange={() => handleSelect(theme.id)}
            />

            <div
              class="theme-swatch"
              aria-hidden="true"
              style:--sw-app={theme.preview.bgApp}
              style:--sw-surface={theme.preview.bgSurface}
              style:--sw-subtle={theme.preview.bgSubtle}
              style:--sw-border={theme.preview.border}
              style:--sw-text={theme.preview.textPrimary}
              style:--sw-muted={theme.preview.textMuted}
              style:--sw-accent={theme.preview.accent}
              style:--sw-success={theme.preview.success}
            >
              <div class="sw-sidebar">
                <span class="sw-dot"></span>
                <span class="sw-nav active"></span>
                <span class="sw-nav"></span>
              </div>
              <div class="sw-main">
                <div class="sw-card">
                  <span class="mini-line strong"></span>
                  <span class="mini-line short"></span>
                </div>
                <div class="sw-footer">
                  <span class="mini-pill"></span>
                  <span class="mini-chip"></span>
                </div>
              </div>
            </div>

            <div class="option-meta">
              <div class="option-head">
                <span class="option-name">{theme.name}</span>
                <span class={["radio-mark", selected && "checked"]} aria-hidden="true">
                  <span class="radio-dot"></span>
                </span>
              </div>
              <p class="option-desc">{theme.description}</p>
            </div>
          </label>
        {/each}
      </div>
    </div>

    <!-- Tema Gelap -->
    <div class="theme-group" role="group" aria-labelledby="theme-group-dark">
      <div id="theme-group-dark" class="group-label">
        <Icon name="moon" size={14} />
        <span>Gelap</span>
      </div>
      <div class="theme-grid">
        {#each darkThemes as theme (theme.id)}
          {@const selected = themeStore.preference === theme.id}
          <label class={["theme-option", selected && "selected"]}>
            <input
              type="radio"
              class="sr-only theme-radio"
              name="app-theme"
              value={theme.id}
              checked={selected}
              onchange={() => handleSelect(theme.id)}
            />

            <div
              class="theme-swatch"
              aria-hidden="true"
              style:--sw-app={theme.preview.bgApp}
              style:--sw-surface={theme.preview.bgSurface}
              style:--sw-subtle={theme.preview.bgSubtle}
              style:--sw-border={theme.preview.border}
              style:--sw-text={theme.preview.textPrimary}
              style:--sw-muted={theme.preview.textMuted}
              style:--sw-accent={theme.preview.accent}
              style:--sw-success={theme.preview.success}
            >
              <div class="sw-sidebar">
                <span class="sw-dot"></span>
                <span class="sw-nav active"></span>
                <span class="sw-nav"></span>
              </div>
              <div class="sw-main">
                <div class="sw-card">
                  <span class="mini-line strong"></span>
                  <span class="mini-line short"></span>
                </div>
                <div class="sw-footer">
                  <span class="mini-pill"></span>
                  <span class="mini-chip"></span>
                </div>
              </div>
            </div>

            <div class="option-meta">
              <div class="option-head">
                <span class="option-name">{theme.name}</span>
                <span class={["radio-mark", selected && "checked"]} aria-hidden="true">
                  <span class="radio-dot"></span>
                </span>
              </div>
              <p class="option-desc">{theme.description}</p>
            </div>
          </label>
        {/each}
      </div>
    </div>
  </div>
</section>

<style>
  .theme-selector-card {
    --theme-card-hairline: 0.5px;
    --theme-card-focus-ring: var(--focus-ring, var(--text-muted));
    --theme-card-tile-bg: var(--bg-subtle);
    --theme-card-tile-hover: var(--bg-hover);
    --theme-card-tile-selected: var(--bg-active);
    --theme-card-shadow:
      0 0 0 1px color-mix(in srgb, var(--text-primary) 7%, transparent),
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 3px 4px -2px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --theme-card-shadow-badge:
      0 1px 2px 0 color-mix(in srgb, currentColor 16%, transparent),
      0 0 0 1px color-mix(in srgb, currentColor 14%, transparent);

    padding: var(--space-5);
    border: none;
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    box-shadow: var(--theme-card-shadow);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  :global(:root[data-theme="gelap"]) .theme-selector-card,
  :global(:root[data-theme="malam"]) .theme-selector-card {
    --theme-card-tile-bg: var(--bg-subtle);
    --theme-card-tile-hover: var(--bg-hover);
    --theme-card-tile-selected: var(--bg-hover);
    --theme-card-shadow:
      0 0 0 0.5px var(--border-strong),
      var(--shadow-sm),
      0 3px 4px -2px color-mix(in srgb, var(--bg-app) 85%, transparent);
    --theme-card-shadow-badge:
      0 0 0 0.5px color-mix(in srgb, currentColor 34%, var(--bg-app)),
      var(--shadow-sm);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .theme-selector-card {
      --theme-card-tile-bg: var(--bg-subtle);
      --theme-card-tile-hover: var(--bg-hover);
      --theme-card-tile-selected: var(--bg-hover);
      --theme-card-shadow:
        0 0 0 0.5px var(--border-strong),
        var(--shadow-sm),
        0 3px 4px -2px color-mix(in srgb, var(--bg-app) 85%, transparent);
      --theme-card-shadow-badge:
        0 0 0 0.5px color-mix(in srgb, currentColor 34%, var(--bg-app)),
        var(--shadow-sm);
    }
  }

  .section-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .head-text {
    min-width: 0;
    flex: 1 1 200px;
  }

  .section-title {
    font-size: var(--text-base);
    line-height: 24px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .section-desc {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .tactile-badge {
    height: 20px;
    padding: 0 8px;
    border: none;
    border-radius: var(--radius-full);
    font-size: var(--text-xs);
    line-height: 20px;
    font-weight: 500;
    box-shadow: var(--theme-card-shadow-badge);
  }

  .theme-radiogroup {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .theme-group {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .group-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-muted);
  }

  .theme-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-2);
  }

  .theme-option {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: 10px;
    border-radius: var(--radius-sm);
    border: var(--theme-card-hairline) solid transparent;
    background: var(--theme-card-tile-bg);
    cursor: pointer;
    min-width: 0;
    transition:
      background-color 150ms var(--ease-out),
      border-color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .theme-option-system {
    flex-direction: row;
    align-items: center;
    gap: var(--space-3);
    padding: 10px 12px;
  }

  .theme-option:active {
    transform: scale(0.99);
  }

  @media (hover: hover) and (pointer: fine) {
    .theme-option:hover:not(.selected) {
      background: var(--theme-card-tile-hover);
    }
  }

  .theme-option.selected {
    background: var(--theme-card-tile-selected);
    border-color: var(--border-strong);
  }

  .theme-option:has(.theme-radio:focus-visible) {
    outline: 2px solid var(--theme-card-focus-ring);
    outline-offset: 2px;
  }

  .theme-swatch {
    display: flex;
    height: 62px;
    border-radius: 4px;
    border: var(--theme-card-hairline) solid var(--sw-border);
    background: var(--sw-app);
    overflow: hidden;
  }

  .sw-sidebar {
    width: 28%;
    background: var(--sw-surface);
    border-right: var(--theme-card-hairline) solid var(--sw-border);
    padding: 6px 5px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .sw-dot {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    background: var(--sw-accent);
    margin-bottom: 2px;
  }

  .sw-nav {
    height: 4px;
    border-radius: 2px;
    background: var(--sw-border);
    width: 85%;
  }

  .sw-nav.active {
    background: var(--sw-accent);
    width: 100%;
    opacity: 0.85;
  }

  .sw-main {
    flex: 1;
    padding: 6px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 5px;
    min-width: 0;
  }

  .sw-card {
    background: var(--sw-surface);
    border: var(--theme-card-hairline) solid var(--sw-border);
    border-radius: 3px;
    padding: 5px 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .sw-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
  }

  .mini-line {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--sw-muted);
  }

  .mini-line.strong {
    width: 72%;
    background: var(--sw-text);
  }

  .mini-line.short {
    width: 48%;
    opacity: 0.7;
  }

  .mini-pill {
    display: block;
    width: 22px;
    height: 7px;
    border-radius: 999px;
    background: var(--sw-accent);
  }

  .mini-chip {
    display: block;
    width: 10px;
    height: 7px;
    border-radius: 3px;
    background: var(--sw-success);
  }

  .system-swatch {
    width: 84px;
    height: 48px;
    flex-shrink: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    border-radius: 4px;
    border: var(--theme-card-hairline) solid var(--border-strong);
    overflow: hidden;
  }

  .swatch-half {
    background: var(--sw-app);
    padding: 5px 4px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .mini-card {
    width: 100%;
    background: var(--sw-surface);
    border: var(--theme-card-hairline) solid var(--sw-border);
    border-radius: 3px;
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .system-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .option-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 0 2px 2px;
    min-width: 0;
  }

  .option-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .option-title-row {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-primary);
  }

  .option-name {
    font-size: var(--text-sm);
    font-weight: 500;
    color: var(--text-primary);
    line-height: 20px;
  }

  .radio-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 18px;
    height: 18px;
    border-radius: var(--radius-full);
    border: 1.5px solid var(--border-strong);
    background: var(--bg-surface);
    flex-shrink: 0;
    transition:
      border-color 150ms var(--ease-out),
      background-color 150ms var(--ease-out);
  }

  .radio-dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    background: var(--text-primary);
    opacity: 0;
    transform: scale(0.85);
    transition:
      opacity 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .radio-mark.checked {
    border-color: var(--text-primary);
  }

  .radio-mark.checked .radio-dot {
    opacity: 1;
    transform: scale(1);
  }

  .option-desc {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    line-height: 16px;
  }

  .target-name {
    color: var(--text-primary);
  }

  @media (max-width: 520px) {
    .theme-selector-card {
      padding: var(--space-4);
    }

    .theme-grid {
      grid-template-columns: 1fr;
    }

    .theme-option-system {
      flex-direction: column;
      align-items: stretch;
    }

    .system-swatch {
      width: 100%;
      height: 52px;
    }
  }
</style>
