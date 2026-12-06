<script lang="ts">
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import type { Service, ServiceCategory } from "$lib/types";
  import {
    SERVICE_CATEGORIES,
    categoryLabel,
    formatQty,
    formatRupiah,
    unitLabel,
  } from "$lib/utils/format";
  import type { CartLine, KasirController } from "../../controller.svelte";
  import { groupServicesByCategory } from "./helpers";

  interface Props {
    ctl: KasirController;
    onOpenDrawer: () => void;
    onProceed: () => void;
  }

  let { ctl, onOpenDrawer, onProceed }: Props = $props();

  const cartLineMap = $derived.by(() => {
    const map = new Map<string, CartLine>();
    for (const line of ctl.cartLines) {
      map.set(line.service.id, line);
    }
    return map;
  });

  const availableCategories = $derived.by(() => {
    const present = new Set<string>(ctl.services.map((s) => s.category));
    const ordered: { value: ServiceCategory | "semua"; label: string }[] = [
      { value: "semua", label: "Semua" },
    ];
    for (const cat of SERVICE_CATEGORIES) {
      if (present.has(cat.value)) {
        ordered.push(cat);
      }
    }
    return ordered;
  });

  const groups = $derived(groupServicesByCategory(ctl.filteredServices));

  function formatTiersSummary(service: Service): string {
    if (!service.tiers || service.tiers.length === 0) return "";
    return service.tiers
      .map((t) => `≥${formatQty(t.minQty)}: ${formatRupiah(t.price)}`)
      .join(" · ");
  }

  function resetFilters() {
    ctl.searchQuery = "";
    ctl.selectedCategory = "semua";
  }
</script>

