<script lang="ts">
  import { ChevronLeft, ChevronRight, Calendar, X, Trash2, Plus, Minus } from 'lucide-svelte';
  import { api, type PaymentMethod, type Transaction, type YearDaySummary } from '../api';
  import { formatMinorCompact, formatMinorCurrency, parseAmountToMinor } from '../format';
  import { toast } from '../toast.svelte';

  interface Props {
    currencySymbol: string;
    paymentMethods: PaymentMethod[];
    refreshVersion: number;
    onDataChanged: () => Promise<void>;
  }

  let { currencySymbol, paymentMethods, refreshVersion, onDataChanged }: Props = $props();

  let selectedYear = $state(new Date().getFullYear());
  let daySummaries = $state<YearDaySummary[]>([]);
  let loading = $state(false);

  // Day detail drawer/modal
  let activeDate = $state<string | null>(null);
  let activeDayTxs = $state<Transaction[]>([]);
  let loadingDay = $state(false);

  // Add-for-this-day inline form
  let addType = $state<'ADDITION' | 'SUBTRACTION'>('SUBTRACTION');
  let addAmount = $state('');
  let addPmId = $state('');
  let addNote = $state('');
  let drawerBusy = $state(false);
  let drawerError = $state('');

  const MONTHS = [
    'JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN',
    'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC',
  ];
  const WEEKDAYS = ['M', 'T', 'W', 'T', 'F', 'S', 'S'];

  let activeMethods = $derived(paymentMethods.filter((m) => !m.is_archived));

  $effect(() => {
    if (activeMethods.length === 0) {
      addPmId = '';
    } else if (!addPmId || !activeMethods.some((m) => m.id === addPmId)) {
      addPmId = activeMethods[0].id;
    }
  });

  async function loadYear() {
    loading = true;
    try {
      daySummaries = await api.getYearCalendar(selectedYear);
    } catch {
      // toast already shown by api layer
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    selectedYear;
    refreshVersion;
    loadYear();
  });

  let summaryMap = $derived.by(() => {
    const map = new Map<string, YearDaySummary>();
    for (const row of daySummaries) {
      map.set(row.entry_date, row);
    }
    return map;
  });

  let yearTotals = $derived.by(() => {
    let add = 0;
    let sub = 0;
    for (const row of daySummaries) {
      add += row.total_add_minor;
      sub += row.total_sub_minor;
    }
    return { add, sub, net: add - sub };
  });

  let maxOutflow = $derived.by(() => {
    let max = 0;
    for (const row of daySummaries) {
      if (row.total_sub_minor > max) max = row.total_sub_minor;
    }
    return max;
  });

  function daysInMonth(year: number, monthIndex: number): number {
    return new Date(year, monthIndex + 1, 0).getDate();
  }

  function mondayOffset(year: number, monthIndex: number): number {
    const jsDay = new Date(year, monthIndex, 1).getDay(); // 0=Sun..6=Sat
    return (jsDay + 6) % 7; // 0=Mon..6=Sun
  }

  function formatDateKey(year: number, monthIndex: number, day: number): string {
    return `${year}-${String(monthIndex + 1).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
  }

  function cellColor(summary: YearDaySummary | undefined): string {
    if (!summary || summary.tx_count === 0) return 'bg-white';
    if (summary.total_sub_minor === 0 && summary.total_add_minor > 0) {
      return 'bg-[var(--accent-add)]';
    }
    if (maxOutflow <= 0) return 'bg-[var(--accent-sub)]';
    const ratio = summary.total_sub_minor / maxOutflow;
    if (ratio < 0.25) return 'bg-[#FFE4E6]';
    if (ratio < 0.5) return 'bg-[#FECDD3]';
    if (ratio < 0.75) return 'bg-[var(--accent-sub)]';
    return 'bg-[#FB7185]';
  }

  async function openDay(dateStr: string) {
    activeDate = dateStr;
    drawerError = '';
    loadingDay = true;
    try {
      activeDayTxs = await api.getDayTransactions(dateStr);
    } catch {
      activeDayTxs = [];
    } finally {
      loadingDay = false;
    }
  }

  async function addTxInDrawer(e: SubmitEvent) {
    e.preventDefault();
    if (!activeDate || drawerBusy) return;
    drawerError = '';

    const minor = parseAmountToMinor(addAmount);
    if (!minor) {
      drawerError = 'Enter a valid amount greater than 0.';
      toast.error(drawerError);
      return;
    }
    const pmId = addPmId || activeMethods[0]?.id || '';
    if (!pmId) {
      drawerError = 'No active payment method selected.';
      toast.error(drawerError);
      return;
    }

    drawerBusy = true;
    try {
      await api.addTransaction({
        amount_minor: minor,
        tx_type: addType,
        payment_method_id: pmId,
        note: addNote.trim(),
        entry_date: activeDate,
      });
      addAmount = '';
      addNote = '';
      activeDayTxs = await api.getDayTransactions(activeDate);
      await loadYear();
      await onDataChanged();
      toast.success(`Added entry for ${activeDate}.`);
    } catch (err) {
      drawerError = err instanceof Error ? err.message : String(err);
    } finally {
      drawerBusy = false;
    }
  }

  async function deleteTxFromDrawer(id: string) {
    if (!activeDate || drawerBusy) return;
    drawerBusy = true;
    try {
      await api.deleteTransaction(id);
      activeDayTxs = await api.getDayTransactions(activeDate);
      await loadYear();
      await onDataChanged();
      toast.info('Transaction deleted.');
    } catch {
      // toast already shown by api layer
    } finally {
      drawerBusy = false;
    }
  }

  function pmName(id: string): string {
    return paymentMethods.find((m) => m.id === id)?.name ?? 'Unknown';
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && activeDate) {
      activeDate = null;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="space-y-4">
  <div class="brutal-card p-4 sm:p-5 space-y-4">
    <!-- Header + Year Switcher -->
    <div class="flex flex-wrap items-center justify-between gap-3 border-b-2 border-black pb-3">
      <div class="flex items-center gap-2">
        <Calendar class="w-5 h-5 stroke-[2.5]" />
        <h2 class="font-black uppercase tracking-tight text-lg">Yearly Tracker</h2>
      </div>

      <div class="flex items-center gap-2">
        <button
          type="button"
          class="brutal-btn bg-white px-2.5 min-h-[44px]"
          onclick={() => (selectedYear -= 1)}
          aria-label="Previous year"
        >
          <ChevronLeft class="w-4 h-4" />
        </button>
        <span class="font-black text-lg tabular-nums px-2">{selectedYear}</span>
        <button
          type="button"
          class="brutal-btn bg-white px-2.5 min-h-[44px]"
          onclick={() => (selectedYear += 1)}
          aria-label="Next year"
        >
          <ChevronRight class="w-4 h-4" />
        </button>
      </div>
    </div>

    <!-- Yearly Summary Stats -->
    <div class="grid grid-cols-3 gap-2 sm:gap-3">
      <div class="border-2 border-black bg-[var(--accent-add)] p-2.5">
        <div class="text-[10px] sm:text-xs font-black uppercase">Total In</div>
        <div class="font-black text-sm sm:text-base tabular-nums">
          {formatMinorCompact(yearTotals.add, currencySymbol)}
        </div>
      </div>
      <div class="border-2 border-black bg-[var(--accent-sub)] p-2.5">
        <div class="text-[10px] sm:text-xs font-black uppercase">Total Out</div>
        <div class="font-black text-sm sm:text-base tabular-nums">
          {formatMinorCompact(yearTotals.sub, currencySymbol)}
        </div>
      </div>
      <div class="border-2 border-black bg-[var(--accent-highlight)] p-2.5">
        <div class="text-[10px] sm:text-xs font-black uppercase">Net Saved</div>
        <div class="font-black text-sm sm:text-base tabular-nums">
          {formatMinorCompact(yearTotals.net, currencySymbol)}
        </div>
      </div>
    </div>

    <!-- Legend -->
    <div class="flex flex-wrap items-center gap-2 text-[11px] font-black uppercase">
      <span>Outflow:</span>
      <span class="inline-block w-4 h-4 border-2 border-black bg-white"></span>
      <span>0</span>
      <span class="inline-block w-4 h-4 border-2 border-black bg-[#FFE4E6]"></span>
      <span>Low</span>
      <span class="inline-block w-4 h-4 border-2 border-black bg-[#FECDD3]"></span>
      <span>Med</span>
      <span class="inline-block w-4 h-4 border-2 border-black bg-[var(--accent-sub)]"></span>
      <span>High</span>
      <span class="inline-block w-4 h-4 border-2 border-black bg-[#FB7185]"></span>
      <span>Peak</span>
      <span class="inline-block w-4 h-4 border-2 border-black bg-[var(--accent-add)] ml-2"></span>
      <span>Inflow Only</span>
    </div>

    <!-- 12-Month Grid -->
    {#if loading}
      <div class="py-8 text-center font-black uppercase text-sm">Loading {selectedYear}...</div>
    {:else}
      <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
        {#each MONTHS as monthName, mIdx}
          {@const count = daysInMonth(selectedYear, mIdx)}
          {@const offset = mondayOffset(selectedYear, mIdx)}
          <div class="border-2 border-black bg-[var(--bg-canvas)] p-2.5">
            <div class="font-black text-xs uppercase mb-1.5">{monthName}</div>
            <div class="grid grid-cols-7 gap-1 mb-1">
              {#each WEEKDAYS as wd}
                <div class="text-[9px] font-black text-center opacity-60">{wd}</div>
              {/each}
            </div>
            <div class="grid grid-cols-7 gap-1">
              {#each Array(offset) as _}
                <div class="aspect-square"></div>
              {/each}
              {#each Array(count) as _, dIdx}
                {@const day = dIdx + 1}
                {@const dateKey = formatDateKey(selectedYear, mIdx, day)}
                {@const summary = summaryMap.get(dateKey)}
                <button
                  type="button"
                  title={`${dateKey}: ${summary ? `${summary.tx_count} tx` : 'No entries'}`}
                  class="aspect-square border border-black text-[10px] font-black tabular-nums flex items-center justify-center cursor-pointer hover:ring-2 hover:ring-black {cellColor(
                    summary
                  )}"
                  onclick={() => openDay(dateKey)}
                >
                  {day}
                </button>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  <!-- Day Detail Drawer / Modal -->
  {#if activeDate}
    <div
      class="fixed inset-0 bg-black/50 z-50 flex items-end sm:items-center justify-center p-2 sm:p-4"
      role="dialog"
      aria-modal="true"
      aria-label={`Entries for ${activeDate}`}
    >
      <div class="brutal-card w-full max-w-lg max-h-[85vh] overflow-y-auto p-4 sm:p-5 space-y-4 bg-[var(--accent-highlight)]">
        <div class="flex items-center justify-between border-b-2 border-black pb-2">
          <h3 class="font-black uppercase text-base tabular-nums">Entries for {activeDate}</h3>
          <button
            type="button"
            class="brutal-btn bg-white px-2.5 min-h-[44px]"
            onclick={() => (activeDate = null)}
            aria-label="Close day details"
          >
            <X class="w-4 h-4" />
          </button>
        </div>

        {#if loadingDay}
          <p class="text-sm font-bold">Loading...</p>
        {:else if activeDayTxs.length === 0}
          <p class="text-sm font-bold opacity-75">No transactions recorded on {activeDate}.</p>
        {:else}
          <div class="space-y-2">
            {#each activeDayTxs as tx (tx.id)}
              <div class="flex items-center justify-between gap-2 bg-white border-2 border-black p-2.5">
                <div class="min-w-0 flex-1">
                  <span
                    class="text-[11px] font-black uppercase px-1.5 py-0.5 border border-black {tx.tx_type === 'ADDITION'
                      ? 'bg-[var(--accent-add)]'
                      : 'bg-[var(--accent-sub)]'}"
                  >
                    {pmName(tx.payment_method_id)}
                  </span>
                  {#if tx.note}
                    <p class="text-sm font-bold mt-1 break-words">{tx.note}</p>
                  {/if}
                </div>
                <div class="flex items-center gap-2 shrink-0">
                  <span class="font-black tabular-nums">
                    {tx.tx_type === 'ADDITION' ? '+' : '-'}{formatMinorCurrency(
                      tx.amount_minor,
                      currencySymbol
                    )}
                  </span>
                  <button
                    type="button"
                    class="brutal-btn bg-white p-1.5 min-h-[44px] min-w-[44px] flex items-center justify-center"
                    onclick={() => deleteTxFromDrawer(tx.id)}
                    aria-label="Delete"
                    disabled={drawerBusy}
                  >
                    <Trash2 class="w-4 h-4" />
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}

        <!-- Add Entry for this day -->
        <form onsubmit={addTxInDrawer} class="border-2 border-black bg-white p-3 space-y-2.5" novalidate>
          <div class="text-xs font-black uppercase">Add Entry for {activeDate}</div>
          <div class="grid grid-cols-2 gap-2">
            <button
              type="button"
              class="brutal-btn py-1.5 text-xs flex items-center justify-center gap-1 {addType === 'ADDITION'
                ? 'bg-[var(--accent-add)]'
                : 'bg-white'}"
              onclick={() => (addType = 'ADDITION')}
            >
              <Plus class="w-3.5 h-3.5" /> Add
            </button>
            <button
              type="button"
              class="brutal-btn py-1.5 text-xs flex items-center justify-center gap-1 {addType === 'SUBTRACTION'
                ? 'bg-[var(--accent-sub)]'
                : 'bg-white'}"
              onclick={() => (addType = 'SUBTRACTION')}
            >
              <Minus class="w-3.5 h-3.5" /> Subtract
            </button>
          </div>
          <div class="grid grid-cols-1 sm:grid-cols-2 gap-2">
            <input
              type="text"
              inputmode="decimal"
              placeholder="Amount"
              bind:value={addAmount}
              class="brutal-input w-full text-sm tabular-nums"
            />
            <select bind:value={addPmId} class="brutal-input w-full text-sm">
              {#each activeMethods as pm}
                <option value={pm.id}>{pm.name}</option>
              {/each}
            </select>
          </div>
          <input
            type="text"
            placeholder="Note (optional)"
            bind:value={addNote}
            class="brutal-input w-full text-sm"
          />
          {#if drawerError}
            <div class="border-2 border-black bg-[var(--accent-sub)] p-2 text-xs font-bold">
              {drawerError}
            </div>
          {/if}
          <button
            type="submit"
            disabled={drawerBusy}
            class="brutal-btn w-full bg-[var(--accent-cyan)] text-xs"
          >
            {drawerBusy ? 'Saving...' : 'Save Entry'}
          </button>
        </form>
      </div>
    </div>
  {/if}
</div>
