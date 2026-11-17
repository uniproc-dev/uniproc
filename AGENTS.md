# AGENTS.md

## What this is

Uniproc is a task manager for Windows 11 and WSL: processes, services, machine metrics,
WSL distributions. The UI is WinUI 3, driven from Rust through `windows-reactor`, with
`guinea` on top for routing, features, actors and reducers.

Uniproc reads nothing heavy itself. Numbers come from two out-of-process agents over
capnp-rpc (`ogurpchik`):

- **the Windows service** (`uniproc-windows-agent`, LocalSystem, session 0) — processes,
  services, machine;
- **the Linux agent** inside a WSL distribution (`uniproc-linux-agent`, eBPF) — Linux
  processes, containers, the WSL machine.

Windows is the only target. No `cfg(windows)` gates, no fallbacks. "Linux" in the code
means the WSL agent the Windows host talks to.

Taskmgr is the reference for what to show, not for how it gets it wrong: where it is wrong
we show the right thing.

## Crates

| crate | owns |
|---|---|
| `app-contracts` | What domain and UI agree on: rows, states, reducers, messages, actions. No behaviour, no platform calls. |
| `domain` | Behaviour. One module per feature: actor, installer, settings, platform code. |
| `ui` | Views. Pages, widgets, theme, formatting. Reads state, dispatches actions. |
| `context` | Icon and metadata extraction from executables, packages and windows. |
| `desktop` | The binary: routes, layouts, page wiring, tracing, test fakes. |
| `xtask` | Dev tasks. |
| `service-fixture` | Dev-only neutral SCM service for Services action e2e and manual checks. |

`desktop` → `ui` → `app-contracts` ← `domain`. `ui` never depends on `domain`.

`desktop` is scaffolding and will be rewritten once guinea settles; keep it working, do not
polish it.

Tables use native Views through ItemsRepeater and ScrollViewer in `ui::widgets::table`.
Table row backgrounds and headers share `widgets::table` helpers; selection indicators
and keeping selected rows in place live in `widgets::selection`. Desktop `table_events`
connects page selection and menu dismissal to window events; native menu appearance
lives in `menu`. Expansion content and actions belong to each page. Activity has no
header; do not add one for parity. WSL distribution names have no agent-status dots.
Services columns are catalogued by `ServiceColumn::ALL` with stable ids and default
visibility and widths. The overview and settings page use that same catalogue;
`ServicesSettings` persists visibility, widths and order. `ServicesArea` owns the feature
across both routes. Service startup type, account and control capabilities come from
the Windows service, never from SCM calls made by the UI.
The Processes overview is a layout and installs ServicesFeature for actions on hosted-service rows.
Its table reads ServicesState only while a service menu is open; ProcessesFeedback
owns failure feedback and its state subscriptions separately. Unrelated service reports
must not rebuild the process table. The grouping cache refreshes existing Windows groups
when input PID order, names, categories and console ownership are unchanged; topology or
layout changes rebuild them. CPU sorting caches comparison keys and retains hysteresis. Processes supports Ctrl toggling,
Shift ranges in visible row order and Ctrl+Shift additive ranges. Right-clicking an
already selected row keeps the set. Selected PIDs (Windows and WSL separately) are
published atomically by ProcessesActor. Groups resolve to their current members;
Windows bulk actions deduplicate PIDs, skip protected or exited processes and apply
file actions to every eligible process, including repeated executable paths.
Successful End actions retain each selected target for one second, then remove it
from the selection. User selection changes invalidate pending release timers and
in-flight action replies; other selected targets survive partial failures. Natural
exits retain the existing selected-row behaviour.
Bulk pinning pins all images unless all are already pinned, in which case it unpins
all. WSL retains its existing lack of process actions.
Processes persists its view mode separately from category grouping: Apps aggregates
same-name processes, List keeps individual Windows processes, and Tree uses parent
PIDs and creation times from service reports. Category grouping, pins, section order
and collapse apply to all modes. Parent edges stay within their current section;
missing/reused parents and cycles become roots rather than dropping processes.
Tree rows retain their own metrics and process actions. WSL keeps its existing
environment hierarchy because the current Linux report exposes no parent PID.
Both pages use `widgets::service_menu` and the Services actor for Start, Stop and Restart;
process termination is never substituted for an action on a hosted service.

## A feature

