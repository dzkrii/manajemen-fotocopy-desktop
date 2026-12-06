import { api } from "$lib/api";
import { toast } from "$lib/stores/toast.svelte";
import type {
  PaymentMethod,
  PriceTier,
  Service,
  ServiceCategory,
  Transaction,
} from "$lib/types";
import {
  categoryLabel,
  extractErrorMessage,
  formatRupiah,
  resolveEffectiveUnitPrice,
} from "$lib/utils/format";

export interface CartEntry {
  service: Service;
  qty: number;
}

export interface CartLine extends CartEntry {
  unitPrice: number;
  appliedTier: PriceTier | null;
  subtotal: number;
}

export interface QuickEntryMatch {
  service: Service;
  qty: number;
}

const MAX_QTY = 1_000_000;

const TOKEN_ALIASES: Record<string, string[]> = {
  fc: ["fotocopy"],
  fotokopi: ["fotocopy"],
  bw: ["hitam", "putih"],
};

function tokenize(input: string): string[] {
  return input
    .toLowerCase()
    .split(/[\s/,+&()\-]+/)
    .filter((token) => token.length > 0);
}

function expandQueryToken(token: string): string[] {
  return TOKEN_ALIASES[token] ?? [token];
}

function scoreSingleToken(queryPart: string, serviceTokens: string[]): number {
  let best = 0;

  for (let i = 0; i < serviceTokens.length; i += 1) {
    const target = serviceTokens[i];
    const positionBonus = Math.max(0, 5 - i);
    let score = 0;

    if (target === queryPart) {
      score = 100 + positionBonus;
    } else if (target.startsWith(queryPart)) {
      score = 70 + Math.round((queryPart.length / target.length) * 20) + positionBonus;
    } else if (queryPart.length >= 2 && target.includes(queryPart)) {
      score = 40 + Math.round((queryPart.length / target.length) * 20) + positionBonus;
    }

    if (score > best) {
      best = score;
    }
  }

  return best;
}

function scoreServiceMatch(queryTokens: string[], service: Service): number {
  const serviceTokens = tokenize(service.name);
  if (serviceTokens.length === 0) return 0;

  let totalScore = 0;
  const matchedIndices = new Set<number>();

  for (const qt of queryTokens) {
    const candidates = expandQueryToken(qt);
    let bestForToken = 0;
    let bestIdx = -1;

    for (const part of candidates) {
      const partScore = scoreSingleToken(part, serviceTokens);
      if (partScore > bestForToken) {
        bestForToken = partScore;
      }
      for (let i = 0; i < serviceTokens.length; i += 1) {
        const st = serviceTokens[i];
        if (
          st === part ||
          st.startsWith(part) ||
          (part.length >= 2 && st.includes(part))
        ) {
          if (bestIdx === -1) bestIdx = i;
        }
      }
    }

    if (bestForToken === 0) {
      return 0;
    }

    totalScore += bestForToken;
    if (bestIdx !== -1) {
      matchedIndices.add(bestIdx);
    }
  }

  // Prefer more specific matches (higher coverage of the service name tokens)
  const specificityRatio = matchedIndices.size / serviceTokens.length;
  return totalScore + specificityRatio * 50;
}

/**
 * Parse quick entry text like "fc a4 60", "60 print warna", or "jilid 2"
 * into `{ service, qty } | null`.
 */
