import { afterEach, describe, expect, it, vi } from "vitest";
import {
  categoryLabel,
  extractErrorMessage,
  formatDateLong,
  formatDateShort,
  formatDateTime,
  formatQty,
  formatRelativeTime,
  formatRupiah,
  formatTime,
  movementTypeLabel,
  offsetLocalISO,
  parseLocalYmd,
  paymentMethodLabel,
  resolveEffectiveUnitPrice,
  statusLabel,
  todayLocalISO,
  toLocalDateISO,
  unitLabel,
} from "$lib/utils/format";

const RUPIAH_SHAPE = /^-?Rp \d{1,3}(\.\d{3})*$/;

afterEach(() => {
  vi.useRealTimers();
});

describe("formatRupiah", () => {
  it("formats zero and small integers", () => {
    expect(formatRupiah(0)).toBe("Rp 0");
    expect(formatRupiah(500)).toBe("Rp 500");
    expect(formatRupiah(999)).toBe("Rp 999");
  });

  it("formats thousands and millions with Indonesian dot grouping", () => {
    expect(formatRupiah(1000)).toBe("Rp 1.000");
    expect(formatRupiah(12500)).toBe("Rp 12.500");
    expect(formatRupiah(1_250_000)).toBe("Rp 1.250.000");
    expect(formatRupiah(25_750_000)).toBe("Rp 25.750.000");
  });

  it("formats negative numbers with leading minus before Rp", () => {
    expect(formatRupiah(-500)).toBe("-Rp 500");
    expect(formatRupiah(-12500)).toBe("-Rp 12.500");
    expect(formatRupiah(-1_250_000)).toBe("-Rp 1.250.000");
  });

  it("rounds fractional amounts to nearest integer Rupiah", () => {
    expect(formatRupiah(1250.4)).toBe("Rp 1.250");
    expect(formatRupiah(1250.6)).toBe("Rp 1.251");
    expect(formatRupiah(-1250.6)).toBe("-Rp 1.251");
  });

  it("formats very large numbers accurately", () => {
    expect(formatRupiah(1_000_000_000_000)).toBe("Rp 1.000.000.000.000");
    expect(formatRupiah(Number.MAX_SAFE_INTEGER)).toBe("Rp 9.007.199.254.740.991");
  });

  it("falls back to Rp 0 for nullish or non-finite inputs", () => {
    expect(formatRupiah(null)).toBe("Rp 0");
    expect(formatRupiah(undefined)).toBe("Rp 0");
    expect(formatRupiah(Number.NaN)).toBe("Rp 0");
    expect(formatRupiah(Number.POSITIVE_INFINITY)).toBe("Rp 0");
    expect(formatRupiah(Number.NEGATIVE_INFINITY)).toBe("Rp 0");
  });

  it("produces consistent output format across representative values", () => {
    const samples = [0, 1, 500, 12500, 1_500_000, 1_000_000_000, -1, -15000, null, undefined];
    for (const sample of samples) {
      expect(formatRupiah(sample)).toMatch(RUPIAH_SHAPE);
    }
  });

  it("normalizes negative zero and near-zero negative decimals to Rp 0", () => {
    expect(formatRupiah(-0)).toBe("Rp 0");
    expect(formatRupiah(-0.1)).toBe("Rp 0");
    expect(formatRupiah(-0.5)).toBe("Rp 0");
    expect(formatRupiah(-0.6)).toBe("-Rp 1");
  });
});

describe("formatQty", () => {
  it("formats integers, decimals, and nullish values in id-ID locale", () => {
    expect(formatQty(0)).toBe("0");
    expect(formatQty(null)).toBe("0");
    expect(formatQty(undefined)).toBe("0");
    expect(formatQty(Number.NaN)).toBe("0");
    expect(formatQty(2400)).toBe("2.400");
    expect(formatQty(1.5)).toBe("1,5");
    expect(formatQty(0.1234)).toBe("0,123");
    expect(formatQty(1.25, 1)).toBe("1,3");
  });
});

