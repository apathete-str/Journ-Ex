<script lang="ts">
  import { Download, Upload, Settings } from 'lucide-svelte';
  import { api, type PaymentMethod } from '../api';
  import { toast } from '../toast.svelte';
  import PaymentMethodManager from './PaymentMethodManager.svelte';

  interface Props {
    currencySymbol: string;
    paymentMethods: PaymentMethod[];
    onDataChanged: () => Promise<void>;
  }

  let { currencySymbol, paymentMethods, onDataChanged }: Props = $props();

  let symbolInput = $state('');
  let statusMsg = $state('');
  let errorMsg = $state('');
  let busy = $state(false);
  let showImportConfirm = $state(false);

  $effect(() => {
    symbolInput = currencySymbol;
  });

  async function saveCurrency(e: SubmitEvent) {
    e.preventDefault();
    if (!symbolInput.trim() || busy) return;
    busy = true;
    statusMsg = '';
    errorMsg = '';
    try {
      await api.setSetting('currency_symbol', symbolInput.trim());
      statusMsg = 'Currency symbol updated.';
      toast.success(statusMsg);
      await onDataChanged();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleExport() {
    if (busy) return;
    busy = true;
    statusMsg = '';
    errorMsg = '';
    try {
      const saved = await api.exportBackupToFile();
      if (saved) {
        statusMsg = 'Backup exported successfully.';
        toast.success(statusMsg);
      } else {
        toast.info('Export cancelled.');
      }
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleImportConfirmed() {
    if (busy) return;
    busy = true;
    statusMsg = '';
    errorMsg = '';
    showImportConfirm = false;
    try {
      const imported = await api.importBackupFromFile();
      if (imported) {
        statusMsg = 'Backup restored atomically.';
        toast.success(statusMsg);
        await onDataChanged();
      } else {
        toast.info('Import cancelled.');
      }
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="space-y-6">
  <form onsubmit={saveCurrency} class="brutal-card p-4 sm:p-6 space-y-4">
    <div class="flex items-center gap-2 border-b-2 border-black pb-2">
      <Settings class="w-5 h-5 stroke-[2.5]" />
      <h2 class="font-black uppercase tracking-tight text-lg">Preferences</h2>
    </div>

    <div>
      <label for="cur-sym" class="block text-xs font-black uppercase tracking-wider mb-1.5">
        Currency Symbol
      </label>
      <div class="flex gap-2">
        <input
          id="cur-sym"
          type="text"
          maxlength="5"
          bind:value={symbolInput}
          class="brutal-input w-28 text-center text-lg font-black"
        />
        <button type="submit" disabled={busy} class="brutal-btn bg-[var(--accent-highlight)] px-5 text-sm">
          Save
        </button>
      </div>
    </div>
  </form>

  <div class="brutal-card p-4 sm:p-6 space-y-4">
    <h2 class="font-black uppercase tracking-tight text-lg border-b-2 border-black pb-2">
      Payment Modes
    </h2>
    <PaymentMethodManager {paymentMethods} {onDataChanged} />
  </div>

  <div class="brutal-card p-4 sm:p-6 space-y-4">
    <h2 class="font-black uppercase tracking-tight text-lg border-b-2 border-black pb-2">
      Backup & Restore (JSON)
    </h2>

    <p class="text-sm font-bold opacity-80">
      Export all settings, payment methods, periodic rules, transactions, and savings targets into a
      portable JSON file.
    </p>

    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
      <button
        type="button"
        disabled={busy}
        class="brutal-btn bg-[var(--accent-add)] flex items-center justify-center gap-2 py-3 text-sm"
        onclick={handleExport}
      >
        <Download class="w-4 h-4 stroke-[2.5]" />
        <span>Export Backup</span>
      </button>

      <button
        type="button"
        disabled={busy}
        class="brutal-btn bg-[var(--accent-cyan)] flex items-center justify-center gap-2 py-3 text-sm"
        onclick={() => (showImportConfirm = true)}
      >
        <Upload class="w-4 h-4 stroke-[2.5]" />
        <span>Import Backup</span>
      </button>
    </div>

    {#if showImportConfirm}
      <div class="border-2 border-black bg-[var(--accent-highlight)] p-3 space-y-2.5">
        <p class="text-xs font-black uppercase">
          Warning: Importing a backup replaces all current data atomically. Continue?
        </p>
        <div class="flex gap-2 justify-end">
          <button
            type="button"
            class="brutal-btn bg-white px-4 text-xs"
            onclick={() => (showImportConfirm = false)}
          >
            Cancel
          </button>
          <button
            type="button"
            class="brutal-btn bg-[var(--accent-sub)] px-4 text-xs"
            onclick={handleImportConfirmed}
          >
            Choose File & Restore
          </button>
        </div>
      </div>
    {/if}

    {#if statusMsg}
      <div class="border-2 border-black bg-[var(--accent-add)] p-2.5 text-sm font-bold">
        {statusMsg}
      </div>
    {/if}
    {#if errorMsg}
      <div class="border-2 border-black bg-[var(--accent-sub)] p-2.5 text-sm font-bold">
        {errorMsg}
      </div>
    {/if}
  </div>
</div>
