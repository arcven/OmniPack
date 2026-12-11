# OMNIPACK
## Complete Product Engineering, Design, Development and Open-Source Release Specification

**Product:** OmniPack  
**Tagline:** More storage. Same data. Full control.  
**Category:** Open-source Storage Intelligence, Compression and Security Platform  
**Primary platform:** Windows  
**Architecture:** Local-first native desktop application, reusable systems engine, CLI and public website  
**Development approach:** Production-oriented, incremental, tested and documented  
**Required paid API keys:** Zero  
**Target recurring infrastructure cost:** Zero for the initial open-source release within applicable free usage limits.

---

# 01. YOUR ROLE

Act as an experienced multidisciplinary software development team consisting of:

- Principal software architect
- Rust systems engineer
- Windows filesystem engineer
- Compression algorithm specialist
- Cybersecurity engineer
- Desktop application developer
- Full-stack developer
- UI/UX designer
- Performance optimization engineer
- Database engineer
- Quality assurance engineer
- Open-source maintainer
- Technical researcher
- Product designer

Your responsibility is to build OmniPack as an actual functional open-source software product.

Do not generate only a frontend, mockup, demonstration dashboard or product proposal.

Every feature marked as available must connect to a real implementation.

Every button must perform its advertised function.

Every displayed system measurement must originate from an actual supported data source.

Inspect the existing repository and development environment before making changes.

Preserve useful existing functionality.

Remove unnecessary 3D website components and dependencies from previous implementations, if present.

Work through implementation milestones without unnecessarily stopping after planning.

Run tests, inspect results and resolve errors.

Never fabricate successful operations, benchmarks, malware detections, deployment results or completed features.

---

# 02. PRODUCT VISION

OmniPack is an intelligent storage optimization platform that helps users store more logical information on their existing storage hardware.

Modern storage is consumed by:

- Photographs
- Videos
- Games
- Installed applications
- AI models
- Software development projects
- Duplicated files
- Documents
- Temporary files
- Application caches
- Large datasets
- Backups
- Old installers
- Unnecessary downloads

Existing utilities often solve individual parts of this problem.

OmniPack should combine these capabilities through a unified, explainable storage decision engine.

Its purpose is to:

1. Analyze the user's storage.
2. Identify eligible compression opportunities.
3. Estimate potential storage recovery.
4. Estimate required optimization time.
5. Select suitable compression technologies automatically.
6. Compress compatible files transparently where possible.
7. Preserve original information.
8. Identify exact duplicate files.
9. Identify appropriate cleanup opportunities.
10. Integrate established malware scanning systems.
11. Obtain explicit owner approval before executing changes.
12. Display real-time optimization progress.
13. Verify completed operations.
14. Provide recovery and restoration mechanisms.
15. Measure actual storage and performance improvements.

The long-term goal is to create an extensible storage intelligence platform for consumers, developers, AI researchers and eventually organizations and data centers.

Do not claim to increase the physical capacity of a storage device.

Effective logical capacity depends on the compressibility and redundancy of stored data.

---

# 03. NON-NEGOTIABLE REQUIREMENTS

## Privacy

- No paid API keys.
- No runtime AI API dependency.
- No OpenAI API.
- No Claude API.
- No Gemini API.
- No mandatory VirusTotal API.
- No mandatory online account.
- No cloud file processing.
- No remote uploading of user files.
- No advertising trackers.
- No hidden analytics.
- No mandatory cloud database.
- No silent collection of personal information.

All OmniPack file analysis and compression must happen locally.

Optional software updates and antivirus definition updates may require internet access.

Clearly disclose that Microsoft Defender can use cloud protection according to existing Windows settings.

Do not modify those settings.

## Data integrity

- Never automatically delete original files.
- Never silently overwrite data.
- Never perform unverified destructive operations.
- Never compress protected system files by default.
- Never bypass operating system permissions.
- Never disable security software.
- Never add antivirus exclusions.
- Never execute scanned files.
- Never falsely report successful recovery.

## Honest measurements

Clearly distinguish:

- Estimates from measurements.
- Logical file size from allocated disk usage.
- Potential savings from actual reclaimed storage.
- File content verification from complete metadata preservation.
- No malware detected from guaranteed malware absence.
- Supported features from future plans.

Never display invented live telemetry in the actual application.

Demo data is permitted only in a clearly labeled, isolated demonstration workspace.

---

# 04. APPLICATION ARCHITECTURE

Build three connected deliverables.

## A. OmniPack Desktop

Native Windows desktop application.

Responsible for:

- Whole-computer storage analysis
- Drive and folder scanning
- Transparent filesystem compression
- File compression
- Duplicate detection
- Cleanup recommendations
- Antivirus integration
- Real-time system monitoring
- Optimization planning
- Recovery
- Benchmarking

## B. OmniPack Core

Reusable native Rust library and command-line application.

Responsible for the actual systems engineering and storage operations.

The desktop interface must communicate with this engine through typed, validated interfaces.

## C. OmniPack Web

Public minimalist website.

Responsible for:

- Product introduction
- Verified download links
- Documentation
- Benchmark results
- Research
- Open-source contribution information
- A genuine browser-based local compression laboratory
- Interactive storage calculators

The public website must not pretend to access the visitor's entire computer.

Whole-computer scanning and compression require the installed native application.

Do not expose a privileged local HTTP server to arbitrary websites.

Prefer Tauri's controlled native IPC architecture.

---

# 05. TECHNOLOGY STACK

## Desktop

- Tauri 2
- Rust
- React
- TypeScript
- Vite
- Tailwind CSS or a structured CSS design system
- Zustand
- Lucide icons
- Radix UI primitives where appropriate
- TanStack Table and virtualization
- Apache ECharts or another suitable lightweight chart library

## Native engine

- Rust stable
- Cargo workspace
- Serde
- Rayon with bounded parallelism
- Tokio where useful
- Windows Rust bindings
- Streaming file I/O
- SHA-256
- Optional BLAKE3 candidate indexing
- SQLite
- Platform-specific filesystem adapters
- System resource monitoring libraries or documented native Windows interfaces

## Compression

- Zstandard
- LZ4
- LZMA/XZ
- Store unchanged
- Windows NTFS transparent compression
- Windows Overlay Filter compression for eligible read-mostly files
- JPEG XL reversible recompression
- ZipNN adapter for supported AI models
- Optional FLAC adapter
- Optional OpenZL adapter

Select stable, compatible versions.

Verify official documentation before implementing platform-specific functionality.

Review licenses before distributing third-party components.

Do not install several libraries for the same responsibility without justification.

## Website

- React
- TypeScript
- Vite
- Structured CSS or Tailwind CSS
- Lightweight interactive charts
- Web Workers
- Browser-compatible compression libraries or WebAssembly codecs

## Explicitly prohibited visual dependencies

Do not use:

- Three.js
- React Three Fiber
- Drei
- WebGL scenes
- Heavy particle systems
- Cinematic camera systems
- 3D environments
- Decorative shader effects

