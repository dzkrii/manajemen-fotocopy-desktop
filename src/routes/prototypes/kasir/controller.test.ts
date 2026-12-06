import { describe, expect, it, vi } from "vitest";
import type { Service } from "$lib/types";
import { KasirController, parseQuickEntry } from "./controller.svelte";

const TS = "2026-12-06T00:00:00.000Z";

function makeService(
  id: string,
  name: string,
  overrides: Partial<Service> = {},
): Service {
  return {
    id,
    name,
    category: "fotocopy",
    unit: "lembar",
    price: 500,
    active: true,
    tiers: [],
    stockUsage: [],
    createdAt: TS,
    updatedAt: TS,
    deletedAt: null,
    ...overrides,
  };
}

const SAMPLE_SERVICES: Service[] = [
  makeService("srv-fc-a4-bw", "Fotocopy A4 Hitam Putih", {
    category: "fotocopy",
    price: 300,
    tiers: [
      {
        id: "t1",
        serviceId: "srv-fc-a4-bw",
        minQty: 50,
        price: 250,
        createdAt: TS,
        updatedAt: TS,
        deletedAt: null,
      },
    ],
  }),
  makeService("srv-fc-f4-bw", "Fotocopy F4 Hitam Putih", {
    category: "fotocopy",
    price: 350,
  }),
  makeService("srv-pr-a4", "Print A4", {
    category: "print",
    price: 500,
  }),
  makeService("srv-pr-a4-clr", "Print A4 Warna Full", {
    category: "print",
    price: 2000,
  }),
  makeService("srv-jilid-lakban", "Jilid Lakban Biasa", {
    category: "jilid",
    unit: "jilid",
    price: 4000,
  }),
  makeService("srv-jilid-spiral", "Jilid Spiral Kawat", {
    category: "jilid",
    unit: "jilid",
    price: 12000,
  }),
  makeService("srv-laminating", "Laminating A4 / KTP", {
    category: "laminating",
    price: 4000,
  }),
  makeService("srv-nonaktif", "Print Kalkir A3 Arsip", {
    category: "print",
    price: 6000,
    active: false,
  }),
];

describe("parseQuickEntry", () => {
  it("parses qty at the end with shorthand alias (fc a4 60)", () => {
    const res = parseQuickEntry("fc a4 60", SAMPLE_SERVICES);
    expect(res?.service.id).toBe("srv-fc-a4-bw");
    expect(res?.qty).toBe(60);
  });

  it("parses qty at the front (60 print warna)", () => {
    const res = parseQuickEntry("60 print warna", SAMPLE_SERVICES);
    expect(res?.service.id).toBe("srv-pr-a4-clr");
    expect(res?.qty).toBe(60);
  });

  it("parses service and qty at the back (jilid 2)", () => {
    const res = parseQuickEntry("jilid 2", SAMPLE_SERVICES);
    expect(res?.service.id).toBe("srv-jilid-lakban");
    expect(res?.qty).toBe(2);
  });

  it("defaults qty to 1 when no number is provided", () => {
    const res = parseQuickEntry("laminating ktp", SAMPLE_SERVICES);
    expect(res?.service.id).toBe("srv-laminating");
    expect(res?.qty).toBe(1);
  });

  it("returns null when no service matches", () => {
    expect(parseQuickEntry("cetak spanduk 3", SAMPLE_SERVICES)).toBeNull();
    expect(parseQuickEntry("   ", SAMPLE_SERVICES)).toBeNull();
    expect(parseQuickEntry("60", SAMPLE_SERVICES)).toBeNull();
  });

  it("picks the most specific match when multiple services match", () => {
    // Both "Print A4" and "Print A4 Warna Full" match "print a4";
    // "Print A4" matches 2/2 tokens so it is more specific.
    const res = parseQuickEntry("print a4 15", SAMPLE_SERVICES);
    expect(res?.service.id).toBe("srv-pr-a4");
    expect(res?.qty).toBe(15);

    // Adding "warna" makes "Print A4 Warna Full" the exact match.
    const resColor = parseQuickEntry("print a4 warna 5", SAMPLE_SERVICES);
    expect(resColor?.service.id).toBe("srv-pr-a4-clr");
    expect(resColor?.qty).toBe(5);
  });

  it("matches case-insensitively across uppercase and mixed case", () => {
    const res = parseQuickEntry("PRINT WARNA 12", SAMPLE_SERVICES);
    expect(res?.service.id).toBe("srv-pr-a4-clr");
    expect(res?.qty).toBe(12);

    const resMixed = parseQuickEntry("Fc F4 25", SAMPLE_SERVICES);
    expect(resMixed?.service.id).toBe("srv-fc-f4-bw");
    expect(resMixed?.qty).toBe(25);
  });

  it("matches by token prefix and ignores inactive services", () => {
    const res = parseQuickEntry("jilid spi 4", SAMPLE_SERVICES);
    expect(res?.service.id).toBe("srv-jilid-spiral");
    expect(res?.qty).toBe(4);

    expect(parseQuickEntry("kalkir 2", SAMPLE_SERVICES)).toBeNull();
  });

  it("rejects zero qty and clamps oversized qty to 1_000_000", () => {
    expect(parseQuickEntry("jilid 0", SAMPLE_SERVICES)).toBeNull();

    const capped = parseQuickEntry("fc a4 9999999", SAMPLE_SERVICES);
    expect(capped?.service.id).toBe("srv-fc-a4-bw");
    expect(capped?.qty).toBe(1_000_000);
  });
});

