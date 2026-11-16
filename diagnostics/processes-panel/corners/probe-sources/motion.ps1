$ErrorActionPreference='Stop'
. "$PSScriptRoot/native.ps1"
. "$PSScriptRoot/backing.ps1"
$exe='C:\Users\ignat\AppData\Local\Temp\guinea-panel-build\debug\corner-motion-probe.exe'
$out="$PSScriptRoot/motion"
New-Item -ItemType Directory -Force $out | Out-Null
$rows=@()
foreach($shadows in @($true,$false)) {
foreach($theme in @('dark','light')) {
 if($theme -eq 'light'){$env:CORNER_LIGHT='1'}else{Remove-Item Env:CORNER_LIGHT -ErrorAction SilentlyContinue}
 $args=@('--stress');if(!$shadows){$args+='--no-shadow'}
 $p=Start-Process $exe -ArgumentList $args -PassThru -WindowStyle Hidden -RedirectStandardError "$out/$theme-shadow$shadows-native.log"
 $backing=[IntPtr]::Zero
 try {
  $watch=[Diagnostics.Stopwatch]::StartNew();$main=[IntPtr]::Zero;$index=0
  while(!$p.HasExited -and $watch.ElapsedMilliseconds -lt 10000) {
   $windows=[CornerAB]::Windows($p.Id)
   $found=@($windows|Where-Object{[CornerAB]::Class($_)-eq 'WinUIDesktopWin32WindowClass' -and [CornerAB]::IsWindowVisible($_)})
   if($found.Count -eq 1){
    $main=$found[0]
    if($backing -eq [IntPtr]::Zero){
     $shadow=@($windows|Where-Object{[CornerAB]::Class($_)-eq 'GuineaPanelShadowPreview'})
     $after=if($shadow.Count){$shadow[0]}else{$main}
     $backing=[Backing]::Create(0xE0C090,$after,636,400,648,632)
    }
    $rect=[CornerAB+Rect]::new();[void][CornerAB]::GetWindowRect($main,[ref]$rect)
    $r=[CornerAB]::CreateRectRgn(0,0,0,0);[void][CornerAB]::GetWindowRgn($main,$r)
    $box=[CornerAB+Rect]::new();[void][CornerAB]::GetRgnBox($r,[ref]$box)
    $black=0;$corners=0
    if($box.R -gt $box.L -and $rect.T+520+20 -le 1032){
     foreach($corner in @('TL','TR','BL','BR')) {
      $x=$rect.L+660+$(if($corner.EndsWith('R')){580}else{0})
      $y=$rect.T+520+$(if($corner.StartsWith('B')){480}else{0})
      if($y+20 -gt 1032){continue}
      $b=[Drawing.Bitmap]::new(20,20);$g=[Drawing.Graphics]::FromImage($b)
      $g.CopyFromScreen([Drawing.Point]::new($x,$y),[Drawing.Point]::Empty,$b.Size);$g.Dispose()
      foreach($py in 0..19){foreach($px in 0..19){$c=$b.GetPixel($px,$py);if($c.R -eq 0 -and $c.G -eq 0 -and $c.B -eq 0){$black++}}}
      if($index%5 -eq 0){$b.Save("$out/$theme-shadow$shadows-$index-$corner.png")};$b.Dispose();$corners++
     }
    }
    $rows += [pscustomobject]@{Theme=$theme;Shadow=$shadows;Ms=$watch.ElapsedMilliseconds;Index=$index;DeltaY=$rect.T;RegionHeight=$box.B-$box.T;Black=$black;Corners=$corners;Foreground=([CornerAB]::GetForegroundWindow()-eq $main);Workarea=($rect.T+$box.B -le 1032)}
    [void][CornerAB]::DeleteObject($r);$index++
   }
   Start-Sleep -Milliseconds 16;$p.Refresh()
  }
  if(!$p.HasExited){throw 'Own stress probe failed to exit'}
  $p.WaitForExit();if($p.ExitCode -ne 0){throw "Native stress failed: $theme exit=$($p.ExitCode)"}
 } finally {
  if($backing -ne [IntPtr]::Zero){[void][Backing]::DestroyWindow($backing)}
  $current=Get-Process -Id $p.Id -ErrorAction SilentlyContinue
  if($current -and $current.Path -eq $exe){Stop-Process -Id $p.Id}
 }
}
}
$rows|ConvertTo-Json|Set-Content "$out/results.json"
if(@($rows|Where-Object{$_.Black -gt 0 -or $_.Foreground -or !$_.Workarea}).Count){throw 'Motion pixel/activation/workarea regression'}
$rows|Group-Object Theme|ForEach-Object{[pscustomobject]@{Theme=$_.Name;Frames=$_.Count;Corners=($_.Group|Measure-Object Corners -Sum).Sum;Black=($_.Group|Measure-Object Black -Sum).Sum}}