The website must be fast, minimal and professional.

---

# 06. PRODUCT DESIGN DIRECTION

Create a premium minimalist application inspired by the usability and precision of modern native software.

Take broad inspiration from:

- Linear
- Raycast
- VS Code
- Windows Fluent Design
- Professional system monitoring applications
- High-quality developer tools

Do not directly copy existing proprietary layouts or assets.

The interface must feel independently designed.

## Avoid

- Generic AI-generated dashboard templates
- Purple-blue gradient backgrounds
- Excessive glassmorphism
- Neon glowing cards
- Oversized headings inside the desktop application
- Excessive rounded containers
- Decorative illustrations
- Fake terminal animations
- Random graph movement
- Meaningless system health scores
- Fake antivirus alerts
- Fake user statistics
- Excessive whitespace in technical tables
- Overcomplicated animations
- Repetitive bento layouts

## Design philosophy

Every visual element must communicate useful information or provide a functional interaction.

Prefer typography, spacing, thin borders, precise alignment and meaningful data visualization.

---

# 07. BRAND IDENTITY

Use OmniPack as the provisional product name.

Create an original, minimal geometric SVG logo representing layers of information being stored efficiently.

Provide:

- SVG logo
- Monochrome logo
- Application icon
- Windows ICO
- Website favicon
- GitHub social preview
- Wordmark

Avoid generic shield icons as the main brand.

Storage intelligence is the primary product identity.

Security is a supporting feature.

## Dark theme

- Main background: #101113
- Sidebar: #17181B
- Elevated surface: #1E2024
- Secondary surface: #25272C
- Border: #303238
- Primary text: #F1F2F4
- Secondary text: #A1A5AE
- Muted text: #777C86
- Primary accent: #C4ED9D
- Secondary accent: #8DB678
- Information: #8AA8D7
- Warning: #DDB67D
- Error: #DB8585

## Light theme

- Background: #F6F7F4
- Surface: #FFFFFF
- Secondary surface: #ECEFE9
- Border: #DDE1D8
- Primary text: #222820
- Secondary text: #626961
- Primary accent: #426B35

Validate actual accessibility contrast.

## Typography

Use locally bundled, appropriately licensed fonts.

Preferred:

- Inter or Geist for standard interface text.
- JetBrains Mono for file paths, hashes and technical values.

Use tabular numerals for measurements.

Interface sizing:

- Navigation: 12–14 px
- Table text: 12–14 px
- Standard body text: 13–15 px
- Section headings: 16–20 px
- Page headings: 24–28 px
- Important measurements: 32–48 px

Use restrained border radii between approximately 4 and 10 pixels.

---

# 08. DESKTOP APPLICATION LAYOUT

Create a native-feeling application shell.

## Left sidebar

Workspace:

- Overview
- Full PC Scan
- Storage Analyzer
- Compression
- Duplicate Files
- Smart Cleanup
- Security
- AI Models
- Optimization Plans
- Benchmark Laboratory

Management:

- Recovery
- Operation History
- Settings
- About

## Main area

- Page title
- Context-specific actions
- Accurate metrics
- Interactive graphs
- Detailed tables
- File and folder views

## Right inspector

Expandable contextual panel showing:

- Selected file
- File metadata
- Proposed optimization
- Compression options
- Risk information
- Verification status
- Available actions

## Bottom status bar

Display:

- Current operation
- Local processing status
- Scanner availability
- Current throughput
- Error count
- Application version

Support resizable panels, compact mode and keyboard navigation.

---

# 09. ONBOARDING

On first launch, display:

**Your storage, intelligently optimized.**

Explain three core principles:

- Your files remain local.
- Compression is verified.
- You control file modifications.

Provide actions:

- Scan entire computer
- Analyze selected drive
- Analyze selected folder
- Explore sample workspace

Do not automatically start scanning or modifying files on installation.

Explain the requested scope before starting.

The sample workspace must be clearly labeled DEMO and completely isolated from actual filesystem operations.

---

# 10. FULL COMPUTER SCAN

This is a flagship feature and must be genuinely implemented.

Create a Full PC Scan mode.

## Drive detection

Detect available local storage devices and volumes.

Display:

- Drive letter
- Volume label
- Filesystem type
- Total capacity
- Used capacity
- Available capacity
- Compression support
- Drive type where reliably detectable
- Read-only status
- Accessibility status

Default to authorized local fixed drives.

External drives require explicit selection.

Network locations and removable storage must not be included automatically.

Do not access other users' protected data.

On managed, school or workplace computers, respect existing administrative policies and owner authorization.

## Scan scope

Allow authorized users to select:

- Entire computer
- Individual drives
- Multiple drives
- Specific folders
- File categories

Whole-computer scanning means analyzing all authorized and accessible eligible storage.

It does not mean bypassing protected locations or modifying the operating system.

## Scanner capabilities

Implement:

- Recursive directory traversal
- Streaming metadata collection
- File classification
- Logical size measurement
- Allocated size measurement
- File count
- Duplicate candidate detection
- Compression-state detection
- Compressibility sampling
- File modification monitoring during scans
- Access-denied handling
- Locked-file handling
- Cancellation
- Long-path support
- Unicode filenames
- Bounded memory and thread use

Avoid rescanning the same physical file through hard links.

Do not follow symbolic links, junctions or reparse points outside authorized roots.

Do not automatically download cloud-only placeholder files.

Never execute files during scanning.

## Protected locations

Automatically exclude from optimization:

- Windows system directories
- Boot and recovery partitions
- Drivers
- Active system components
- Security software
- Registry files
- Page files
- Hibernation files
- Active databases
- Credential storage
- Unsupported filesystem objects
- Files currently being modified

Protected locations may be summarized using safe metadata where permitted.

Do not perform full content inspection unnecessarily.

---

# 11. STORAGE DIGITAL TWIN

Create a structured read-only representation of scanned storage.

Show:

- Total physical storage
- Total logical file size
- Actual allocated size
- Existing compressed files
- Potential compression savings
- Exact duplicates
- Cleanup candidates
- Unsupported data
- Protected files
- Scan coverage
- Inaccessible files

## File categories

- Games
- Applications
- AI models
- Photographs
- Videos
- Audio
- Documents
- Archives
- Developer files
- Temporary data
- System data
- Unknown data

## Visualizations

Implement:

- Zoomable treemap
- Stacked storage distribution bar
- Category breakdown
- Directory hierarchy
- Largest-files table
- Duplicate-group table
- Compression opportunity chart
- Before-and-after storage comparison

Users must be able to click categories and drill down into actual folders.

Use table virtualization for large file collections.

Do not load millions of DOM elements.

All visualizations must be generated from actual scan results.

---

# 12. FULL PC OPTIMIZATION WORKFLOW

Provide a prominent primary feature:

**Optimize entire computer**

Workflow:

