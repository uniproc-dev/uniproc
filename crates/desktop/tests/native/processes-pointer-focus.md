# Processes — explicit pointer and focus suite

Run these checks from an unlocked Windows test session. A separate session or VM can be used. Use the native UI fixture executable and set `GUINEA_UIA_HELPERS` to Guinea's `uia.ps1`. Run `manual/processes-pointer.ps1` with `-Executable`, `-ConfirmIsolatedSession`, and one of `MultiSelect`, `Menu`, `Focus`, `Exit`, `Outline`, `Dismissal`, `GroupMenu`, `Priority`, `Wheel`, `ServiceRefresh`, or `EndTask` as `-Case`.

The script starts a fresh fixture and logs action requests, shell calls and window deactivation. Follow its prompts to perform the gestures in the test session. It reads the foreground window, status text and action log for its assertions. It sends no mouse or keyboard input. The remaining cases in the table are follow-up checks. The private-desktop UIA runner can exercise buttons and other automation peers without focus.

## Compact preview

Launch the same executable in the test session with `UNIPROC_NATIVE_UI_TEST=compact-preview` and wait for `SearchWorker.exe` (fixture PID 42). Check that the pointer is over the compact panel before each click.

1. Left-click the `SearchWorker.exe` row. Its selected-row highlight appears, and the other fixture row remains unselected.
2. Left-click empty space inside the scrollable table, below all rows and above the compact footer (`TableMark::EmptyArea`). The highlight disappears while `SearchWorker.exe` stays visible. Both rows are unselected.

## Full window follow-ups

| Case | Gesture and assertion |
| --- | --- |
| Row selection | With Notepad and a three-process Chrome group, click Notepad and Ctrl-click Chrome. The group and Notepad are selected, with all four PIDs. Right-click Notepad and verify the group-action menu and unchanged selection. Dismiss and Ctrl-click Notepad, then Chrome. Verify that only Chrome remains after the first toggle and the set is empty after the second. |
| Range selection | Select Notepad, Shift-click cmd, then Shift-click Chrome. Verify the range uses visible rows, includes all Chrome members, and shrinks back to Notepad plus Chrome. Start with cmd, Ctrl-click Notepad, then Ctrl+Shift-click Chrome. Verify cmd is retained. A plain click replaces the range. |
| Expanded group | Expand Chrome, select its group row, then Ctrl-click the first member. Exactly the other two members stay selected. Selecting a group paints its block, including child window rows. Selecting one member paints only that member. A press on the chevron selects the group and changes expansion exactly once. |
| WSL selection | Expand Ubuntu and Shift-select from init through bash. Verify all three Linux rows are selected. Ctrl-select Windows Notepad, whose PID equals init's global PID, then Ctrl-deselect init. Verify the three, then two, Linux targets remain distinct from Notepad. A Linux-only right-click shows no process menu and keeps End task disabled. |
| Dismissal boundaries | With a selection, click the table background, then repeat with a press away from the table. Verify all selections clear. Press the table, its open menu, or End task as appropriate and verify those surfaces preserve selection. With a context menu open, a wheel event over the table leaves scroll position unchanged; a click on its backdrop closes the menu without activating the row underneath. On the column menu, an outside press closes it. |
| Process menu | A left click opens no menu. Right-click another row and check that it replaces the old selection. Invoke Suspend/Resume and each priority level via the displayed menu, checking the fake service log for the command and target. Change the selection while the menu is open and verify that an action cannot jump to a different process. Group-only commands target every eligible member and single-member commands are absent or unavailable as in the Rust assertions. |
| Shell and service menu | Check the menu file commands against the fake shell, including repeated executable paths for distinct selected processes. Right-click an expanded hosted-service row and assert the fake service receives the service name instead of a host-PID command. Check Properties against the service executable. For a window row verify the fake shell receives the window handle, and that the row offers no Pin. |
| Pins | Pin Notepad through its menu and verify it is first and listed once, with its executable path stored. Pin a group, turn category grouping off, and check pin ordering and the separator. Exit a pinned process and verify the placeholder is unselectable, offers file actions without End task, then disappears after Unpin. A mixed selection pins all images and a second action after all are pinned unpins all. |
| Sorting and held rows | Click a sortable header, then click it again and check both directions. Keep a group or several sibling rows selected while new samples change sort keys. They retain their row positions. Exit selected and unselected rows and verify only the selected rows remain visible as Exited. A right-click outside an existing selection replaces the selection. |
| Section gestures | Right-click the Apps heading and verify that it stays expanded. Left-click to check collapse and expansion. Drag Apps below the other sections, verify it renders last and keeps its saved rank when reopened. A movement below the drag threshold leaves the order unchanged. Cancel a drag by losing pointer capture and verify the order and persisted ranks are unchanged and the drop line disappears. |
| Column gestures | Drag a movable column past its neighbour and verify both header and row cells reorder and the order survives reopening. Resize a column by its handle and verify that one layout change occurs for the drag. Check that a Name-only table retains its resize handle. Right-click the header and verify the metric choices and More columns navigation. |
| Window restoration | Minimize with a selected row and publish fixture reports while hidden. Check the Processes render trace and actor state during the hidden period. Restore and verify the current rows, the previous selection, and their original window scope. Repeat with the initially hidden full table and a service state change with its menu open and closed. |