describe("Indonesian date and local ISO helpers", () => {
  it("formats local YYYY-MM-DD without UTC day drift", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 6, 23, 45, 0));

    expect(todayLocalISO()).toBe("2026-12-06");
    expect(offsetLocalISO(-1)).toBe("2026-12-05");
    expect(offsetLocalISO(1)).toBe("2026-12-07");

    vi.setSystemTime(new Date(2026, 11, 1, 0, 15, 0));
    expect(todayLocalISO()).toBe("2026-12-01");
    expect(offsetLocalISO(-1)).toBe("2026-11-30");
  });

  it("converts ISO timestamps into local YYYY-MM-DD and rejects invalid dates", () => {
    const localLateNight = new Date(2026, 11, 6, 23, 50, 0).toISOString();
    expect(toLocalDateISO(localLateNight)).toBe("2026-12-06");
    expect(toLocalDateISO("not-a-date")).toBe("");
    expect(toLocalDateISO("")).toBe("");
  });

  it("formats pure YYYY-MM-DD dates in Indonesian short and long formats without timezone shift", () => {
    expect(formatDateShort("2026-12-06")).toBe("6 Des 2026");
    expect(formatDateShort("2026-01-15")).toBe("15 Jan 2026");
    expect(formatDateLong("2026-12-06")).toBe("Minggu, 6 Desember 2026");
    expect(formatDateLong("2026-08-17")).toBe("Senin, 17 Agustus 2026");
  });

  it("formats time and datetime consistently in Indonesian format", () => {
    const localIso = new Date(2026, 11, 6, 14, 5, 0).toISOString();
    expect(formatTime(localIso)).toBe("14.05");
    expect(formatDateTime(localIso)).toBe("6 Des 2026, 14.05");
    expect(formatTime(localIso)).toMatch(/^\d{2}\.\d{2}$/);
    expect(formatDateTime(localIso)).toMatch(/^\d{1,2} [A-Za-z]+ \d{4}, \d{2}\.\d{2}$/);
  });

  it("validates strict YYYY-MM-DD calendar dates via parseLocalYmd", () => {
    const valid = parseLocalYmd("2026-12-06");
    expect(valid).not.toBeNull();
    expect(valid?.getFullYear()).toBe(2026);
    expect(valid?.getMonth()).toBe(11);
    expect(valid?.getDate()).toBe(6);

    // Leap year Feb 29 (2024 & 2000 valid; 2026 & 1900 invalid)
    expect(parseLocalYmd("2024-02-29")).not.toBeNull();
    expect(parseLocalYmd("2000-02-29")).not.toBeNull();
    expect(parseLocalYmd("2026-02-29")).toBeNull();
    expect(parseLocalYmd("1900-02-29")).toBeNull();

    // Out-of-range month/day, Feb 30, and wrong formats
    for (const invalid of [
      "2026-99-99",
      "2026-13-01",
      "2026-00-10",
      "2026-01-32",
      "2026-01-00",
      "2026-04-31",
      "2026-02-30",
      "2024-02-30",
      "",
      "invalid-date",
      "06-12-2026",
      "2026/12/06",
      "2026-2-6",
      "2026-12-06T12:00:00Z",
    ]) {
      expect(parseLocalYmd(invalid)).toBeNull();
    }
  });

  it("handles leap year Feb 29 and rejects invalid calendar dates or formats in formatters", () => {
    expect(formatDateShort("2024-02-29")).toBe("29 Feb 2024");
    expect(formatDateLong("2024-02-29")).toBe("Kamis, 29 Februari 2024");

    for (const bad of [
      "",
      "invalid-date",
      "31-12-2026",
      "2026/13/40",
      "2026-13-45T00:00:00Z",
      "2026-99-99",
      "2026-13-01",
      "2026-00-10",
      "2026-01-32",
      "2026-01-00",
      "2026-02-30",
      "2026-02-29",
      "1900-02-29",
    ]) {
      expect(formatDateShort(bad)).toBe("-");
      expect(formatDateLong(bad)).toBe("-");
      expect(formatTime(bad)).toBe("-");
      expect(formatDateTime(bad)).toBe("-");
    }
  });
});