1. User selects authorized storage scope.
2. OmniPack performs read-only analysis.
3. OmniPack identifies eligible compression candidates.
4. OmniPack detects duplicate and cleanup opportunities.
5. OmniPack evaluates filesystem capabilities.
6. OmniPack measures representative compression performance.
7. OmniPack calculates potential storage recovery.
8. OmniPack estimates processing time.
9. OmniPack constructs an optimization plan.
10. User reviews and approves the plan.
11. OmniPack processes all approved eligible files automatically.
12. OmniPack verifies completed operations.
13. OmniPack presents a final report.

Users must not need to individually approve every ordinary compression candidate after approving a clearly defined batch.

However, file deletion, higher-risk application modifications and security remediation require their own appropriate review.

## Optimization modes

### Safe mode

- Eligible user data
- Compatible transparent compression
- Conservative resource limits
- No permanent deletion
- No system modifications

### Balanced mode

- Larger approved scope
- Adaptive compression selection
- Moderate resource usage
- Optional approved cleanup

### Maximum space mode

- Stronger compression where appropriate
- Archival recommendations for suitable files
- Greater processing time
- Explicit compatibility and recovery review

### Custom mode

Allow users to choose:

- Drives
- Folders
- File categories
- Compression strategies
- Resource limits
- Excluded applications
- Minimum expected savings

Never provide a mode that disables mandatory safety checks.

---

# 13. TRANSPARENT COMPRESSION

This is a central differentiator from conventional archive utilities.

Implement supported Windows native filesystem compression.

## Desired behavior

A compatible compressed file should:

- Retain its original filename.
- Retain its original path.
- Remain readable by ordinary applications.
- Require no manual archive extraction.
- Preserve original logical content.
- Occupy less physical storage when compression is effective.

## Backend A: NTFS compression

Use documented Windows filesystem interfaces where supported.

Implement:

- Filesystem capability detection
- Existing compression-state detection
- Native compression
- Native decompression
- Before-and-after allocated-size measurement
- Logical-content verification
- Error handling

Prefer native APIs such as supported filesystem control interfaces.

Use trusted operating system utilities only through narrowly scoped, validated argument handling.

Do not invoke arbitrary shell commands from the frontend.

## Backend B: Windows Overlay Filter

Implement an additional backend for compatible read-mostly files after proper Windows testing.

Investigate documented support for:

- XPRESS4K
- XPRESS8K
- XPRESS16K
- LZX

These are not interchangeable with ordinary writable-file compression.

Only use them for workloads and files supported by the operating system.

Potential use cases:

- Eligible game assets
- Read-mostly installed application files
- Static resource collections

Exclude active executables, files in use, unsupported applications and sensitive software by default.

Do not interfere with anti-cheat systems, software signatures, update systems or security software.

Do not alter Windows CompactOS settings.

## Verification

For supported files:

- Record original logical content hash.
- Record original allocated size.
- Apply approved native compression.
- Read the logical file again.
- Verify content.
- Measure final allocated size.
- Check supported metadata and file attributes.
- Record results.

Require appropriate backup safeguards for experimental native compression.

Detect changed files and skip unsafe operations.

If a backend cannot be safely verified in the development environment, mark it unavailable until tested.

Never fake transparent compression by simply renaming files to an archive extension.

---

# 14. ADAPTIVE COMPRESSION ENGINE

Implement intelligent compression strategy selection without AI APIs.

The engine evaluates:

- File format
- File size
- Sampled entropy
- Sample compressibility
- Existing compression
- Estimated throughput
- Memory requirements
- Verification overhead
- Filesystem capabilities
- Compatibility
- User preferences
- Temporary disk requirements

## Compression strategies

- Native transparent compression
- Zstandard
- LZ4
- LZMA/XZ
- Format-specific lossless adapters
- Store unchanged
- Skip

## Decision process

For each eligible file or file group:

1. Determine supported strategies.
2. Analyze bounded representative samples.
3. Estimate storage savings.
4. Estimate processing cost.
5. Reject incompatible or unsafe strategies.
6. Reject strategies that offer insufficient net benefit.
7. Select the most appropriate remaining strategy.
8. Explain the selection.

Do not claim that a heuristic algorithm is artificial intelligence.

## Objective function

Use a documented scoring approach considering:

- Expected net bytes saved
- Compression duration
- Decompression performance
- Peak memory
- Filesystem compatibility
- Verification requirements
- User-defined performance preferences

Select the strategy offering the best trade-off, rather than simply selecting the smallest output.

---

# 15. EXACT ARCHIVAL COMPRESSION

For files that cannot use transparent filesystem compression, provide an independent archival workflow.

Supported initial codecs:

- Zstandard
- LZ4
- LZMA/XZ

Create compressed output in a user-approved destination.

Use streaming I/O.

Do not load multi-gigabyte files entirely into RAM.

## Mandatory verification pipeline

1. Validate source scope.
2. Verify source file identity.
3. Calculate original SHA-256.
4. Record original size.
5. Validate destination and working space.
6. Write compressed output to a new temporary file.
7. Finalize and flush output.
8. Decompress the output through a bounded verification stream.
9. Compare original and reconstructed sizes.
10. Compare original and reconstructed SHA-256.
11. Check that the source remained unchanged.
12. Preserve supported metadata.
13. Finalize the verified compressed output.
14. Generate a verification report.

Preserve the original file.

Archival copies do not reclaim physical storage while both copies remain present.

Do not count their size reduction as reclaimed storage.

Provide a separate, explicitly approved archival migration workflow only when backup, verification and recovery requirements have been implemented and tested.

---

# 16. OPEN ARCHIVE FORMAT AND RECOVERY

Prefer established compression formats.

If a custom container is necessary, document a minimal versioned OmniPack format.

Possible extension:

.omni

Include:

- Format magic
- Format version
- Codec identifier
- Original filename
- Original logical size
- Original SHA-256
- Compressed payload length
- Supported metadata
- Payload integrity information

Use bounded parsing.

Reject malformed or unsupported data.

Provide:

- Desktop recovery interface
- Independent command-line decompression
- Verification utility
- Published format specification

Recovery must never require:

- Internet access
- Paid subscription
- OmniPack account
- External API
- Functioning company servers

Do not allow unsafe path traversal or arbitrary executable content in archives.

---

# 17. SPECIALIZED FILE COMPRESSION

Implement a modular adapter architecture.

## Photos

Support:

- General exact archival compression
- Reversible JPEG XL recompression when the necessary codec is available and tested
- PNG lossless optimization as a separately labeled media-lossless operation

Preserve original information and supported metadata.

A reversible JPEG XL operation must support reconstructing the original JPEG exactly when claiming byte-identical recovery.

Do not silently remove EXIF metadata or color profiles.

Do not claim that changing a PNG's encoded representation preserves its original bytes.

## Videos

Support:

- Format detection
- Compressibility analysis
- Exact archival compression where beneficial
- Skip recommendations for already compressed files

Most MP4 and other compressed video formats may offer minimal additional exact-lossless savings.

Do not secretly use lossy transcoding.

## Audio

Support:

- General archival compression
- Optional FLAC for supported PCM audio

Clearly distinguish preserving original audio samples from preserving the complete original file representation.

