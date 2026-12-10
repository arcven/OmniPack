export const bytes = (value: number) => {
  if (value < 1024) return value.toLocaleString('en') + ' B'
  const step = value < 1024 ** 2 ? 1 : 2
  return (value / 1024 ** step).toLocaleString('en', { maximumFractionDigits: 1 }) + [' B', ' KiB', ' MiB'][step]
}
export const integer = (value: number) => value.toLocaleString('en', { maximumFractionDigits: 2 })
