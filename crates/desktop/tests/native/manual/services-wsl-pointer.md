# Services and WSL pointer checks

Run each case from an unlocked, isolated Windows test session or VM with
`uniproc.exe` built using `native-ui-test`. The launcher does not switch
desktops, activate windows or send input. Perform clicks and focus changes
yourself on the fixture in the isolated session. Use a second PowerShell
window for control files. Reset the fixture between cases by closing it
and launching the next case.

```powershell
./services-wsl-pointer.ps1 -Executable $fixture -Case ServicesLayout -ConfirmIsolatedSession
./services-wsl-pointer.ps1 -Executable $fixture -Case ServicesMenu -ConfirmIsolatedSession
./services-wsl-pointer.ps1 -Executable $fixture -Case ServicesOperations -ConfirmIsolatedSession
./services-wsl-pointer.ps1 -Executable $fixture -Case WslVisible -ConfirmIsolatedSession
./services-wsl-pointer.ps1 -Executable $fixture -Case WslMinimized -ConfirmIsolatedSession
```

Set `$control` in the second shell to the control directory printed by the
launcher. Close the fixture after completing the steps. The launcher checks
the action journal or the scanner acknowledgment and asks for the operator
result. Enter `PASS` only when every observation in the case holds.

## ServicesLayout

1. Maximize the fixture so all headers fit. The rows are **Alpha**, **Beta**,
   **Gamma**, with no selected indicator and
   the sort arrow on **Name**. Left-click **Beta** and see its accent indicator.
   Click blank space below the rows inside the table. Confirm the indicator
   clears. Select **Beta** again and click the page title outside the table.
   Confirm the indicator clears again.
2. Select **Beta** again. Minimize the fixture and create the report switch in
   the second shell. Check that a new `push` for `ServicesState` arrives
   while the fixture is still minimized before you restore.

   ```powershell
   $trace = Join-Path $control 'services-trace.tsv'
   $before = @(Get-Content -LiteralPath $trace).Count
   New-Item -ItemType File -Path (Join-Path $control 'rename-beta')
   Get-Content -LiteralPath $trace | Select-Object -Skip $before
   ```

3. On restore the rows read **Alpha**, **Aardvark**, **Gamma**, and the
   accent indicator stays on the second row. Press outside the table.
   The indicator disappears and **Aardvark** moves to the first slot.
4. Right-click the column header. **Name** is disabled and **Command line**
   is initially hidden. Choose **Command line**. The menu closes and the
   header appears at its configured column position. If the menu is still
   fading, press where **Command line** just was and verify that the column
   stays visible. Reopen the menu and verify **Command line** is checked.
   Press outside the menu. Reopen it again, activate another window, and
   return to the fixture. The menu must close in both cases.
5. Open the Services column settings and verify **Command line** is shown
   there too. Return to the overview and verify the header is still present.
   Left-click **Status**. The arrow moves from **Name** to **Status** and the
   order becomes **Gamma**, **Alpha**, **Aardvark** (Paused, Running, Stopped).

The private `services-presentation.ps1` case additionally checks the same
native ScrollViewer surviving a minimize/restore and that reports do not
redraw Services while minimized.

## ServicesMenu

1. Right-click **Fixture Running**. **Start** and **Properties** are disabled.
   Choose **Restart**. The menu closes. Wait for the journal to record a
   successful reply to `restart running` before continuing.
2. Right-click **Fixture Stopped**. **Stop** is disabled. Choose **Start**.
   Wait for the journal to record a successful reply to `start stopped`.
3. Right-click **Fixture Configured** and choose **Properties**. The menu
   closes without opening a system dialog or adding an operations row. The
   journal must contain one fake shell call with the resolved executable
   `C:\Service Fixtures\host.exe`. The launcher rejects extra requests,
   including commands for the wrong service.

## ServicesOperations

Use a test session with Windows animations enabled to observe the busy indicators.

1. Verify no operations panel or failure tip is visible. Select each row and
   click **Stop** in this order: **Fixture Alpha**, **Fixture Beta**,
   **Fixture Gamma**, **Windows Audio**. After each click verify the
   corresponding row appears in the operations panel. The fixture holds each
   reply until its release file exists. Complete the hold/release steps
   within 60 seconds of the first request, before the normal RPC deadline.
2. Four operations are queued. The panel displays up to three rows at once.
   Verify it scrolls to the fourth with one busy indicator per job. Right-click
   **Fixture Alpha** in the table and check that **Start**, **Stop** and
   **Restart** are disabled. Select **Fixture Alpha** again and verify the
   existing operation stays in the queue and the toolbar cannot Stop it again.
3. Minimize and restore. All four operations remain and the visible indicators
   animate again. The journal records that the panel passed inactive and then
   active to its four indicators, including while the window was minimized.
4. Create the release files in order. After each, wait for exactly the
   corresponding operation to disappear. After **Fixture Alpha** there are
   three entries; after **Fixture Gamma** only **Windows Audio** remains
   with its busy indicator. The first three replies succeed.

   ```powershell
   New-Item -ItemType File -Path (Join-Path $control 'reply-alpha')
   # Wait for the corresponding row to disappear before each next line.
   New-Item -ItemType File -Path (Join-Path $control 'reply-beta')
   New-Item -ItemType File -Path (Join-Path $control 'reply-gamma')
   New-Item -ItemType File -Path (Join-Path $control 'reply-Audiosrv')
   ```

5. The final reply is Busy. The panel closes after the last operation and
   the tip shows **Couldn’t stop Windows Audio** and
   **Another action on it hasn’t finished yet.**

## WslVisible and WslMinimized

1. Start with exactly **Alpha**, **Beta**, **Gamma**, with no selected
   indicator. Select **Beta** and wait until its accent indicator is fully
   visible in the second slot.
2. For **WslMinimized**, minimize the fixture now. For **WslVisible**, leave
   it visible. Write `rescan` to the control file in the second shell.

   ```powershell
   $scan = Join-Path $control 'scan.txt'
   [IO.File]::WriteAllText($scan, 'rescan')
   Get-Content -LiteralPath $scan
   ```

3. Wait for the scanner to replace `rescan` with `scanned`. In
   **WslMinimized**, check the fixture is still minimized before restoring it.
   The list now contains exactly **Aardvark**, **Beta**, **Alpha**,
   **Gamma**, with **Beta** still selected in the second slot.
4. Click the page title outside the list. The indicator disappears and the
   order returns to **Aardvark**, **Alpha**, **Beta**, **Gamma**.

The private `wsl.ps1` scenario also checks the native table persists through
minimize/restore and the updated report is visible on restoration.