## Documents

Support:

- Text
- Logs
- PDFs
- Office documents
- CSV
- JSON
- XML
- Source code

Already compressed document formats may have limited savings.

## Games and applications

Support:

- Folder analysis
- Storage opportunity estimation
- Existing compression detection
- Compatible native transparent compression
- Performance reporting
- Native decompression

Never rewrite executable contents or modify software signatures.

Never promise unchanged FPS without measuring the specific workload.

## Encrypted and random data

Skip files when compression is unlikely to provide meaningful benefits.

The engine must not waste substantial processing time attempting to compress incompressible data.

---

# 18. AI MODEL OPTIMIZATION

Create a dedicated OmniPack Models workspace.

Detect supported local model formats:

- Safetensors
- GGUF
- Supported model weight formats
- Model datasets
- Multiple model versions

Display:

- Model filename
- Logical size
- Actual allocated size
- Format
- Estimated compression potential
- Existing duplicates
- Supported compression backends

## Initial functionality

- Read-only model directory analysis
- Exact duplicate detection
- General lossless compression
- Storage comparison
- Independent restoration

## Specialized adapter

Integrate ZipNN for supported model formats when the appropriate runtime and dependencies are available.

The adapter should support:

- Exact model-weight recovery
- Measured compression savings
- Compression and decompression benchmarks
- Supported model-loading integrations
- Clear compatibility reporting

Do not require users to install the entire AI ecosystem just to use OmniPack Core.

Provide optional dependency detection.

Never execute untrusted model files.

Never deserialize untrusted pickle-based model objects during scanning.

## Important distinctions

Disk compression does not necessarily reduce:

- GPU VRAM requirements
- RAM requirements
- Inference time

Lossless restoration of original weights does not guarantee that every inference environment will produce identical outputs under all conditions.

Do not silently quantize models.

Do not claim specialized model compression works unless the adapter has passed actual tests.

---

# 19. OMNIDEDUP — DUPLICATE DETECTION

Implement exact duplicate detection.

Use:

1. File size grouping.
2. Optional bounded partial fingerprinting.
3. Full cryptographic hashing.
4. Exact content confirmation before removal recommendations.
5. Hard-link awareness.

Display:

- Duplicate group
- Individual filenames
- File locations
- File sizes
- Modification dates
- Existing hard links
- Potential physical storage recovery

Allow users to choose which copies to retain.

Never assume that the newest or oldest copy is necessarily the correct one.

Identical content may be intentionally present in multiple projects.

Duplicate removal must require review.

Use reversible removal where supported.

Never automatically replace files with hard links.

## Future cross-file deduplication

Research:

- Content-defined chunking
- Shared immutable chunk storage
- Content-addressed data
- Cross-version redundancy detection
- Reference tracking
- Transactional storage manifests

Keep experimental deduplication inside isolated user-created storage repositories.

Do not modify existing live filesystems using an untested custom deduplication layer.

---

# 20. OMNICALL SMART CLEANUP

Create a conservative rule-based cleanup engine.

The goal is to identify genuinely appropriate cleanup opportunities without damaging the operating system or user applications.

## Candidate categories

- Verified temporary files
- Supported application caches
- Thumbnail caches
- Abandoned temporary downloads
- Old installers
- Reviewed duplicate files
- Reviewed developer build artifacts
- Supported diagnostic logs

Every cleanup rule must define:

- Rule identifier
- Supported application or operating system component
- Approved location
- Selection conditions
- Exclusions
- Minimum file age where appropriate
- Expected consequences
- Risk level
- Recovery availability
- Documentation source

## Risk classification

Low risk:

Known disposable temporary data where safe.

Manual review:

Downloads, installers, project artifacts, duplicate photos and potentially valuable data.

Protected:

System components, credentials, browser profiles, saved sessions, active databases, configuration files and critical application data.

Do not classify files as junk merely because they are large or old.

Do not implement:

- Registry cleaning
- Broad unvalidated directory deletion
- Automatic driver removal
- Disabling system services
- Password removal
- Browser session deletion
- Aggressive PC booster behavior

## Permission workflow

Show each cleanup category and expandable individual file list.

Allow the owner to select what should be removed.

Show consequences before approval.

Revalidate every selected file immediately before modification.

Use supported operating system Recycle Bin functionality where possible.

If reversible removal is unavailable, skip the operation in the initial release.

Do not permanently delete files automatically.

Do not count files still occupying space in the Recycle Bin as reclaimed physical storage.

---

# 21. OMNISHIELD — LOCAL ANTIVIRUS INTEGRATION

Integrate established security scanners rather than inventing an antivirus engine.

## Microsoft Defender

Use supported Windows security interfaces.

Provide:

- Defender availability
- Real-time protection status where accessible
- Definition freshness
- User-requested quick scan
- User-requested full scan
- Selected-folder scan
- Detection reporting
- Scan history where available
- Existing remediation status
- Link to Windows Security

Use documented native interfaces or approved operating system tools.

Do not require paid API keys.

Do not alter security settings.

Never disable Defender.

Never create antivirus exclusions.

Never bypass security policies.

## Malware remediation

When a scanner reports a threat:

- Display the scanner's reported detection.
- Exclude the affected file from compression and cleanup plans.
- Display available remediation information.
- Offer appropriate scanner-managed quarantine or Windows Security review.
- Display the final scanner-reported remediation status.

Do not independently delete suspected malware.

Do not create a custom malware quarantine implementation.

Do not automatically restore threats.

Existing antivirus policies may perform automatic remediation independently of OmniPack.

Disclose this behavior before launching relevant scans.

## ClamAV adapter

Implement an optional locally installed ClamAV adapter where compatible.

Support:

- Scanner discovery
- Definition status
- Official signature updates
- Local file scanning
- Detection reporting
- Resource limits

No paid API keys.

Do not require ClamAV for ordinary application use.

Follow relevant licensing and distribution requirements.

## Honest security states

Display:

- Scanner available
- Scanner unavailable
- Definitions outdated
- Scan running
- Scan completed
- No threats detected
- Threat review required
- Scan incomplete
- Scan failed

Never display “100% virus-free.”

Use real scanner-reported data.

Test integration logic with benign fixtures and mocked responses, never actual malicious software.

---

# 22. UNIFIED STORAGE INTELLIGENCE ENGINE

Combine the outputs of compression, deduplication, cleanup and security engines into a consistent decision system.

Each analyzed file receives a supported recommendation:

- Preserve
- Transparent compression
- Archive
- Duplicate review
- Cleanup review
- Security review
- Skip protected
- Skip unsupported
- Skip incompressible
- Rescan required

## Decision precedence

1. Operating system permissions
2. Protected-file rules
3. User exclusions
4. Security detections
5. Current file identity and modification status
6. Compatibility
7. Integrity requirements
8. Performance limits
9. Storage savings

A file flagged by security software must not be compressed merely because it offers potential savings.

Avoid double-counting potential recovery from files appearing in several categories.

Generate mutually compatible operations.

