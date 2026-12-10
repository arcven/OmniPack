import { useState } from 'react'
import { economics } from './economics.mjs'
import { integer } from './format'

const fields = [
  { label: 'Drive capacity', unit: 'GB', initial: '1000', min: 0.01 },
  { label: 'Logical dataset', unit: 'GB', initial: '800', min: 0 },
  { label: 'Assumed reduction', unit: '%', initial: '25', min: 0, max: 99.99 },
  { label: 'Avoidable storage cost', unit: '$ / GB', initial: '0.08', min: 0 },
  { label: 'Compute & verification cost', unit: '$', initial: '0', min: 0 }
]
export function Calculator() {
  const [values, setValues] = useState(fields.map(f => f.initial))
  const numbers = values.map(v => v.trim() === '' ? NaN : Number(v))
  const output = economics(numbers[0], numbers[1], numbers[2], numbers[3], numbers[4])
  return <section className="section" id="calculator" aria-labelledby="calc-title"><div className="section-heading"><div><span className="eyebrow">Storage economics</span><h2 id="calc-title">Model your capacity</h2></div><span className="unit">Scenario calculator</span></div>
    <p className="intro">Estimate capacity and costs if your dataset achieves the reduction you enter. Keeping both copies requires space for both.</p>
    <div className="calc-grid"><div className="fields">{fields.map((field, i) =>
      <label key={field.label}>{field.label}<span className="input-wrap"><input type="number" min={field.min} max={field.max} step="any" value={values[i]} onChange={e => setValues(old => old.map((v, n) => n === i ? e.target.value : v))}/><span>{field.unit}</span></span></label>)}</div>
      <div className="projection" aria-live="polite">{output ? <><span className="eyebrow">Projected storage difference</span><p className="metric">{integer(output.saved)} <small>GB</small></p>
        <dl className="readout"><div><dt>Stored dataset</dt><dd>{integer(output.stored)} GB</dd></div><div><dt>{output.remaining >= 0 ? 'Remaining space' : 'Space shortfall'}</dt><dd>{integer(Math.abs(output.remaining))} GB</dd></div>
        <div><dt>Potential logical capacity</dt><dd>{integer(output.logicalCapacity)} GB</dd></div><div><dt>Gross avoided cost</dt><dd>${integer(output.gross)}</dd></div><div><dt>Net benefit</dt><dd>${integer(output.net)}</dd></div></dl></> :
        <p role="status">Enter finite, nonnegative values, a positive drive capacity and a reduction under 100%.</p>}</div></div>
  </section>
}
