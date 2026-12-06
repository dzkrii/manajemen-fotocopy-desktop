import type {
  PaymentMethod,
  PriceTier,
  Service,
  ServiceCategory,
  ServiceUnit,
  StockMovementType,
  TransactionStatus,
} from "$lib/types";

const idrFormatter = new Intl.NumberFormat("id-ID", {
  maximumFractionDigits: 0,
});

/**
 * Format integer Rupiah amount into standard Indonesian display: "Rp 12.500".
 */
export function formatRupiah(amount: number | null | undefined): string {
  if (amount === null || amount === undefined || !Number.isFinite(amount)) {
    return "Rp 0";
  }
  const rounded = Math.round(amount);
  if (rounded === 0) {
    return "Rp 0";
  }
  if (rounded < 0) {
    return `-Rp ${idrFormatter.format(Math.abs(rounded))}`;
  }
  return `Rp ${idrFormatter.format(rounded)}`;
}

/**
 * Format numeric quantities (supports decimals for stock like toner/ink).
 */
export function formatQty(value: number | null | undefined, maxDecimals = 3): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "0";
  }
  return new Intl.NumberFormat("id-ID", {
    minimumFractionDigits: 0,
    maximumFractionDigits: maxDecimals,
  }).format(value);
}

/**
 * Returns local YYYY-MM-DD date string without UTC drift.
 */
export function todayLocalISO(baseDate: Date = new Date()): string {
  const year = baseDate.getFullYear();
  const month = String(baseDate.getMonth() + 1).padStart(2, "0");
  const day = String(baseDate.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function offsetLocalISO(daysOffset: number): string {
  const date = new Date();
  date.setDate(date.getDate() + daysOffset);
  return todayLocalISO(date);
}

/**
 * Convert an ISO timestamp (UTC or offset) into local YYYY-MM-DD.
 */
export function toLocalDateISO(isoString: string): string {
  const date = new Date(isoString);
  if (Number.isNaN(date.getTime())) return "";
  return todayLocalISO(date);
}

/**
 * Parse a strict YYYY-MM-DD string into a local Date, rejecting invalid calendar dates like 2026-02-30.
 */
export function parseLocalYmd(ymd: string): Date | null {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(ymd)) return null;
  const [y, m, d] = ymd.split("-").map(Number);
  const date = new Date(y, m - 1, d);
  if (
    date.getFullYear() !== y ||
    date.getMonth() !== m - 1 ||
    date.getDate() !== d
  ) {
    return null;
  }
  return date;
}

/**
 * Inclusive calendar days between two YYYY-MM-DD dates (returns <= 0 if dateFrom > dateTo, or NaN if invalid).
 */
export function diffDaysInclusive(dateFrom: string, dateTo: string): number {
  const start = parseLocalYmd(dateFrom);
  const end = parseLocalYmd(dateTo);
  if (!start || !end) return Number.NaN;
  const startUtc = Date.UTC(start.getFullYear(), start.getMonth(), start.getDate());
  const endUtc = Date.UTC(end.getFullYear(), end.getMonth(), end.getDate());
  return Math.round((endUtc - startUtc) / 86_400_000) + 1;
}

/**
 * Enumerate every YYYY-MM-DD date from dateFrom to dateTo inclusive.
 */
export function eachDateInRange(dateFrom: string, dateTo: string): string[] {
  const start = parseLocalYmd(dateFrom);
  const end = parseLocalYmd(dateTo);
  if (!start || !end || start.getTime() > end.getTime()) return [];

  const dates: string[] = [];
  const cursor = new Date(start.getFullYear(), start.getMonth(), start.getDate());
  while (cursor.getTime() <= end.getTime()) {
    dates.push(todayLocalISO(cursor));
    cursor.setDate(cursor.getDate() + 1);
  }
  return dates;
}

/**
 * Returns local YYYY-MM-DD bounds for current month (offset 0) or previous months (e.g., -1).
 */
export function monthRangeLocalISO(monthsOffset = 0, baseDate: Date = new Date()): {
  dateFrom: string;
  dateTo: string;
} {
  const year = baseDate.getFullYear();
  const month = baseDate.getMonth() + monthsOffset;
  const start = new Date(year, month, 1);
  const end =
    monthsOffset === 0
      ? new Date(year, baseDate.getMonth(), baseDate.getDate())
      : new Date(year, month + 1, 0);
  return {
    dateFrom: todayLocalISO(start),
    dateTo: todayLocalISO(end),
  };
}

export function formatRupiahCompact(amount: number | null | undefined): string {
  if (amount === null || amount === undefined || !Number.isFinite(amount)) {
    return "Rp 0";
  }
  const abs = Math.abs(amount);
  const sign = amount < 0 ? "-" : "";
  const fmt = (val: number) =>
    new Intl.NumberFormat("id-ID", { maximumFractionDigits: 1 }).format(val);

  if (abs >= 1_000_000_000_000) return `${sign}Rp ${fmt(abs / 1_000_000_000_000)} T`;
  if (abs >= 1_000_000_000) return `${sign}Rp ${fmt(abs / 1_000_000_000)} M`;
  if (abs >= 1_000_000) return `${sign}Rp ${fmt(abs / 1_000_000)} jt`;
  if (abs >= 1_000) return `${sign}Rp ${fmt(abs / 1_000)} rb`;
  return `${sign}Rp ${Math.round(abs)}`;
}

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined || !Number.isFinite(bytes) || bytes <= 0) {
    return "0 B";
  }
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  return `${new Intl.NumberFormat("id-ID", {
    minimumFractionDigits: 0,
    maximumFractionDigits: value >= 100 ? 0 : 1,
  }).format(value)} ${units[idx]}`;
}