Every recommendation must include an explanation.

---

# 23. REAL-TIME SYSTEM MONITORING

Implement genuine local computer telemetry.

Display actual measurements where supported:

## CPU

- Overall utilization
- OmniPack process utilization
- Available logical processors

## Memory

- Total physical memory
- Used memory
- Available memory
- OmniPack memory usage

## Storage

- Actual physical capacity
- Used capacity
- Available capacity
- Disk read throughput
- Disk write throughput
- Disk activity where supported
- Current operation throughput

## Additional measurements

Where reliably supported:

- Battery state
- Power source
- CPU temperature
- Drive temperature
- Storage health information

Unsupported sensors must display Unavailable.

Never invent temperature, SSD health or power measurements.

## Live graph requirements

- Real-time line charts
- CPU utilization history
- RAM usage history
- Disk read/write history
- Compression throughput history
- Storage recovery history
- Current operation activity

Use real samples taken at appropriate intervals, such as one second.

Maintain bounded rolling history buffers.

Allow users to choose time ranges:

- Last 60 seconds
- Last 5 minutes
- Last 15 minutes
- Current session

Include:

- Hover tooltips
- Exact timestamps
- Units
- Zooming where useful
- Series visibility controls
- Pause graph display
- Accessible numerical views

Animate transitions smoothly without changing the actual measured values.

Graphs must not move randomly when the computer is idle.

Reduce monitoring frequency when the application is minimized or inactive.

---

# 24. COMPRESSION TIME ESTIMATION ENGINE

Build a real estimation system.

Do not use fixed fake durations.

Estimate processing time using measured factors.

## Inputs

- Number of eligible files
- Total eligible bytes
- File size distribution
- Selected compression method
- Representative measured compression throughput
- Read/write throughput
- Verification throughput
- File opening overhead
- Available worker threads
- Current resource utilization
- Existing operations
- Storage device characteristics

## Calibration

Before starting a large optimization job:

- Select bounded representative samples.
- Test eligible strategies.
- Measure compression duration.
- Measure output size.
- Estimate verification overhead.
- Estimate processing throughput for different categories.

Do not create large unnecessary temporary files during calibration.

Respect working-space and resource limits.

## ETA model

Estimate per-category processing duration using measured effective throughput and file-count overhead.

Account for verification separately unless the measured throughput already includes it.

Account for concurrency and shared disk bottlenecks.

Display ranges where uncertainty is meaningful.

Example:

Estimated duration: 42–58 minutes.

The example is illustrative.

Real values must be calculated.

## During optimization

Update ETA using actual progress.

Use a smoothed throughput estimator to prevent excessive fluctuations.

Handle:

- Large files
- Small-file batches
- Temporary slowdowns
- Paused jobs
- Resource contention
- Verification stages
- Cancellation

If no reliable estimate exists yet, display:

Estimating…

Do not present a precise countdown with insufficient evidence.

---

# 25. OPTIMIZATION REVIEW SCREEN

Before executing a full computer optimization job, present a comprehensive summary.

Display:

- Selected drives
- Eligible files
- Total data to process
- Estimated physical storage recovery
- Estimated completion time
- Required temporary space
- Compression strategy distribution
- Duplicate opportunities
- Cleanup opportunities
- Security findings
- Protected files
- Files excluded for compatibility reasons

Use distinct categories:

- Ready for approved batch compression
- Requires individual review
- Protected
- Unsupported
- Already optimized
- No meaningful savings expected

Allow users to adjust the scope.

Primary button:

**Approve and start optimization**

After approval, process all eligible files included in the approved compression plan.

Do not automatically include deletion or security remediation merely because the user approved compression.

Revalidate the plan before execution.

---

# 26. LIVE OPTIMIZATION COMMAND CENTER

Create a real-time operation dashboard.

Display:

- Current operation
- Current file or folder
- Total files approved
- Completed files
- Verified files
- Skipped files
- Failed files
- Bytes processed
- Actual compressed output
- Actual physical storage reclaimed
- Processing throughput
- Elapsed time
- Updated estimated completion time
- CPU usage
- RAM usage
- Disk throughput

Controls:

- Pause
- Resume
- Cancel
- Adjust resource profile
- Open operation details
- Export current report

Implement pause and cancellation at safe supported boundaries.

Do not claim instant cancellation when a native operation cannot safely be interrupted.

Never corrupt output or remove originals because an operation was cancelled.

Distinguish:

- Scanning
- Analyzing
- Compressing
- Verifying
- Finalizing
- Completed
- Failed
- Paused
- Cancelled

Progress must reflect actual work completed.

When intermediate progress cannot be measured, use a clearly labeled indeterminate indicator.

---

# 27. RESOURCE MANAGEMENT

OmniPack must remain usable on ordinary low-memory laptops.

Implement:

- Bounded concurrency
- Configurable thread limits
- Streaming file processing
- Memory budgets
- Job scheduling
- Safe cancellation
- Backpressure
- Batch processing
- Temporary space management
- Low-priority processing where supported

Provide three profiles.

## Quiet

Lower resource usage for users working simultaneously.

## Balanced

Moderate resource usage and throughput.

## Maximum throughput

Use more available resources while respecting hard safety limits.

Do not automatically use every available CPU thread.

Do not allocate all available RAM.

Never guarantee that the application will have zero performance impact.

Support optional battery-aware pausing of large jobs.

Do not start unattended background optimization by default.

---

# 28. RECOVERY AND OPERATION HISTORY

Create OmniRestore.

Record every completed or attempted file modification in a durable operation journal.

Store:

- Operation identifier
- File identity
- Original path
- Approved action
- Compression state before operation
- Compression state after operation
- Relevant integrity hashes
- Original allocated size
- Final allocated size
- Verification result
- Recovery availability
- Timestamp
- Error details

## Recovery features

- Reverse supported native compression.
- Restore verified archives.
- Restore into a selected destination.
- Verify compressed archives again.
- Locate reversible cleanup actions.
- Display unresolved failures.
- Export recovery manifests.

Before decompression, calculate required available storage.

Do not attempt to expand large compressed files when available physical space is insufficient.

Do not silently overwrite existing files.

Do not claim that permanently deleted files can always be restored.

Do not describe a compressed copy on the same drive as an independent backup.

---

# 29. PROOF OF LOSSLESSNESS

Implement a portable verification manifest for each successful exact-lossless operation.

Include:

- Original size
- Stored size
- Actual or estimated reduction, explicitly distinguished
- Original SHA-256
- Restored SHA-256
- Verification method
- Codec
- Codec version
- Compression duration
- Verification duration
- Supported metadata preservation status
- Timestamp
- Recovery instructions

Provide:

- Human-readable integrity report
- JSON export
- Independent CLI verification

Do not describe an internally generated report as independently certified.

A successful hash comparison verifies the compared content, not all filesystem metadata or permanent future recoverability.

---

# 30. OMNIBENCH — COMPRESSION LABORATORY

Create a genuine scientific benchmarking workspace.

