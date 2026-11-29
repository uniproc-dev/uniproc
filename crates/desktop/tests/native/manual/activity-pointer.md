# Activity pointer and focus checks

Use an unlocked interactive Windows desktop with the WinUI runtime and the Uniproc
fixture built with `native-ui-test`. A test session or VM also works. Run one case
at a time with the fixture focused. The launcher starts a fixture and asks for the
result after it closes. It never switches desktops or sends input.

```powershell
./activity-pointer.ps1 -Executable $fixture -Case Exits -ConfirmFixtureFocus
./activity-pointer.ps1 -Executable $fixture -Case Rows -ConfirmFixtureFocus
```

## Exits

1. Find `coded.exe`. Its collapsed row contains no exit code.
2. Left-click the row. The facts show an Exit line with `code 3`.

## Rows

1. Start with the unfiltered Activity rows. Check that `taskhostw.exe` has the
   Windows background stripe and `tool.exe` has no stripe. Neither row is selected.
2. Left-click `taskhostw.exe`. Its selection surface, accent indicator and facts
   appear. The row menu and its filtering commands stay closed. With the window
   still focused, have a second shell write the text `append` to the path printed
   by the launcher. Wait for `fixture-newer.exe` and `fixture-latest.exe`. The opened
   `taskhostw.exe` row stays first with its indicator and facts, despite the newer
   rows. Click the page title outside the list. Its selection and indicator
   clear and the facts stay open. Click the row again to collapse it.
3. Left-click `tool.exe`. Check that the previously absent command line
   `tool.exe --check` appears in the facts. Click again to close the facts.
4. Right-click collapsed `tool.exe`. Check that it is selected, its facts stay
   closed, and the menu offers **Hide this program**, **Hide this folder** and
   **Only this program**. Click the backdrop inside the list away from the menu.
   The menu closes. Reopen it and click the page title outside the list. It
   closes again. Reopen it and activate another window on the same desktop. It is
   closed on returning to Uniproc.
5. With repeat grouping on, right-click the `git.exe × 3` series. The menu
   offers **Hide what launcher.exe starts**. Dismiss it without choosing that
   command.
6. Right-click `tool.exe` and choose **Only this program**. Exactly its row and
   the Only chip remain. Clear the chip, right-click `tool.exe` again and choose
   **Hide this program**. The menu closes, exactly that program's row disappears
   and there is no Only chip. In **Manage groups**, check that `tool.exe` is listed
   under **Hidden entirely** and the empty message is absent. Click **Show again**.
   The entry disappears and the empty message returns. Use the breadcrumb and
   verify the `tool.exe` row is back.
7. Right-click `taskhostw.exe`, choose **New group** and verify the menu closes.
   In **Manage groups**, verify that the new `taskhostw.exe` card has just that
   rule. Return to Activity, open the same row menu and put it into **Windows
   background**. In **Manage groups**, check that the rule is in Windows
   background and the newly created card has no rules.
8. Return to Activity. Use the same menu on `tool.exe` to create a new group
   with its rule. In **Manage groups**, expand the new card and verify it has
   an editable name. Move it up to first, choose the first colour (Teal) and
   verify the swatch and selected colour ring. Remove its rule using the rule's
   button. Check that the card has no rules and Windows background retains
   its `taskhostw.exe` rule. Move the empty card down and delete it. The
   Windows background card remains.

The old tree assertion for the row and menu backdrop both being descendants of a
selection keeper requires a native XAML tree inspection. In Live Visual Tree, locate
`ActivityMark::Row` and `ActivityMark::RowMenuBackdrop` by their AutomationIds
while the menu is open. Both must have a `SelectionMark::Keeper` ancestor.
Use the visual tree inspection to confirm the ancestry in addition to step 4.