const dateShortFormatter = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
});

const dateLongFormatter = new Intl.DateTimeFormat("id-ID", {
  weekday: "long",
  day: "numeric",
  month: "long",
  year: "numeric",
});

const timeFormatter = new Intl.DateTimeFormat("id-ID", {
  hour: "2-digit",
  minute: "2-digit",
  hour12: false,
});

const dateTimeFormatter = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
  hour12: false,
});

const relativeTimeFormatter = new Intl.RelativeTimeFormat("id-ID", {
  numeric: "auto",
});

function parseDateSafe(input: string): Date | null {
  if (!input) return null;
  // Treat pure YYYY-MM-DD as local midnight to prevent timezone day shift
  if (/^\d{4}-\d{2}-\d{2}$/.test(input)) {
    return parseLocalYmd(input);
  }
  const date = new Date(input);
  return Number.isNaN(date.getTime()) ? null : date;
}

export function formatDateShort(input: string): string {
  const date = parseDateSafe(input);
  return date ? dateShortFormatter.format(date) : "-";
}

export function formatDateLong(input: string): string {
  const date = parseDateSafe(input);
  return date ? dateLongFormatter.format(date) : "-";
}

export function formatTime(input: string): string {
  const date = parseDateSafe(input);
  return date ? timeFormatter.format(date) : "-";
}

export function formatDateTime(input: string): string {
  const date = parseDateSafe(input);
  return date ? dateTimeFormatter.format(date) : "-";
}

export function formatRelativeTime(input: string, now: Date = new Date()): string {
  const date = parseDateSafe(input);
  if (!date) return "-";
  const diffSeconds = Math.round((date.getTime() - now.getTime()) / 1000);
  if (Math.abs(diffSeconds) < 45) {
    return "baru saja";
  }
  const diffMinutes = Math.round(diffSeconds / 60);
  if (Math.abs(diffMinutes) < 60) {
    return relativeTimeFormatter.format(diffMinutes, "minute");
  }
  const diffHours = Math.round(diffMinutes / 60);
  if (Math.abs(diffHours) < 24) {
    return relativeTimeFormatter.format(diffHours, "hour");
  }
  const diffDays = Math.round(diffHours / 24);
  if (Math.abs(diffDays) < 30) {
    return relativeTimeFormatter.format(diffDays, "day");
  }
  const diffMonths = Math.round(diffDays / 30);
  if (Math.abs(diffMonths) < 12) {
    return relativeTimeFormatter.format(diffMonths, "month");
  }
  const diffYears = Math.round(diffDays / 365);
  return relativeTimeFormatter.format(diffYears, "year");
}

export const SERVICE_CATEGORIES: { value: ServiceCategory; label: string }[] = [
  { value: "fotocopy", label: "Fotocopy" },
  { value: "print", label: "Print" },
  { value: "scan", label: "Scan" },
  { value: "jilid", label: "Jilid" },
  { value: "laminating", label: "Laminating" },
  { value: "atk", label: "ATK" },
  { value: "lainnya", label: "Lainnya" },
];

export const SERVICE_UNITS: { value: ServiceUnit; label: string }[] = [
  { value: "lembar", label: "Lembar" },
  { value: "pcs", label: "Pcs" },
  { value: "jilid", label: "Jilid" },
  { value: "file", label: "File" },
];

export const PAYMENT_METHODS: { value: PaymentMethod; label: string }[] = [
  { value: "tunai", label: "Tunai" },
  { value: "transfer", label: "Transfer" },
  { value: "qris", label: "QRIS" },
];

export function categoryLabel(category: ServiceCategory): string {
  return SERVICE_CATEGORIES.find((c) => c.value === category)?.label ?? category;
}

export function unitLabel(unit: ServiceUnit | string): string {
  return SERVICE_UNITS.find((u) => u.value === unit)?.label ?? unit;
}

export function paymentMethodLabel(method: PaymentMethod): string {
  return PAYMENT_METHODS.find((m) => m.value === method)?.label ?? method;
}

export function statusLabel(status: TransactionStatus): string {
  return status === "selesai" ? "Selesai" : "Batal";
}

export function movementTypeLabel(type: StockMovementType): string {
  switch (type) {
    case "in":
      return "Masuk";
    case "out":
      return "Keluar";
    case "adjust":
      return "Koreksi";
  }
}

/**
 * Resolve effective unit price using the tier with largest minQty <= qty.
 */
export function resolveEffectiveUnitPrice(
  service: Pick<Service, "price" | "tiers">,
  qty: number,
): { unitPrice: number; appliedTier: PriceTier | null } {
  if (!service.tiers || service.tiers.length === 0 || qty <= 0) {
    return { unitPrice: service.price, appliedTier: null };
  }

  let bestTier: PriceTier | null = null;
  for (const tier of service.tiers) {
    if (tier.minQty <= qty) {
      if (!bestTier || tier.minQty > bestTier.minQty) {
        bestTier = tier;
      }
    }
  }

  return {
    unitPrice: bestTier ? bestTier.price : service.price,
    appliedTier: bestTier,
  };
}

export function extractErrorMessage(err: unknown): string {
  if (typeof err === "string" && err.trim().length > 0) {
    return err;
  }
  if (err instanceof Error && err.message.trim().length > 0) {
    return err.message;
  }
  if (err && typeof err === "object" && "message" in err && typeof err.message === "string") {
    return err.message;
  }
  return "Terjadi kesalahan yang tidak diketahui.";
}
