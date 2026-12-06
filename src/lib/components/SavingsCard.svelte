<script lang="ts">
  import { Target, CheckCircle2, Edit3 } from 'lucide-svelte';
  import { api, type SavingsTarget, type TotalsSummary } from '../api';
  import {
    formatMinorCurrency,
    getLocalDateString,
    isMonthlyCheckDayDue,
    parseAmountToMinor,
  } from '../format';
  import { toast } from '../toast.svelte';

  interface Props {
    currencySymbol: string;
    totals: TotalsSummary;
    target: SavingsTarget | null;
    onDataChanged: () => Promise<void>;
  }

  let { currencySymbol, totals, target, onDataChanged }: Props = $props();

  let editing = $state(false);
  let nameInput = $state('Emergency Fund');
  let amountInput = $state('50000');
  let checkInterval = $state<'DAILY' | 'WEEKLY' | 'MONTHLY' | 'CUSTOM_DATE'>('MONTHLY');
  let checkDayInput = $state('1');
  let customDate = $state(getLocalDateString());
  let busy = $state(false);
  let errorMsg = $state('');

  function openEditor() {
    errorMsg = '';
    if (target) {
      nameInput = target.name;
      amountInput = (target.target_amount_minor / 100).toString();
      checkInterval = target.check_interval;
      checkDayInput = String(target.check_day ?? 1);
      customDate = target.custom_check_date ?? getLocalDateString();
    }
    editing = true;
  }

  let progressPct = $derived.by(() => {
    if (!target || target.target_amount_minor <= 0) return 0;
    if (totals.net_balance_minor <= 0) return 0;
    const raw = (totals.net_balance_minor / target.target_amount_minor) * 100;
    if (!Number.isFinite(raw)) return 0;
    return Math.max(0, Math.min(100, Math.round(raw)));
  });

  let filledBlocks = $derived(Math.round((progressPct / 100) * 12));

  let isCheckDueToday = $derived.by(() => {
    if (!target || !target.is_active) return false;
    const todayStr = getLocalDateString();
    if (target.last_checked_date === todayStr) return false;

    const now = new Date();
    if (target.check_interval === 'DAILY') return true;
    if (target.check_interval === 'WEEKLY') {
      const jsDay = now.getDay(); // 0=Sun..6=Sat
      const isoDay = jsDay === 0 ? 7 : jsDay; // 1=Mon..7=Sun
      return isoDay === (target.check_day ?? 1);
    }
    if (target.check_interval === 'MONTHLY') {
      return isMonthlyCheckDayDue(now, target.check_day ?? 1);
    }
    if (target.check_interval === 'CUSTOM_DATE') {
      return target.custom_check_date === todayStr;
    }
    return false;
  });

  let scheduleLabel = $derived.by(() => {
    if (!target) return '';
    if (target.check_interval === 'DAILY') return 'CHECK: DAILY';
    if (target.check_interval === 'WEEKLY') {
      const days = ['MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT', 'SUN'];
      const d = days[(target.check_day ?? 1) - 1] ?? 'MON';
      return `CHECK: EVERY ${d}`;
    }
    if (target.check_interval === 'MONTHLY') {
      return `CHECK: DAY ${target.check_day ?? 1} OF MONTH`;
    }
    return `CHECK: ${target.custom_check_date ?? 'CUSTOM'}`;
  });

  async function handleSave(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    errorMsg = '';

    const minor = parseAmountToMinor(amountInput);
    if (!minor) {
      errorMsg = 'Enter a valid target amount greater than 0.';
      toast.error(errorMsg);
      return;
    }

    let checkDay: number | null = null;
    if (checkInterval === 'WEEKLY' || checkInterval === 'MONTHLY') {
      const parsedDay = Number(String(checkDayInput).trim());
      const maxDay = checkInterval === 'WEEKLY' ? 7 : 31;
      if (!Number.isInteger(parsedDay) || parsedDay < 1 || parsedDay > maxDay) {
        errorMsg = `Check day must be an integer between 1 and ${maxDay}.`;
        toast.error(errorMsg);
        return;
      }
      checkDay = parsedDay;
    }

    if (checkInterval === 'CUSTOM_DATE' && !customDate) {
      errorMsg = 'Select a custom check date.';
      toast.error(errorMsg);
      return;
    }

    busy = true;
    try {
      await api.upsertSavingsTarget({
        id: target?.id ?? null,
        name: nameInput.trim() || 'Savings Goal',
        target_amount_minor: minor,
        check_interval: checkInterval,
        check_day: checkDay,
        custom_check_date: checkInterval === 'CUSTOM_DATE' ? customDate : null,
        is_active: true,
      });
      editing = false;
      toast.success('Savings target saved.');
      await onDataChanged();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleMarkChecked() {
    if (!target || busy) return;
    busy = true;
    try {
      await api.markSavingsChecked(target.id, getLocalDateString());
      toast.success('Savings target marked checked.');
      await onDataChanged();
    } catch {
      // toast already shown by api layer
    } finally {
      busy = false;
    }
  }
</script>

<div class="brutal-card p-4 sm:p-5 space-y-4">
  <div class="flex items-start justify-between gap-3">
    <div class="min-w-0">
      <div class="flex items-center gap-2">
        <Target class="w-5 h-5 stroke-[2.5] shrink-0" />
        <h2 class="font-black uppercase tracking-tight text-base sm:text-lg truncate">
          {target ? target.name : 'Savings Target'}
        </h2>
      </div>
      <div class="text-xs font-bold uppercase opacity-75 mt-0.5">
        {target ? scheduleLabel : 'No target configured yet'}
      </div>
    </div>

    <button
      type="button"
      class="brutal-btn bg-white px-3 py-1.5 text-xs flex items-center gap-1.5 min-h-[44px] shrink-0"
      onclick={openEditor}
    >
      <Edit3 class="w-3.5 h-3.5" />
      <span>{target ? 'Edit' : 'Set Target'}</span>
    </button>
  </div>

  <!-- Net Balance vs Target -->
  <div class="grid grid-cols-2 sm:grid-cols-3 gap-3 border-2 border-black bg-[var(--bg-canvas)] p-3">
    <div>
      <div class="text-[11px] font-black uppercase opacity-70">Net Balance</div>
      <div class="text-lg sm:text-xl font-black tabular-nums">
        {formatMinorCurrency(totals.net_balance_minor, currencySymbol)}
      </div>
    </div>
    <div>
      <div class="text-[11px] font-black uppercase opacity-70">Target</div>
      <div class="text-lg sm:text-xl font-black tabular-nums">
        {target ? formatMinorCurrency(target.target_amount_minor, currencySymbol) : '—'}
      </div>
    </div>
    <div class="col-span-2 sm:col-span-1">
      <div class="text-[11px] font-black uppercase opacity-70">Progress</div>
      <div class="text-lg sm:text-xl font-black tabular-nums">{progressPct}%</div>
    </div>
  </div>

  <!-- Chunky segmented progress bar -->
  {#if target}
    <div class="grid grid-cols-12 gap-1">
      {#each Array(12) as _, i}
        <div
          class="h-4 border-2 border-black {i < filledBlocks
            ? 'bg-[var(--accent-cyan)]'
            : 'bg-white'}"
        ></div>
      {/each}
    </div>
  {/if}

  {#if isCheckDueToday && target}
    <div class="border-2 border-black bg-[var(--accent-highlight)] p-3 flex items-center justify-between gap-3">
      <div class="font-black text-xs sm:text-sm uppercase">CHECK DUE TODAY</div>
      <button
        type="button"
        disabled={busy}
        class="brutal-btn bg-[var(--accent-add)] px-3 py-1.5 text-xs flex items-center gap-1.5 min-h-[44px]"
        onclick={handleMarkChecked}
      >
        <CheckCircle2 class="w-4 h-4" />
        <span>MARK CHECKED</span>
      </button>
    </div>
  {/if}

  {#if editing}
    <form onsubmit={handleSave} class="border-2 border-black bg-[var(--bg-canvas)] p-3 space-y-3" novalidate>
      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div>
          <label for="sav-name" class="block text-xs font-black uppercase mb-1">Target Name</label>
          <input id="sav-name" type="text" bind:value={nameInput} class="brutal-input w-full" required />
        </div>
        <div>
          <label for="sav-amt" class="block text-xs font-black uppercase mb-1">
            Target Amount ({currencySymbol})
          </label>
          <input
            id="sav-amt"
            type="text"
            inputmode="decimal"
            bind:value={amountInput}
            class="brutal-input w-full tabular-nums"
          />
        </div>
      </div>

      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
        <div>
          <label for="sav-int" class="block text-xs font-black uppercase mb-1">Check Interval</label>
          <select id="sav-int" bind:value={checkInterval} class="brutal-input w-full">
            <option value="DAILY">DAILY</option>
            <option value="WEEKLY">WEEKLY</option>
            <option value="MONTHLY">MONTHLY</option>
            <option value="CUSTOM_DATE">CUSTOM DATE</option>
          </select>
        </div>

        {#if checkInterval === 'WEEKLY'}
          <div>
            <label for="sav-wday" class="block text-xs font-black uppercase mb-1">Weekday (1=Mon..7=Sun)</label>
            <input
              id="sav-wday"
              type="text"
              inputmode="numeric"
              bind:value={checkDayInput}
              class="brutal-input w-full tabular-nums"
            />
          </div>
        {:else if checkInterval === 'MONTHLY'}
          <div>
            <label for="sav-mday" class="block text-xs font-black uppercase mb-1">Day of Month (1-31)</label>
            <input
              id="sav-mday"
              type="text"
              inputmode="numeric"
              bind:value={checkDayInput}
              class="brutal-input w-full tabular-nums"
            />
          </div>
        {:else if checkInterval === 'CUSTOM_DATE'}
          <div>
            <label for="sav-cdate" class="block text-xs font-black uppercase mb-1">Custom Date</label>
            <input id="sav-cdate" type="date" bind:value={customDate} class="brutal-input w-full" />
          </div>
        {/if}
      </div>

      {#if errorMsg}
        <div class="border-2 border-black bg-[var(--accent-sub)] p-2 text-xs font-bold">
          {errorMsg}
        </div>
      {/if}

      <div class="flex gap-2 justify-end">
        <button type="button" class="brutal-btn bg-white px-4 text-xs" onclick={() => (editing = false)}>
          Cancel
        </button>
        <button type="submit" disabled={busy} class="brutal-btn bg-[var(--accent-add)] px-4 text-xs">
          Save Target
        </button>
      </div>
    </form>
  {/if}
</div>
