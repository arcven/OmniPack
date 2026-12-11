export const bytes = (value: number) => {
  if (value < 1024) return value.toLocaleString('en') + ' B'
  const units = [' B',' KiB',' MiB',' GiB',' TiB',' PiB']
  const step = Math.min(units.length-1, Math.floor(Math.log2(value)/10))
  return (value / 1024 ** step).toLocaleString('en', { maximumFractionDigits: 1 }) + units[step]
}
export const integer = (value: number) => value.toLocaleString('en', { maximumFractionDigits: 2 })
