export function getLocalDateString(date: Date = new Date()): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  return `${year}-${month}-${day}`;
}

export function daysInMonthLocal(year: number, monthIndexZeroBased: number): number {
  return new Date(year, monthIndexZeroBased + 1, 0).getDate();
}

export function isMonthlyCheckDayDue(date: Date, checkDay: number): boolean {
  const clampedReq = Math.max(1, Math.min(31, Math.floor(checkDay || 1)));
  const maxDay = daysInMonthLocal(date.getFullYear(), date.getMonth());
  const effectiveDay = Math.min(clampedReq, maxDay);
  return date.getDate() === effectiveDay;
}

export function parseAmountToMinor(input: string | number | null | undefined): number | null {
  if (input === null || input === undefined) return null;
  const raw = typeof input === 'number' ? String(input) : input;
  const cleaned = raw.replace(/,/g, '').trim();
  if (!cleaned) return null;
  if (!/^(?:\d+(?:\.\d{1,2})?|\.\d{1,2})$/.test(cleaned)) {
    return null;
  }
  const num = Number(cleaned);
  if (!Number.isFinite(num) || num <= 0) return null;
  const minor = Math.round(num * 100);
  if (!Number.isSafeInteger(minor) || minor <= 0) return null;
  return minor;
}

export function formatMinorCurrency(minor: number, symbol: string = '₹'): string {
  const sign = minor < 0 ? '-' : '';
  const abs = Math.abs(minor);
  const major = (abs / 100).toLocaleString('en-IN', {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
  return `${sign}${symbol}${major}`;
}

export function formatMinorCompact(minor: number, symbol: string = '₹'): string {
  const sign = minor < 0 ? '-' : '';
  const abs = Math.abs(minor) / 100;
  if (abs >= 100000) {
    return `${sign}${symbol}${(abs / 100000).toFixed(1)}L`;
  }
  if (abs >= 1000) {
    return `${sign}${symbol}${(abs / 1000).toFixed(1)}k`;
  }
  return `${sign}${symbol}${abs.toFixed(0)}`;
}