describe("resolveEffectiveUnitPrice", () => {
  const makeTier = (minQty: number, price: number) => ({
    id: `t-${minQty}`,
    serviceId: "srv-1",
    minQty,
    price,
    createdAt: "2026-12-06T00:00:00.000Z",
    updatedAt: "2026-12-06T00:00:00.000Z",
    deletedAt: null,
  });

  it("returns base price when tiers are empty or qty <= 0 or below smallest tier", () => {
    const service = {
      price: 300,
      tiers: [makeTier(200, 200), makeTier(50, 250)],
    };

    expect(resolveEffectiveUnitPrice({ price: 300, tiers: [] }, 100)).toEqual({
      unitPrice: 300,
      appliedTier: null,
    });
    expect(resolveEffectiveUnitPrice(service, 0)).toEqual({
      unitPrice: 300,
      appliedTier: null,
    });
    expect(resolveEffectiveUnitPrice(service, -5)).toEqual({
      unitPrice: 300,
      appliedTier: null,
    });
    expect(resolveEffectiveUnitPrice(service, 49)).toEqual({
      unitPrice: 300,
      appliedTier: null,
    });
  });

  it("selects the tier with largest minQty <= qty regardless of tier ordering", () => {
    const tier50 = makeTier(50, 250);
    const tier200 = makeTier(200, 200);
    const tier100 = makeTier(100, 225);
    const service = {
      price: 300,
      tiers: [tier200, tier50, tier100],
    };

    expect(resolveEffectiveUnitPrice(service, 50)).toEqual({
      unitPrice: 250,
      appliedTier: tier50,
    });
    expect(resolveEffectiveUnitPrice(service, 99)).toEqual({
      unitPrice: 250,
      appliedTier: tier50,
    });
    expect(resolveEffectiveUnitPrice(service, 100)).toEqual({
      unitPrice: 225,
      appliedTier: tier100,
    });
    expect(resolveEffectiveUnitPrice(service, 200)).toEqual({
      unitPrice: 200,
      appliedTier: tier200,
    });
    expect(resolveEffectiveUnitPrice(service, 500)).toEqual({
      unitPrice: 200,
      appliedTier: tier200,
    });
  });
});

describe("label helpers and extractErrorMessage", () => {
  it("maps domain enums to Indonesian labels", () => {
    expect(categoryLabel("fotocopy")).toBe("Fotocopy");
    expect(categoryLabel("atk")).toBe("ATK");
    expect(unitLabel("lembar")).toBe("Lembar");
    expect(unitLabel("rim")).toBe("rim");
    expect(paymentMethodLabel("tunai")).toBe("Tunai");
    expect(paymentMethodLabel("qris")).toBe("QRIS");
    expect(statusLabel("selesai")).toBe("Selesai");
    expect(statusLabel("batal")).toBe("Batal");
    expect(movementTypeLabel("in")).toBe("Masuk");
    expect(movementTypeLabel("out")).toBe("Keluar");
    expect(movementTypeLabel("adjust")).toBe("Koreksi");
  });

  it("extracts readable error messages from various error values", () => {
    expect(extractErrorMessage("Stok habis")).toBe("Stok habis");
    expect(extractErrorMessage(new Error("Gagal simpan"))).toBe("Gagal simpan");
    expect(extractErrorMessage({ message: "Object error" })).toBe("Object error");
    expect(extractErrorMessage("   ")).toBe("Terjadi kesalahan yang tidak diketahui.");
    expect(extractErrorMessage(null)).toBe("Terjadi kesalahan yang tidak diketahui.");
    expect(extractErrorMessage(123)).toBe("Terjadi kesalahan yang tidak diketahui.");
  });
});

describe("formatRelativeTime", () => {
  it("formats recent, past, future, and invalid timestamps in Indonesian", () => {
    const base = new Date(2026, 11, 6, 12, 0, 0);
    expect(formatRelativeTime(new Date(base.getTime() - 10_000).toISOString(), base)).toBe("baru saja");
    expect(formatRelativeTime(new Date(base.getTime() - 5 * 60_000).toISOString(), base)).toBe(
      "5 menit yang lalu",
    );
    expect(formatRelativeTime(new Date(base.getTime() - 2 * 3600_000).toISOString(), base)).toBe(
      "2 jam yang lalu",
    );
    expect(formatRelativeTime(new Date(base.getTime() - 86_400_000).toISOString(), base)).toBe(
      "kemarin",
    );
    expect(formatRelativeTime(new Date(base.getTime() + 3 * 86_400_000).toISOString(), base)).toBe(
      "dalam 3 hari",
    );
    expect(formatRelativeTime("not-a-date", base)).toBe("-");
  });
});
