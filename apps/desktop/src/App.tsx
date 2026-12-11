import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  Archive,
  BarChart3,
  Boxes,
  CircleHelp,
  ClipboardList,
  Copy,
  HardDrive,
  History,
  Layers3,
  LayoutDashboard,
  ListFilter,
  Monitor,
  RotateCcw,
  ScanLine,
  Settings2,
  ShieldCheck,
} from "lucide-react";
import "./style.css";
import {OperationResult,OutputLocation} from "./OperationResult";

const nav = [
  ["Overview", LayoutDashboard],
  ["Full PC Scan", ScanLine],
  ["Storage Analyzer", BarChart3],
  ["Compression", Archive],
  ["Duplicate Files", Copy],
  ["Smart Cleanup", ListFilter],
  ["AI Models", Boxes],
  ["Optimization Plans", ClipboardList],
  ["Benchmark Laboratory", Activity],
  ["Security", ShieldCheck],
  ["Recovery", RotateCcw],
  ["Operation History", History],
  ["Settings", Settings2],
  ["About", CircleHelp],
] as const;
type Page = (typeof nav)[number][0];
type Drive = {
  auto_select: boolean;
  root: string;
  label: string | null;
  kind: string;
  filesystem: string | null;
  total_bytes: number | null;
  available_bytes: number | null;
  accessible: boolean;
  compression_supported: boolean | null;
};
type Telemetry = {
  idle_100ns: number;
  kernel_100ns: number;
  user_100ns: number;
  total_memory_bytes: number;
  available_memory_bytes: number;
  logical_processors: number;
};
type Summary = {
  files: number;
  logical: number;
  allocated: number;
  protected: number;
  inaccessible: number;
  hardlinks: number;
  cleanup: number;
  roots: string[];
  truncated: boolean;
  categories: Record<string, number>;
  errors: string[];
};
type Entry = {
  path: string;
  category: string;
  eligible: boolean;
  facts: {
    logical_bytes: number;
    allocated_bytes: number;
    compressed: boolean;
    links: number;
  };
};
type Plan = {
  fingerprint: string;
  count: number;
  estimated_archive_reduction: number;
  estimated_seconds: number;
  duplicate_groups: number;
  cleanup_files: number;
  roots: string[];
  skipped: number;
  truncated: boolean;
  examples: { path: string; codec: string; estimated_bytes: number }[];
};
type Action = {
  kind: string;
  approved?:string;
  roots?: string[];
  engine?: string;
  fingerprint?: string;
};
type EventData = { stage: string; count: number };
type NativeReview={fingerprint:string,review:{path:string,requested_compressed:boolean,before:{logical_bytes:number,allocated_bytes:number}}};
function bytes(n: number | null | undefined) {
  if (n == null) return "—";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let i = 0;
  while (Math.abs(n) >= 1024 && i < 4) {
    n /= 1024;
    i++;
  }
  return (
    n.toLocaleString(undefined, { maximumFractionDigits: i ? 1 : 0 }) +
    " " +
    units[i]
  );
}
function pref(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {}
}
function stored(key: string, fallback: string) {
  try {
    return localStorage.getItem(key) || fallback;
  } catch {
    return fallback;
  }
}
function App() {
  const [pendingFolder,setPendingFolder]=useState<{action:Action,path:string,place:Page}>();
  const [nativeAvailable,setNativeAvailable]=useState(false);
  const [nativeReview,setNativeReview]=useState<NativeReview>();
  const [nativeApproved,setNativeApproved]=useState(false);
  const [page, setPage] = useState<Page>("Overview"),
    [drives, setDrives] = useState<Drive[]>([]),
    [chosen, setChosen] = useState<string[]>([]);
  const [scan, setScan] = useState<Summary>(),
    [plan, setPlan] = useState<Plan>(),
    [rows, setRows] = useState<Entry[]>([]),
    [total, setTotal] = useState(0),
    [offset, setOffset] = useState(0),
    [category, setCategory] = useState(""),
    [entry, setEntry] = useState<Entry>();
  const [busy, setBusy] = useState(""),
    [error, setError] = useState(""),
    [progress, setProgress] = useState<EventData>(),
    [report, setReport] = useState<unknown>(),
    [reportPage, setReportPage] = useState<Page>(),
    [reportKind, setReportKind] = useState(""),
    [exported, setExported] = useState(""),
    [approve, setApprove] = useState(false);
  const [tele, setTele] = useState<Telemetry>(),
    [cpu, setCpu] = useState<number>(),
    [scanners, setScanners] = useState<
      { engine: string; executable_present: boolean }[]
    >([]);
  const [theme, setTheme] = useState(stored("theme", "dark")),
    [density, setDensity] = useState(stored("density", "comfortable"));
  useEffect(() => {
    const refresh=(e:MessageEvent)=>{
      if(e.origin!==location.origin || e.source!==document.querySelector<HTMLIFrameElement>('.media-lab')?.contentWindow || e.data?.type!=='omnipack-file-replaced')return;
      setScan(undefined);setPlan(undefined);setApprove(false);setNativeReview(undefined);setReport(undefined);setRows([]);setEntry(undefined);
    };
    window.addEventListener('message',refresh);
    return ()=>window.removeEventListener('message',refresh);
  }, []);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.dataset.density = density;
    pref("theme", theme);
    pref("density", density);
  }, [theme, density]);
  useEffect(() => {
    invoke<Drive[]>("drives")
      .then((d) => {
        setDrives(d);
        setChosen(
          d
            .filter((v) => v.auto_select && v.accessible)
            .map((v) => v.root),
        );
      })
      .catch((e) => setError(String(e)));
    invoke<typeof scanners>("scanners")
      .then(setScanners)
      .catch((e) => setError(String(e)));
    invoke<boolean>("native_available").then(setNativeAvailable).catch(()=>setNativeAvailable(false));
    let prev: Telemetry | undefined,
      alive = true;
    const sample = async () => {
      try {
        const t = await invoke<Telemetry>("telemetry");
        if (!alive) return;
        if (prev) {
          const dt =
            t.kernel_100ns + t.user_100ns - prev.kernel_100ns - prev.user_100ns;
          if (dt > 0) setCpu(100 * (1 - (t.idle_100ns - prev.idle_100ns) / dt));
        }
        prev = t;
        setTele(t);
      } catch {
        if (alive) {
          setTele(undefined);
          setCpu(undefined);
        }
      }
    };
    sample();
    const id = window.setInterval(sample, 2000);
    const off = listen<EventData>("work-progress", (e) =>
      setProgress(e.payload),
    );
    return () => {
      alive = false;
      window.clearInterval(id);
      off.then((fn) => fn()).catch(() => {});
    };
  }, []);
  useEffect(() => {
    if (
      !scan ||
      !["Storage Analyzer", "AI Models", "Smart Cleanup"].includes(page)
    )
      return;
    let valid = true;
    invoke<{ entries: Entry[]; total: number }>("rows", {
      offset,
      category: page === "AI Models" ? "AI models" : category,
      cleanup: page === "Smart Cleanup",
    })
      .then((v) => {
        if (valid) {
          setRows(v.entries);
          setTotal(v.total);
        }
      })
      .catch((e) => {
        if (valid) setError(String(e));
      });
    return () => {
      valid = false;
    };
  }, [page, scan, offset, category]);
  function go(p: Page) {
    setPendingFolder(undefined);
    setPage(p);
    setCategory("");
    setOffset(0);
    setEntry(undefined);
    setError("");
    setExported("");
  }
  const openFolder = (path:string) => {invoke("show_output_folder",{path}).catch(e=>setError(String(e)))};
  async function work(action: Action, place: Page = page) {
    if (busy) return;
    if(action.kind==="native_review" || action.kind==="native_apply"){setNativeApproved(false);setNativeReview(undefined)}
    setBusy(action.kind);
    if (!["export","export_plan","export_catalog"].includes(action.kind)) setReport(undefined);
    setExported("");
    setProgress(undefined);
    setError("");
    try {
      if (["folder","apply","security_scan"].includes(action.kind) && !action.approved) {
        const path=await invoke<string>("work",{action:{kind:"select_folder",purpose:action.kind}});
        setPendingFolder({action,path,place});return;
      }
      setPendingFolder(undefined);
      const value = await invoke<unknown>("work", { action });
      if (action.kind === "folder" || action.kind === "drives") {
        setScan(value as Summary);
        setPlan(undefined);
        setApprove(false);
        go((["AI Models","Smart Cleanup","Duplicate Files","Optimization Plans"] as Page[]).includes(place) ? place : "Storage Analyzer");
      }
      if (action.kind === "plan") {
        setPlan(value as Plan);
        setApprove(false);
      }
      if (action.kind === "apply") {setApprove(false);setPlan(undefined)}
      if (action.kind === "native_review") setNativeReview(value as NativeReview);
      if (action.kind === "native_apply"){setScan(undefined);setPlan(undefined);setApprove(false)}
      if (!["export","export_plan","export_catalog"].includes(action.kind)) {
        setReport(value);
        setReportPage(place);
        setReportKind(action.kind);
      } else setExported((value as {saved:string}).saved);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy("");
      setProgress(undefined);
    }
  }
  const button = (
    label: string,
    action: Action,
    primary = false,
    disabled = false,
  ) => (
    <button
      className={primary ? "primary" : ""}
      disabled={!!busy || disabled}
      onClick={() => work(action)}
    >
      {label}
    </button>
  );
  const scopes = () => (
    <div className="driveList">
      {drives.map((d) => (
        <label className="drive" key={d.root}>
          <input
            type="checkbox"
            checked={chosen.includes(d.root)}
            disabled={
              !!busy ||
              !d.accessible ||
              !["fixed", "removable"].includes(d.kind)
            }
            onChange={(e) =>
              setChosen(
                e.target.checked
                  ? [...chosen, d.root]
                  : chosen.filter((s) => s !== d.root),
              )
            }
          />
          <HardDrive size={21} />
          <span>
            <b>
              {d.label || d.root} {d.label && <code>{d.root}</code>}
            </b>
            <small>
              {d.filesystem || "Unknown filesystem"} · {d.kind}
            </small>
          </span>
          <span className="right">
            <b>{bytes(d.available_bytes)} free</b>
            <small>{bytes(d.total_bytes)} total</small>
          </span>
        </label>
      ))}
    </div>
  );
  const metrics = scan && (
    <div className="metrics">
      <Metric label="Files indexed" value={scan.files.toLocaleString()} />
      <Metric label="Logical size" value={bytes(scan.logical)} />
      <Metric label="Allocated on disk" value={bytes(scan.allocated)} />
    </div>
  );
  const table = scan ? (
    <>
      <div className="toolbar">
        {page === "Storage Analyzer" && (
          <label>
            Category{" "}
            <select
              value={category}
              onChange={(e) => {
                setCategory(e.target.value);
                setOffset(0);
              }}
            >
              <option value="">All files</option>
              {Object.keys(scan.categories).map((k) => (
                <option key={k}>{k}</option>
              ))}
            </select>
          </label>
        )}
        <span>{total.toLocaleString()} files · largest first</span>
      </div>
      <div className="tablebox">
        <table>
          <thead>
            <tr>
              <th>File</th>
              <th>Category</th>
              <th>Logical</th>
              <th>Allocated</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr key={r.path}>
                <td>
                  <button
                    className="file"
                    onClick={() => setEntry(r)}
                    title={r.path}
                  >
                    {r.path.split(/[\\/]/).pop()}
                  </button>
                </td>
                <td>{r.category}</td>
                <td>{bytes(r.facts.logical_bytes)}</td>
                <td>{bytes(r.facts.allocated_bytes)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {!rows.length && <p>No matching files in this scan.</p>}
      <div className="actions">
        <button disabled={!offset} onClick={() => setOffset(offset - 100)}>
          Previous
        </button>
        <span>
          {offset + Math.min(1, total)}–{Math.min(offset + 100, total)} of{" "}
          {total}
        </span>
        <button
          disabled={offset + 100 >= total}
          onClick={() => setOffset(offset + 100)}
        >
          Next
        </button>
      </div>
    </>
  ) : (
    <div className="empty"><p>Choose a folder to see its files here.</p>{button("Analyze a folder",{kind:"folder"})}</div>
  );
  const explanatory: Partial<Record<Page, string>> = {
    "Full PC Scan":
      "Choose the local drives or folder you authorize. The scanner reads eligible files under your Windows permissions.",
    "Storage Analyzer":
      "Logical file sizes, disk allocation, and coverage from your latest scan.",
    "Smart Cleanup":
      "Review .tmp files last modified at least 30 days ago. Each remains at its original location.",
    "Duplicate Files":
      "Compare SHA-256 fingerprints of eligible, equal-size files. Hard links count once.",
    "AI Models":
      "Explore model files identified by filename extension. Byte sizes come from the filesystem.",
    "Optimization Plans":
      "Sample eligible files, compare LZ4 and Zstandard, and review a batch of verified archive copies.",
    Compression:
      "Choose a file, compare its size after compression, then decide whether to replace the original or save a copy.",
    Recovery:
      "Verify an OmniPack archive or restore its original bytes to a new data file.",
    "Benchmark Laboratory":
      "Compare Store, LZ4, Zstandard, and XZ on up to 96 KiB sampled from a file you choose.",
    Security:
      "Check locally installed scanners and request a folder scan. Defender may use cloud protection according to your Windows settings.",
    "Operation History":
      "Open the durable journal from a batch output folder to review completed and interrupted operations.",
  };
  return (
    <div className="shell">
      <aside>
        <div className="brand">
          <Layers3 aria-hidden="true" />
          <b>OmniPack</b>
        </div>
        <div className="navgroup">Workspace</div>
        <nav>
          {nav.map(([p, Icon], i) => (
            <React.Fragment key={p}>
              {i === 10 && <div className="navgroup">Management</div>}
              <button
                aria-current={page === p ? "page" : undefined}
                onClick={() => go(p)}
                className={page === p ? "active" : ""}
              >
                <Icon size={16} />
                {p}
              </button>
            </React.Fragment>
          ))}
        </nav>
      </aside>
      <main>
        {pendingFolder && <dialog ref={el=>{if(el&&!el.open)el.showModal()}} onCancel={()=>setPendingFolder(undefined)} aria-label="Confirm selected folder" className="scopeDialog">
          <h2>{pendingFolder.action.kind==="apply"?"Confirm archive destination":"Confirm scan scope"}</h2>
          <p>{pendingFolder.action.kind==="apply"?"Verified archives will be written to a new batch directory here.":pendingFolder.action.kind==="security_scan"?"The selected security scanner will process this folder.":"Read-only analysis will include this folder and its eligible subfolders."}</p>
          <code>{pendingFolder.path}</code>
          <div className="actions"><button autoFocus onClick={()=>setPendingFolder(undefined)}>Cancel selection</button>
          <button className="primary" onClick={()=>work({...pendingFolder.action,approved:pendingFolder.path},pendingFolder.place)}>Confirm selected folder</button></div>
        </dialog>}
        <header>
          <div>
            <span className="crumb">Workspace / {page}</span>
            <h1>{page}</h1>
          </div>
          <span className="local">
            <Monitor size={14} /> Local workspace
          </span>
        </header>
        {error && (
          <div role="alert" className="error">
            {error}
          </div>
        )}
        {explanatory[page] && <p className="intro">{explanatory[page]}</p>}
        {page === "Overview" && (
          <>
            <section className="hero">
              <div className="mark">
                <Layers3 size={30} />
              </div>
              <h2>Your storage, intelligently optimized.</h2>
              <p>
                Choose a folder or drive to measure its contents. Files stay
                local, compression is verified, and you approve each batch.
              </p>
              <div className="actions">
                {button("Analyze a folder", { kind: "folder" }, true)}
                <button onClick={() => go("Full PC Scan")}>
                  Select drives
                </button>
              </div>
            </section>
            <h2>System activity</h2>
            <div className="metrics">
              <Metric
                label="CPU utilization"
                value={cpu == null ? "—" : cpu.toFixed(1) + "%"}
              />
              <Metric
                label="Available memory"
                value={bytes(tele?.available_memory_bytes)}
              />
              <Metric
                label="Logical processors"
                value={String(tele?.logical_processors ?? "—")}
              />
            </div>
            <h2>Local volumes</h2>
            {scopes()}
          </>
        )}
        {page === "Storage Analyzer" && scan && button("Save SQLite catalog", {kind:"export_catalog"})}
        {page === "Full PC Scan" && (
          <>
            {scopes()}
            <div className="actions">
              {button(
                "Scan selected drives",
                { kind: "drives", roots: chosen },
                true,
                !chosen.length,
              )}
              {button("Choose a folder", { kind: "folder" })}
            </div>
            <p>
              Protected directories, reparse points, and cloud placeholders are
              excluded. Each scan can index up to 50,000 files.
            </p>
          </>
        )}
        {page === "Storage Analyzer" && (
          <>
            {metrics}
            {scan && (
              <>
                <h2>Storage by category</h2>
                <div className="bars">
                  {Object.entries(scan.categories)
                    .sort((a, b) => b[1] - a[1])
                    .map(([k, v]) => (
                      <button
                        key={k}
                        onClick={() => {
                          setCategory(k);
                          setOffset(0);
                        }}
                      >
                        <span>{k}</span>
                        <i>
                          <i
                            style={{
                              width:
                                (scan.logical ? (100 * v) / scan.logical : 0) +
                                "%",
                            }}
                          />
                        </i>
                        <code>{bytes(v)}</code>
                      </button>
                    ))}
                </div>
                <p className="coverage">
                  {scan.truncated ? "Partial scan · index limit reached. " : ""}
                  {scan.protected} exclusions · {scan.hardlinks} repeated file
                  identities · {scan.inaccessible} access or traversal errors
                </p>
              </>
            )}
            {table}
          </>
        )}
        {["AI Models", "Smart Cleanup"].includes(page) && table}
        {entry &&
          ["Storage Analyzer", "AI Models", "Smart Cleanup"].includes(page) && (
            <section className="inspector">
              <button onClick={() => setEntry(undefined)} className="close">
                Close
              </button>
              <h2>File details</h2>
              <code>{entry.path}</code>
              <p>
                {entry.category} · {entry.facts.links} hard link(s) ·{" "}
                {entry.facts.compressed
                  ? "Compressed"
                  : "Compression attribute clear"}
              </p>
              <p>
                {entry.eligible
                  ? "Eligible for a compression sample"
                  : "Excluded from archive planning"}
              </p>
            </section>
          )}
        {page === "Optimization Plans" && (
          <>
            {button("Build archive plan", { kind: "plan" }, true, !scan)}
            {!scan && <div><p>Analyze a folder to build a plan.</p>{button("Analyze a folder",{kind:"folder"})}</div>}
            {plan && (
              <>
                <div className="metrics">
                  <Metric label="Eligible files" value={String(plan.count)} />
                  <Metric
                    label="Estimated archive reduction"
                    value={bytes(plan.estimated_archive_reduction)}
                  />
                  <Metric
                    label="Estimated duration"
                    value={
                      plan.count === 0 ? "—" : "≈ " +
                      Math.max(1, Math.ceil(plan.estimated_seconds)) +
                      " s"
                    }
                  />
                </div>
                <p>
                  {plan.roots.join(", ")} · {plan.skipped} skipped{" "}
                  {plan.truncated ? "· Partial scan" : ""}
                  {" · "}{plan.duplicate_groups} duplicate groups and {plan.cleanup_files} cleanup candidates reserved for review
                </p>
                <p>
                  The estimate uses sampled codec and hash timings. Disk load
                  and file contents can change it. Creating extra archive copies
                  reclaims 0 bytes.
                </p>
                <details>
                  <summary>Preview up to 20 candidates</summary>
                  {plan.examples.map((c) => (
                    <p key={c.path}>
                      <code>{c.path}</code> · {c.codec}
                    </p>
                  ))}
                </details>
                {button("Save full plan for review", {kind: "export_plan"})}
                <label className="approval">
                  <input
                    type="checkbox"
                    checked={approve}
                    onChange={(e) => setApprove(e.target.checked)}
                  />
                  I approve creating {plan.count} archive copies in the
                  destination I select.
                </label>
                {button(
                  "Choose destination and run",
                  { kind: "apply", fingerprint: plan.fingerprint },
                  true,
                  !approve || !plan.count,
                )}
              </>
            )}
          </>
        )}
        {page === "Duplicate Files" && !scan && <div><p>Analyze a folder to find duplicates.</p>{button("Analyze a folder",{kind:"folder"})}</div>}
        {page === "Duplicate Files" &&
          button(
            "Find exact duplicate groups",
            { kind: "duplicates" },
            true,
            !scan,
          )}
        {page === "Compression" && <iframe className="media-lab" src="./lab/index.html?embedded=1" title="File and media compression"/>}
        {page === "Compression" && <details><summary>Save a separate OmniPack archive (.omni)</summary>
          <p>Create a verified archive for the Recovery tool. The original stays in place.</p>
          {button("Save .omni archive", { kind: "pack" })}</details>}
        {page==="Compression" && nativeAvailable && <section><h2>Experimental NTFS compression</h2>
          <p>Review one eligible text file for compression or expansion at its existing path. Keep a separate backup. This operation records a journal and verifies the primary file contents.</p>
          {button("Review a text file",{kind:"native_review"})}
          {nativeReview && <div className="inspector"><code>{nativeReview.review.path}</code>
            <p>{bytes(nativeReview.review.before.logical_bytes)} logical · {bytes(nativeReview.review.before.allocated_bytes)} allocated</p>
            <label className="approval"><input type="checkbox" checked={nativeApproved} onChange={e=>setNativeApproved(e.target.checked)}/> I approve {nativeReview.review.requested_compressed?"compressing":"expanding"} this file in place.</label>
            {button("Choose journal and apply",{kind:"native_apply",fingerprint:nativeReview.fingerprint},true,!nativeApproved)}</div>}
        </section>}
        {page === "Recovery" && (
          <div className="actions">
            {button("Restore to a new file", { kind: "restore" }, true)}
            {button("Verify an archive", { kind: "verify" })}
          </div>
        )}
        {page === "Benchmark Laboratory" &&
          button("Benchmark a file", { kind: "benchmark" }, true)}
        {page === "Operation History" &&
          button("Open batch journal", { kind: "history" }, true)}
        {page === "Security" &&
          scanners.map((v) => (
            <section className="line" key={v.engine}>
              <div>
                <b>
                  {v.engine === "defender" ? "Microsoft Defender" : "ClamAV"}
                </b>
                <p>
                  {v.executable_present
                    ? "Scanner available for a folder scan"
                    : "Scanner unavailable at supported path"}
                </p>
              </div>
              {button(
                "Scan folder",
                { kind: "security_scan", engine: v.engine },
                false,
                !v.executable_present,
              )}
            </section>
          ))}
        {page === "Security" && button("Read Defender protection and definition status", {kind: "defender_status"})}
        {page === "Settings" && (
          <>
            <label className="line">
              Appearance
              <select value={theme} onChange={(e) => setTheme(e.target.value)}>
                <option value="dark">Dark</option>
                <option value="light">Light</option>
                <option value="system">System</option>
              </select>
            </label>
            <label className="line">
              Table density
              <select
                value={density}
                onChange={(e) => setDensity(e.target.value)}
              >
                <option value="comfortable">Comfortable</option>
                <option value="compact">Compact</option>
              </select>
            </label>
          </>
        )}
        {page === "About" && (
          <section>
            <h2>OmniPack 0.2.1</h2>
            <p>More storage. Same data. Full control.</p>
            <p>
              Windows engineering preview · MIT license. OmniPack uses local
              processing and standard Windows permissions. Archive recovery
              preserves the primary data stream. File metadata, alternate
              streams, and permissions require a separate backup.
            </p>
          </section>
        )}
        {exported && <section role="status"><h2>Export saved</h2><OutputLocation path={exported} open={openFolder}/></section>}
        {reportPage === page &&
          report != null &&
          !busy && (
            <><OperationResult kind={reportKind} value={report} open={openFolder}/>
              {reportKind!=="native_review" && button("Export report as JSON", { kind: "export" })}</>
          )}
        {busy && (
          <div className="progress" role="status">
            <Activity size={16} />
            <span>
              {progress
                ? progress.stage + " · " + progress.count.toLocaleString()
                : "Operation in progress"}{" "}
            </span>
            {!["security_scan", "export", "history","export_plan","defender_status","native_apply","native_review"].includes(busy) && (
              <button onClick={() => invoke("cancel")}>Cancel</button>
            )}
          </div>
        )}
      </main>
      <footer>
        <span>
          <span className="dot" />{" "}
          {busy ? "Processing locally" : "Local engine ready"}
        </span>
        <span>
          {tele
            ? "Memory available " + bytes(tele.available_memory_bytes)
            : "Telemetry unavailable"}
        </span>
        <span>v0.2.1</span>
      </footer>
    </div>
  );
}
function Metric({ label, value }: { label: string; value: string }) {
  return (
    <div className="metric">
      <small>{label}</small>
      <strong>{value}</strong>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
