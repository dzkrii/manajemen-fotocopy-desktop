<script lang="ts">
  import { onMount } from "svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { KasirController } from "$lib/kasir/controller.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";
  import Icon from "$lib/components/Icon.svelte";

  import type { PriceTier, Service, ServiceCategory } from "$lib/types";
  import { SERVICE_CATEGORIES } from "$lib/utils/format";
  import ServiceCard from "$lib/components/kasir/etalase/ServiceCard.svelte";
  import StrukPanel from "$lib/components/kasir/etalase/StrukPanel.svelte";
  import SuccessReceiptModal from "$lib/components/kasir/etalase/SuccessReceiptModal.svelte";
  import { getCategoryTone } from "$lib/components/kasir/etalase/categoryTheme";

  const ctl = $state(new KasirController());
  const storeDisplayName = $derived(settingsStore.settings.storeName.trim() || "Toko Fotocopy");
  onMount(() => { void ctl.load(); });

  let searchInputEl = $state<HTMLInputElement | null>(null);
  let paidInputEl = $state<HTMLInputElement | null>(null);
  let gridEl = $state<HTMLDivElement | null>(null);

  const cartInfoByServiceId = $derived.by(() => {
    const map = new Map<string, { qty: number; appliedTier: PriceTier | null }>();
    for (const line of ctl.cartLines) {
      map.set(line.service.id, {
        qty: line.qty,
        appliedTier: line.appliedTier,
      });
    }
    return map;
  });

  const categoryCounts = $derived.by(() => {
    const counts = new Map<ServiceCategory, number>();
    for (const s of ctl.services) {
      counts.set(s.category, (counts.get(s.category) ?? 0) + 1);
    }
    return counts;
  });

  const visibleCategories = $derived(
    SERVICE_CATEGORIES.filter((cat) => (categoryCounts.get(cat.value) ?? 0) > 0),
  );

  function getGridColumnCount(): number {
    if (!gridEl) return 1;
    const style = window.getComputedStyle(gridEl).gridTemplateColumns;
    if (!style || style === "none") return 1;
    const count = style.trim().split(/\s+/).length;
    return Math.max(1, count);
  }

  function moveHighlight(delta: number, focusCard: boolean) {
    const len = ctl.filteredServices.length;
    if (len === 0) return;

    const current = Math.min(Math.max(0, ctl.highlightedIndex), len - 1);
    const next = Math.min(Math.max(0, current + delta), len - 1);
    ctl.highlightedIndex = next;

    const buttons = gridEl?.querySelectorAll<HTMLButtonElement>(".card-main");
    const targetBtn = buttons?.[next];
    if (targetBtn) {
      targetBtn.scrollIntoView({ block: "nearest" });
      if (focusCard) {
        targetBtn.focus();
      }
    }
  }

  function handleAddService(service: Service, qty: number) {
    ctl.addToCart(service, qty);
  }

  function handleNewTransaction() {
    ctl.dismissSuccess();
    queueMicrotask(() => {
      searchInputEl?.focus();
    });
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (ctl.lastSuccess) return;

    const target = e.target as HTMLElement | null;
    const isTextInput = Boolean(
      target &&
        (/^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) ||
          target.isContentEditable),
    );

    if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      void ctl.checkout().then((trx) => {
        if (!trx && ctl.paymentMethod === "tunai" && ctl.cart.length > 0 && ctl.paidAmount < ctl.totalAmount) {
          paidInputEl?.focus();
        }
      });
      return;
    }

    if (e.ctrlKey || e.metaKey || e.altKey) return;

    if (e.key === "/" && !isTextInput) {
      e.preventDefault();
      e.stopPropagation();
      searchInputEl?.focus();
      searchInputEl?.select();
      return;
    }

    if (!isTextInput && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      e.preventDefault();
      const cols = getGridColumnCount();
      moveHighlight(e.key === "ArrowDown" ? cols : -cols, true);
    }
  }

  function handleSearchKeydown(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;

    if (e.key === "Escape") {
      if (ctl.searchQuery) {
        e.preventDefault();
        ctl.searchQuery = "";
      } else {
        e.currentTarget.blur();
      }
      return;
    }

    if (e.key === "Enter") {
      const selected = ctl.filteredServices[ctl.highlightedIndex];
      if (selected) {
        e.preventDefault();
        handleAddService(selected, 1);
      }
      return;
    }

    if (e.key === "ArrowDown") {
      e.preventDefault();
      e.stopPropagation();
      moveHighlight(getGridColumnCount(), false);
      return;
    }

    if (e.key === "ArrowUp") {
      e.preventDefault();
      e.stopPropagation();
      moveHighlight(-getGridColumnCount(), false);
      return;
    }

    if (
      ctl.searchQuery === "" &&
      (e.key === "ArrowRight" || e.key === "ArrowLeft")
    ) {
      e.preventDefault();
      e.stopPropagation();
      moveHighlight(e.key === "ArrowRight" ? 1 : -1, false);
    }
  }

  function handleGridKeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (
      e.key !== "ArrowRight" &&
      e.key !== "ArrowLeft" &&
      e.key !== "ArrowDown" &&
      e.key !== "ArrowUp"
    ) {
      return;
    }

    e.preventDefault();
    e.stopPropagation();
    const cols = getGridColumnCount();

    if (e.key === "ArrowRight") moveHighlight(1, true);
    else if (e.key === "ArrowLeft") moveHighlight(-1, true);
    else if (e.key === "ArrowDown") moveHighlight(cols, true);
    else if (e.key === "ArrowUp") moveHighlight(-cols, true);
  }
