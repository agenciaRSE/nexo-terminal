# Windows PowerShell can expand brackets in the starting path as wildcards.
# The working directory inherited from ConPTY still has the literal name.
if ($PWD.Path -ne [Environment]::CurrentDirectory) {
    Set-Location -LiteralPath ([Environment]::CurrentDirectory)
}
$global:__nexoLastHistory = -1
function global:prompt {
    $ok = $?
    $e = [char]27
    $p = $ExecutionContext.SessionState.Path.CurrentLocation.Path
    $line = ''
    $duration = 0
    $state = 0
    $hist = Get-History -Count 1
    if ($global:__nexoLastHistory -eq -1) {
        # The bootstrap itself can be the first Get-History item in Windows PowerShell.
        $global:__nexoLastHistory = if ($hist) { $hist.Id } else { 0 }
    } elseif ($hist -and $hist.Id -ne $global:__nexoLastHistory) {
        $global:__nexoLastHistory = $hist.Id
        $duration = [math]::Max(0, [long]($hist.EndExecutionTime - $hist.StartExecutionTime).TotalMilliseconds)
        if (-not $ok) { $state = 1 }
        if ($hist.CommandLine.Length -le 4096) { $line = $hist.CommandLine }
    }
    if ($line) { [Console]::WriteLine() }
    $dir = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($p))
    $cmd = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($line))
    [Console]::Write("$e]633;NEXO;$dir;$state;$duration;$cmd$([char]7)")
    if ($p -eq $HOME) { $p = '~' }
    elseif ($p.StartsWith($HOME + '\',[StringComparison]::OrdinalIgnoreCase)) { $p = '~' + $p.Substring($HOME.Length) }
    $color = if ($ok) { '142;226;189' } else { '255;152;135' }
    [Console]::Write("$e[38;2;145;174;216m$p$e[0m")
    return " $e[38;2;" + $color + "m>$e[0m "
}
