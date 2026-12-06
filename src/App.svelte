<script lang="ts">
  import { onMount } from 'svelte';
  import { PlusCircle, Repeat, Calendar, Settings } from 'lucide-svelte';
  import {
    api,
    type PaymentMethod,
    type PeriodicRule,
    type SavingsTarget,
    type TotalsSummary,
    type Transaction,
  } from './lib/api';
  import { formatMinorCurrency, getLocalDateString } from './lib/format';
  import QuickEntry from './lib/components/QuickEntry.svelte';
  import PeriodicRules from './lib/components/PeriodicRules.svelte';
  import SavingsCard from './lib/components/SavingsCard.svelte';
  import YearlyCalendar from './lib/components/YearlyCalendar.svelte';
  import SettingsBackup from './lib/components/SettingsBackup.svelte';
  import ToastBanner from './lib/components/ToastBanner.svelte';

  type Tab = 'home' | 'periodic' | 'calendar' | 'settings';

  let activeTab = $state<Tab>('home');
  let currencySymbol = $state('₹');
  let paymentMethods = $state<PaymentMethod[]>([]);
  let todayTransactions = $state<Transaction[]>([]);
  let periodicRules = $state<PeriodicRule[]>([]);
  let savingsTarget = $state<SavingsTarget | null>(null);
  let totals = $state<TotalsSummary>({
    total_add_minor: 0,
    total_sub_minor: 0,
    net_balance_minor: 0,
  });
  let refreshVersion = $state(0);
  let initError = $state('');

  async function refreshAll() {
    const today = getLocalDateString();
    const [settings, pms, dayTxs, rules, sav, sum] = await Promise.all([
      api.getSettings(),
      api.getPaymentMethods(),
      api.getDayTransactions(today),
      api.getPeriodicRules(),
      api.getSavingsTarget(),
      api.getTotalsSummary(),
    ]);

    const cur = settings.find((s) => s.key === 'currency_symbol');
    if (cur) currencySymbol = cur.value;
    paymentMethods = pms;
    todayTransactions = dayTxs;
    periodicRules = rules;
    savingsTarget = sav;
    totals = sum;
    refreshVersion += 1;
  }

  async function initializeApp() {
    initError = '';
    try {
      const today = getLocalDateString();
      await api.syncPeriodicRules(today);
      await refreshAll();
    } catch (err) {
      initError = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(() => {
    initializeApp();
  });

  const NAV_ITEMS: { id: Tab; label: string }[] = [
    { id: 'home', label: 'Quick' },
    { id: 'periodic', label: 'Periodic' },
    { id: 'calendar', label: 'Year' },
    { id: 'settings', label: 'Backup' },
  ];
</script>

<ToastBanner />

<div class="min-h-screen flex flex-col md:flex-row bg-[var(--bg-canvas)] text-black safe-top overflow-x-hidden">
  <!-- Desktop Sidebar -->
  <aside class="hidden md:flex md:w-60 md:flex-col md:border-r-3 md:border-black bg-white p-4 shrink-0">
    <div class="border-b-3 border-black pb-3 mb-4">
      <h1 class="font-black text-2xl uppercase tracking-tight">JOURN-EX</h1>
      <p class="text-xs font-bold uppercase opacity-70">Offline Expense Ledger</p>
    </div>

    <nav class="space-y-2.5 flex-1">
      {#each NAV_ITEMS as item}
        <button
          type="button"
          class="brutal-btn w-full flex items-center gap-3 px-4 py-3 text-sm {activeTab === item.id
            ? 'bg-[var(--accent-highlight)]'
            : 'bg-white'}"
          onclick={() => (activeTab = item.id)}
        >
          {#if item.id === 'home'}
            <PlusCircle class="w-4 h-4 stroke-[2.5]" />
          {:else if item.id === 'periodic'}
            <Repeat class="w-4 h-4 stroke-[2.5]" />
          {:else if item.id === 'calendar'}
            <Calendar class="w-4 h-4 stroke-[2.5]" />
          {:else}
            <Settings class="w-4 h-4 stroke-[2.5]" />
          {/if}
          <span>{item.label}</span>
        </button>
      {/each}
    </nav>

    <div class="border-2 border-black bg-[var(--bg-canvas)] p-3 mt-4">
      <div class="text-[10px] font-black uppercase opacity-70">Net Balance</div>
      <div class="font-black text-lg tabular-nums">
        {formatMinorCurrency(totals.net_balance_minor, currencySymbol)}
      </div>
    </div>
  </aside>

  <!-- Mobile Top Bar -->
  <header class="md:hidden flex items-center justify-between border-b-3 border-black bg-white px-4 py-3">
    <h1 class="font-black text-xl uppercase tracking-tight">JOURN-EX</h1>
    <div class="border-2 border-black bg-[var(--accent-highlight)] px-2.5 py-1 font-black text-sm tabular-nums">
      {formatMinorCurrency(totals.net_balance_minor, currencySymbol)}
    </div>
  </header>

  <!-- Main Content -->
  <main class="flex-1 p-4 sm:p-6 pb-24 md:pb-8 max-w-4xl w-full mx-auto space-y-6">
    {#if initError}
      <div class="brutal-card bg-[var(--accent-sub)] p-4 flex items-center justify-between gap-3">
        <span class="text-xs sm:text-sm font-black">Initialization error: {initError}</span>
        <button type="button" class="brutal-btn bg-white px-3 text-xs" onclick={initializeApp}>
          Retry
        </button>
      </div>
    {/if}

    {#if activeTab === 'home'}
      <SavingsCard
        {currencySymbol}
        {totals}
        target={savingsTarget}
        onDataChanged={refreshAll}
      />
      <QuickEntry
        {currencySymbol}
        {paymentMethods}
        {todayTransactions}
        onDataChanged={refreshAll}
      />
    {:else if activeTab === 'periodic'}
      <PeriodicRules
        {currencySymbol}
        {paymentMethods}
        rules={periodicRules}
        onDataChanged={refreshAll}
      />
    {:else if activeTab === 'calendar'}
      <YearlyCalendar
        {currencySymbol}
        {paymentMethods}
        {refreshVersion}
        onDataChanged={refreshAll}
      />
    {:else}
      <SettingsBackup
        {currencySymbol}
        {paymentMethods}
        onDataChanged={refreshAll}
      />
    {/if}
  </main>

  <!-- Mobile Bottom Navigation -->
  <nav
    class="md:hidden fixed bottom-0 left-0 right-0 bg-white border-t-3 border-black grid grid-cols-4 gap-1.5 p-2 safe-bottom z-40"
  >
    {#each NAV_ITEMS as item}
      <button
        type="button"
        class="brutal-btn flex flex-col items-center justify-center py-1.5 text-[11px] {activeTab === item.id
          ? 'bg-[var(--accent-highlight)]'
          : 'bg-white'}"
        onclick={() => (activeTab = item.id)}
      >
        {#if item.id === 'home'}
          <PlusCircle class="w-4 h-4 stroke-[2.5]" />
        {:else if item.id === 'periodic'}
          <Repeat class="w-4 h-4 stroke-[2.5]" />
        {:else if item.id === 'calendar'}
          <Calendar class="w-4 h-4 stroke-[2.5]" />
        {:else}
          <Settings class="w-4 h-4 stroke-[2.5]" />
        {/if}
        <span class="mt-0.5">{item.label}</span>
      </button>
    {/each}
  </nav>
</div>