<div class="pilih-wrap">
  <header class="pilih-topbar">
    <div class="topbar-title-group">
      <span class="step-pill">Langkah 1 / 2</span>
      <h1 class="topbar-heading">Pilih Layanan</h1>
    </div>

    <div class="topbar-actions">
      <button
        type="button"
        class="cart-drawer-btn"
        onclick={onOpenDrawer}
        aria-label="Buka ringkasan keranjang, {ctl.totalItemsCount} item, total {formatRupiah(ctl.totalAmount)}"
      >
        <svg
          width="20"
          height="20"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4Z" />
          <path d="M3 6h18" />
          <path d="M16 10a4 4 0 0 1-8 0" />
        </svg>
        <span class="cart-btn-meta">
          <span class="cart-btn-count tabular">
            {formatQty(ctl.totalItemsCount)} item
          </span>
          <span class="cart-btn-sep" aria-hidden="true">•</span>
          <span class="cart-btn-total tabular">
            {formatRupiah(ctl.totalAmount)}
          </span>
        </span>
        <span class="cart-btn-tag">Keranjang</span>
      </button>

      <button
        type="button"
        class="proceed-btn"
        disabled={ctl.cart.length === 0}
        onclick={onProceed}
      >
        <span>Lanjut bayar</span>
        <svg
          width="20"
          height="20"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2.2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M5 12h14" />
          <path d="m12 5 7 7-7 7" />
        </svg>
      </button>
    </div>
  </header>

  <div class="pilih-content">
    {#if ctl.services.length > 0}
      <div class="filters-bar">
        <div class="search-box">
          <span class="search-icon" aria-hidden="true">
            <Icon name="search" size={18} />
          </span>
          <input
            type="search"
            class="search-input"
            placeholder="Cari layanan (mis. fotocopy, print, jilid)..."
            aria-label="Cari layanan"
            bind:value={ctl.searchQuery}
          />
          {#if ctl.searchQuery.trim().length > 0}
            <button
              type="button"
              class="search-clear"
              aria-label="Hapus pencarian"
              onclick={() => (ctl.searchQuery = "")}
            >
              <Icon name="close" size={16} />
            </button>
          {/if}
        </div>

        {#if availableCategories.length > 2}
          <div class="cat-pills" role="tablist" aria-label="Filter kategori layanan">
            {#each availableCategories as cat (cat.value)}
              {@const active = ctl.selectedCategory === cat.value}
              <button
                type="button"
                role="tab"
                aria-selected={active}
                class={["cat-pill", active && "active"]}
                onclick={() => (ctl.selectedCategory = cat.value)}
              >
                {cat.label}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    {#if ctl.loadError}
      <ErrorBanner message={ctl.loadError} onretry={() => ctl.load()} />
    {/if}

    {#if ctl.loading}
      <div class="loading-status" role="status" aria-live="polite">
        <div class="skeleton-grid">
          {#each Array(6) as _, idx (idx)}
            <div class="skeleton-tile" aria-hidden="true"></div>
          {/each}
        </div>
      </div>
    {:else if ctl.services.length === 0 && !ctl.loadError}
      <EmptyState
        title="Belum ada layanan aktif"
        description="Tambahkan atau aktifkan layanan di menu Layanan & Harga untuk mulai menerima transaksi."
      >
        {#snippet action()}
          <button type="button" class="btn btn-secondary btn-lg" onclick={() => ctl.load()}>
            <Icon name="refresh" size={18} />
            Muat ulang layanan
          </button>
        {/snippet}
      </EmptyState>
    {:else if ctl.filteredServices.length === 0 && !ctl.loadError}
      <EmptyState
        title="Layanan tidak ditemukan"
        description="Tidak ada layanan yang sesuai dengan kata kunci atau kategori yang dipilih."
      >
        {#snippet action()}
          <button type="button" class="btn btn-secondary btn-lg" onclick={resetFilters}>
            Reset filter
          </button>
        {/snippet}
      </EmptyState>
    {:else}
      <div class="category-sections">
        {#each groups as group (group.category)}
          <section class="category-group" aria-labelledby="cat-{group.category}">
            <div class="category-header">
              <h2 id="cat-{group.category}" class="category-title">
                {group.label || categoryLabel(group.category as ServiceCategory)}
              </h2>
              <span class="category-count tabular">{group.services.length} layanan</span>
            </div>

            <div class="tiles-grid">
              {#each group.services as service (service.id)}
                {@const line = cartLineMap.get(service.id)}
                {@const inCartQty = line?.qty ?? 0}
                {@const effectivePrice = line ? line.unitPrice : service.price}
                {@const tierText = formatTiersSummary(service)}
                <div
                  class={["service-tile", inCartQty > 0 && "in-cart"]}
                  data-service-id={service.id}
                >
                  <button
                    type="button"
                    class="tile-tap"
                    onclick={() => ctl.addToCart(service, 1)}
                    aria-label="Tambah 1 {service.name}, harga {formatRupiah(effectivePrice)} per {unitLabel(service.unit)}{inCartQty > 0 ? `, saat ini ${formatQty(inCartQty)} di keranjang` : ''}"
                  >
                    <div class="tile-head">
                      <span class="tile-name" title={service.name}>
                        {service.name}
                      </span>
                      {#if inCartQty > 0}
                        <span class="tile-qty-badge tabular" aria-hidden="true">
                          {formatQty(inCartQty)}
                        </span>
                      {:else}
                        <span class="tile-plus-hint" aria-hidden="true">+1</span>
                      {/if}
                    </div>

                    <div class="tile-price-row">
                      <span class="tile-price tabular">
                        {formatRupiah(effectivePrice)}
                        <span class="tile-unit">/ {unitLabel(service.unit)}</span>
                      </span>
                      {#if line?.appliedTier}
                        <span class="tile-tier-active">
                          Tier ≥{formatQty(line.appliedTier.minQty)}
                        </span>
                      {/if}
                    </div>

                    {#if tierText}
                      <div class="tile-tier-hint truncate" title="Harga grosir: {tierText}">
                        Grosir {tierText}
                      </div>
                    {/if}
                  </button>

                  <div
                    class="tile-chips"
                    role="group"
                    aria-label="Tambah cepat {service.name}"
                  >
                    <button
                      type="button"
                      class="chip-btn tabular"
                      aria-label="Tambah 10 {service.name}"
                      onclick={() => ctl.addToCart(service, 10)}
                    >
                      +10
                    </button>
                    <button
                      type="button"
                      class="chip-btn tabular"
                      aria-label="Tambah 50 {service.name}"
                      onclick={() => ctl.addToCart(service, 50)}
                    >
                      +50
                    </button>
                    <button
                      type="button"
                      class="chip-btn tabular"
                      aria-label="Tambah 100 {service.name}"
                      onclick={() => ctl.addToCart(service, 100)}
                    >
                      +100
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          </section>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .pilih-wrap {
    display: flex;
    flex-direction: column;
    min-height: 100%;
    width: 100%;
  }

  .pilih-topbar {
    position: sticky;
    top: 0;
    z-index: 20;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: 12px var(--space-5);
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
  }

  .topbar-title-group {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .step-pill {
    display: inline-flex;
    align-items: center;
    padding: 4px 10px;
    border-radius: var(--radius-full);
    background: var(--accent-soft);
    border: 1px solid var(--accent-border);
    color: var(--accent);
    font-size: var(--text-xs);
    font-weight: 700;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .topbar-heading {
    font-size: var(--text-xl);
    font-weight: 700;
    letter-spacing: -0.01em;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .topbar-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    min-width: 0;
  }

  .cart-drawer-btn {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-height: 48px;
    padding: 8px 14px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-subtle);
    color: var(--text-primary);
    font-size: var(--text-sm);
    font-weight: 600;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .cart-drawer-btn:hover {
      background: var(--bg-hover);
      border-color: var(--accent-border);
    }
  }

  .cart-drawer-btn:active {
    transform: scale(0.97);
  }

  .cart-btn-meta {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }

  .cart-btn-count {
    color: var(--text-secondary);
    font-weight: 600;
  }

  .cart-btn-sep {
    color: var(--text-muted);
  }

  .cart-btn-total {
    color: var(--text-primary);
    font-weight: 700;
  }

  .cart-btn-tag {
    padding: 2px 8px;
    border-radius: var(--radius-full);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    font-size: var(--text-xs);
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .proceed-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 48px;
    padding: 10px 22px;
    border: 0;
    border-radius: var(--radius-md);
    background: var(--accent);
    color: var(--accent-contrast);
    font-size: var(--text-base);
    font-weight: 700;
    white-space: nowrap;
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .proceed-btn:hover:not(:disabled) {
      background: var(--accent-hover);
    }
  }

  .proceed-btn:active:not(:disabled) {
    transform: scale(0.97);
  }

  .proceed-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .pilih-content {
    padding: var(--space-4) var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    max-width: 1400px;
    width: 100%;
    margin: 0 auto;
  }

  .filters-bar {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .search-box {
    position: relative;
    display: flex;
    align-items: center;
    max-width: 480px;
    width: 100%;
  }

  .search-icon {
    position: absolute;
    left: 14px;
    display: inline-flex;
    color: var(--text-muted);
    pointer-events: none;
  }

  .search-input {
    width: 100%;
    min-height: 46px;
    padding: 8px 44px 8px 42px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: var(--text-base);
  }

  .search-input:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .search-clear {
    position: absolute;
    right: 4px;
    width: 38px;
    height: 38px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
  }

  @media (hover: hover) and (pointer: fine) {
    .search-clear:hover {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .cat-pills {
    display: flex;
    align-items: center;
    gap: 8px;
    overflow-x: auto;
    padding-bottom: 2px;
  }

  .cat-pill {
    min-height: 44px;
    padding: 8px 16px;
    border-radius: var(--radius-full);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: var(--text-sm);
    font-weight: 600;
    white-space: nowrap;
    flex-shrink: 0;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .cat-pill:hover:not(.active) {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .cat-pill:active {
    transform: scale(0.97);
  }

  .cat-pill.active {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-contrast);
  }

  .category-sections {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .category-group {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .category-header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
    border-bottom: 1px solid var(--border);
    padding-bottom: 6px;
  }

  .category-title {
    font-size: var(--text-lg);
    font-weight: 700;
    color: var(--text-primary);
  }

  .category-count {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .tiles-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(244px, 1fr));
    gap: var(--space-3);
  }

  .service-tile {
    display: flex;
    flex-direction: column;
    min-height: 120px;
    border-radius: var(--radius-lg);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    box-shadow: var(--shadow-sm);
    overflow: hidden;
    transition: border-color 120ms ease;
  }

  .service-tile.in-cart {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent-border), var(--shadow-sm);
  }

  .tile-tap {
    flex: 1;
    min-height: 82px;
    width: 100%;
    padding: 12px 14px 10px;
    border: 0;
    background: transparent;
    text-align: left;
    display: flex;
    flex-direction: column;
    justify-content: flex-start;
    gap: 6px;
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  .service-tile.in-cart .tile-tap {
    background: var(--accent-soft);
  }

  @media (hover: hover) and (pointer: fine) {
    .tile-tap:hover {
      background: var(--bg-hover);
    }
    .service-tile.in-cart .tile-tap:hover {
      background: var(--bg-active);
    }
  }

  .tile-tap:active {
    transform: scale(0.98);
  }

  .tile-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
  }

  .tile-name {
    flex: 1;
    min-width: 0;
    font-size: var(--text-base);
    font-weight: 700;
    line-height: 1.35;
    color: var(--text-primary);
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .tile-qty-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 30px;
    padding: 2px 9px;
    border-radius: var(--radius-full);
    background: var(--accent);
    color: var(--accent-contrast);
    font-size: var(--text-sm);
    font-weight: 800;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .tile-plus-hint {
    font-size: var(--text-xs);
    font-weight: 700;
    color: var(--text-muted);
    padding: 2px 6px;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .tile-price-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px;
    min-width: 0;
  }

  .tile-price {
    font-size: var(--text-base);
    font-weight: 700;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .tile-unit {
    font-size: var(--text-xs);
    font-weight: 500;
    color: var(--text-secondary);
  }

  .tile-tier-active {
    display: inline-flex;
    align-items: center;
    padding: 1px 7px;
    border-radius: var(--radius-full);
    background: var(--success-soft);
    border: 1px solid var(--success-border);
    color: var(--success);
    font-size: 11px;
    font-weight: 700;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .tile-tier-hint {
    font-size: var(--text-xs);
    color: var(--text-muted);
    line-height: 1.3;
  }

  .tile-chips {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    border-top: 1px solid var(--border);
    background: var(--bg-subtle);
  }

  .chip-btn {
    min-height: 48px;
    padding: 6px 4px;
    border: 0;
    border-right: 1px solid var(--border);
    background: transparent;
    color: var(--accent);
    font-size: var(--text-sm);
    font-weight: 700;
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  .chip-btn:last-child {
    border-right: 0;
  }

  @media (hover: hover) and (pointer: fine) {
    .chip-btn:hover {
      background: var(--accent-soft);
    }
  }

  .chip-btn:active {
    transform: scale(0.95);
    background: var(--bg-active);
  }

  .skeleton-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(244px, 1fr));
    gap: var(--space-3);
  }

  .skeleton-tile {
    height: 126px;
    border-radius: var(--radius-lg);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    opacity: 0.65;
  }

  @media (max-width: 900px) {
    .pilih-topbar {
      padding: 10px var(--space-4);
    }

    .pilih-content {
      padding: var(--space-3) var(--space-4);
    }
  }
</style>