export function parseQuickEntry(
  text: string,
  services: Service[],
): QuickEntryMatch | null {
  const rawTokens = tokenize(text);
  if (rawTokens.length === 0 || services.length === 0) {
    return null;
  }

  const numberIndices: number[] = [];
  for (let i = 0; i < rawTokens.length; i += 1) {
    if (/^\d+$/.test(rawTokens[i])) {
      numberIndices.push(i);
    }
  }

  let qty = 1;
  let qtyIndex = -1;

  if (numberIndices.length === 1) {
    qtyIndex = numberIndices[0];
  } else if (numberIndices.length > 1) {
    const lastIdx = rawTokens.length - 1;
    qtyIndex = numberIndices.includes(lastIdx)
      ? lastIdx
      : numberIndices.includes(0)
        ? 0
        : numberIndices[numberIndices.length - 1];
  }

  if (qtyIndex !== -1) {
    const parsed = Number.parseInt(rawTokens[qtyIndex], 10);
    if (!Number.isFinite(parsed) || parsed <= 0) {
      return null;
    }
    qty = Math.min(MAX_QTY, parsed);
  }

  const queryTokens = rawTokens.filter((_, idx) => idx !== qtyIndex);
  if (queryTokens.length === 0) {
    return null;
  }

  let bestService: Service | null = null;
  let bestScore = 0;

  for (const service of services) {
    if (service.active === false) continue;

    const score = scoreServiceMatch(queryTokens, service);
    if (score <= 0) continue;

    if (
      !bestService ||
      score > bestScore ||
      (score === bestScore && service.name.length < bestService.name.length)
    ) {
      bestService = service;
      bestScore = score;
    }
  }

  if (!bestService) {
    return null;
  }

  return {
    service: bestService,
    qty,
  };
}

export class KasirController {
  #services = $state<Service[]>([]);
  loading = $state(true);
  loadError = $state<string | null>(null);

  #searchQuery = $state("");
  #selectedCategory = $state<ServiceCategory | "semua">("semua");
  highlightedIndex = $state(0);

  cart = $state<CartEntry[]>([]);
  customerName = $state("");
  note = $state("");
  #paymentMethod = $state<PaymentMethod>("tunai");
  paidInput = $state("");

  submitting = $state(false);
  submitError = $state<string | null>(null);
  lastSuccess = $state<Transaction | null>(null);

  get services(): Service[] {
    return this.#services;
  }

  set services(value: Service[]) {
    this.#services = value;
    this.#clampHighlightedIndex();
  }

  get searchQuery(): string {
    return this.#searchQuery;
  }

  set searchQuery(value: string) {
    this.#searchQuery = value;
    this.#clampHighlightedIndex();
  }

  get selectedCategory(): ServiceCategory | "semua" {
    return this.#selectedCategory;
  }

  set selectedCategory(value: ServiceCategory | "semua") {
    this.#selectedCategory = value;
    this.#clampHighlightedIndex();
  }

  get paymentMethod(): PaymentMethod {
    return this.#paymentMethod;
  }

  set paymentMethod(value: PaymentMethod) {
    this.#paymentMethod = value;
    this.#syncNonCashPaid();
  }

