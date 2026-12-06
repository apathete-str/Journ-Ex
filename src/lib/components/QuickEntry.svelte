<script lang="ts">
  import { Plus, Minus, Repeat, Trash2, Settings2 } from 'lucide-svelte';
  import { api, type PaymentMethod, type Transaction } from '../api';
  import { formatMinorCurrency, getLocalDateString, parseAmountToMinor } from '../format';
  import { toast } from '../toast.svelte';
  import PaymentMethodManager from './PaymentMethodManager.svelte';

  interface Props {
    currencySymbol: string;
    paymentMethods: PaymentMethod[];
    todayTransactions: Transaction[];
    onDataChanged: () => Promise<void>;
  }

  let { currencySymbol, paymentMethods, todayTransactions, onDataChanged }: Props = $props();

  let txType = $state<'ADDITION' | 'SUBTRACTION'>('SUBTRACTION');
  let entryMode = $state<'JUST_TODAY' | 'PERIODIC_DAILY'>('JUST_TODAY');
  let amountInput = $state('');
  let selectedPmId = $state('');
  let noteInput = $state('');
  let entryDate = $state(getLocalDateString());

  // Periodic fields
  let startDate = $state(getLocalDateString());
  let endDate = $state('');
  let isOngoing = $state(true);
  let timesPerDayInput = $state('1');

  // Payment method modal/inline
  let showNewPm = $state(false);
  let newPmName = $state('');
  let showPmManager = $state(false);

  let busy = $state(false);
  let errorMsg = $state('');

  let activeMethods = $derived(paymentMethods.filter((m) => !m.is_archived));

  $effect(() => {
    if (activeMethods.length === 0) {
      selectedPmId = '';
    } else if (!selectedPmId || !activeMethods.some((m) => m.id === selectedPmId)) {
      selectedPmId = activeMethods[0].id;
    }
  });

  function pmName(id: string): string {
    return paymentMethods.find((m) => m.id === id)?.name ?? 'Unknown';
  }

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    errorMsg = '';

    try {
      const minor = parseAmountToMinor(amountInput);
      if (!minor) {
        errorMsg = 'Enter a valid amount greater than 0 (up to 2 decimals).';
        toast.error(errorMsg);
        return;
      }

      const effectivePmId =
        selectedPmId && activeMethods.some((m) => m.id === selectedPmId)
          ? selectedPmId
          : activeMethods[0]?.id ?? '';

      if (!effectivePmId) {
        errorMsg = 'Select or create an active payment method first.';
        toast.error(errorMsg);
        return;
      }
      selectedPmId = effectivePmId;

      const today = getLocalDateString();

      if (entryMode === 'PERIODIC_DAILY') {
        const parsedTimes = Number(String(timesPerDayInput).trim());
        if (!Number.isInteger(parsedTimes) || parsedTimes < 1) {
          errorMsg = 'Times per day must be a whole number of at least 1.';
          toast.error(errorMsg);
          return;
        }
        const effectiveStart = startDate || today;
        if (!isOngoing) {
          if (!endDate) {
            errorMsg = 'Pick an end date or toggle "Ongoing".';
            toast.error(errorMsg);
            return;
          }
          if (endDate < effectiveStart) {
            errorMsg = 'End date cannot be earlier than start date.';
            toast.error(errorMsg);
            return;
          }
        }

        busy = true;
        await api.createPeriodicRule(
          {
            amount_minor: minor,
            tx_type: txType,
            times_per_day: parsedTimes,
            start_date: effectiveStart,
            end_date: isOngoing ? null : endDate,
            payment_method_id: effectivePmId,
            note: noteInput.trim(),
          },
          today
        );
        toast.success('Periodic rule created and synced.');
      } else {
        busy = true;
        await api.addTransaction({
          amount_minor: minor,
          tx_type: txType,
          payment_method_id: effectivePmId,
          note: noteInput.trim(),
          entry_date: entryDate || today,
        });
        toast.success(
          `${txType === 'ADDITION' ? 'Added' : 'Logged'} ${formatMinorCurrency(minor, currencySymbol)}.`
        );
      }

      amountInput = '';
      noteInput = '';
      await onDataChanged();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleAddPm() {
    errorMsg = '';
    const trimmed = newPmName.trim();
    if (!trimmed) {
      errorMsg = 'Payment method name cannot be empty.';
      return;
    }
    busy = true;
    try {
      const created = await api.createPaymentMethod(trimmed);
      newPmName = '';
      showNewPm = false;
      selectedPmId = created.id;
      toast.success(`Payment mode "${created.name}" selected.`);
      await onDataChanged();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleDeleteTx(id: string) {
    if (busy) return;
    busy = true;
    errorMsg = '';
    try {
      await api.deleteTransaction(id);
      toast.info('Transaction deleted.');
      await onDataChanged();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="space-y-6">
  <form onsubmit={handleSubmit} class="brutal-card p-4 sm:p-6 space-y-5" novalidate>
    <!-- + ADDITION vs - SUBTRACTION -->
    <div class="grid grid-cols-2 gap-3">
      <button
        type="button"
        class="brutal-btn flex items-center justify-center gap-2 py-3 text-base sm:text-lg {txType === 'ADDITION'
          ? 'bg-[var(--accent-add)]'
          : 'bg-white'}"
        onclick={() => (txType = 'ADDITION')}
      >
        <Plus class="w-5 h-5 stroke-[3]" />
        <span>ADDITION</span>
      </button>
      <button
        type="button"
        class="brutal-btn flex items-center justify-center gap-2 py-3 text-base sm:text-lg {txType === 'SUBTRACTION'
          ? 'bg-[var(--accent-sub)]'
          : 'bg-white'}"
        onclick={() => (txType = 'SUBTRACTION')}
      >
        <Minus class="w-5 h-5 stroke-[3]" />
        <span>SUBTRACTION</span>
      </button>
    </div>

    <!-- JUST TODAY vs PERIODIC DAILY -->
    <div class="grid grid-cols-2 gap-3">
      <button
        type="button"
        class="brutal-btn py-2 px-3 text-xs sm:text-sm {entryMode === 'JUST_TODAY'
          ? 'bg-[var(--accent-highlight)]'
          : 'bg-white'}"
        onclick={() => (entryMode = 'JUST_TODAY')}
      >
        JUST TODAY
      </button>
      <button
        type="button"
        class="brutal-btn py-2 px-3 text-xs sm:text-sm flex items-center justify-center gap-1.5 {entryMode === 'PERIODIC_DAILY'
          ? 'bg-[var(--accent-cyan)]'
          : 'bg-white'}"
        onclick={() => (entryMode = 'PERIODIC_DAILY')}
      >
        <Repeat class="w-4 h-4 stroke-[2.5]" />
        <span>PERIODIC DAILY</span>
      </button>
    </div>

    <!-- Amount -->
    <div>
      <label for="quick-amount" class="block text-xs font-black uppercase tracking-wider mb-1.5">
        Amount ({currencySymbol})
      </label>
      <div class="flex items-stretch">
        <span
          class="border-2 border-r-0 border-black bg-[var(--bg-canvas)] px-4 flex items-center font-black text-xl"
        >
          {currencySymbol}
        </span>
        <input
          id="quick-amount"
          type="text"
          inputmode="decimal"
          autocomplete="off"
          placeholder="0.00"
          bind:value={amountInput}
          class="brutal-input w-full text-2xl font-black tabular-nums"
        />
      </div>
    </div>

    <!-- Mode-specific date / frequency controls -->
    {#if entryMode === 'JUST_TODAY'}
      <div>
        <label for="entry-date" class="block text-xs font-black uppercase tracking-wider mb-1.5">
          Local Date
        </label>
        <input id="entry-date" type="date" bind:value={entryDate} class="brutal-input w-full" />
      </div>
    {:else}
      <div class="border-2 border-black bg-[var(--bg-canvas)] p-3 space-y-3">
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div>
            <label for="p-start" class="block text-xs font-black uppercase mb-1">Start Date</label>
            <input id="p-start" type="date" bind:value={startDate} class="brutal-input w-full" />
          </div>
          <div>
            <div class="flex items-center justify-between mb-1">
              <label for="p-end" class="text-xs font-black uppercase">End Date</label>
              <label class="flex items-center gap-1.5 text-xs font-bold cursor-pointer">
                <input type="checkbox" bind:checked={isOngoing} class="w-4 h-4 accent-black" />
                Ongoing
              </label>
            </div>
            <input
              id="p-end"
              type="date"
              bind:value={endDate}
              disabled={isOngoing}
              class="brutal-input w-full disabled:opacity-40"
            />
          </div>
        </div>

        <div>
          <span class="block text-xs font-black uppercase mb-1.5">Times Per Day</span>
          <div class="flex flex-wrap gap-2">
            {#each [1, 2, 3] as n}
              <button
                type="button"
                class="brutal-btn px-4 py-2 text-sm {timesPerDayInput === String(n)
                  ? 'bg-[var(--accent-highlight)]'
                  : 'bg-white'}"
                onclick={() => (timesPerDayInput = String(n))}
              >
                {n}x
              </button>
            {/each}
            <input
              type="text"
              inputmode="numeric"
              bind:value={timesPerDayInput}
              class="brutal-input w-24 text-center tabular-nums"
              aria-label="Custom times per day"
            />
          </div>
        </div>
      </div>
    {/if}

    <!-- Payment Method Selector -->
    <div>
      <div class="flex items-center justify-between mb-1.5">
        <span class="text-xs font-black uppercase tracking-wider">Payment Method</span>
        <button
          type="button"
          class="text-xs font-black uppercase underline flex items-center gap-1 cursor-pointer min-h-[32px]"
          onclick={() => (showPmManager = !showPmManager)}
        >
          <Settings2 class="w-3.5 h-3.5" />
          {showPmManager ? 'Close Manager' : 'Manage / Delete'}
        </button>
      </div>

      <div class="flex flex-wrap gap-2">
        {#each activeMethods as pm (pm.id)}
          <button
            type="button"
            class="brutal-btn px-3.5 py-2 text-xs sm:text-sm {selectedPmId === pm.id
              ? 'bg-[var(--accent-highlight)]'
              : 'bg-white'}"
            onclick={() => (selectedPmId = pm.id)}
          >
            {pm.name}
          </button>
        {/each}
        <button
          type="button"
          class="brutal-btn px-3.5 py-2 text-xs sm:text-sm bg-[var(--bg-canvas)]"
          onclick={() => (showNewPm = !showNewPm)}
        >
          + NEW
        </button>
      </div>

      {#if showNewPm}
        <div class="mt-2.5 flex gap-2">
          <input
            type="text"
            placeholder="e.g. Credit Card, Bank"
            bind:value={newPmName}
            class="brutal-input flex-1 text-sm"
          />
          <button
            type="button"
            class="brutal-btn bg-[var(--accent-add)] px-4 text-xs"
            onclick={handleAddPm}
            disabled={busy}
          >
            Add
          </button>
        </div>
      {/if}

      {#if showPmManager}
        <div class="mt-3">
          <PaymentMethodManager
            {paymentMethods}
            {onDataChanged}
            onDeletedId={(deletedId) => {
              if (selectedPmId === deletedId) {
                selectedPmId = activeMethods.find((m) => m.id !== deletedId)?.id ?? '';
              }
            }}
          />
        </div>
      {/if}
    </div>

    <!-- Note -->
    <div>
      <label for="quick-note" class="block text-xs font-black uppercase tracking-wider mb-1.5">
        Note (Optional)
      </label>
      <input
        id="quick-note"
        type="text"
        placeholder="What was this for?"
        bind:value={noteInput}
        class="brutal-input w-full"
      />
    </div>

    {#if errorMsg}
      <div class="border-2 border-black bg-[var(--accent-sub)] p-2.5 text-sm font-bold">
        {errorMsg}
      </div>
    {/if}

    <button
      type="submit"
      disabled={busy}
      class="brutal-btn w-full py-3.5 text-base font-black {txType === 'ADDITION'
        ? 'bg-[var(--accent-add)]'
        : 'bg-[var(--accent-sub)]'}"
    >
      {#if busy}
        SAVING...
      {:else if entryMode === 'PERIODIC_DAILY'}
        CREATE PERIODIC RULE
      {:else if txType === 'ADDITION'}
        LOG + ADDITION
      {:else}
        LOG - SUBTRACTION
      {/if}
    </button>
  </form>

  <!-- Today's Feed -->
  <div class="brutal-card p-4 sm:p-5 space-y-3">
    <div class="flex items-center justify-between border-b-2 border-black pb-2">
      <h2 class="font-black uppercase tracking-tight text-base">Today's Entries</h2>
      <span class="text-xs font-black bg-[var(--accent-highlight)] border-2 border-black px-2 py-0.5 tabular-nums">
        {todayTransactions.length} ITEMS
      </span>
    </div>

    {#if todayTransactions.length === 0}
      <p class="text-sm font-bold opacity-60 py-4 text-center">
        No transactions logged for today yet.
      </p>
    {:else}
      <div class="space-y-2.5">
        {#each todayTransactions as tx (tx.id)}
          <div class="flex items-center justify-between gap-3 border-2 border-black p-3 bg-[var(--bg-canvas)]">
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-2 flex-wrap">
                <span
                  class="text-xs font-black uppercase px-2 py-0.5 border-2 border-black {tx.tx_type === 'ADDITION'
                    ? 'bg-[var(--accent-add)]'
                    : 'bg-[var(--accent-sub)]'}"
                >
                  {pmName(tx.payment_method_id)}
                </span>
                {#if tx.rule_id}
                  <span class="text-[11px] font-black uppercase px-1.5 py-0.5 border-2 border-black bg-[var(--accent-cyan)]">
                    AUTO
                  </span>
                {/if}
              </div>
              {#if tx.note}
                <p class="text-sm font-bold mt-1 break-words">{tx.note}</p>
              {/if}
            </div>

            <div class="flex items-center gap-2 shrink-0">
              <span class="font-black text-base sm:text-lg tabular-nums">
                {tx.tx_type === 'ADDITION' ? '+' : '-'}{formatMinorCurrency(
                  tx.amount_minor,
                  currencySymbol
                )}
              </span>
              <button
                type="button"
                class="brutal-btn bg-white p-2 min-h-[44px] min-w-[44px] flex items-center justify-center"
                aria-label="Delete transaction"
                onclick={() => handleDeleteTx(tx.id)}
                disabled={busy}
              >
                <Trash2 class="w-4 h-4" />
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