| layer | file |
|---|---|
| contract | `app-contracts/src/features/<f>/{model,state,messages}.rs` |
| behaviour | `domain/src/features/<f>/actor/{mod,actions,events,tasks}.rs`, `install.rs` |
| view | `ui/src/pages/<f>/` |
| wiring | `desktop/src/pages/<f>/page.rs` or a layout in `desktop/src/layouts/` |

- **State** is a `#[reducer]` over `<F>Msg`. Only the feature's actor sends `<F>Msg`,
  through its `Push<State>` port.
- **Actor files**: `actor/mod.rs` owns the actor, its declaration and coordination;
  `actions.rs` handles user actions, `events.rs` handles incoming data and task results,
  and `tasks.rs` performs background work. Omit files with no role in the feature.
  Selection, pending work, epochs and publication remain with the actor. Row building,
  sorting, rate calculations and group rules live in the feature's own subject modules.
- **Shared Windows operations** live in `domain/src/platform`: `shell` opens files,
  launches programs and controls windows; `executable` resolves a service command line.
  Processes, Services and System use these operations through their own dependency
  parameters. Services receives `ServicesDeps`, not another feature's dependency bundle.
  Shared machine summaries belong to `app_contracts::machine`.
- **Actions** are `#[derive(guinea::Remote)] #[remote(action)]` structs. The view
  dispatches them; the actor handles them.
- **The installer** (`#[installs]`) builds the state with `cx.state::<S>().driven_by(..)`,
  starts timers with `cx.every(..)`. The actor declares bus subscriptions in `subscribes`
  and publications in `publishes`; its handlers use `In<Actor, Message>` and `cx.task()`.
  Long-lived work belongs to the installation scope; dropping a source handle does not
  stop it. The bus belongs to the application tree, not the process.
- **`<F>Deps`** (`ProcessesDeps`, `WslDeps`, `SystemDeps`, `AgentLinkDeps`) is what the
  installer calls into the platform with. `Default` is the real thing; tests swap fakes.
  The `Platform` plugin in `desktop/src/platform.rs` declares these values in `provides`;
  its parameters select real platform functions or test fakes. A page or layout receives
  its dependency as an injected `install` argument and passes it as feature
  parameters; the installer reads `cx.params()` from `Install<FDeps>`.
  It is not route params. `StorePlugin` automatically publishes the settings `Store`,
  which is injected explicitly into feature installers. No `provide` or service lookup.
- **Where it is installed decides how long it lives.** A page's own state goes in the page
  or in the area layout above it (`ProcessesArea`, `SystemArea`), never in `Shell`: the
  shell installs only what the shell itself shows (the sidebar). A separately mounted
  part has its own feature (`SidebarCharts` → metrics, `Connecting` →
  agent link); window-wide state (settings) is in `MainWindow`. 
  App-lifetime features use `feature!` and a `#[installs]` function taking
  `&mut FeatureBuilder`. The application function in `desktop/src/app.rs` installs
  them (`agents`, `activity`) with `app.install::<F>()`, builds plugins with explicit
  configs and returns the initial WinUI `Window`. `provides` outputs are published by
  guinea only after their installer succeeds; use returned values for startup wiring.
  App state is claimed with `app.state` and listed in the feature's `exports`.

