import { AllocationMap } from "./AllocationMap";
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
  sample_ms:number;disk_read_bytes:number|null;disk_write_bytes:number|null;
  idle_100ns: number;
  kernel_100ns: number;
  user_100ns: number;
  total_memory_bytes: number;
  available_memory_bytes: number;
  logical_processors: number;
};
type Summary = {
  coverage:{path:string,state:string,files:number,allocated:number,logical:number,errors:number,excluded:number,repeated:number,seconds:number}[];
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
  estimates:Record<string,number>;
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
  roots?: string[];path?:string;
  engine?: string;install?:boolean;id?:number;index?:number;
  fingerprint?: string;
  offset?:number;resume?:boolean;profile?:string;mode?:string;consent?:boolean;
};
type EventData = { stage: string; count: number; elapsed:number };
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
  const [cleanupReview,setCleanupReview]=useState<{review:{path:string},fingerprint:string}>();
  const [scannerConsent,setScannerConsent]=useState(false);
  const [setupConsent,setSetupConsent]=useState(false);
  const [paused,setPaused]=useState(false),[profile,setProfile]=useState(stored("profile","balanced")),[resume,setResume]=useState(false);
  const [busy, setBusy] = useState(""),
    [error, setError] = useState(""),
    [progress, setProgress] = useState<EventData>(),
    [report, setReport] = useState<unknown>(),
    [reportPage, setReportPage] = useState<Page>(),
    [reportKind, setReportKind] = useState(""),
    [exported, setExported] = useState(""),
    [approve, setApprove] = useState(false);
  const [disk,setDisk]=useState<[number,number]>();
  const [tele, setTele] = useState<Telemetry>(),
    [cpu, setCpu] = useState<number>(),
    [scanners, setScanners] = useState<
      { engine: string; executable_present: boolean;managed:boolean;ready:boolean }[]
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
      alive = true, sampling=false;
    const sample = async () => {
      if(sampling)return;sampling=true;
      try {
        const t = await invoke<Telemetry>("telemetry");
        if (!alive) return;
        if (prev) {
          const dt =
            t.kernel_100ns + t.user_100ns - prev.kernel_100ns - prev.user_100ns;
          const idle=t.idle_100ns-prev.idle_100ns;
          setCpu(dt>0 && idle>=0 && idle<=dt ? 100*(1-idle/dt):undefined);
          const seconds=(t.sample_ms-prev.sample_ms)/1000;
          if(seconds>0 && t.disk_read_bytes!==null && prev.disk_read_bytes!==null && t.disk_write_bytes!==null && prev.disk_write_bytes!==null && t.disk_read_bytes>=prev.disk_read_bytes && t.disk_write_bytes>=prev.disk_write_bytes)
            setDisk([(t.disk_read_bytes-prev.disk_read_bytes)/seconds,(t.disk_write_bytes-prev.disk_write_bytes)/seconds]);
          else setDisk(undefined);
        }
        prev = t;
        setTele(t);
      } catch {
        if (alive) {
          prev=undefined;setDisk(undefined);setTele(undefined);
          setCpu(undefined);
        }
      } finally {sampling=false;}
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
    setScannerConsent(false);
    setPendingFolder(undefined);setCleanupReview(undefined);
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
    if(action.kind==="defender_scan")setScannerConsent(false);
    setPaused(false);setBusy(action.kind);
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
      if(action.kind==="cleanup_review")setCleanupReview(value as typeof cleanupReview);
      if(action.kind==="cleanup_apply"){setCleanupReview(undefined);setScan(undefined);setPlan(undefined);setRows([]);setEntry(undefined);}
      if (action.kind === "plan" || action.kind==="load_plan") {
        setResume(action.kind==="load_plan");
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
      if(action.kind==="clam_update"){
        setSetupConsent(false);
        invoke<typeof scanners>("scanners").then(setScanners).catch(e=>setError(String(e)));
      }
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
      "Review temporary files and unfinished downloads at least 30 days old. Recycling one file requires your approval and a verified recovery archive.",
    "Duplicate Files":
      "Compare SHA-256 fingerprints of eligible, equal-size files. Hard links count once.",
    "AI Models":
      "Review model candidates by extension. Inspect a supported GGUF or Safetensors header without running the model.",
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
      "Review local operations in the recovery vault. Open a batch journal for individual files and verification results.",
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
            <p>Physical disk throughput · {disk ? bytes(disk[0])+"/s read · "+bytes(disk[1])+"/s written" : "Awaiting two available disk-counter samples"}</p>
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
              {button("Resume selected drives",{kind:"drives",roots:chosen,resume:true},false,!chosen.length)}
              {button("Choose a folder", { kind: "folder" })}
            </div>
            <p>
              Resume reuses finished drives from the same selection for 24 hours. The interrupted drive starts over. A new drive scan replaces the saved checkpoint. Saved rows may be older than the current files.
              Protected directories, reparse points, and cloud placeholders are
              excluded. The full catalog is stored on disk and shown in pages.
            </p>
          </>
        )}
        {page === "Storage Analyzer" && (
          <>
            {metrics}
            {scan && (
              <>
                <h2>Coverage by selected root</h2>
                {scan.coverage.map(r=><p key={r.path}><strong>{r.path}</strong> · {r.state} · {r.files.toLocaleString()} files · {bytes(r.logical)} logical · {bytes(r.allocated)} allocated · {r.errors} errors · {r.excluded} excluded · {r.repeated} repeated · {r.seconds.toFixed(2)} s</p>)}
                <AllocationMap key={JSON.stringify(scan.coverage)} />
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
        {page==="AI Models" && <div className="actions">{button("Inspect model structure",{kind:"inspect_model"})}{button("Archive validated weights",{kind:"pack_model"})}</div>}
        {["AI Models", "Smart Cleanup"].includes(page) && table}
        {page==="Smart Cleanup" && entry && button("Review recycling this file",{kind:"cleanup_review",path:entry.path})}
        {page==="Smart Cleanup" && cleanupReview && entry?.path===cleanupReview.review.path && <section><h2>Approve recycling one file</h2><code>{cleanupReview.review.path}</code><p>OmniPack will first save a verified recovery archive. The original goes to the Windows Recycle Bin, which still uses disk space.</p>{button("Approve and choose recovery archive",{kind:"cleanup_apply",fingerprint:cleanupReview.fingerprint})}</section>}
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
            {button("Load an interrupted batch plan",{kind:"load_plan"})}
            {button("Build archive plan", { kind: "plan" }, true, !scan)}
            {!scan && !plan && <div><p>Analyze a folder to build a new plan.</p>{button("Analyze a folder",{kind:"folder"})}</div>}
            {plan && (
              <>
                <div className="metrics">
                  <Metric label="Eligible files" value={String(plan.count)} />
                  <Metric
                    label="Estimated archive reduction"
                    value={bytes(plan.estimated_archive_reduction)}
                  />
                  <Metric
                    label="Estimated time with profile"
                    value={
                      plan.count === 0 ? "—" : "≈ " +
                      (plan.estimates[profile]??plan.estimated_seconds).toFixed(3) +
                      " s"
                    }
                  />
                </div>
                <p>Plan fingerprint <code>{plan.fingerprint}</code></p><p>
                  {plan.roots.join(", ")} · {plan.skipped} skipped{" "}
                  {plan.truncated ? "· Partial scan or plan budget reached" : ""}
                  {" · "}{plan.duplicate_groups} duplicate groups and {plan.cleanup_files} cleanup candidates reserved for review
                </p>
                <p>
                  The estimate uses sampled codec and hash timings plus the selected worker limits. Disk load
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
                <p>One isolated worker processes one file at a time. Windows enforces CPU and memory limits. OmniPack paces archive data transfers.</p><label>Worker profile <select value={profile} onChange={e=>{setProfile(e.target.value);pref("profile",e.target.value)}}><option value="quiet">Quiet · 8 MiB/s · 35% CPU cap · 384 MiB limit</option><option value="balanced">Balanced · 64 MiB/s · 75% CPU cap · 768 MiB limit</option><option value="maximum">Maximum · unrestricted rate · 128 KiB buffer</option></select></label>
                <label><input type="checkbox" checked={resume} onChange={e=>{setResume(e.target.checked);setApprove(false)}}/> Resume this exact batch in its original destination</label>
                {button("Save full plan for review", {kind: "export_plan"})}
                <label className="approval">
                  <input
                    type="checkbox"
                    checked={approve}
                    onChange={(e) => setApprove(e.target.checked)}
                  />
                  I approve {resume ? "checking and resuming" : "creating"} {plan.count} archive copies in the
                  destination I select.
                </label>
                {button(
                  "Choose destination and run",
                  { kind: "apply", fingerprint: plan.fingerprint,resume,profile },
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
        {page==="Compression" && <details><summary>Exact JPEG reconstruction (.jxl)</summary><p>Requires the upstream libjxl 0.13.0 x64 static tools. The original JPEG and metadata are compared before saving a new archive.</p>{button("Archive a JPEG exactly",{kind:"exact_jpeg"})}</details>}
        {page==="Compression" && <details><summary>Verified WAV to FLAC</summary><p>Requires the Xiph FLAC 1.5.0 Win64 folder. Only recordings that reconstruct the complete WAV file pass verification.</p>{button("Save a verified FLAC",{kind:"exact_flac"})}</details>}
        {page==="Compression" && nativeAvailable && <section><h2>Windows transparent compression</h2>
          {button("Save a read-mostly WOF copy",{kind:"wof_copy"})}
          <h3>Experimental in-place NTFS compression</h3>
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
        {["Recovery","Operation History"].includes(page) && button("Open local recovery vault",{kind:"vault",offset:0})}
        {reportKind==="vault" && reportPage===page && report!=null && <div className="actions">{button("Previous 50 operations",{kind:"vault",offset:Math.max(0,Number((report as {offset:number}).offset)-50)},false,(report as {offset:number}).offset===0)}{button("Next 50 operations",{kind:"vault",offset:(report as {offset:number}).offset+50},false,(report as {offset:number}).offset+50>=(report as {total:number}).total)}</div>}
        {page === "Operation History" &&
          button("Open batch journal", { kind: "history" }, true)}
        {page==="Security" && scanners.map(v=><section key={v.engine}>
          <h2>{v.engine==="defender"?"Microsoft Defender":"ClamAV"}</h2>
          <p>{v.ready ? (v.managed?"Local engine and definitions installed":"System scanner detected") : v.executable_present ? "Download definitions before scanning." : "Scanner unavailable"}</p>
          <div className="actions">
            {button("Scan file",{kind:"security_file",engine:v.engine},false,!v.ready)}
            {button("Scan folder",{kind:"security_scan",engine:v.engine},false,!v.ready)}
            {v.managed && button("Update ClamAV definitions",{kind:"clam_update",install:false})}
          </div>
          {v.engine==="clamav" && !v.executable_present && <>
            <label><input type="checkbox" checked={setupConsent} onChange={e=>setSetupConsent(e.target.checked)}/> Download ClamAV 1.5.5 x64 and official definitions to my local app data. Allow 1 GB of free space.</label>
            {button("Set up ClamAV",{kind:"clam_update",install:true},false,!setupConsent)}
          </>}
        </section>)}
        {page==="Security" && <section><h2>System scans and protection history</h2><p>Defender uses this PC’s existing security policy. A quick or full scan may quarantine or remediate files.</p>
        <label><input type="checkbox" checked={scannerConsent} onChange={e=>setScannerConsent(e.target.checked)}/> Approve the next system scan under the existing policy</label>
        <div className="actions">{["quick","full"].map(mode=><span key={mode}>{button("Start "+mode+" scan",{kind:"defender_scan",consent:scannerConsent,mode},false,!scannerConsent || !scanners.some(v=>v.engine==="defender" && v.ready))}</span>)}</div>
        {button("Review quarantine and detection history",{kind:"defender_history"})}
        {button("Open Windows Security",{kind:"security_review"})}
        {button("Check ClamAV version and signatures",{kind:"clam_diagnostics"})}</section>}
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
            <h2>OmniPack 0.3.0</h2>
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
            <><OperationResult kind={reportKind} value={report} open={openFolder} vault={(id,offset,index)=>work(index===undefined?{kind:"vault_files",id,offset}:{kind:"vault_restore",id,index})}/>
              {reportKind!=="native_review" && button("Export report as JSON", { kind: "export" })}</>
          )}
        {busy && (
          <div className="progress" role="status">
            <Activity size={16} />
            <span>
              {progress
                ? progress.stage.endsWith("seconds") ? progress.stage + " · "+progress.count.toLocaleString() : progress.stage + " · " + progress.count.toLocaleString() + (progress.stage.startsWith("Batch ")?"":" · "+progress.elapsed.toFixed(1)+" s elapsed")
                : "Operation in progress"}{" "}
            </span>
            {!["security_file","clam_update","defender_scan","defender_history","security_review","clam_diagnostics","security_scan", "export","export_plan","defender_status","native_apply","native_review"].includes(busy) && (
              <><button onClick={async()=>{try{await invoke("set_paused",{paused:!paused});setPaused(!paused)}catch(e){setError(String(e))}}}>{paused?"Resume":"Pause at checkpoint"}</button>
              <button onClick={() => invoke("cancel")}>Cancel</button></>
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
        <span>v0.3.0</span>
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
