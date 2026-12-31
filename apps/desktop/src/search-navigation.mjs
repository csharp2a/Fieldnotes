export function nextSearchFocusIndex(key, currentIndex, resultCount) {
  if (resultCount <= 0) return -1;
  if (key === "ArrowDown") return Math.min(currentIndex + 1, resultCount - 1);
  if (key === "ArrowUp") return currentIndex < 0 ? resultCount - 1 : Math.max(currentIndex - 1, -1);
  if (key === "Home") return 0;
  if (key === "End") return resultCount - 1;
  return currentIndex;
}