Routes are a `Routable` enum in `desktop/src/routes.rs`. Layouts explicitly mount their
children and select routes with `cx.outlet`. `MainWindow` is the root; the
last route survives a restart, see `route_memory.rs`. It owns the window (size, backdrop,
theme, colour scheme) and holds `Shell`, which draws the title bar and navigation.
Settings has its own area and nested Overview/Compact routes. Compact view settings
use a native screen diagram with four edge-centered positions, plus transient or
shortcut-only visibility. `CompactFeature` is application-lived, so both windows
observe its choices. The compact table uses its own `compact` settings namespace,
including independent pins; the full table and CPU participant menus keep `processes`.
Column defaults for the compact profile show only Name, CPU and Memory. Settings writes
refresh the visible compact table without replacing its row/selection state. The footer
gear opens Settings > Compact view in the existing full window through an application
navigation event, without creating a window bus. Theme and units continue using the
general settings namespace.
Compact monitor policy defaults to keeping the panel's current monitor. The optional
active-window policy captures the foreground monitor when Show/Toggle is invoked,
before queuing window work, and retargets only when showing a hidden panel. The native
host refreshes work-area geometry, DPI-dependent noise and shadow without remounting
the process table; changing the saved policy alone does not move a visible panel.
The compact shortcut is persisted as Guinea's `HotKey` and registered once by
`CompactFeature` through a recovering, reactive Guinea global-hotkey binding.
Its application subscription toggles the named panel, including before first creation.
Registration conflicts retain the previous effective combination and appear in settings.
The native shortcut editor adapts PowerToys' ShortcutControl and KeyVisual; attribution
and its MIT license live in `assets/ui/powertoys-shortcut-*`. A scoped keyboard hook
captures only while its dialog recorder has focus in this application's foreground
window, and is released on focus loss or teardown. Its Win32 bindings are generated
by `xtask bindings` from `desktop/src/shortcut_capture/bindings.txt`.
Shell persists route changes through its existing navigation subscription; remembering
the last route does not subscribe or redraw MainWindow.
The shell mounts parts (`desktop/src/parts/`) for its footer and overlay. They redraw
on their own: a machine sample redraws `SidebarCharts`, not the shell or the page.
Sidebar CPU and GPU charts show available package/core temperatures from the existing
report stream, excluding GPU hotspot and VRAM readings. Missing readings stay absent;
disconnect clears them. GeneralSettings persists `monochrome_navigation`; the Appearance
switch is labelled Task Manager like and uses native FontIcon glyphs for matching
Task Manager entries, with 16-DIP icon boxes in that mode. Color navigation keeps
18-DIP icon boxes, updated by the Shell effect when the mode changes. WSL and System keep monochrome
SVGs; the switch does not change other application icons.
Color navigation uses apps-28 for Processes and data-bar-vertical-ascending-20 for
Performance, and data-scatter-32 for Activity. Color navigation rotates original SVG hues in HSL toward the Windows
accent while preserving saturation, lightness, gradients and opacity when
GeneralSettings.accent_navigation is enabled. It defaults to false and otherwise uses
the original SVG colors. Settings always keeps its original colors. The Appearance
switch is disabled while monochrome navigation is active, retaining its saved choice. Each artwork caches only its latest accent image. WSL uses the same
head motif in monochrome. Asset sources and adaptations are recorded beside the SVGs.
`ProcessesArea` is mounted with `.keep()`: leaving it
puts its scope to sleep instead of tearing it down, so coming back shows the rows at once.
Asleep, its timers and bus subscriptions are paused; `cx.on_wake` is where a feature
catches up (Processes resets its rates and asks for the service state).
Ordinary tasks can finish and deliver replies while asleep; sleep is not cancellation.

Window presentation is separate from route sleep. MainWindow installs
`WindowPresentationFeature` and observes `on_window_presented` once in its installer.
Visible and not minimized means presented; focus and occlusion do not change it.
Heavy leaf views read `WindowPresentationState` before report state and return an
empty native subtree while hidden. This removes chart Mount timers and table Views,
while keeping their Guinea page state and data features alive. Layout mount/outlet
passes continue, including ProcessesFeedback. On restore, views read the latest
shared data and rebuild. Activity continues recording all events while its view
projection is paused, then publishes a fresh view on restore. Harness-only standalone
pages install the same presentation feature with a manual source.


## Agents

`domain/features/agents` owns the connections: one `GenericAgentActor<B>` per backend
(`WindowsBackend`, `WslBackend`), with `ConnectionMachine` as its state machine.

- Connecting: one attempt per window (`connect_attempt_secs`, 3 s). After 5 failures the
  state is `GaveUp`, and attempts continue. A service too old to `watch` is `Outdated`, also
  retried. A connection lost before one window has passed waits out the rest of it.
- Data is pushed, not polled: once connected the actor runs the backend's streams with
  `cx.task().pour`. Backend operations receive the actor's `AsyncContext`; reports
  land on that application's bus as `WindowsReportMessage`,
  `WindowsMachineSample` and `RemoteScanResult`; features subscribe to what they need.
- Windows: `WindowsFeed` and `windows_report::Reports` turn the service's lists and columns
  into `WindowsReport`. The service runs in session 0 and cannot see user windows; those
  come from `domain/features/processes/windows_scan.rs`, in-process.
  VM hosts use raw working set for the Memory column. Raw `working_set_bytes` is preserved.
  Ordinary Windows processes retain the private-working-set policy. The UI does no
  memory-map walking or deduplication.
  `WindowsMachineStats::temperatures` carries the service's LHM snapshots for CPU, GPU
  (including exposed VRAM sensors), memory and storage. Hardware and sensor IDs are LHM
  identifiers; names are presentation only. Backend and device availability are explicit,
  and an absent reading is not zero Celsius. The service owns the native bridge, polling
  and stale-data detection; the UI never loads LHM or reads hardware itself.
