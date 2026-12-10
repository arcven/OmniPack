export function economics(capacity, dataset, percent, unitCost, processingCost) {
  if (![capacity, dataset, percent, unitCost, processingCost].every(Number.isFinite) ||
      capacity <= 0 || dataset < 0 || percent < 0 || percent >= 100 || unitCost < 0 || processingCost < 0) return null
  const fraction = 1 - percent / 100
  const stored = dataset * fraction
  const saved = dataset - stored
  const result = { stored, saved, logicalCapacity: capacity / fraction,
    remaining: capacity - stored, gross: saved * unitCost, net: saved * unitCost - processingCost }
  return Object.values(result).every(Number.isFinite) ? result : null
}
