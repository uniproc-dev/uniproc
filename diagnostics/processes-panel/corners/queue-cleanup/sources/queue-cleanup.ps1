$ErrorActionPreference='Stop'
$exe='C:\Users\ignat\AppData\Local\Temp\guinea-panel-build\debug\corner-queue-cleanup-probe.exe'
$out='D:/projects/uniproc/diagnostics/processes-panel/corners/queue-cleanup'
foreach($mode in @('owned','external')) {
 $args=if($mode -eq 'external'){@('--external')}else{@()}
 $options=@{FilePath=$exe;PassThru=$true;WindowStyle='Hidden';RedirectStandardError="$out/$mode-native.log";RedirectStandardOutput="$out/$mode-stdout.log"}
 if($args.Count){$options.ArgumentList=$args}
 $p=Start-Process @options
 try {
  if(!$p.WaitForExit(20000)){throw "Own $mode lifecycle probe exceeded20s"}
  $p.Refresh();$code=$p.ExitCode
  "$mode exit=$code"|Add-Content "$out/runtime-results.txt"
  if($code -ne 0){throw "$mode lifecycle failed exit=$code"}
 }finally{
  $current=Get-Process -Id $p.Id -ErrorAction SilentlyContinue
  if($current -and $current.Path -eq $exe -and !$current.HasExited){Stop-Process -Id $p.Id}
 }
}
Get-Content "$out/runtime-results.txt"
