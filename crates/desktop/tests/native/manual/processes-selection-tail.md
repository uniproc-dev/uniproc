# Processes selection and tree follow-ups

Run on a separate Windows test VM with the same fixture and guards as the
[Processes pointer suite](../processes-pointer-focus.md). These checks use the
existing pointer gestures. The UIA [view modes scenario](../processes-view-modes.ps1)
separately covers the settings controls, table remount and collapsed tree.

```powershell
./processes-selection-tail.ps1 -Executable $fixture -TestComputer $vmName -Case Positions
```

The launcher prints the report control file and action log. Use one case per
fixture and compare the observations below. It sends no input.

| Case | Observable check |
| --- | --- |
| Ctrl | Click Notepad, Ctrl-click Chrome, then Ctrl-click Notepad. With only Chrome selected, Ctrl-click Chrome again. The selection status and highlights disappear. Recreate the multi-selection, right-click a process outside it and verify only that row is selected and its single-target commands are shown. |
| Positions | Select Notepad and the Chrome group. Record their row positions, write `resort` to the fixture control file and wait for the changed CPU values. Both selected rows stay at their recorded positions. Click outside the table and verify both highlights clear and the next plain click selects just its target. On a fresh run, expand Chrome and select its first and third members. Use their distinct Memory cells to identify them and repeat the position check after `resort`. |
| Exited | Select Notepad and the Chrome group, then write `exit-selection`. Expect an Exited Notepad row, the selected Chrome group and the exited Chrome member still present when expanded. Right-click idle.exe and verify only it is selected, with its single-target End task command. |
| Pins | Select Notepad and Chrome. Right-click a selected row and choose Pin. Verify the Pinned section contains both images once. Repeat with Unpin to remove both. Start with just Notepad pinned and repeat to check that a mixed selection pins the other image. File actions and protected PIDs are checked by `processes_state.rs`. |
| Tree | Switch to Process tree. Check that fixture-worker.exe starts hidden under fixture-launcher.exe. Click the launcher's chevron and confirm the differently named worker appears immediately below it. Open Processes settings and return without changing the mode. The newly mounted tree starts collapsed, and switching to Flat view shows the worker again. |

Ctrl and Shift selection membership, including overlapping Windows and Linux PIDs,
is checked by Rust tests in `components/selection.rs`. The layout tests check
selected sibling position retention and the ancestor that must open when a selected
child moves from its own category into the parent's tree.
