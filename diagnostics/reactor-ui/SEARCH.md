# Windows search scratchpad

Run from this directory:

```powershell
$env:WINUI_WINMD = '<windows-rs>/crates/tools/reactor/winmd'
cargo run --locked --features native-search --bin search_box
```

A standalone windows-reactor experiment with a leading search glyph and a native
32-DIP TextBox. Starts in dark mode; the button switches to light mode and also
provides a focus destination. The unfocused shell has a slightly lighter fill
and a top highlight fading over 2 DIP, with no bottom stroke. Hover uses the same
shell with a brighter fill. Focus restores the native active background and
accent stroke. The same native TextBox owns the whole surface, including the
area behind the search glyph.

Type to filter six fictional process entries by name, publisher or PID.
The native TextBox supplies selection, clipboard, IME, text scrolling and its
clear button. Ctrl+F focuses the input; Escape clears the query and keeps focus.
Clicking the leading glyph also focuses the input. Tab leaves the input.

The reactor API does not expose TextBox.Padding. A small native WinUI bridge
installs an implicit TextBox style with left padding of 44 DIP and corner radius
of 16 DIP, half the field height. An overlaid TextBlock supplies the glyph. The scratchpad also makes its
TextBlocks hit-test transparent through an implicit style, so pointer input over
the glyph reaches the TextBox underneath. There is no separate icon background
or custom implementation of native editing and focus states.

The native bridge requires the same WinUI metadata as the other native probes.
Older checkouts use `crates/tools/reactor-metadata/winmd`. No Uniproc service or
Guinea is required. This emulates the system search interaction and composition,
without claiming to reproduce Task Manager's internal control or template.