describe("KasirController", () => {
  it("loads services, computes tier pricing, clamps qty, and syncs non-cash paid", async () => {
    const ctl = new KasirController();
    await ctl.load();

    expect(ctl.loading).toBe(false);
    expect(ctl.loadError).toBeNull();
    expect(ctl.services.length).toBeGreaterThan(0);

    const fc = ctl.services.find((s) => s.id === "srv-fc-a4-bw")!;
    ctl.addToCart(fc, 50);
    expect(ctl.cartLines[0].unitPrice).toBe(250);
    expect(ctl.totalAmount).toBe(12500);
    expect(ctl.totalItemsCount).toBe(50);

    ctl.updateQty(fc.id, 1_500_000.4);
    expect(ctl.cart[0].qty).toBe(1_000_000);

    ctl.updateQty(fc.id, 49.6);
    expect(ctl.cart[0].qty).toBe(50);

    ctl.paymentMethod = "qris";
    expect(ctl.paidInput).toBe("12500");
    expect(ctl.paidAmount).toBe(12500);
    expect(ctl.changeAmount).toBe(0);
    expect(ctl.canSubmit).toBe(true);
  });

  it("validates empty cart and insufficient payment in Indonesian, and completes checkout", async () => {
    vi.resetModules();
    const ctl = new KasirController();
    await ctl.load();

    expect(await ctl.checkout()).toBeNull();
    expect(ctl.submitError).toBe(
      "Keranjang masih kosong. Pilih layanan terlebih dahulu.",
    );

    const fc = ctl.services.find((s) => s.id === "srv-fc-a4-bw")!;
    ctl.addToCart(fc, 10); // 10 * 300 = 3000
    ctl.setQuickCash(2000);
    expect(ctl.canSubmit).toBe(false);

    expect(await ctl.checkout()).toBeNull();
    expect(ctl.submitError).toContain("Nominal bayar kurang");

    ctl.setQuickCash(5000);
    expect(ctl.canSubmit).toBe(true);

    const trx = await ctl.checkout();
    expect(trx).not.toBeNull();
    expect(ctl.lastSuccess?.id).toBe(trx?.id);
    expect(ctl.cart).toHaveLength(0);
    expect(ctl.paidInput).toBe("");
    expect(ctl.paymentMethod).toBe("tunai");

    ctl.dismissSuccess();
    expect(ctl.lastSuccess).toBeNull();
  });
});
