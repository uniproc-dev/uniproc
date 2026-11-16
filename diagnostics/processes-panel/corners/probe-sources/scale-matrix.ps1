$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
. "$PSScriptRoot/native.ps1"
. "$PSScriptRoot/backing.ps1"
$exe=[IO.Path]::GetFullPath('C:/Users/ignat/AppData/Local/Temp/guinea-panel-build/debug/corner-native-probe.exe')
New-Item -ItemType Directory -Force "$PSScriptRoot/scale-$env:CORNER_XAML_SCALE"|Out-Null
$results=@()
foreach($color in @(0xE0C090)) {
foreach($radius in @(0,4,8,12,16)) {
 Remove-Item -LiteralPath "$PSScriptRoot/scale-$env:CORNER_XAML_SCALE/r$radius.log" -Force -ErrorAction SilentlyContinue
 $process=Start-Process $exe -ArgumentList @('--inspect',"--radius=$radius") -WindowStyle Hidden -PassThru -RedirectStandardError "$PSScriptRoot/scale-$env:CORNER_XAML_SCALE/r$radius.log"
 $backing=[IntPtr]::Zero
 try {
  Start-Sleep -Seconds 7
  $windows=[CornerAB]::Windows($process.Id)
  $main=@($windows|Where-Object{[CornerAB]::Class($_)-eq 'WinUIDesktopWin32WindowClass' -and [CornerAB]::IsWindowVisible($_)})
  $shadow=@($windows|Where-Object{[CornerAB]::Class($_)-eq 'GuineaPanelShadowPreview'})
  if($main.Count-ne 1){throw 'Missing own main window'};$main=$main[0]
  [CornerAB]::Shift($main,480)
  if($shadow.Count -eq 1){[CornerAB]::Shift($shadow[0],480)}
  $rect=[CornerAB+Rect]::new();[void][CornerAB]::GetWindowRect($main,[ref]$rect)
  $backing=[IntPtr]::Zero
  $saved=[CornerAB]::CreateRectRgn(0,0,0,0);[void][CornerAB]::GetWindowRgn($main,$saved)
  $box=[CornerAB+Rect]::new();[void][CornerAB]::GetRgnBox($saved,[ref]$box)
  $after=if($shadow.Count -eq 1){$shadow[0]}else{$main}
  $backing=[Backing]::Create($color,$after,$rect.L+$box.L-24,$rect.T+$box.T-24,$box.R-$box.L+48,$box.B-$box.T+48)
  Start-Sleep -Milliseconds 1800
  function Snap($name) {
   Start-Sleep -Milliseconds 400
   $b=[Drawing.Bitmap]::new($box.R-$box.L,$box.B-$box.T);$g=[Drawing.Graphics]::FromImage($b)
   $g.CopyFromScreen([Drawing.Point]::new($rect.L+$box.L,$rect.T+$box.T),[Drawing.Point]::Empty,$b.Size);$g.Dispose()
   $b.Save("$PSScriptRoot/scale-$env:CORNER_XAML_SCALE/c$color-$name.png");return $b
  }
  foreach($sh in @($true,$false)) {
   if($shadow.Count-eq 1){[void][CornerAB]::ShowWindow($shadow[0],$(if($sh){4}else{0}))}
   $copy=[CornerAB]::CreateRectRgn(0,0,0,0);[void][CornerAB]::CombineRgn($copy,$saved,$saved,5);[void][CornerAB]::SetWindowRgn($main,$copy,$true)
   $candidate=Snap "r$radius-shadow$sh-candidate"
   $full=[CornerAB]::CreateRectRgn($box.L,$box.T,$box.R,$box.B);[void][CornerAB]::SetWindowRgn($main,$full,$true)
   $reference=Snap "r$radius-shadow$sh-reference"
   foreach($corner in @('TL','TR','BL','BR')) {
    $black=0;$cut=@()
    foreach($y in 0..19){foreach($x in 0..19){
     $px=if($corner.EndsWith('R')){$candidate.Width-1-$x}else{$x};$py=if($corner.StartsWith('B')){$candidate.Height-1-$y}else{$y}
     $a=$candidate.GetPixel($px,$py);$b=$reference.GetPixel($px,$py)
     if($a.R-eq 0 -and $a.G-eq 0 -and $a.B-eq 0){$black++}
     if(($b.R-ne 0 -or $b.G-ne 0 -or $b.B-ne 0) -and $a.ToArgb()-ne $b.ToArgb()){$cut+="$x,$y"}
    }}
    $results += [pscustomobject]@{Color=$color;NativeDPI=96;XamlScale=$env:CORNER_XAML_SCALE;Radius=$radius;Shadow=$sh;Corner=$corner;Black=$black;ChangedNonblack=$cut.Count;Positions=$cut-join ';'}
   }
   $candidate.Dispose();$reference.Dispose()
  }
  [void][CornerAB]::DeleteObject($saved)
 } finally {
  if($null -ne $backing -and $backing -ne [IntPtr]::Zero){[void][Backing]::DestroyWindow($backing)}
  $current=Get-Process -Id $process.Id -ErrorAction SilentlyContinue
  if($current -and [string]::Equals([IO.Path]::GetFullPath($current.Path),$exe,[StringComparison]::OrdinalIgnoreCase)){Stop-Process -Id $process.Id}
 }
}
}
$results|ConvertTo-Json|Set-Content "$PSScriptRoot/scale-$env:CORNER_XAML_SCALE/results.json"
$results|Format-Table -AutoSize
