import { invoke } from "@tauri-apps/api/core";
import type { Api } from "$lib/api/types";
import type {
  DailyReport,
  Service,
  ServiceInput,
  StockItem,
  StockItemInput,
  StockMoveInput,
  StockMovement,
  Transaction,
  TransactionCreateInput,
  TransactionsFilter,
} from "$lib/types";

export const tauriApi: Api = {
  servicesList(includeInactive: boolean) {
    return invoke<Service[]>("services_list", { includeInactive });
  },

  serviceSave(input: ServiceInput) {
    return invoke<Service>("service_save", { input });
  },

  serviceDelete(id: string) {
    return invoke<void>("service_delete", { id });
  },

  stockList() {
    return invoke<StockItem[]>("stock_list");
  },

  stockSave(input: StockItemInput) {
    return invoke<StockItem>("stock_save", { input });
  },

  stockDelete(id: string) {
    return invoke<void>("stock_delete", { id });
  },

  stockMove(input: StockMoveInput) {
    return invoke<StockItem>("stock_move", { input });
  },

  stockMovementsList(stockItemId?: string, limit?: number) {
    return invoke<StockMovement[]>("stock_movements_list", {
      stockItemId: stockItemId ?? null,
      limit: limit ?? null,
    });
  },

  transactionCreate(input: TransactionCreateInput) {
    return invoke<Transaction>("transaction_create", { input });
  },

  transactionsList(filter: TransactionsFilter = {}) {
    return invoke<Transaction[]>("transactions_list", { filter });
  },

  transactionGet(id: string) {
    return invoke<Transaction>("transaction_get", { id });
  },

  transactionVoid(id: string, reason?: string) {
    return invoke<Transaction>("transaction_void", {
      id,
      reason: reason ?? null,
    });
  },

  reportDaily(date: string) {
    return invoke<DailyReport>("report_daily", { date });
  },
};