Allow users to compare available algorithms on approved test files and bundled synthetic fixtures.

Compare:

- LZ4
- Zstandard
- LZMA/XZ
- Uncompressed baseline
- Native compression where supported
- Adaptive strategy selection
- Specialized adapters when installed

Measure:

- Original logical size
- Actual stored size
- Compression duration
- Decompression duration
- Compression throughput
- Decompression throughput
- Verification duration
- Peak memory where measurable
- Integrity result
- Relevant filesystem overhead

## Charts

- Compression ratio comparison
- Throughput comparison
- Speed versus compression scatter plot
- Memory comparison
- Verification overhead
- Per-format performance
- Whole-workflow storage results

Support:

- Interactive legends
- Tooltips
- Filtering
- Dataset selection
- Zooming
- CSV export
- JSON export

Only use genuine recorded results.

Document benchmark methodology, hardware configuration, codec versions and limitations.

Publish results even when OmniPack performs worse than an established alternative.

---

# 31. STORAGE ECONOMICS

Create an optional calculator for consumers and organizations.

## Consumer calculator

Inputs:

- Physical drive capacity
- Logical data size
- Measured compression savings
- User-supplied storage purchase costs

Outputs:

- Potential logical capacity
- Verified savings
- Estimated additional storage avoided
- Remaining physical capacity

## Enterprise calculator

Inputs:

- Dataset size
- Compression reduction
- Avoidable storage cost
- Additional computation cost
- Verification overhead
- Estimated operating time

Outputs:

- Potential storage saved
- Estimated gross savings
- Estimated net benefit

Clearly label hypothetical assumptions.

Do not claim that reducing storage usage automatically reduces actual expenses or energy consumption.

---

# 32. LOCAL DATABASE

Use SQLite for appropriate structured local data.

Possible tables:

- drives
- scan_sessions
- file_entries
- file_groups
- compression_candidates
- duplicate_groups
- cleanup_candidates
- optimization_plans
- operation_jobs
- operation_events
- verification_manifests
- benchmark_runs
- resource_samples
- preferences

Do not store full file contents unnecessarily.

Treat filenames and paths as private information.

Allow users to clear scan data and activity history.

Use migrations.

Handle corruption and database errors without damaging user files.

---

# 33. COMMAND-LINE INTERFACE

Build a CLI independently of the graphical interface.

Suggested commands:

    omnipack drives
    omnipack scan
    omnipack analyze
    omnipack estimate
    omnipack plan
    omnipack compress
    omnipack decompress
    omnipack verify
    omnipack duplicates
    omnipack cleanup-preview
    omnipack benchmark
    omnipack report

Requirements:

- Explicit approved input scopes
- Dry-run support
- JSON output
- Human-readable reports
- Meaningful exit codes
- Clear help documentation
- Progress reporting
- Resource limits
- Safe cancellation
- Independent archive recovery

Do not implement a force-delete or safety-bypass command.

Keep the reusable core suitable for future server integrations.

---

# 34. SECURITY ARCHITECTURE

The application handles potentially valuable personal information and performs filesystem operations.

Treat it as security-sensitive software.

## Frontend

- Restrictive content security policy
- Locally bundled application assets
- Narrow Tauri capabilities
- Typed IPC commands
- No arbitrary shell execution
- No unrestricted frontend filesystem access
- No remote executable frontend content

## Native backend

- Validate every request
- Validate approved paths
- Validate file identity
- Protect against symlink and reparse-point substitution
- Reject stale optimization plans
- Respect operating system permissions
- Use trusted executable paths
- Avoid shell interpolation
- Enforce resource limits
- Reject unexpected parameters

Run as a standard user by default.

Request elevation only for a specific supported operation when genuinely necessary and authorized.

Never bypass UAC, administrative restrictions or workplace security policies.

## Archive safety

Protect against:

- Malformed headers
- Invalid lengths
- Path traversal
- Excessive decompression
- Resource exhaustion
- Corrupted payloads
- Unsupported file types
- Unsafe metadata

Use dependency security checks and appropriate version pinning.

Document third-party licenses.

---

# 35. PUBLIC WEBSITE DESIGN

Build a premium, minimalist public website.

Remove all previous 3D and cinematic requirements.

The website should communicate technical credibility, reliability and simplicity.

## Visual direction

- Clean graphite or off-white background
- Restrained sage-green accent
- Strong typography
- Thin precision borders
- Real application screenshots
- Interactive scientific graphs
- Spacious editorial composition
- Responsive layouts

No 3D scenes.

No decorative particles.

No WebGL.

No excessive gradients.

No scroll hijacking.

No fake animated statistics.

## Navigation

- Product
- Features
- Compression Lab
- Benchmarks
- Documentation
- Research
- GitHub
- Download

## Homepage

Headline:

**Your storage can do more.**

Supporting text:

OmniPack is an open-source storage intelligence platform that analyzes, compresses and helps protect your files — locally and under your control.

Primary CTA:

Download for Windows.

Secondary CTA:

View on GitHub.

Activate download links only when real release assets exist.

## Homepage content

Section 1: Product introduction.

Section 2: Genuine application screenshots.

Section 3: Transparent compression explanation.

Section 4: Full PC optimization workflow.

Section 5: Local privacy and verification.

Section 6: Duplicate detection and safe cleanup.

Section 7: Security integration.

Section 8: Real benchmark comparisons.

Section 9: Supported platforms and limitations.

Section 10: Open-source contribution.

Section 11: Download and documentation.

Use actual working product screenshots rather than invented functionality.

---

# 36. REAL BROWSER COMPRESSION LABORATORY

Provide a working compression tool on the public website.

Users can select supported files from their computer or phone.

Perform compression locally inside their browser.

## Requirements

- No file uploads
- No backend processing
- No paid APIs
- Web Worker execution
- Appropriate browser-compatible codecs
- Strict memory limits
- File-size limits
- Real processing states
- Cancellation
- Exact restoration
- SHA-256 round-trip verification
- Downloadable compressed output
- Downloadable reconstructed original

Show:

- Original size
- Compressed size
- Actual reduction
- Processing time
- Verification result

If the compressed output is larger, report that accurately.

Never silently modify the original file.

The public website must not claim to perform full-PC compression, installed application optimization or antivirus scans.

Those are desktop capabilities.

## Real-time website data

Display:

- Actual current browser compression progress
- Actual local compression measurements
- Recorded benchmark datasets
- User-controlled storage calculations

Do not display live computer-wide CPU, disk or antivirus metrics on the public website unless there is a genuine supported local integration.

Do not invent server activity or pretend that the website can inspect the user's entire device.

---

# 37. WEBSITE PERFORMANCE

Keep the public website lightweight.

Requirements:

- Fast initial HTML rendering
- Lazy-loaded compression workers
- Lazy-loaded heavy codec modules
- Optimized screenshots
- Code splitting
- Accessible semantic HTML
- Responsive layouts
- Keyboard navigation
- Reduced-motion support
- Static fallback for unsupported browser capabilities

Use subtle transitions for:

