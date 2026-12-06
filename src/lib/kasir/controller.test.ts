import { describe, expect, it, vi } from "vitest";
import type { Service } from "$lib/types";
import { KasirController } from "./controller.svelte";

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

describe("KasirController", () => {
  it("filters the catalog with fc and bw aliases", () => {
    const ctl = new KasirController();
    ctl.services = SAMPLE_SERVICES;

    ctl.searchQuery = "fc a4 bw";
    expect(ctl.filteredServices.map((service) => service.id)).toEqual([
      "srv-fc-a4-bw",
    ]);

    ctl.searchQuery = "bw";
    expect(ctl.filteredServices.map((service) => service.id)).toEqual([
      "srv-fc-a4-bw",
      "srv-fc-f4-bw",
    ]);
  });

  it("clears customer name and note when clearing the cart", () => {
    const ctl = new KasirController();
    ctl.cart = [{ service: SAMPLE_SERVICES[0], qty: 2 }];
    ctl.customerName = "Dina";
    ctl.note = "Ambil sore";
    ctl.paidInput = "5000";

    ctl.clearCart();

    expect(ctl.cart).toEqual([]);
    expect(ctl.customerName).toBe("");
    expect(ctl.note).toBe("");
    expect(ctl.paidInput).toBe("");
  });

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