</script>

<svelte:head><title>{storeDisplayName} — Kasir</title></svelte:head>
<svelte:window onkeydown={handleWindowKeydown} />
<header class="page-header"><h1 class="page-title">Kasir</h1></header>

<div class="etalase-root">
  <section class="etalase-catalog" aria-label="Etalase katalog layanan">
    <div class="catalog-top">
      <div class="search-row">
        <div class="search-box">
          <Icon name="search" size={16} />
          <label class="sr-only" for="etalase-search">Cari layanan</label>
          <input
            bind:this={searchInputEl}
            id="etalase-search"
            type="text"
            class="search-input"
            placeholder="Cari layanan fotocopy, print, jilid..."
            value={ctl.searchQuery}
            oninput={(e) => {
              ctl.searchQuery = e.currentTarget.value;
              ctl.highlightedIndex = 0;
            }}
            onkeydown={handleSearchKeydown}
          />
          {#if ctl.searchQuery}
            <button
              type="button"
              class="search-clear"
              aria-label="Hapus pencarian"
              onclick={() => {
                ctl.searchQuery = "";
                ctl.highlightedIndex = 0;
                searchInputEl?.focus();
              }}
            >
              <Icon name="close" size={14} />
            </button>
          {:else}
            <span class="kbd search-kbd" aria-hidden="true">/</span>
          {/if}
        </div>

        <div class="catalog-meta" aria-live="polite">
          {#if !ctl.loading && !ctl.loadError}
            <span class="result-count tabular">
              {ctl.filteredServices.length} layanan
            </span>
          {/if}
          <span class="kbd-hint" aria-hidden="true">
            <span class="kbd">↑↓←→</span> + <span class="kbd">Enter</span> tambah
          </span>
        </div>
      </div>

      <div class="category-tabs" role="tablist" aria-label="Kategori layanan">
        <button
          type="button"
          role="tab"
          aria-selected={ctl.selectedCategory === "semua"}
          class={["cat-tab", ctl.selectedCategory === "semua" && "active"]}
          onclick={() => {
            ctl.selectedCategory = "semua";
            ctl.highlightedIndex = 0;
          }}
        >
          <span>Semua</span>
          {#if ctl.services.length > 0}
            <span class="tab-count tabular">{ctl.services.length}</span>
          {/if}
        </button>

        {#each visibleCategories as cat (cat.value)}
          {@const active = ctl.selectedCategory === cat.value}
          {@const tone = getCategoryTone(cat.value)}
          <button
            type="button"
            role="tab"
            aria-selected={active}
            class={["cat-tab", active && "active"]}
            onclick={() => {
              ctl.selectedCategory = cat.value;
              ctl.highlightedIndex = 0;
            }}
          >
            <span class="tab-dot" style:background={tone.dot} aria-hidden="true"></span>
            <span>{cat.label}</span>
            <span class="tab-count tabular">{categoryCounts.get(cat.value) ?? 0}</span>
          </button>
        {/each}
      </div>
    </div>

    <div class="catalog-scroll">
      {#if ctl.loading}
        <div class="catalog-grid" aria-busy="true" aria-label="Memuat layanan">
          {#each Array.from({ length: 6 }, (_, i) => i) as idx (idx)}
            <div class="skeleton-card" aria-hidden="true">
              <div class="skel-pill"></div>
              <div class="skel-title"></div>
              <div class="skel-price"></div>
              <div class="skel-footer"></div>
            </div>
          {/each}
        </div>
      {:else if ctl.loadError}
        <div class="state-wrap">
          <ErrorBanner message={ctl.loadError} onretry={() => void ctl.load()} />
        </div>
      {:else if ctl.services.length === 0}
        <div class="state-wrap">
          <EmptyState
            title="Belum ada layanan aktif"
            description="Daftar layanan belum tersedia. Muat ulang untuk mengambil data layanan."
          >
            {#snippet action()}
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                onclick={() => void ctl.load()}
              >
                <Icon name="refresh" size={14} />
                Muat Ulang
              </button>
            {/snippet}
          </EmptyState>
        </div>
      {:else if ctl.filteredServices.length === 0}
        <div class="state-wrap">
          <EmptyState
            title="Layanan tidak ditemukan"
            description="Tidak ada layanan yang cocok dengan kata kunci atau kategori yang dipilih."
          >
            {#snippet action()}
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                onclick={() => {
                  ctl.searchQuery = "";
                  ctl.selectedCategory = "semua";
                  ctl.highlightedIndex = 0;
                  searchInputEl?.focus();
                }}
              >
                Reset Pencarian
              </button>
            {/snippet}
          </EmptyState>
        </div>
      {:else}
        <div
          bind:this={gridEl}
          class="catalog-grid"
          role="region"
          aria-label="Daftar kartu layanan"
        >
          {#each ctl.filteredServices as service, idx (service.id)}
            {@const cartInfo = cartInfoByServiceId.get(service.id)}
            <ServiceCard
              {service}
              qtyInCart={cartInfo?.qty ?? 0}
              appliedTier={cartInfo?.appliedTier ?? null}
              highlighted={idx === ctl.highlightedIndex}
              onAdd={handleAddService}
              onFocusCard={() => {
                ctl.highlightedIndex = idx;
              }}
              onCardKeydown={handleGridKeydown}
            />
          {/each}
        </div>
      {/if}
    </div>
  </section>

  <div class="etalase-struk-col">
    <StrukPanel {ctl} bind:paidInputEl />
  </div>
</div>

{#if ctl.lastSuccess}
  <SuccessReceiptModal
    transaction={ctl.lastSuccess}
    onNewTransaction={handleNewTransaction}
  />
{/if}

<style>
  .etalase-root {
    /* Subtle category accents (light) */
    --cat-fotocopy-bg: #eff6ff;
    --cat-fotocopy-fg: #1d4ed8;
    --cat-fotocopy-border: #bfdbfe;

    --cat-print-bg: #eef2ff;
    --cat-print-fg: #4338ca;
    --cat-print-border: #c7d2fe;

    --cat-scan-bg: #ecfeff;
    --cat-scan-fg: #0e7490;
    --cat-scan-border: #a5f3fc;

    --cat-jilid-bg: #fffbeb;
    --cat-jilid-fg: #b45309;
    --cat-jilid-border: #fde68a;

    --cat-laminating-bg: #ecfdf5;
    --cat-laminating-fg: #047857;
    --cat-laminating-border: #a7f3d0;

    --cat-atk-bg: #fff1f2;
    --cat-atk-fg: #be123c;
    --cat-atk-border: #fecdd3;

    display: flex;
    gap: 14px;
    padding: 12px 16px 0;
    height: calc(100vh - 72px);
    min-height: 520px;
    max-height: calc(100vh - 72px);
    width: 100%;
    max-width: 1520px;
    margin: 0 auto;
    min-width: 0;
  }

  @media (prefers-color-scheme: dark) {
    .etalase-root {
      --cat-fotocopy-bg: rgba(59, 130, 246, 0.16);
      --cat-fotocopy-fg: #93c5fd;
      --cat-fotocopy-border: rgba(59, 130, 246, 0.32);

      --cat-print-bg: rgba(99, 102, 241, 0.18);
      --cat-print-fg: #a5b4fc;
      --cat-print-border: rgba(129, 140, 248, 0.34);

      --cat-scan-bg: rgba(6, 182, 212, 0.16);
      --cat-scan-fg: #67e8f9;
      --cat-scan-border: rgba(34, 211, 238, 0.32);

      --cat-jilid-bg: rgba(245, 158, 11, 0.16);
      --cat-jilid-fg: #fcd34d;
      --cat-jilid-border: rgba(251, 191, 36, 0.32);

      --cat-laminating-bg: rgba(16, 185, 129, 0.16);
      --cat-laminating-fg: #6ee7b7;
      --cat-laminating-border: rgba(52, 211, 153, 0.32);

      --cat-atk-bg: rgba(244, 63, 94, 0.16);
      --cat-atk-fg: #fda4af;
      --cat-atk-border: rgba(251, 113, 133, 0.32);
    }
  }

  .etalase-catalog {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .catalog-top {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .search-row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    flex-wrap: wrap;
  }

  .search-box {
    flex: 1;
    min-width: 210px;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 10px 0 12px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    color: var(--text-muted);
    box-shadow: var(--shadow-sm);
  }

  .search-box:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
    color: var(--accent);
  }

  .search-input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--text-primary);
    font-size: var(--text-sm);
    outline: none;
  }

  .search-input::placeholder {
    color: var(--text-muted);
  }

  .search-clear {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  @media (hover: hover) and (pointer: fine) {
    .search-clear:hover {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .search-kbd {
    flex-shrink: 0;
  }

  .catalog-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
    font-size: 12px;
    color: var(--text-muted);
  }

  .result-count {
    font-weight: 600;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .kbd-hint {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    white-space: nowrap;
  }

  @media (max-width: 1180px) {
    .kbd-hint {
      display: none;
    }
  }

  .category-tabs {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
  }

  .cat-tab {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 28px;
    padding: 3px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-full);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 600;
    line-height: 1.25;
    white-space: nowrap;
  }

  @media (hover: hover) and (pointer: fine) {
    .cat-tab:hover:not(.active) {
      background: var(--bg-hover);
      color: var(--text-primary);
      border-color: var(--border-strong);
    }
  }

  .cat-tab.active {
    background: var(--accent-soft);
    border-color: var(--accent-border);
    color: var(--accent);
  }

  .tab-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .tab-count {
    font-size: 11px;
    font-weight: 600;
    opacity: 0.78;
  }

  .catalog-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 2px 4px 8px 2px;
  }

  .catalog-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    gap: 10px;
    align-items: stretch;
  }

  .state-wrap {
    padding-top: 8px;
  }

  .skeleton-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    min-height: 138px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-surface);
  }

  .skel-pill,
  .skel-title,
  .skel-price,
  .skel-footer {
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
  }

  .skel-pill {
    width: 68px;
    height: 18px;
  }

  .skel-title {
    width: 86%;
    height: 18px;
  }

  .skel-price {
    width: 52%;
    height: 16px;
    margin-top: auto;
  }

  .skel-footer {
    width: 100%;
    height: 24px;
  }

  .etalase-struk-col {
    width: clamp(336px, 30vw, 384px);
    flex-shrink: 0;
    height: 100%;
    min-height: 0;
  }

  @media (max-width: 1080px) {
    .etalase-root {
      gap: 12px;
      padding: 8px 12px 0;
    }

    .etalase-struk-col {
      width: 336px;
    }
  }

  @media (max-width: 860px) {
    .etalase-root {
      flex-direction: column;
      height: auto;
      max-height: none;
      min-height: 0;
    }

    .etalase-struk-col {
      width: 100%;
      height: auto;
      min-height: 460px;
    }
  }
</style>
