export function runStartupRefreshOnce(ref, operation) {
  if (!ref.current) ref.current = Promise.resolve().then(operation);
  return ref.current;
}
