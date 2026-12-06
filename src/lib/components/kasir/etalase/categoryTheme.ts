import type { PriceTier, ServiceCategory } from "$lib/types";
import { formatQty, formatRupiah, unitLabel } from "$lib/utils/format";

export interface CategoryTone {
  bg: string;
  fg: string;
  border: string;
  dot: string;
}

const CATEGORY_TONES: Record<ServiceCategory, CategoryTone> = {
  fotocopy: {
    bg: "var(--cat-fotocopy-bg)",
    fg: "var(--cat-fotocopy-fg)",
    border: "var(--cat-fotocopy-border)",
    dot: "var(--cat-fotocopy-fg)",
  },
  print: {
    bg: "var(--cat-print-bg)",
    fg: "var(--cat-print-fg)",
    border: "var(--cat-print-border)",
    dot: "var(--cat-print-fg)",
  },
  scan: {
    bg: "var(--cat-scan-bg)",
    fg: "var(--cat-scan-fg)",
    border: "var(--cat-scan-border)",
    dot: "var(--cat-scan-fg)",
  },
  jilid: {
    bg: "var(--cat-jilid-bg)",
    fg: "var(--cat-jilid-fg)",
    border: "var(--cat-jilid-border)",
    dot: "var(--cat-jilid-fg)",
  },
  laminating: {
    bg: "var(--cat-laminating-bg)",
    fg: "var(--cat-laminating-fg)",
    border: "var(--cat-laminating-border)",
    dot: "var(--cat-laminating-fg)",
  },
  atk: {
    bg: "var(--cat-atk-bg)",
    fg: "var(--cat-atk-fg)",
    border: "var(--cat-atk-border)",
    dot: "var(--cat-atk-fg)",
  },
  lainnya: {
    bg: "var(--bg-subtle)",
    fg: "var(--text-secondary)",
    border: "var(--border)",
    dot: "var(--text-muted)",
  },
};

export function getCategoryTone(category: ServiceCategory): CategoryTone {
  return CATEGORY_TONES[category] ?? CATEGORY_TONES.lainnya;
}

export function sortTiersAsc(tiers: PriceTier[]): PriceTier[] {
  return [...tiers].sort((a, b) => a.minQty - b.minQty);
}

/**
 * Format compact tier hint for catalog cards, e.g. "50+ lembar: Rp 250".
 */
export function formatTierHint(tier: PriceTier, unit: string): string {
  return `${formatQty(tier.minQty)}+ ${unitLabel(unit).toLowerCase()}: ${formatRupiah(tier.price)}`;
}
