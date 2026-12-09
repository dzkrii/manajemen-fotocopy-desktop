<script lang="ts">
  import type { PriceTier, Service } from "$lib/types";
  import { categoryLabel, formatQty, formatRupiah, unitLabel } from "$lib/utils/format";
  import { formatTierHint, getCategoryTone, sortTiersAsc } from "./categoryTheme";

  interface Props {
    service: Service;
    qtyInCart: number;
    appliedTier: PriceTier | null;
    highlighted?: boolean;
    onAdd: (service: Service, qty: number) => void;
    onFocusCard?: () => void;
    onCardKeydown?: (e: KeyboardEvent) => void;
  }

  let {
    service,
    qtyInCart,
    appliedTier,
    highlighted = false,
    onAdd,
    onFocusCard,
    onCardKeydown,
  }: Props = $props();

  const tone = $derived(getCategoryTone(service.category));
  const sortedTiers = $derived(sortTiersAsc(service.tiers ?? []));
  const unitText = $derived(unitLabel(service.unit).toLowerCase());
  const inCartLabel = $derived(qtyInCart > 0 ? `${formatQty(qtyInCart)}×` : "");
</script>

<article
  class={["etalase-card", qtyInCart > 0 && "in-cart", highlighted && "highlighted"]}
  data-highlighted={highlighted ? "true" : undefined}
>
  <button
    type="button"
    class="card-main"
    onclick={() => onAdd(service, 1)}
    onfocus={onFocusCard}
    onkeydown={onCardKeydown}
    aria-label="Tambah 1 {service.name}, harga {formatRupiah(service.price)} per {unitText}"
  >
    <div class="card-top">
      <span
        class="cat-pill"
        style:background={tone.bg}
        style:color={tone.fg}
        style:border-color={tone.border}
      >
        <span class="cat-dot" style:background={tone.dot} aria-hidden="true"></span>
        <span class="truncate">{categoryLabel(service.category)}</span>
      </span>

      {#if qtyInCart > 0}
        <span
          class="cart-qty-badge tabular mono"
          title="{formatQty(qtyInCart)} {unitText} di struk"
        >
          {inCartLabel}
        </span>
      {/if}
    </div>

    <h3 class="card-name" title={service.name}>{service.name}</h3>

    <div class="card-price-row">
      <span class="card-price tabular">{formatRupiah(service.price)}</span>
      <span class="card-unit">/ {unitText}</span>
    </div>

    {#if sortedTiers.length > 0}
      <div class="card-tiers" aria-label="Harga grosir">
        {#each sortedTiers.slice(0, 2) as tier (tier.id)}
          {@const isActive = appliedTier?.id === tier.id}
          <span class={["tier-hint", isActive && "tier-active"]}>
            {formatTierHint(tier, service.unit)}
          </span>
        {/each}
        {#if sortedTiers.length > 2}
          <span class="tier-more">+{sortedTiers.length - 2} tier</span>
        {/if}
      </div>
    {/if}
  </button>

  <div class="card-actions" aria-label="Tambah cepat {service.name}">
    <span class="tap-hint" aria-hidden="true">Klik: +1</span>
    <div class="quick-btns">
      <button
        type="button"
        class="quick-btn tabular mono"
        onclick={() => onAdd(service, 10)}
        aria-label="Tambah 10 {service.name}"
      >
        +10
      </button>
      <button
        type="button"
        class="quick-btn tabular mono"
        onclick={() => onAdd(service, 50)}
        aria-label="Tambah 50 {service.name}"
      >
        +50
      </button>
    </div>
  </div>
</article>

<style>
  .etalase-card {
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-sm);
    overflow: hidden;
    transition:
      border-color 140ms ease,
      box-shadow 140ms ease,
      background-color 140ms ease;
  }

  .etalase-card.in-cart {
    border-color: var(--accent-border);
    background: linear-gradient(
      to bottom,
      var(--accent-soft) 0%,
      var(--bg-surface) 42px
    );
  }

  .etalase-card.highlighted {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft), var(--shadow-sm);
  }

  @media (hover: hover) and (pointer: fine) {
    .etalase-card:hover {
      border-color: var(--border-strong);
    }

    .etalase-card.in-cart:hover {
      border-color: var(--accent);
    }
  }

  .card-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    justify-content: flex-start;
    text-align: left;
    gap: 6px;
    padding: 11px 12px 10px;
    border: 0;
    background: transparent;
    min-width: 0;
    width: 100%;
    transition: transform 110ms var(--ease-out);
  }

  .card-main:active {
    transform: scale(0.985);
  }

  .card-main:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
    border-radius: var(--radius-lg) var(--radius-lg) 0 0;
  }

  .card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    min-width: 0;
  }

  .cat-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    max-width: 100%;
    padding: 2px 8px;
    border-radius: var(--radius-full);
    border: 1px solid transparent;
    font-size: 11px;
    font-weight: 600;
    line-height: 1.4;
  }

  .cat-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .cart-qty-badge {
    flex-shrink: 0;
    padding: 2px 7px;
    border-radius: var(--radius-full);
    background: var(--accent-solid);
    color: var(--accent-contrast);
    font-size: 11px;
    font-weight: 700;
    line-height: 1.4;
    white-space: nowrap;
  }

  .card-name {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.38;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .card-price-row {
    display: flex;
    align-items: baseline;
    gap: 4px;
    flex-wrap: wrap;
  }

  .card-price {
    font-size: var(--text-base);
    font-weight: 700;
    color: var(--text-primary);
    line-height: 1.25;
  }

  .card-unit {
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .card-tiers {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding-top: 2px;
  }

  .tier-hint {
    display: inline-flex;
    align-items: center;
    width: fit-content;
    max-width: 100%;
    padding: 2px 7px;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    color: var(--text-secondary);
    font-size: 11px;
    line-height: 1.35;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }

  .tier-hint.tier-active {
    background: var(--success-soft);
    border-color: var(--success-border);
    color: var(--success);
    font-weight: 600;
  }

  .tier-more {
    font-size: 11px;
    color: var(--text-muted);
    padding-left: 2px;
  }

  .card-actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 6px 10px;
    border-top: 1px dashed var(--border);
    background: var(--bg-subtle);
  }

  .tap-hint {
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .quick-btns {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .quick-btn {
    min-height: 26px;
    padding: 2px 9px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 600;
    line-height: 1.2;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      transform 110ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .quick-btn:hover {
      background: var(--accent-soft);
      border-color: var(--accent-border);
      color: var(--accent);
    }
  }

  .quick-btn:active {
    transform: scale(0.96);
  }
</style>
