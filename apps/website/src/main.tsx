import { createRoot } from 'react-dom/client'
import { useState } from 'react'
import { Lab } from './Lab'
import { Calculator } from './Calculator'
import { integer } from './format'
import recorded from './benchmark.json'
import './style.css'

function Wordmark() {
  return <a href="#product" className="wordmark" aria-label="OmniPack home"><img src="./mark.svg" alt="" width="36" height="36"/>OmniPack</a>
}

function Profile() {
  return <figure className="profile"><figcaption><span className="eyebrow">Recorded benchmark</span><h2>Compression profile</h2><span className="muted">Gzip size as a share of original bytes</span></figcaption>
    <div className="bars">{recorded.rows.map(row => {
      const percentage = row.stored / row.original * 100
      return <div className="bar-row" key={row.name}><div><span>{row.name}</span><b>{integer(percentage)}%</b></div>
        <svg aria-hidden="true" className="bar" viewBox="0 0 102 6" preserveAspectRatio="none">
          <rect width="102" height="6" fill="#2a302b"/><rect width={percentage} height="6" fill="currentColor"/>
          <path d="M25 0v6M50 0v6M75 0v6M100 0v6" stroke="#111714" strokeWidth=".4"/></svg></div>
    })}</div><div className="axis"><span>0%</span><span>50%</span><span>100%</span></div>
    <a className="figure-foot" href="#benchmarks"><span className="mono">3 deterministic fixtures</span><span>View measurements</span></a></figure>
}

function Benchmarks() {
  const [filter, setFilter] = useState('All fixtures')
  const data = recorded.rows.filter(row => filter === 'All fixtures' || row.name === filter)
  const json = 'data:application/json;charset=utf-8,' + encodeURIComponent(JSON.stringify(recorded, null, 2))
  const csvRows = [['fixture','original_bytes','stored_bytes','encode_ms','decode_ms','roundtrip_ms','sha256'], ...data.map(x => [x.name,x.original,x.stored,x.encodeMs,x.decodeMs,x.totalMs,x.sha256])]
  const csv = 'data:text/csv;charset=utf-8,' + encodeURIComponent(csvRows.map(row => row.join(',')).join('\r\n'))
  return <section id="benchmarks" className="section" aria-labelledby="bench-title"><div className="section-heading"><div><span className="eyebrow">Benchmarks &amp; research</span><h2 id="bench-title">Recorded measurements</h2></div><label className="filter">Dataset <select value={filter} onChange={e => setFilter(e.target.value)}>{['All fixtures', ...recorded.rows.map(row => row.name)].map(name => <option key={name}>{name}</option>)}</select></label></div>
    <p className="intro">The same gzip pipeline produces different results across three synthetic workloads. Compare the output against the original byte count.</p>
    <div className="table-wrap" tabIndex={0} role="region" aria-label="Scrollable benchmark results"><table><caption>Gzip, median of five measured runs per fixture</caption><thead><tr><th>Fixture</th><th>Original (B)</th><th>Gzip (B)</th><th>Encode (ms)</th><th>Decode (ms)</th><th>Round trip (ms)</th></tr></thead><tbody>{data.map(row => <tr key={row.name}><th scope="row">{row.name}</th><td>{integer(row.original)}</td><td>{integer(row.stored)}</td><td>{integer(row.encodeMs)}</td><td>{integer(row.decodeMs)}</td><td>{integer(row.totalMs)}</td></tr>)}</tbody></table></div>
    <div className="bench-foot"><details id="research"><summary>Method and limitations</summary><p>A warm-up run precedes five timed runs of the lab’s compression, decompression and SHA-256 checks. Each reported time is its own median. The corpus contains generated event records, half zero bytes mixed with seeded noise, and seeded noise alone. The last input grew by {recorded.rows[2].stored - recorded.rows[2].original} bytes.</p><p>Recorded with Node {recorded.runtime}, zlib {recorded.zlib} on {recorded.cpu}, {recorded.os}. Timing includes runtime overhead and varies with device load. Byte counts describe file contents. Allocated disk space depends on the filesystem.</p></details>
    <div className="actions"><a className="text-button" href={csv} download="omnipack-benchmarks.csv">Export CSV</a><a className="text-button" href={json} download="omnipack-benchmarks.json">Full JSON</a></div></div>
  </section>
}