The existing Rust assertions remain the reference for cases awaiting a live fixture or exact observation. Accessibility bounds can verify visible row placement. Exact XAML dependency properties, selection paint and private visual layer order need an in-process native probe or a rendered comparison with a defined baseline.

## Checks for the first migration block

| Invariant | Check |
| --- | --- |
| Retry preserves the table and its previous rows, then applies a new sample | Run `processes-reconnect-overlay.ps1` with the private-desktop runner and a 70-second outer timeout. |
| Category grouping, exits, order during selection and app placement | Check the projected section and row order, retained PIDs, zeroed metrics and selection ranges in the UI unit tests. The actor tests independently check report, PID and timer state. |
| End and Suspend target the whole group, priority lists six levels, and the chosen process receives the command | Check the menu entries and actor RPCs in the unit tests. Run `GroupMenu` and `Priority` to verify the native gesture-to-command path. |
| Child rows open in the chevron hit area, Memory sorts both ways and a heading collapses without being selected | Run `Outline`. |
| Left click selects without a menu, the backdrop closes it without selecting the row underneath, and empty space clears selection | Run `Dismissal`. |
| An open menu takes wheel input | Run `Wheel`. The script enables a long fixture list and samples the table's scroll position with the popup open and after dismissal. |
| The full table can start hidden and waits for presentation | Start the real window with presentation false. Verify incoming actor rows before the first table render. Present the same window and verify the table and latest rows appear. This needs a fixture switch for initial presentation. |
| A hosted-service menu responds to reports and a closed menu adds no render | Run `ServiceRefresh`. Check Start and Stop swap enabled states for Windows Audio, then count Processes renders by report cause after closing the menu. |

## Native row and cell construction probe

Build `cargo build --locked -p desktop --example processes_render_probe`. With the Guinea private-desktop launcher, use `target/debug/examples/processes_render_probe.exe` as the executable and `processes-cell-construction.ps1` as the scenario.

The probe starts with nine realized fixture processes. It records `processes_probe.row_view` and `processes_probe.cell_view` with cell counts by column. It asserts zero constructions after an equal report, a header-only update and a sort of unchanged rows. A CPU change must rebuild a strict subset of rows. A network-scale change must rebuild more Network cells than Name cells, while a network-unit change must rebuild Network cells and leave Name, CPU, Memory and Disk cells alone. The scenario checks both CPU readings through UIA and returns the span counts in its output.

A private-desktop key trace attributed the original sort regression to `section/background-third-party`. Sorting requested the same nine process keys in a different order and rebuilt zero process cells. The existing section heading rebuilt all six cells because accumulating GPU percentages in `f32` changed its total by one bit. The section now accumulates percentages in `f64` and converts them when creating the row. The grouping unit test compares the two headings for exact equality. A second private-desktop run measured zero row and cell constructions on sort.