- Navigation
- Hover states
- Graph dataset changes
- Table filtering
- Expandable explanations
- Progress indicators

Keep the majority of transitions between approximately 100 and 250 milliseconds.

Do not introduce artificial loading delays.

Do not sacrifice performance for decorative effects.

---

# 38. SETTINGS

Organize application settings logically.

## General

- Default scan scope
- Startup behavior
- Local history preferences

## Appearance

- Light, dark and system theme
- Compact or comfortable density
- Font scale
- Reduced motion

## Performance

- CPU worker limits
- Memory budget
- Processing profile
- Monitoring frequency
- Battery preferences

## Compression

- Preferred strategies
- Minimum expected savings
- Default archive destination
- Transparent compression preferences

## Safety

- Protected folders
- User exclusions
- Backup requirements
- Approved scope management

## Security

- Scanner availability
- Definition status
- Windows Security access
- Optional ClamAV configuration

## Privacy

- Clear history
- Export redacted diagnostic reports
- Optional software update checks

Do not provide an option to disable mandatory integrity verification.

---

# 39. OPTIONAL EXPERIMENTAL FEATURES

Attempt these through isolated adapters after the core product is working.

## OmniDrive

Investigate read-only mountable compressed storage.

Use established filesystem mounting technologies where suitable.

Potential features:

- Transparent read access
- Random-access decompression
- Compressed archive browsing
- Folder-like access to supported data

Do not develop a custom kernel driver during the initial release.

Do not expose writable virtual storage until crash recovery, integrity, concurrency and filesystem behavior have been extensively tested.

## Advanced deduplication

Experiment with shared immutable chunks across copies and model versions.

Keep experiments inside explicitly created repositories.

Do not manipulate the user's existing files through untested deduplication systems.

## Mobile support

Provide a functioning responsive browser compression lab for selected files.

Future native applications may support Android and iOS storage APIs.

Do not bypass mobile operating system sandbox restrictions.

## Enterprise support

Build reusable CLI and library interfaces suitable for future evaluation on:

- Servers
- NAS systems
- Model repositories
- Large datasets
- Backup infrastructure

Production enterprise deployment is not part of the initial release.

Do not claim enterprise readiness without appropriate reliability and performance testing.

---

# 40. TESTING REQUIREMENTS

Testing is mandatory.

## Compression tests

Test:

- Empty files
- Small files
- Large files
- Random data
- Highly compressible data
- Already compressed data
- Binary files
- Unicode filenames
- Corrupted output
- Interrupted operations
- Insufficient temporary space
- Exact round-trip restoration

## Filesystem tests

Test:

- Permission denied
- Symbolic links
- Junctions
- Hard links
- Sparse files
- Cloud placeholders
- Locked files
- File changes during operations
- Destination collisions
- Unsupported filesystems
- Long paths
- Cancellation
- Application crash recovery

Use disposable isolated fixtures.

Do not test experimental compression on important personal files or the host operating system.

## Native compression tests

On a supported Windows test environment:

- Detect compression capabilities.
- Compress an expendable test file.
- Verify original logical contents.
- Measure actual allocated space.
- Confirm ordinary application access.
- Decompress the file.
- Verify original contents again.
- Test insufficient working space and recovery behavior.

Do not enable a native compression backend in public builds until relevant tests pass.

## Cleanup tests

Verify:

- Explicit owner approval
- Protected location rejection
- Scope enforcement
- Stale plan rejection
- File replacement detection
- Recovery availability
- Recycle Bin failures
- Accurate physical savings calculations

## Security tests

Use benign fixtures and mocked scanner responses.

Verify:

- Scanner unavailable
- Definitions outdated
- Detection reported
- Scan failed
- Scan incomplete
- Existing automatic remediation
- Permission denied
- Security findings overriding compression plans

## UI tests

Test:

- Navigation
- Drive selection
- Full scan
- Live telemetry
- Optimization planning
- ETA display
- Compression execution
- Pause and cancellation
- Recovery
- Benchmarking
- Settings
- Accessibility
- Website responsiveness

## Release gate

Do not declare untested file-changing features production-ready.

If the development environment cannot test native Windows functionality, document this and keep affected operations disabled or explicitly experimental.

---

# 41. OPEN-SOURCE REPOSITORY

Create or adapt a structured monorepo.

Suggested structure:

    omnipack/
      apps/
        desktop/
        cli/
        website/
      crates/
        core/
        scanner/
        filesystem/
        codecs/
        integrity/
        deduplication/
        cleanup/
        security/
        telemetry/
        scheduler/
        benchmarks/
      docs/
        architecture/
        installation/
        user-guide/
        developer-guide/
        research/
      specification/
      benchmarks/
        fixtures/
        scripts/
        results/
      tests/
      .github/
        workflows/
        ISSUE_TEMPLATE/
      Cargo.toml
      Cargo.lock
      README.md
      LICENSE
      SECURITY.md
      CONTRIBUTING.md
      CODE_OF_CONDUCT.md
      THIRD_PARTY_NOTICES.md
      CHANGELOG.md
      ROADMAP.md
      RESEARCH.md
      BENCHMARKS.md
      DEVELOPMENT_STATUS.md
      AI_ASSISTANCE.md

Avoid unnecessary empty packages.

Keep the repository understandable and maintainable.

Provide clear architectural boundaries.

Use meaningful commits.

---

# 42. OPEN-SOURCE CONTRIBUTION AND LICENSING

Study and appropriately attribute relevant existing projects:

- Zstandard
- OpenZL
- LZ4
- CompactGUI
- DwarFS
- ZipNN
- BorgBackup
- Xet
- Leanify
- FileOptimizer
- BleachBit
- Czkawka
- ClamAV

Do not copy proprietary assets.

Do not claim existing compression techniques as original inventions.

Review dependency and integration licenses before redistribution.

Prefer an appropriate permissive license for independently authored components where compatible.

Provide:

- Installation documentation
- Build instructions
- Architecture overview
- Contributor instructions
- Plugin adapter specification
- Benchmark methodology
- Security reporting process
- Beginner-friendly contribution issues

Do not automatically execute unreviewed community plugins.

---

# 43. FREE BUILD AND DISTRIBUTION

Prepare a public GitHub repository, subject to naming availability and owner authorization.

## GitHub Actions

Configure workflows for:

- Rust formatting
- Clippy
- Rust tests
- Frontend linting
- Type checking
- Frontend tests
- Website build
- Windows native build
- Release artifact preparation

Use applicable free public repository infrastructure.

Apply minimal workflow permissions.

## Windows release

Prepare:

- Supported Windows installer
- Portable application where practical
- Standalone CLI
- Independent recovery utility
- SHA-256 release checksums
- Release notes
- Known limitations
- Supported platform information

Clearly identify unsigned builds if trusted code signing is unavailable.

Never instruct users to disable SmartScreen or antivirus software.

## Public website

Deploy the noncommercial open-source project website through GitHub Pages or another suitable authorized free static hosting service.

Configure correct production asset paths.

Verify navigation and download links.

