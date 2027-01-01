export function runStartupRefreshOnce<T>(
  ref: { current: Promise<T> | null },
  operation: () => Promise<T>,
): Promise<T>;
