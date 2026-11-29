function Read-ActionLog([string]$Path) {
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
    $reader = [IO.StreamReader]::new($stream)
    try {
        while (!$reader.EndOfStream) { $reader.ReadLine() }
    } finally {
        $reader.Dispose()
    }
}