  filteredServices = $derived.by(() => {
    const q = this.#searchQuery.trim().toLowerCase();
    return this.#services.filter((s) => {
      if (this.#selectedCategory !== "semua" && s.category !== this.#selectedCategory) {
        return false;
      }
      if (!q) return true;
      return (
        s.name.toLowerCase().includes(q) ||
        categoryLabel(s.category).toLowerCase().includes(q) ||
        s.unit.toLowerCase().includes(q)
      );
    });
  });

  cartLines = $derived.by<CartLine[]>(() =>
    this.cart.map((entry) => {
      const { unitPrice, appliedTier } = resolveEffectiveUnitPrice(
        entry.service,
        entry.qty,
      );
      return {
        ...entry,
        unitPrice,
        appliedTier,
        subtotal: unitPrice * entry.qty,
      };
    }),
  );

  totalAmount = $derived(
    this.cartLines.reduce((sum, line) => sum + line.subtotal, 0),
  );

  totalItemsCount = $derived(
    this.cart.reduce((sum, item) => sum + item.qty, 0),
  );

  paidAmount = $derived.by(() => {
    const digits = this.paidInput.replaceAll(/[^\d]/g, "");
    if (!digits) return 0;
    const n = Number.parseInt(digits, 10);
    return Number.isFinite(n) ? n : 0;
  });

  changeAmount = $derived(this.paidAmount - this.totalAmount);

  canSubmit = $derived(
    this.cart.length > 0 && this.paidAmount >= this.totalAmount && !this.submitting,
  );

  #clampHighlightedIndex(): void {
    const len = this.filteredServices.length;
    if (this.highlightedIndex >= len) {
      this.highlightedIndex = Math.max(0, len - 1);
    }
  }

  #syncNonCashPaid(): void {
    if (this.#paymentMethod !== "tunai") {
      this.paidInput = this.totalAmount > 0 ? String(this.totalAmount) : "";
    }
  }

  async load(): Promise<void> {
    this.loading = true;
    this.loadError = null;
    try {
      this.services = await api.servicesList(false);
    } catch (err) {
      this.loadError = extractErrorMessage(err);
    } finally {
      this.loading = false;
    }
  }

  addToCart(service: Service, qty = 1): void {
    this.submitError = null;
    if (!Number.isFinite(qty) || qty <= 0) return;
    const rounded = Math.round(qty);
    if (rounded <= 0) return;
    const addedQty = Math.min(MAX_QTY, rounded);

    const existing = this.cart.find((c) => c.service.id === service.id);
    if (existing) {
      const nextQty = Math.min(MAX_QTY, existing.qty + addedQty);
      this.cart = this.cart.map((c) =>
        c.service.id === service.id ? { ...c, qty: nextQty } : c,
      );
    } else {
      this.cart = [...this.cart, { service, qty: addedQty }];
    }
    this.#syncNonCashPaid();
  }

  updateQty(serviceId: string, qty: number): void {
    this.submitError = null;
    if (!Number.isFinite(qty) || qty <= 0) {
      this.cart = this.cart.filter((c) => c.service.id !== serviceId);
      this.#syncNonCashPaid();
      return;
    }
    const clamped = Math.min(MAX_QTY, Math.round(qty));
    if (clamped <= 0) {
      this.cart = this.cart.filter((c) => c.service.id !== serviceId);
      this.#syncNonCashPaid();
      return;
    }
    this.cart = this.cart.map((c) =>
      c.service.id === serviceId ? { ...c, qty: clamped } : c,
    );
    this.#syncNonCashPaid();
  }

  removeFromCart(serviceId: string): void {
    this.submitError = null;
    this.cart = this.cart.filter((c) => c.service.id !== serviceId);
    this.#syncNonCashPaid();
  }

  clearCart(): void {
    this.cart = [];
    this.customerName = "";
    this.note = "";
    this.paidInput = "";
    this.submitError = null;
  }

  setQuickCash(amount: number): void {
    this.submitError = null;
    this.paidInput = String(amount);
  }

  async checkout(): Promise<Transaction | null> {
    if (this.submitting) return null;
    if (this.cart.length === 0) {
      this.submitError =
        "Keranjang masih kosong. Pilih layanan terlebih dahulu.";
      return null;
    }
    if (this.paidAmount < this.totalAmount) {
      this.submitError = `Nominal bayar kurang ${formatRupiah(this.totalAmount - this.paidAmount)}.`;
      return null;
    }

    this.submitting = true;
    this.submitError = null;

    try {
      const trx = await api.transactionCreate({
        customerName: this.customerName.trim() || undefined,
        note: this.note.trim() || undefined,
        paymentMethod: this.#paymentMethod,
        paid: this.paidAmount,
        items: this.cart.map((c) => ({
          serviceId: c.service.id,
          qty: c.qty,
        })),
      });

      this.lastSuccess = trx;
      this.clearCart();
      this.paymentMethod = "tunai";
      toast.success(
        `Transaksi ${trx.number} berhasil`,
        `Total ${formatRupiah(trx.total)} • Kembalian ${formatRupiah(trx.change)}`,
      );
      return trx;
    } catch (err) {
      this.submitError = extractErrorMessage(err);
      toast.error("Gagal menyimpan transaksi", this.submitError);
      return null;
    } finally {
      this.submitting = false;
    }
  }

  dismissSuccess(): void {
    this.lastSuccess = null;
  }
}
