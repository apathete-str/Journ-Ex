<script lang="ts">
  import { Trash2, Check, X, RotateCcw, Edit3 } from 'lucide-svelte';
  import { api, type PaymentMethod } from '../api';
  import { toast } from '../toast.svelte';

  interface Props {
    paymentMethods: PaymentMethod[];
    onDataChanged: () => Promise<void>;
    onDeletedId?: (id: string) => void;
  }

  let { paymentMethods, onDataChanged, onDeletedId }: Props = $props();

  let newPmName = $state('');
  let editingPmId = $state<string | null>(null);
  let editingPmName = $state('');
  let busy = $state(false);
  let localError = $state('');

  async function handleAddPm() {
    localError = '';
    const trimmed = newPmName.trim();
    if (!trimmed) {
      localError = 'Enter a payment method name.';
      return;
    }
    busy = true;
    try {
      const created = await api.createPaymentMethod(trimmed);
      newPmName = '';
      toast.success(`Payment mode "${created.name}" ready.`);
      await onDataChanged();
    } catch (err) {
      localError = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleSavePmEdit(pm: PaymentMethod) {
    localError = '';
    const trimmed = editingPmName.trim();
    if (!trimmed) {
      localError = 'Payment method name cannot be empty.';
      return;
    }
    busy = true;
    try {
      await api.updatePaymentMethod(pm.id, trimmed, pm.is_archived);
      editingPmId = null;
      toast.success(`Renamed to "${trimmed}".`);
      await onDataChanged();
    } catch (err) {
      localError = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleRestorePm(pm: PaymentMethod) {
    localError = '';
    busy = true;
    try {
      await api.updatePaymentMethod(pm.id, pm.name, false);
      toast.success(`Restored "${pm.name}".`);
      await onDataChanged();
    } catch (err) {
      localError = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleDeletePm(pm: PaymentMethod) {
    localError = '';
    busy = true;
    try {
      const res = await api.deletePaymentMethod(pm.id);
      if (res.action === 'DELETED') {
        toast.success(`Deleted payment mode "${res.name}".`);
      } else {
        toast.info(`Archived "${res.name}" (used in past history).`);
      }
      onDeletedId?.(pm.id);
      await onDataChanged();
    } catch (err) {
      localError = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="border-2 border-black bg-[var(--bg-canvas)] p-3 space-y-2.5">
  <div class="text-xs font-black uppercase">Manage Payment Modes</div>

  <div class="flex gap-2">
    <input
      type="text"
      placeholder="Add mode (e.g. Credit Card)"
      bind:value={newPmName}
      class="brutal-input flex-1 text-sm"
      disabled={busy}
    />
    <button
      type="button"
      class="brutal-btn bg-[var(--accent-add)] px-4 text-xs shrink-0"
      onclick={handleAddPm}
      disabled={busy}
    >
      + Add
    </button>
  </div>

  {#if localError}
    <div class="border-2 border-black bg-[var(--accent-sub)] p-2 text-xs font-bold">
      {localError}
    </div>
  {/if}

  <div class="space-y-2">
    {#each paymentMethods as pm (pm.id)}
      <div class="flex items-center justify-between gap-2 bg-white border-2 border-black p-2">
        {#if editingPmId === pm.id}
          <input
            type="text"
            bind:value={editingPmName}
            class="brutal-input flex-1 text-sm py-1 min-w-0"
          />
          <button
            type="button"
            class="brutal-btn bg-[var(--accent-add)] px-2.5 min-h-[38px]"
            aria-label="Save name"
            onclick={() => handleSavePmEdit(pm)}
            disabled={busy}
          >
            <Check class="w-4 h-4" />
          </button>
          <button
            type="button"
            class="brutal-btn bg-white px-2.5 min-h-[38px]"
            aria-label="Cancel rename"
            onclick={() => (editingPmId = null)}
          >
            <X class="w-4 h-4" />
          </button>
        {:else}
          <div class="min-w-0 flex-1 flex items-center gap-2">
            <span class="font-bold text-sm truncate {pm.is_archived ? 'line-through opacity-50' : ''}">
              {pm.name}
            </span>
            {#if pm.is_archived}
              <span class="text-[10px] font-black uppercase border border-black px-1 bg-[var(--bg-canvas)]">
                Archived
              </span>
            {/if}
          </div>
          <div class="flex gap-1.5 shrink-0">
            <button
              type="button"
              class="brutal-btn bg-white px-2.5 min-h-[38px] text-xs flex items-center gap-1"
              aria-label={`Rename ${pm.name}`}
              onclick={() => {
                editingPmId = pm.id;
                editingPmName = pm.name;
              }}
              disabled={busy}
            >
              <Edit3 class="w-3.5 h-3.5" />
              <span class="hidden sm:inline">Rename</span>
            </button>
            {#if pm.is_archived}
              <button
                type="button"
                class="brutal-btn bg-[var(--accent-add)] px-2.5 min-h-[38px] text-xs flex items-center gap-1"
                aria-label={`Restore ${pm.name}`}
                onclick={() => handleRestorePm(pm)}
                disabled={busy}
              >
                <RotateCcw class="w-3.5 h-3.5" />
                <span class="hidden sm:inline">Restore</span>
              </button>
            {/if}
            <button
              type="button"
              class="brutal-btn bg-[var(--accent-sub)] px-2.5 min-h-[38px] text-xs flex items-center gap-1"
              aria-label={`Delete ${pm.name}`}
              title={pm.is_archived ? 'Delete unused archived mode' : 'Delete or archive mode'}
              onclick={() => handleDeletePm(pm)}
              disabled={busy}
            >
              <Trash2 class="w-3.5 h-3.5" />
              <span class="hidden sm:inline">Delete</span>
            </button>
          </div>
        {/if}
      </div>
    {/each}
  </div>
</div>
