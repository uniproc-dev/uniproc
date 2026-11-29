# Processes table scenarios

`processes-table-status-units.ps1` runs on the private desktop. Its fixture
supplies a 9-process report, a 109-process report, and a WSL report with 13
total processes. It checks visible status counts and that neighbouring labels
keep their positions as counts grow. It reads memory from the table header
and network and disk rates from the same UIA row as Notepad.

`processes-table-gestures.ps1` runs in a separate Windows test VM. Use a VM
display large enough to show the table through GPU. Point `GUINEA_UIA_HELPERS`
at the runner's `uia.ps1`. Run one case at a time with a fresh native fixture:

```powershell
./processes-table-gestures.ps1 -Executable $fixture -TestComputer $env:COMPUTERNAME -Case Wsl
./processes-table-gestures.ps1 -Executable $fixture -TestComputer $env:COMPUTERNAME -Case Columns
./processes-table-gestures.ps1 -Executable $fixture -TestComputer $env:COMPUTERNAME -Case Sections
./processes-table-gestures.ps1 -Executable $fixture -TestComputer $env:COMPUTERNAME -Case Cancel
```

- **Wsl** checks grouped and ungrouped placement, a single toggle when the
  pointer hits the Ubuntu chevron, process order and alignment, distinct
  selections for equal Linux and Windows PIDs, and clearing on an outside press.
  Visually confirm `WSL (1)` containing just `Ubuntu (3)`, the three WSL
  tooltip notes, the three then four status share segments, and that only the
  identified row has the selection highlight. The Linux fixture includes a
  process with private mounts that still belongs to Ubuntu's PID namespace.
- **Columns** checks header order, unchanged CPU sort, and persisted Memory/CPU
  ranks after dragging CPU past Memory. Visually confirm the Notepad values
  moved under their new headers.
- **Sections** checks that Apps moves last, the saved rank is 6, the other
  sections retain their order, and release keeps Apps expanded. The next
  plain click must collapse it. Visually confirm the drop line disappears.
- **Cancel** checks that a small movement acts as a click and leaves the
  order untouched. Start a real drag and observe the drop line before taking
  pointer capture away. Return to the fixture, confirm the drop line is
  gone and follow the prompt to verify the next click works.

The launcher reads UIA and the fake settings log. The operator supplies the
pointer gestures in the VM.
