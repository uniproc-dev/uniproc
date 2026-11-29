# Processes overview checks

Use the `native-ui-test` executable inside a separate interactive Windows VM,
with `GUINEA_UIA_HELPERS` set to Guinea's `uia.ps1`. Run each case separately.
The script does not send input or move focus. Perform the gestures yourself in
the VM, then return to the terminal and enter `PASS` after making the listed
observations. The launcher checks the journal and closes the fixture.

```powershell
./processes-overview-cases.ps1 -Executable $fixture -TestComputer 'TEST-VM' -Case HostedService
```

## HostedService

1. Before opening **notepad.exe**, verify the process has an expander but no
   window marker. Expand it. **Untitled - Notepad** is indented, carries the
   window marker and has no expander of its own.
2. Right-click **Untitled - Notepad**. Its menu has **Switch to**, with no
   **End task**, **Pin** or **Unpin**. Click **Switch to**. The journal must
   contain exactly one SwitchTo request to fake HWND 1001.
3. Expand **DHCP Client +1 — svchost.exe** and right-click **Windows Audio**.
   Its menu has **Stop** and **Properties**, with no **End task** or **Pin**.
   Click **Stop**. The RPC names `Audiosrv` and sends no host-PID action.
   The fake reply is Busy. Verify **Couldn’t stop Windows Audio** and
   **Another action on it hasn’t finished yet.** appear on Processes.
4. Dismiss the tip, reopen the hosted-service menu and choose **Properties**.
   The shell journal must show `C:\Service Fixtures\host.exe`, without a
   process command or a call for `svchost.exe`.

## Focus

1. Right-click **notepad.exe**. Verify the process menu opens and Notepad is
   selected. Activate the VM terminal, then switch back with Alt+Tab. The
   menu is closed and **Selected: notepad.exe | PID 10** is still shown.
2. Reopen the menu, then click the Processes page title outside the table.
   Verify both the menu and selection clear. Select Notepad again with a
   left click. The previous menu stays closed.
3. Reopen the menu and click the table background below the rows. Verify the
   menu closes. Click the table background again if the first press hit the
   menu backdrop. Selection clears and a subsequent click selects Notepad
   without reopening the old menu.
4. Right-click the **Apps** section heading. Verify the section stays
   expanded, Notepad stays visible and no menu opens.

## Protected

1. Right-click **System**. The row is selected and the toolbar's **End task**
   is disabled. Verify the menu's **End task**, **Suspend** and **Priority**
   are disabled while **Pin** is available.
2. Repeat for **uniproc.exe** and **uniproc-windows-agent.exe**. Toolbar
   **End task** and all three process menu commands are disabled for each.
   The fixture journal must contain no shell requests or process RPCs.
3. Select **notepad.exe**. Toolbar **End task** is available again.
   The state suite separately dispatches the protected actions directly.

## Pins

1. Right-click **notepad.exe**, then **Pin**. The first two entries are
   **Pinned (1)** and **notepad.exe**. Notepad appears only once. Its menu now
   offers **Unpin** instead of **Pin**. Choose **Unpin** and verify the
   Pinned section disappears.
2. Pin the **chrome.exe (3)** group. It appears immediately below
   **Pinned (1)** with all three members available when expanded. Unpin the
   group before continuing.
3. Pin Notepad and select Chrome. In a second shell, write `exit-notepad`
   to the report-control path printed by the launcher using
   `[IO.File]::WriteAllText($step, 'exit-notepad')`. The first two entries
   are now **Pinned (1)** and **notepad.exe Not running**. Left-click the
   placeholder. Chrome's selection stays selected.
4. Right-click the placeholder. **End task** is absent and **Open file
   location**, **Properties** and **Search online** are available. Invoke
   **Open file location**, then **Properties** from a reopened menu. The
   launcher checks both calls use Notepad's stored executable path.
   Unpin the placeholder and verify both it and the Pinned section disappear.
5. Turn off category grouping in Processes settings. Pin **idle.exe**.
   It is first, has the separating rule immediately below it and is the only
   row with that rule. There are no Windows category or Pinned headings.

## Headers

1. With no selected row, right-click the header. Check **CPU**, **Memory**,
   **Disk**, **Network**, **GPU**, **Dedicated GPU memory** and **More
   columns…** are offered. **PID** and **Pin** are absent from this menu.
2. Click outside the table and confirm it closes. Select Notepad and repeat;
   the outside press closes the header menu with a selection too.
3. Reopen the header menu and turn **GPU** off. The GPU header disappears and
   the menu closes. Reopen it and select **More columns…**. This opens the
   Processes settings route with the header menu closed. In Columns verify
   that **GPU** is hidden. Return to the table and verify it stays hidden.

## NameOnly

The fixture starts with just the **Name** column. The header still has its
resize affordance. Move the pointer over its right edge and drag the handle.
Verify the handle is present and moves with the column width.

## PidSort

The fixture displays Name, PID and Process name with category grouping off.
Click **PID**. The sort arrow points up and the visible numeric PID values
read top to bottom **10**, **40**, **50**. The collapsed Chrome group has no
single PID. Click the header again and verify the order becomes **50**,
**40**, **10**.

## WindowGroup

1. Start with **notepad.exe (2)**. Open the group. Its member with a window
   has a window marker and its own expander. The other member has no window
   marker. **Untitled - Notepad** is not visible before opening the member.
2. Open the marked member using its expander. **Untitled - Notepad** and the
   owned **conhost.exe** appear under it. The window row is visibly indented
   relative to its parent.

## StatusBadges

1. The collapsed **chrome.exe (3)** group shows badges for an unresponsive
   window, a suspended process, efficiency mode and an attached debugger.
   Inspect the badge tooltips to distinguish them. **Elevated permissions**
   is hidden under the fixture's settings.
2. Expand Chrome and then the member with the window marker. The
   **Editor - Chrome** window row shows its own unresponsive badge and has
   neither a suspended nor a debugger badge.
3. In a second shell, write `badges-clear` to the printed report-control
   path. Wait for the refresh. Confirm all five status badges are absent
   from the group and the window's unresponsive badge clears too.