function Docs() {
  return <section id="documentation" className="section docs" aria-labelledby="doc-title"><div><span className="eyebrow">Documentation</span><h2 id="doc-title">Using OmniPack</h2></div>
    <div className="articles"><details open><summary>Which files can the browser read?</summary><p>You select one file or choose a generated sample. The browser compresses it in a dedicated worker. Large archives and video jobs use temporary browser storage. Clear result releases those files. Downloads go through your browser’s normal save workflow.</p></details>
    <details><summary>What does verification cover?</summary><p>Exact archive mode decompresses its gzip output, checks the exact byte count, then compares SHA-256 hashes of the input and restored contents. The downloaded gzip is a standard stream. File permissions, alternate data streams and filesystem timestamps are outside this browser workflow.</p></details>
    <details><summary>How do I use the Windows tools?</summary><p>Use the README and development status report in the source distribution for supported native commands, recovery instructions and platform test results. The native storage analyzer requires Windows x64. The same file compression lab runs in compatible desktop and mobile browsers. Release packages include a standalone HTML edition.</p></details>
    <details><summary>How does transparent compression differ from gzip?</summary><p>On compatible Windows volumes, filesystem compression keeps a file at its existing path and applications read its original logical contents. A gzip download is an additional archive that takes storage alongside the original. The browser lab creates this additional copy.</p></details>
    <details><summary>How can I contribute?</summary><p>Reproduce a fixture, verify a restored file with an independent gzip tool, or add a regression test. The source package contains the build instructions, contribution guide and reproducible benchmark script. <a href="https://github.com/arcven/OmniPack">View the project on GitHub</a>.</p></details></div>
  </section>
}

function App() {
  return <><header><div className="wrap top"><Wordmark/><nav aria-label="Main navigation"><a href="#product">Product</a><a href="#benchmarks">Benchmarks</a><a href="#documentation">Documentation</a></nav><a href="#lab" className="nav-cta">Open lab</a></div></header>
    <main className="wrap"><section id="product" className="hero" aria-labelledby="hero-title"><div className="hero-copy"><p className="eyebrow"><span className="ruling"/>Open-source storage intelligence</p><h1 id="hero-title">Your storage<br/>can do <em>more.</em></h1><p className="lede">Explore what your files can save. OmniPack measures compression locally and verifies that you can recover the original bytes.</p><div className="actions"><a className="primary" href="#lab">Try compression lab</a><a className="secondary" href="https://github.com/arcven/OmniPack/releases/tag/v0.2.1">Download OmniPack</a></div></div><Profile/></section>
    <Lab/>
    <section className="section desktop-detail" aria-labelledby="desktop-heading">
      <div className="section-heading"><div><span className="eyebrow">Windows desktop</span><h2 id="desktop-heading">Inside the storage analyzer</h2></div></div>
      <p className="intro">Choose a scope, compare logical size with disk allocation, and inspect the files behind each category. Duplicate review and archive planning use the same local scan.</p>
      <figure><img src="./desktop-scan.png" width="1525" height="1000" loading="lazy" alt="OmniPack Storage Analyzer showing five synthetic files, logical sizes and allocated sizes."/><figcaption>Captured from the Windows application after a read-only scan of five generated test files.</figcaption></figure>
    </section>
    <Benchmarks/><Calculator/><Docs/></main>
    <footer><div className="wrap"><Wordmark/><span>More storage. Same data. Full control.</span><a href="#product">Back to top</a></div></footer></>
}
createRoot(document.getElementById('root')!).render(new URLSearchParams(location.search).has('embedded') ? <main className="wrap embedded"><Lab/></main> : <App/>)
