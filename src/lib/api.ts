import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';
import { readTextFile, writeTextFile } from '@tauri-apps/plugin-fs';
import { getLocalDateString } from './format';
import { toast } from './toast.svelte';

export interface AppSetting {
  key: string;
  value: string;
}

export interface PaymentMethod {
  id: string;
  name: string;
  is_archived: boolean;
  sort_order: number;
}

export interface DeletePaymentMethodResult {
  id: string;
  name: string;
  action: 'DELETED' | 'ARCHIVED';
}

export interface PeriodicRule {
  id: string;
  amount_minor: number;
  tx_type: 'ADDITION' | 'SUBTRACTION';
  times_per_day: number;
  start_date: string;
  end_date: string | null;
  payment_method_id: string;
  note: string;
  is_active: boolean;
  created_at: string;
}

export interface Transaction {
  id: string;
  amount_minor: number;
  tx_type: 'ADDITION' | 'SUBTRACTION';
  payment_method_id: string;
  note: string;
  entry_date: string;
  created_at: string;
  rule_id: string | null;
}

export interface SavingsTarget {
  id: string;
  name: string;
  target_amount_minor: number;
  check_interval: 'DAILY' | 'WEEKLY' | 'MONTHLY' | 'CUSTOM_DATE';
  check_day: number | null;
  custom_check_date: string | null;
  last_checked_date: string | null;
  is_active: boolean;
}

export interface YearDaySummary {
  entry_date: string;
  total_add_minor: number;
  total_sub_minor: number;
  tx_count: number;
}

export interface TotalsSummary {
  total_add_minor: number;
  total_sub_minor: number;
  net_balance_minor: number;
}

function formatError(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === 'string') return err;
  try {
    return JSON.stringify(err);
  } catch {
    return String(err);
  }
}

async function callIpc<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    const msg = formatError(err);
    console.error(`[IPC:${command}]`, err);
    toast.error(`${command}: ${msg}`);
    throw new Error(msg);
  }
}

export const api = {
  getSettings: () => callIpc<AppSetting[]>('get_settings'),
  setSetting: (key: string, value: string) => callIpc<void>('set_setting', { key, value }),

  getPaymentMethods: () => callIpc<PaymentMethod[]>('get_payment_methods'),
  createPaymentMethod: (name: string) => callIpc<PaymentMethod>('create_payment_method', { name }),
  updatePaymentMethod: (id: string, name: string, isArchived: boolean) =>
    callIpc<void>('update_payment_method', { id, name, isArchived }),
  deletePaymentMethod: (id: string) =>
    callIpc<DeletePaymentMethodResult>('delete_payment_method', { id }),

  addTransaction: (input: {
    amount_minor: number;
    tx_type: 'ADDITION' | 'SUBTRACTION';
    payment_method_id: string;
    note: string;
    entry_date: string;
  }) => callIpc<Transaction>('add_transaction', { input }),

  deleteTransaction: (id: string) => callIpc<void>('delete_transaction', { id }),
  getDayTransactions: (entryDate: string) =>
    callIpc<Transaction[]>('get_day_transactions', { entryDate }),
  getTotalsSummary: () => callIpc<TotalsSummary>('get_totals_summary'),
  getYearCalendar: (year: number) => callIpc<YearDaySummary[]>('get_year_calendar', { year }),

  syncPeriodicRules: (todayLocal: string) =>
    callIpc<number>('sync_periodic_rules', { todayLocal }),
  getPeriodicRules: () => callIpc<PeriodicRule[]>('get_periodic_rules'),
  createPeriodicRule: (
    input: {
      amount_minor: number;
      tx_type: 'ADDITION' | 'SUBTRACTION';
      times_per_day: number;
      start_date: string;
      end_date: string | null;
      payment_method_id: string;
      note: string;
    },
    todayLocal: string
  ) => callIpc<PeriodicRule>('create_periodic_rule', { input, todayLocal }),
  updatePeriodicRule: (
    input: {
      id: string;
      amount_minor: number;
      tx_type: 'ADDITION' | 'SUBTRACTION';
      times_per_day: number;
      start_date: string;
      end_date: string | null;
      payment_method_id: string;
      note: string;
      is_active: boolean;
    },
    todayLocal: string
  ) => callIpc<void>('update_periodic_rule', { input, todayLocal }),
  deletePeriodicRule: (id: string, keepLoggedEntries: boolean) =>
    callIpc<void>('delete_periodic_rule', { id, keepLoggedEntries }),

  getSavingsTarget: () => callIpc<SavingsTarget | null>('get_savings_target'),
  upsertSavingsTarget: (input: {
    id: string | null;
    name: string;
    target_amount_minor: number;
    check_interval: 'DAILY' | 'WEEKLY' | 'MONTHLY' | 'CUSTOM_DATE';
    check_day: number | null;
    custom_check_date: string | null;
    is_active: boolean;
  }) => callIpc<SavingsTarget>('upsert_savings_target', { input }),
  markSavingsChecked: (id: string, todayLocal: string) =>
    callIpc<void>('mark_savings_checked', { id, todayLocal }),

  exportBackupToFile: async (): Promise<boolean> => {
    try {
      const jsonStr = await callIpc<string>('export_backup_json');
      const defaultName = `expense-tracker-backup-${getLocalDateString()}.json`;
      const filePath = await save({
        defaultPath: defaultName,
        filters: [{ name: 'JSON Backup', extensions: ['json'] }],
      });
      if (!filePath) return false;
      await writeTextFile(filePath, jsonStr);
      return true;
    } catch (err) {
      const msg = formatError(err);
      console.error('[exportBackupToFile]', err);
      toast.error(`Export failed: ${msg}`);
      throw new Error(msg);
    }
  },

  importBackupFromFile: async (): Promise<boolean> => {
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: 'JSON Backup', extensions: ['json', 'application/json'] }],
      });
      if (!selected || Array.isArray(selected)) return false;
      const jsonStr = await readTextFile(selected);
      await callIpc<void>('import_backup_json', { jsonStr });
      return true;
    } catch (err) {
      const msg = formatError(err);
      console.error('[importBackupFromFile]', err);
      toast.error(`Import failed: ${msg}`);
      throw new Error(msg);
    }
  },
};
