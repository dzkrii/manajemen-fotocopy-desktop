import type { Service, ServiceCategory } from "$lib/types";
import { SERVICE_CATEGORIES, categoryLabel } from "$lib/utils/format";

export const MAX_PAID_DIGITS = 12;
export const MAX_CART_QTY = 1_000_000;

export interface ServiceGroup {
  category: ServiceCategory | string;
  label: string;
  services: Service[];
}

/**
 * Group services by canonical category order, preserving any unexpected categories at the end.
 */
export function groupServicesByCategory(services: Service[]): ServiceGroup[] {
  const buckets = new Map<string, Service[]>();

  for (const service of services) {
    const existing = buckets.get(service.category);
    if (existing) {
      existing.push(service);
    } else {
      buckets.set(service.category, [service]);
    }
  }

  const groups: ServiceGroup[] = [];
  for (const cat of SERVICE_CATEGORIES) {
    const items = buckets.get(cat.value);
    if (items && items.length > 0) {
      groups.push({
        category: cat.value,
        label: cat.label,
        services: items,
      });
      buckets.delete(cat.value);
    }
  }

  for (const [category, items] of buckets.entries()) {
    if (items.length > 0) {
      groups.push({
        category,
        label: categoryLabel(category as ServiceCategory),
        services: items,
      });
    }
  }

  return groups;
}

/**
 * Append keypad digits ("0"-"9", "00", "000") to a numeric string safely.
 */
export function appendPaidDigits(currentRaw: string, addition: string): string {
  const currentDigits = currentRaw.replaceAll(/[^\d]/g, "");
  const cleanAdd = addition.replaceAll(/[^\d]/g, "");
  if (!cleanAdd) return currentDigits;

  const combined =
    currentDigits === "" || currentDigits === "0"
      ? cleanAdd.replace(/^0+/, "") || "0"
      : `${currentDigits}${cleanAdd}`;

  if (combined === "0") return "";
  return combined.slice(0, MAX_PAID_DIGITS);
}

/**
 * Remove the last digit from a numeric input string.
 */
export function popPaidDigit(currentRaw: string): string {
  const currentDigits = currentRaw.replaceAll(/[^\d]/g, "");
  if (currentDigits.length <= 1) return "";
  return currentDigits.slice(0, -1);
}

/**
 * Sanitize direct text input for paid amount into bounded digits.
 */
export function sanitizePaidDigits(raw: string): string {
  const digits = raw.replaceAll(/[^\d]/g, "").replace(/^0+/, "");
  return digits.slice(0, MAX_PAID_DIGITS);
}

/**
 * Format raw digits string with Indonesian thousand separators for display inside an input.
 */
export function formatDigitsDisplay(rawDigits: string): string {
  const digits = sanitizePaidDigits(rawDigits);
  if (!digits) return "";
  const num = Number.parseInt(digits, 10);
  if (!Number.isFinite(num) || num <= 0) return "";
  return new Intl.NumberFormat("id-ID", { maximumFractionDigits: 0 }).format(num);
}

/**
 * Clamp user-typed quantity to a valid integer in [1, MAX_CART_QTY].
 */
export function clampQtyInput(raw: string): number | null {
  const digits = raw.replaceAll(/[^\d]/g, "");
  if (!digits) return null;
  const parsed = Number.parseInt(digits, 10);
  if (!Number.isFinite(parsed) || parsed <= 0) return 0;
  return Math.min(MAX_CART_QTY, parsed);
}