- WSL: uniproc starts the agent through `wsl.exe` (distro and path from `AgentSettings`)
  and connects over vsock. `linux_report::LinuxReports` applies `watch` updates (full,
  delta against a `baseEtag`, unchanged); anything it cannot apply asks for a resync.
  Disk is the agent's file I/O (`fileRead/WriteBytes`), not the block layer.
- When the service does not answer, the splash offers "Open monitor in process" after 5 s.
  The monitor in process is the same Windows agent reached another way: `agent_link`
  publishes `RunWindowsAgentInProcess`, and the Windows agent actor switches its source
  from the service to `AgentBackend::connect_in_process` (`Agent::local()`, the same
  `WindowsClient` and `WindowsFeed`), runs the same streams and announces the same
  transport. It stays in process for the rest of the run and answers with
  `WindowsAgentInProcess` (`Running`, `NotElevated`, `Failed`); a start that fails hands
  back to the service. A switch bumps the actor's epoch, so answers and timers left from
  the old source are dropped. `agent_link` itself holds only the splash: the offer, the
  elevation and the restart.
  `Local` needs an elevated uniproc. Without it the button carries a shield and restarts
  uniproc through `runas` with `--in-process --after <pid>`, then closes this window; the
  new copy waits in `main` for that pid to exit (the single-instance lock is the old
  copy's until then) and starts the monitor at once. A refused UAC prompt leaves things
  as they were. `AgentLinkDeps::elevation` is that platform side; tests fake it.
- Actions on processes and services are an RPC: `WindowsActionRequest(action)` answered
  with `ActionOutcome`, asked through `agents::actions::request`. Only `WindowsActions`
  answers. It hears the current transport (`WindowsTransport::Connected`, announced by
  the Windows agent actor on connect, `Lost` on loss), whichever source it came from, and
  calls `act` on it through `ActsOnWindows`. Guinea allows
  one answerer per request type and panics on a second; with none, the request fails
  at once without being published. Page tests that act fake the service with
  `h.bus().answer_fn`, keeping the returned subscription for the test's lifetime.
- Uniproc never offers to end or suspend itself or its service (`ProcessRow::is_monitor`).
- Process starts and exits are `WindowsProcessEvents` (a history on connect, then live
  batches), keyed by `ProcessInstance` (pid, sequence), from the service's
  `watch_process_events` (or the monitor in process). `activity` keeps the log for the
  whole run; batches only record, a 250 ms flush publishes the view, and the view builds
  full rows only for the newest 200. The Activity list virtualizes those rows
through a keyed ItemsRepeater; its key revision changes with ordered instance keys.
ActivityArea is kept across navigation and owns ActivityWatchFeature's clocks,
which pause with the area and refresh immediately on waking. The log remains
app-lifetime. Activity supplies Scatter with an owned, resumable series-major
cursor over immutable pieces and enables a soft 4 ms frame budget. The widget
owns offscreen rendering, keeps the last completed front, and retains only the
latest pending snapshot while a job finishes. No custom renderer lives here.
Activity's chart mounts after a one-shot native Rendered callback
registered after the initial scene commit, followed by a cancellable low-priority
UI message. This protects the first core UI frame, not GPU/DWM present timing;
the soft budget does not bound all native or layout work. Measurements are in
`diagnostics/activity-navigation/20261107/RESULTS.txt`.

UI text says **service**, never "agent".

Performance has CPU and memory views under `Route::Performance`.
Desktop pages live in per-feature directories: `mod.rs` declares and exports,
`page.rs` wires the main page, and settings/feedback/operations stay beside it.
Performance's layout only selects the resource and section and mounts its children.
Resources owns the mini charts; kept Cpu and Memory children own their chart handles
and read shared metrics independently. Cpu owns brushing, hover, composition demand,
process actions, pins, menus and feedback. It can also be mounted directly without
Performance. The section is a native view context, not a remount key or window bus.
Its resource list has its own Performance header on the left; the right header
contains a native SelectorBar for Overview and Details. The selected resource
and section are page-local fields retained by keep. Selector changes are read
by native item index through the desktop bridge, never keyed by translated text.
CPU Details currently contains only Temperature and Power charts. CPU identity
and instruction metadata are intentionally not shown. Power is an optional
reading in watts from the Windows service's coherent LHM snapshot through SDK 0.32.
The adapter preserves zero, rejects invalid values and keeps unavailable readings
absent. The page shows no-data feedback when unavailable. Do not replace actual
CPU package power with TDP/frequency estimates. Multi-package completeness and
stale-data handling belong to the service.
The CPU package temperature chart uses a bounded shared MetricsState history,
with unavailable readings clearing it rather than becoming zero Celsius.
Disk and Network are separate section headings in its resource list, without charts
or selection behaviour yet. Shell installs one `MetricsFeature` for both Performance
and SidebarCharts. Its bounded histories and latest performance sample live in
`MetricsState`; both surfaces read the same buffers from the existing Windows streams,
without another scan or timer. Performance uses `.keep()` to preserve its selected
resource and chart handles across navigation. Shared collection continues while the
page sleeps; returning immediately shows the latest sample and existing history.
Histories reset on service disconnection; charts show the last 60 seconds.
Line charts use monotone interpolation without overshoot, with smooth live
movement capped at 30 FPS. Main CPU charts show total utilization without a
separate kernel overlay or legend. Rendering stays in
guinea-widgets; consumers do not draw their own chart surfaces.
Physical memory usage and commit are separate measurements. Temperatures come from
the service's temperature sample; unavailable sensors do not become zero readings.
CPU identity comes from `WindowsMachineStats::cpu_name`, independently of temperature
backend availability. Per-core readings use the service's LHM `CPU Core #N` sensor names,
not logical processor indices; package and aggregate sensors stay separate. Unknown
sensor layouts remain ordinary named readings. CPU package temperature appears beside
Utilization and Speed in the left statistics block, without core-average or maximum
summary rows. Hardware properties stay on the right. There is no core grid or bottom
status bar. The statistics use independent content-sized columns per row:
Utilization/Speed/Temperature, then Processes/Threads/Handles, then an independent Up time block.
The shared metrics state retains total and kernel CPU histories with the same sample timestamps.
CPU inventory, system-wide process/thread/handle counts and uptime come from the
service. Optional groups and individual inventory fields remain unavailable when absent;
maximum frequency is never substituted for base frequency. A present hypervisor is
shown as Enabled; otherwise firmware virtualization status is used.

CPU Overview is also the process-range inspector. It always uses the shared MetricsState
CPU history and the same monotone chart publisher, native frame, fill, live movement
and spacing. A committed brush replaces the overview information beneath it with a
native process table; the graph and table share the available height. CPU Overview
uses the same star-sized plot and information rows with and without a selection,
so replacing statistics cannot move or resize the graph. The participant table
uses standard row surfaces and text, a compact header, non-resizable numeric columns,
and whole-row linked highlighting. Average is measured natively from its localized heading and the maximum formatted
percentage, so CPU time stays beside it without a fixed Average width. The selected period sits beside the graph's history-start
label. No inspection footer consumes table space; incomplete row metrics carry
a lower-bound marker. PressedAway
clears the range and restores general information unless persistent composition is enabled. The graph and participant table
are selection keepers. There is no separate Processes section, sampling control,
selection instruction or Clear button. Charts fill available space with a 320-DIP
minimum width and 180-DIP minimum height; the right pane has no outer vertical scroller.

ProcessChartFeature is application-lived and installed before connections. It
records executable CPU by case-insensitive image path, falling back to the name.
CPU Overview holds a separate CPU-only SDK watch at its stored interval, minimum
100 ms. Details, other resources, navigation and minimization release fast demand.
Ordinary reports supply background history. Histories stay in RAM, with no added
database. Existing settings retain the sampling interval and executable registry.
The registry expires absent executables after 24 hours; it does not restore history.

Process rates and the total use matching machine/process counter deltas and the
sample's monotonic clock. CPU time in the table is calculated using measured machine
CPU capacity, not the requested cadence or an assumed fixed processor count. First
samples and regressing counters are unavailable. Unknown data and disconnects are
gaps. Detailed process runs and machine intervals are bounded to 4096 entries.

CPU brush starts may also use 20-DIP horizontal gutters beside the plot, with the
same height as the plot. The widget owns coordinate conversion, capture and
clamping. Its host is a selection keeper and extends beside a decorative frame;
the actual plot rectangle stays unchanged. Table and information areas are not
selection hosts. Every layer, including Other and Unattributed, has a curve along
its cumulative upper boundary on the shared reference grid. All points are retained for Monotone
tangents, while per-series clipping limits those lines to the selected period.
The total curve remains unclipped.

The CPU graph context menu offers Always show processes, persisted in ProcessChartSettings.
With no explicit brush, this mode composes the live visible 60-second window and keeps
the participant table visible. A brush freezes inspection as usual; PressedAway removes
only that brush and resumes live composition. Selected period and effective composition
period are separate: a live full-window composition must never freeze the chart or
be echoed into native X selection. Live layers use the full retained reference
points with no additional temporal clip, sharing the total curve's moving viewport;
only an explicit brush clips layers and their outlines. Heavy live composition runs only while CPU Overview
is active and the window is presented.

CPU participant rows use the same `widgets::process_menu` as Processes. Performance
installs ProcessesFeature in its own kept scope for current process actions, with
an empty window enumeration because this menu needs no user-window scan. Main chart
views read its rows only while a menu is open; action failure feedback is a separate
mounted part. Executable matching ignores path case and keeps different paths
separate. Exited executables retain file actions and the shared Processes pins.

X brushing comes from guinea-widgets. Only Ended/Cleared commits the selected range;
ordinary view updates never echo an old controlled selection into an active drag.
The displayed range freezes while recording continues; clearing returns to live data.
Composition runs in background work with one running and one latest pending request.
Immutable imbl histories share chunks, and epochs reject obsolete period results.

The four individual consumers are ranked for the entire period. During live
composition, existing individual layers retain their
order until a challenger exceeds the weakest participant by both 15% and a
0.3-percentage-point contribution over the displayed window. An explicit brush
starts a fresh ranking. Other consumers
share one layer; unattributed load is the positive difference from the original
machine total. Counter excess is reported, never normalized away. The native table
lists participants with CPU time, average load, Peak and matching swatches. Peak is
the maximum measured aggregate executable load in the displayed period, using raw
counter intervals rather than interpolated curve values. Idle intervals do not
dilute it; values outside the brush are excluded. Missing process
data produces explicit incomplete feedback and lower-bound CPU-time, average and Peak
values, displayed with >=. Average uses only the sampled intervals in which an executable is alive; known
idle readings remain in that denominator. Time before start, after exit and
between restarts is excluded. Hovering a
row or band links the two by stable ID. Table rendering uses the existing native table
helper; all area-between drawing, temporal clipping, hit testing and highlighting
belong to guinea-widgets. MetricsActor publishes the timestamp and source report used
by the shared CPU history; composition bands use those same points and monotone
interpolation. Fast CPU counters determine period statistics, not a second total curve.
The painted X window and source points freeze during inspection. No custom
chart renderer or executable heatmap remains in Uniproc.

Product ideas not yet implemented are recorded in `BACKLOG.md`.

## UI

```
ui/src/pages/<name>/
  mod.rs          modules and re-exports only
  page.rs         the page view
  <sub>.rs        a second page sharing this page's components (processes/settings.rs)
  marks.rs        the page's marks
  components/     private to the page
```

- Nothing in one page's `components` is reachable from another page. What two pages share
  goes to `widgets/`; what one page uses stays in its `components`.
- Views get `&L10n` and a `Palette` from the desktop page, which calls `use_tr(cx)` and
  `Palette::of(..)`; ui views have no `cx`.
- Marks (`#[derive(guinea::Mark)]`) are how tests find things. Add one when a test needs it.

### Theme

`ui/src/theme/`: `space`, `size`, `radius`, `opacity`, `palette`.

- A token is a value that must match **between** components. Arithmetic inside one
  component stays a local constant in that component.
- System brushes: `ThemeBrush` where it has one. The pinned reactor has only eight, so the
  rest of WinUI's named brushes are in `Palette`, light and dark, until the reactor exposes
  them. Never a bare colour constant: it has one value for both themes.
- Type: the factories in `widgets/text.rs` (`text`, `caption`, `body_strong`, `body_large`,
  `subtitle`). They are the only place with `.font_size(..)`.
- Bytes, rates and percents are formatted in `ui/src/format.rs`.

### Localization

`locales/en/` mirrors where a string is shown: `common.ftl`, `layouts/shell.ftl`,
`pages/<page>.ftl`, `widgets/<widget>.ftl`. `taskmgr.ftl` holds strings taken from
Taskmgr's own resources by `cargo run -p xtask -- l10n-taskmgr`.

- Ids are global; the file-name prefix is the namespace (`processes-col-name`).
- Do not share a string because two surfaces spell it the same in English.
- Sentences, counts and separators are composed in Fluent, not with `format!`.
- Never use a localized string as a key. Persisted enums have `id()`; display goes through
  a label function.

## Settings

Open settings with `StoreAccess::try_settings` and return opening errors from
installers and startup through `Result`. `Store` is a required dependency;
do not hide missing settings behind optional injection or use panicking `settings`.

Settings are `#[amethystate(prefix = ..)]` structs per feature, stored by
`guinea-plugin-store`. There are no users yet: when a key changes, drop the old one; no
migrations or compatibility shims for old local data.

## Generated, do not edit

- `app-contracts/src/icons.rs` and the l10n accessors — `app-contracts/build.rs`, from
  `icons.gui.toml` (+ `icons.vendor.gui.toml`) and `locales/`.
- Icon SVGs: fetched by guicons into `.cache/guicons/`, pinned by `icons.lock`. Both are
  committed.
- App metadata — `desktop/build.rs`, from `app.toml`.
- `<crate>/src/bindings.rs` in `context`, `domain`, `ui`, `xtask` — `cargo run -p xtask --
  bindings`, from `bindings.txt` next to it; an xtask test fails when one is out of date.
- `desktop/src/window_press/bindings.rs` and `desktop/src/frame_ready/bindings.rs` — `cargo run -p xtask --
  winui-bindings <winmd dir>`, from `bindings.txt` next to it. The WinUI metadata is
  `crates/tools/reactor-metadata/winmd` of a windows-rs checkout at the commit
  `windows-reactor-pre` was published from; without the argument the command names that
  commit. That commit is not always on GitHub; the last upstream commit to change the
  directory before it has the same files.
- Anything under `target/`.

## Tests

`cargo test --workspace`. Behaviour is proved by tests, not by clicking through the app.

- UI behaviour: guinea harness tests in `desktop` (`#[guinea::test(iterations = ..)]`). They run in
  parallel; a test that touches a fake's statics takes its key: `exclusive = "agent"` for
  `test_agent`, `exclusive = "system"` for `test_system`.
  A page: `h.install::<F>(..)` + `Mounted::mount_at(h.child(), ..)`. The real tree:
  `h.app(|app| crate::app::with_fakes(app, deps))` (in-memory store, fake agent) and
  `Mounted::from_window(h, window)`; read and drive it with `state`, `dispatch`, `route`,
  `is_mounted`. No probe pages.
- Fakes: `PlatformDeps` parameters of the same `Platform` plugin as production;
  `test_support::install_with` installs it with an in-memory store and localisation.
  Keep the returned `Store` for assertions, rather than looking it up from the harness.
  `test_agent.rs` is a fake Windows agent
  (`FakeAgentFeature`, switches for up, outdated, dropping); `test_system.rs` for the
  System page.
- Time is virtual: `h.advance(..)`, then `settle()`.
- Don't test guinea, the harness or the reactor; don't keep snapshot lists that change with
  every feature.
- `app::tests::application_declarations_are_valid` checks the linked application graph
  through `guinea::app::validate_declarations`; harness installation alone does not run
  this global check. Production and tests share one provider declaration per type.

## Running

- `cargo run` (or `cargo rdesk`) starts the app; the Windows service must be installed and
  running. `cargo ragent` waits for a manually started service, then runs the app.
- `cargo run -p xtask -- agent-check [--wsl]` runs `domain/examples/agent_e2e.rs` against the
  live agents.
- `cargo run -p domain --example temperatures` checks the live Windows service for 30 s,
  prints its temperature devices and sensors, validates IDs and finite readings, and
  fails if no actual temperature arrives. Unsupported devices can remain unavailable;
  this probe does not require every machine to expose every sensor category.
- `cargo run -p domain --example cpu_power` checks the live Windows service for 30 s,
  prints actual CPU package watts through the production adapter, validates finite
  nonnegative values and fails if no actual power reading arrives. Zero is available;
  unsupported, warming up and stale sensors remain unavailable.
- `cargo test -p domain live_cpu_watch_changes -- --ignored --nocapture` checks the
  real CPU-only subscription at 100 and 500 ms, prints actual intervals and verifies
  that its projection does not request memory, GPU or temperatures. It needs the
  running Windows service; it does not control processes or restart the service.
- `cargo run -p xtask -- test-service install` creates `Uniproc.UiTest`: a stopped,
  Manual, LocalService fixture with no background work. `test-service remove` removes
  only that fixture after checking its executable. Both require administrator rights.
  The executable is deployed in `%ProgramData%\Uniproc\ServiceFixture`; LocalService
  receives read/execute only on that fixture directory and executable.
- `cargo run -p xtask -- services-e2e` requires administrator rights and the real Windows
  monitor. It builds the fixture and runs the ignored `services_scm_e2e` harness test:
  Start, Restart and Stop go through ServicesActor, WindowsActions and real IPC to SCM;
  SCM state/PID and returned report metadata are checked. Real IPC uses a separate
  wall-clock runtime; the harness receives completed real results. Each run creates a
  unique temporary service and removes it with an owning guard, including on panic.
- Logs: plain text on stderr, and one JSON object per line in `run_desktop.log` (`ts`,
  `level`, `target`, `cause`, fields), recreated on every start. Debug builds write it in
  the working directory; release builds in `%LOCALAPPDATA%\<app name>\logs\`.
  `trace-scopes.toml` configures scopes.
- Environment (debug builds):
  - `UNIPROC_AGENT_PIPE=<name>` — another Windows service pipe name.
  - `UNIPROC_NO_DEVTOOLS` — don't launch guinea devtools.
  - `UNIPROC_PROCESSES_PREVIEW` — open the existing Processes table in a 600×400 window without the shell, page header, status bar or CPU graph.
  - `UNIPROC_PROFILE_PROCESSES` — start at Processes for unattended profiling, without changing the configured start page.
  - `UNIPROC_PROFILE_ROUTE=<saved route id>` — start a debug run at an existing route, such as CompactSettings, without changing the configured start page.
  - `UNIPROC_SYNTHETIC_AGENT=<n>` (+ `UNIPROC_SYNTHETIC_UNIQUE`, `UNIPROC_SYNTHETIC_JITTER`) —
    a generated Windows report of `n` processes instead of the service.
  - `dhat-heap` feature + `UNIPROC_DHAT_FILE` — heap profile.

For correlated CPU and Guinea recordings, install `guinea-profile` with
`cargo install --locked guinea-profile`, build Uniproc with symbols and run
`guinea-profile record -- <uniproc.exe> <args>`. The desktop attaches the Perfetto
recorder to the application's current sink before installing features and finishes
it after WinUI shutdown. Without `GUINEA_TRACE_FILE` no recording is created.
Use `guinea-profile view <recording-directory>` to reopen a recording. Keep ordinary
build settings unchanged; profiling builds must override `/DEBUG:NONE` to produce
PDBs. Windows recording requires Windows Performance Toolkit; the initial Perfetto
UI build requires WSL. Follow `D:/projects/guinea/tools/perfetto/AGENT_GUIDE.md` for
recording and interpretation.

Build the desktop with `--features trace-allocations` to record Rust allocations
and attribute them to Guinea operations. This installs Guinea's allocator and
allocation profiler before the application host starts. It can be combined with
`dhat-heap`: one Guinea allocator wraps DHAT's allocator. Allocation instrumentation
adds overhead; use matching features when comparing recordings. Native WinUI/COM/GPU
allocations are outside the Rust allocator's coverage.

## Dependencies

Ignat authorizes publishing tested changes and release tags needed for the work
he has requested. Do not ask for separate approval for each routine release of
Uniproc or the coordinated stack. Complete the repository's checks and publishing
workflow, coordinate with its owner, and report the actual published commit/tag.
This standing instruction was explicitly clarified on 2026-11-13.

- Our crates come from two organisations: `guinea-rs` (guinea, guinea-plugins, guicons,
  amethystate) and `uniproc-dev` (the agents, `uniproc-protocol`, `ogurpchik`). Each repo
  has its own owner; problems found there are reported to it, not patched here.
- No `windows` crate: each crate generates the Win32/WinRT items it calls with
  windows-bindgen 0.100 over `windows-core` 0.100. The reactor crates come from crates.io
  (`-pre`).
- CI: `.github/workflows/deps.yml` calls the shared `guinea-rs/.github` workflows
  (cargo-deny with `deny.toml`, one version of each of our crates, a weekly issue listing
  newer tags). Dependabot ignores our own crates; those are bumped by hand.

## Code style

- No comments in code. Rationale goes in the commit message or here.
- Import types and functions used in bodies instead of repeating fully qualified paths.
  Keep qualification where it resolves a real name collision or identifies a derive macro.
- Follow `rustfmt.toml`; expand branches and keep separate operations on separate lines.
- Separate semantic blocks with blank lines: subscriptions, state reads, calculations,
  view construction and context wrapping. Keep related short operations together;
  `rustfmt` alone does not establish these boundaries.
- Destructure messages in a handler's signature.
- Constants that belong together live in a namespace (`impl Pace { const Report: .. }`).
