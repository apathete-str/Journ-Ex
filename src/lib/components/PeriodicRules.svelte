<script lang="ts">
  import { Repeat, Pause, Play, Trash2, Edit3, X } from 'lucide-svelte';
  import { api, type PaymentMethod, type PeriodicRule } from '../api';
  import { formatMinorCurrency, getLocalDateString, parseAmountToMinor } from '../format';
  import { toast } from '../toast.svelte';

  interface Props {
    currencySymbol: string;
    paymentMethods: PaymentMethod[];
    rules: PeriodicRule[];
    onDataChanged: () => Promise<void>;
  }

  let { currencySymbol, paymentMethods, rules, onDataChanged }: Props = $props();

  let editingRule = $state<PeriodicRule | null>(null);
  let editAmount = $state('');
  let editTimesInput = $state('1');
  let editEndDate = $state('');
  let editOngoing = $state(true);
  let editNote = $state('');
  let editPmId = $state('');
  let busy = $state(false);
  let deleteConfirmId = $state<string | null>(null);
  let editError = $state('');

  function pmName(id: string): string {
    return paymentMethods.find((m) => m.id === id)?.name ?? 'Unknown';
  }

  function startEdit(rule: PeriodicRule) {
    editingRule = rule;
    editAmount = (rule.amount_minor / 100).toString();
    editTimesInput = String(rule.times_per_day);
    editOngoing = !rule.end_date;
    editEndDate = rule.end_date ?? '';
    editNote = rule.note;
    editPmId = rule.payment_method_id;
    editError = '';
  }

  async function saveEdit(e: SubmitEvent) {
    e.preventDefault();
    if (!editingRule || busy) return;
    editError = '';

    const minor = parseAmountToMinor(editAmount);
    if (!minor) {
      editError = 'Enter a valid amount greater than 0.';
      toast.error(editError);
      return;
    }

    const parsedTimes = Number(String(editTimesInput).trim());
    if (!Number.isInteger(parsedTimes) || parsedTimes < 1) {
      editError = 'Times per day must be a whole number of at least 1.';
      toast.error(editError);
      return;
    }

    if (!editOngoing) {
      if (!editEndDate) {
        editError = 'Pick an end date or toggle "Ongoing".';
        toast.error(editError);
        return;
      }
      if (editEndDate < editingRule.start_date) {
        editError = 'End date cannot be earlier than start date.';
        toast.error(editError);
        return;
      }
    }

    busy = true;
    try {
      await api.updatePeriodicRule(
        {
          id: editingRule.id,
          amount_minor: minor,
          tx_type: editingRule.tx_type,
          times_per_day: parsedTimes,
          start_date: editingRule.start_date,
          end_date: editOngoing ? null : editEndDate,
          payment_method_id: editPmId,
          note: editNote.trim(),
          is_active: editingRule.is_active,
        },
        getLocalDateString()
      );
      editingRule = null;
      toast.success('Periodic rule updated.');
      await onDataChanged();
    } catch (err) {
      editError = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function toggleActive(rule: PeriodicRule) {
    if (busy) return;
    busy = true;
    try {
      await api.updatePeriodicRule(
        {
          id: rule.id,
          amount_minor: rule.amount_minor,
          tx_type: rule.tx_type,
          times_per_day: rule.times_per_day,
          start_date: rule.start_date,
          end_date: rule.end_date,
          payment_method_id: rule.payment_method_id,
          note: rule.note,
          is_active: !rule.is_active,
        },
        getLocalDateString()
      );
      toast.info(rule.is_active ? 'Rule paused.' : 'Rule resumed.');
      await onDataChanged();
    } catch {
      // toast already shown by api layer
    } finally {
      busy = false;
    }
  }

  async function confirmDelete(id: string, keepLoggedEntries: boolean) {
    if (busy) return;
    busy = true;
    try {
      await api.deletePeriodicRule(id, keepLoggedEntries);
      deleteConfirmId = null;
      toast.info('Periodic rule deleted.');
      await onDataChanged();
    } catch {
      // toast already shown by api layer
    } finally {
      busy = false;
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      editingRule = null;
      deleteConfirmId = null;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="brutal-card p-4 sm:p-6 space-y-4">
  <div class="flex items-center justify-between border-b-2 border-black pb-2">
    <div class="flex items-center gap-2">
      <Repeat class="w-5 h-5 stroke-[2.5]" />
      <h2 class="font-black uppercase tracking-tight text-lg">Periodic Daily Rules</h2>
    </div>
    <span class="text-xs font-black border-2 border-black bg-[var(--accent-cyan)] px-2 py-0.5 tabular-nums">
      {rules.filter((r) => r.is_active).length} ACTIVE
    </span>
  </div>

  {#if rules.length === 0}
    <p class="text-sm font-bold opacity-60 py-6 text-center">
      No periodic rules yet. Create one from Quick Entry using "PERIODIC DAILY".
    </p>
  {:else}
    <div class="space-y-3">
      {#each rules as rule (rule.id)}
        <div
          class="border-2 border-black p-3.5 space-y-2.5 {rule.is_active
            ? 'bg-white'
            : 'bg-[var(--bg-canvas)] opacity-75'}"
        >
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-2 flex-wrap">
                <span
                  class="text-xs font-black uppercase px-2 py-0.5 border-2 border-black {rule.tx_type === 'ADDITION'
                    ? 'bg-[var(--accent-add)]'
                    : 'bg-[var(--accent-sub)]'}"
                >
                  {rule.tx_type}
                </span>
                <span class="text-xs font-black uppercase px-2 py-0.5 border-2 border-black bg-[var(--accent-highlight)]">
                  {rule.times_per_day}x / DAY
                </span>
                <span class="text-xs font-bold uppercase px-2 py-0.5 border-2 border-black bg-white">
                  {pmName(rule.payment_method_id)}
                </span>
              </div>
              <div class="font-black text-xl tabular-nums mt-1.5">
                {formatMinorCurrency(rule.amount_minor, currencySymbol)}
                <span class="text-xs font-bold opacity-70">each</span>
              </div>
              {#if rule.note}
                <p class="text-sm font-bold mt-0.5 break-words">{rule.note}</p>
              {/if}
              <p class="text-xs font-bold opacity-70 mt-1 tabular-nums">
                {rule.start_date} → {rule.end_date ?? 'Ongoing'}
              </p>
            </div>

            <div class="flex gap-1.5 shrink-0">
              <button
                type="button"
                class="brutal-btn bg-white p-2 min-h-[44px] min-w-[44px] flex items-center justify-center"
                aria-label={rule.is_active ? 'Pause rule' : 'Resume rule'}
                onclick={() => toggleActive(rule)}
                disabled={busy}
              >
                {#if rule.is_active}
                  <Pause class="w-4 h-4" />
                {:else}
                  <Play class="w-4 h-4" />
                {/if}
              </button>
              <button
                type="button"
                class="brutal-btn bg-white p-2 min-h-[44px] min-w-[44px] flex items-center justify-center"
                aria-label="Edit rule"
                onclick={() => startEdit(rule)}
                disabled={busy}
              >
                <Edit3 class="w-4 h-4" />
              </button>
              <button
                type="button"
                class="brutal-btn bg-[var(--accent-sub)] p-2 min-h-[44px] min-w-[44px] flex items-center justify-center"
                aria-label="Delete rule"
                onclick={() => (deleteConfirmId = rule.id)}
                disabled={busy}
              >
                <Trash2 class="w-4 h-4" />
              </button>
            </div>
          </div>

          {#if deleteConfirmId === rule.id}
            <div class="border-2 border-black bg-[var(--accent-highlight)] p-2.5 flex flex-wrap items-center justify-between gap-2">
              <span class="text-xs font-black uppercase">Delete rule: keep past entries?</span>
              <div class="flex gap-2">
                <button
                  type="button"
                  class="brutal-btn bg-white px-3 text-xs min-h-[38px]"
                  onclick={() => confirmDelete(rule.id, true)}
                >
                  Keep Past
                </button>
                <button
                  type="button"
                  class="brutal-btn bg-[var(--accent-sub)] px-3 text-xs min-h-[38px]"
                  onclick={() => confirmDelete(rule.id, false)}
                >
                  Delete All
                </button>
                <button
                  type="button"
                  class="brutal-btn bg-white px-2.5 min-h-[38px]"
                  aria-label="Cancel delete"
                  onclick={() => (deleteConfirmId = null)}
                >
                  <X class="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  {#if editingRule}
    <form onsubmit={saveEdit} class="border-2 border-black bg-[var(--bg-canvas)] p-4 space-y-3" novalidate>
      <div class="flex items-center justify-between">
        <span class="font-black uppercase text-sm">Edit Periodic Rule</span>
        <button type="button" onclick={() => (editingRule = null)} class="cursor-pointer p-1" aria-label="Close edit">
          <X class="w-4 h-4" />
        </button>
      </div>
      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div>
          <label for="er-amt" class="block text-xs font-black uppercase mb-1">Amount</label>
          <input id="er-amt" type="text" inputmode="decimal" bind:value={editAmount} class="brutal-input w-full tabular-nums" />
        </div>
        <div>
          <label for="er-times" class="block text-xs font-black uppercase mb-1">Times / Day</label>
          <input id="er-times" type="text" inputmode="numeric" bind:value={editTimesInput} class="brutal-input w-full tabular-nums" />
        </div>
      </div>
      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div>
          <label for="er-pm" class="block text-xs font-black uppercase mb-1">Payment Method</label>
          <select id="er-pm" bind:value={editPmId} class="brutal-input w-full">
            {#each paymentMethods as pm}
              <option value={pm.id}>{pm.name}{pm.is_archived ? ' (Archived)' : ''}</option>
            {/each}
          </select>
        </div>
        <div>
          <div class="flex items-center justify-between mb-1">
            <label for="er-end" class="text-xs font-black uppercase">End Date</label>
            <label class="flex items-center gap-1 text-xs font-bold">
              <input type="checkbox" bind:checked={editOngoing} class="accent-black" /> Ongoing
            </label>
          </div>
          <input id="er-end" type="date" bind:value={editEndDate} disabled={editOngoing} class="brutal-input w-full disabled:opacity-40" />
        </div>
      </div>
      <div>
        <label for="er-note" class="block text-xs font-black uppercase mb-1">Note</label>
        <input id="er-note" type="text" bind:value={editNote} class="brutal-input w-full" />
      </div>
      {#if editError}
        <div class="border-2 border-black bg-[var(--accent-sub)] p-2 text-xs font-bold">
          {editError}
        </div>
      {/if}
      <div class="flex justify-end gap-2">
        <button type="button" class="brutal-btn bg-white px-4 text-xs" onclick={() => (editingRule = null)}>Cancel</button>
        <button type="submit" disabled={busy} class="brutal-btn bg-[var(--accent-add)] px-4 text-xs">Save</button>
      </div>
    </form>
  {/if}
</div>