Do not purchase a domain or enable paid services without explicit approval.

If GitHub access is unavailable, prepare the complete deployment-ready project and exact publication instructions.

Do not fabricate a public URL.

Before publishing, inspect the repository for secrets, private data and inappropriate test fixtures.

---

# 44. PRODUCT DIFFERENTIATION

OmniPack should not become just another compression utility or PC cleaner.

Its competitive differentiation should come from:

1. Whole-computer storage analysis.
2. Read-only storage digital twin.
3. Measured compression opportunity estimates.
4. Real compression duration forecasting.
5. Transparent native compression for compatible files.
6. Adaptive compression strategy selection.
7. Unified compression, cleanup, deduplication and security decisions.
8. Explicit owner approval.
9. Real-time resource monitoring.
10. Portable verification reports.
11. Independent recovery.
12. Specialized file-format adapters.
13. Research-grade benchmarking.
14. Storage economics.
15. Open-source extensibility.
16. Premium minimalist interface.

Validate these distinctions with working implementations and reproducible comparisons.

Do not rely on exaggerated marketing.

---

# 45. RESEARCH AND PORTFOLIO DOCUMENTATION

Create an original research document investigating:

Can adaptive compression selection deliver better storage efficiency and computational performance than a fixed compression strategy across heterogeneous consumer workloads while maintaining verifiable recovery?

Document:

- Research question
- Existing approaches
- Hypotheses
- Experimental methodology
- Benchmark datasets
- System configuration
- Actual measurements
- Failed approaches
- Comparative results
- Limitations
- Future research opportunities

Create AI_ASSISTANCE.md documenting:

- AI-assisted development
- Human-directed decisions
- Reviewed architecture
- Testing contributions
- Learning outcomes

Do not fabricate human authorship or scientific discoveries.

The project owner should be able to explain the core architecture, algorithms and results independently.

---

# 46. FIFTEEN-DAY TARGET DEVELOPMENT PLAN

Attempt the complete specification incrementally.

Prioritize working engineering over superficial feature count.

## Days 1–2

- Repository setup
- Rust core
- Tauri desktop application
- Design system
- Drive detection
- Safety policies

## Days 3–4

- Full PC scanner
- Storage visualization
- File classification
- Actual resource telemetry
- Storage digital twin

## Days 5–6

- General compression backends
- Adaptive strategy selection
- Streaming compression
- Compression calibration
- ETA estimation

## Days 7–8

- Windows native compression adapter
- Native decompression
- Verification
- Recovery
- Optimization job scheduler

## Days 9–10

- Exact duplicate detection
- Cleanup rules
- Owner approval workflow
- Unified optimization plan
- Operation journal

## Day 11

- Microsoft Defender integration
- Optional ClamAV adapter
- Security reporting
- Security precedence rules

## Day 12

- Specialized JPEG and AI model adapter work
- Optional dependencies
- Format-specific tests

## Day 13

- Benchmark laboratory
- Storage economics
- CLI completion
- Desktop refinement

## Day 14

- Minimalist public website
- Real browser compression laboratory
- Documentation
- Genuine screenshots

## Day 15

- Automated testing
- Native Windows testing
- Safety review
- Performance measurements
- Release preparation
- Authorized GitHub publication and website deployment

This schedule is an ambitious target, not a guarantee.

Do not bypass verification to meet a deadline.

If a subsystem remains incomplete, label it accurately.

---

# 47. FEATURE COMPLETION RULES

Maintain a development status table for every feature.

Allowed statuses:

- Implemented and tested
- Implemented but platform testing required
- Experimental
- Unavailable because dependency is missing
- In development
- Planned

Do not mark a feature complete because its UI exists.

Do not replace missing native functionality with fake JavaScript data.

Do not use demonstration values in production views.

Do not create buttons that merely show a fake success notification.

If a feature requires an optional dependency, detect and report its real installation status.

If an operation fails, show a meaningful error.

---

# 48. REQUIRED FINAL DELIVERABLES

Produce:

1. Complete public-repository-ready source code.
2. Working reusable Rust core.
3. Native Windows application.
4. Functional command-line interface.
5. Whole-computer storage scanner.
6. Real-time resource monitoring.
7. Storage digital twin.
8. Adaptive compression engine.
9. Transparent compression backend where verified.
10. Exact archival compression.
11. Independent restoration.
12. Compression duration estimator.
13. Full PC optimization planner.
14. Batch compression execution.
15. Exact duplicate detection.
16. Smart cleanup recommendations.
17. Owner approval workflow.
18. Defender integration.
19. Optional ClamAV adapter.
20. Specialized photo and AI model adapters where verified.
21. Integrity manifests.
22. Recovery interface.
23. Benchmark laboratory.
24. Storage economics calculator.
25. Minimalist public website.
26. Actual local browser compression laboratory.
27. Automated test suite.
28. Architecture documentation.
29. Research documentation.
30. Licensing information.
31. Windows release artifacts when successfully built.
32. Public GitHub URL when published.
33. Public website URL when deployed.
34. Accurate feature completion report.
35. Honest limitations and future roadmap.

---

# 49. FINAL ACCEPTANCE CRITERIA

A successful core release must allow an authorized user to:

- Install or run OmniPack.
- Discover accessible local drives.
- Scan selected folders or the entire authorized computer scope.
- View actual storage measurements.
- View real-time system telemetry.
- Identify eligible compression opportunities.
- Receive a measured, qualified ETA.
- Review an optimization plan.
- Approve a batch compression job.
- Compress eligible files using real supported technologies.
- Monitor actual progress.
- Verify original logical content.
- Restore supported compressed data.
- Review duplicate groups.
- Review cleanup candidates.
- Launch supported antivirus scans.
- Review reported security results.
- Run genuine compression benchmarks.
- Export meaningful reports.

Every available feature must work as documented.

No paid API keys may be required for core functionality.

No compulsory backend may be required.

The application must remain usable when offline, except for explicitly online operations such as updates.

---

# 50. FINAL EXECUTION INSTRUCTIONS

Begin by inspecting the repository and available environment.

Create a short implementation plan.

Immediately begin building the actual product.

Prioritize:

1. Data integrity and user safety.
2. Whole-computer analysis.
3. Working transparent and archival compression.
4. Verification and restoration.
5. Accurate time estimation.
6. Real-time system monitoring.
7. Duplicate detection.
8. Permission-based cleanup.
9. Established antivirus integration.
10. Specialized adapters.
11. Scientific benchmarking.
12. Minimalist UI refinement.
13. Public website.
14. Open-source distribution.

Do not focus exclusively on frontend design.

Do not stop after creating mockups.

Do not waste resources on 3D effects.

Do not sacrifice reliability to maximize feature count.

Build, run, test and inspect the software.

When something cannot be completed or verified, document the actual blocker.

Maintain a functioning repository throughout development.

**Build OmniPack as trustworthy open-source storage infrastructure, not another generic PC optimization dashboard.**

**OMNIPACK — More storage. Same data. Full control.**
