# Activity facts survive sidebar navigation

Run this check in an isolated Windows test VM with the Uniproc fixture built
with `native-ui-test` and the fixed Guinea UIA helpers. The launcher prompts
for each action and checks the resulting window through UIA. It does not
generate input.

```powershell
./activity-route-pointer.ps1 -Executable $fixture -UiaHelpers $uiaHelpers -ConfirmIsolatedTestSession
```

Click the `tool.exe` row, then click **Settings** in the sidebar. The launcher
adds two process starts while Settings is visible. When prompted, return to
**Activity**. Wait for the two new rows and scroll to `tool.exe` if needed.
Leave the row untouched so the checker can confirm its facts stayed open.

The automated `activity-route-lifetime` scenario separately checks the event
arrives while the Activity route sleeps and the view does not project until
the route is shown again.
