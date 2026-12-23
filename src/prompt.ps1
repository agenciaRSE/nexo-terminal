# Windows PowerShell can expand brackets in the starting path as wildcards.
# The working directory inherited from ConPTY still has the literal name.
if ($PWD.Path -ne [Environment]::CurrentDirectory) {
    Set-Location -LiteralPath ([Environment]::CurrentDirectory)
}
$global:__nexoLastHistory = -1
# Nexo sends F23 and F24 for quotes typed at the prompt and F22 for Backspace.
# Pasted quotes arrive as text, so they are never completed.
function global:__nexoQuote([char]$q) {
    $line = ''; $at = 0; $start = 0; $size = 0
    [Microsoft.PowerShell.PSConsoleReadLine]::GetBufferState([ref]$line, [ref]$at)
    [Microsoft.PowerShell.PSConsoleReadLine]::GetSelectionState([ref]$start, [ref]$size)
    if ($size -gt 0) {
        [Microsoft.PowerShell.PSConsoleReadLine]::Replace($start, $size, $q + $line.Substring($start, $size) + $q)
        [Microsoft.PowerShell.PSConsoleReadLine]::SetCursorPosition($start + $size + 2)
        return
    }
    $open = [char]0; $escaped = $false
    for ($i = 0; $i -lt $at; $i++) {
        $c = $line[$i]
        if ($escaped) { $escaped = $false }
        elseif ($c -eq [char]96 -and $open -ne [char]39) { $escaped = $true }
        elseif ($open -ne [char]0) { if ($c -eq $open) { $open = [char]0 } }
        elseif ($c -eq [char]34 -or $c -eq [char]39) { $open = $c }
    }
    $next = if ($at -lt $line.Length) { $line[$at] } else { [char]32 }
    $before = if ($at -gt 0) { $line[$at - 1] } else { [char]32 }
    if ($open -eq $q -and $next -eq $q -and -not $escaped) {
        [Microsoft.PowerShell.PSConsoleReadLine]::SetCursorPosition($at + 1)
    } elseif ($open -eq [char]0 -and -not $escaped -and $before -match '[\s(\[{,;|&=:+]' -and $next -match '[\s)\]},;|]') {
        [Microsoft.PowerShell.PSConsoleReadLine]::Insert([string]$q + $q)
        [Microsoft.PowerShell.PSConsoleReadLine]::SetCursorPosition($at + 1)
    } else {
        [Microsoft.PowerShell.PSConsoleReadLine]::Insert($q)
    }
}
function global:__nexoBackspace {
    $line = ''; $at = 0; $start = 0; $size = 0
    [Microsoft.PowerShell.PSConsoleReadLine]::GetBufferState([ref]$line, [ref]$at)
    [Microsoft.PowerShell.PSConsoleReadLine]::GetSelectionState([ref]$start, [ref]$size)
    if ($size -le 0 -and $at -gt 0 -and $at -lt $line.Length -and $line[$at] -eq $line[$at - 1] -and
        ($line[$at] -eq [char]34 -or $line[$at] -eq [char]39)) {
        [Microsoft.PowerShell.PSConsoleReadLine]::Delete($at - 1, 2)
    } else {
        [Microsoft.PowerShell.PSConsoleReadLine]::BackwardDeleteChar()
    }
}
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
        # PSReadLine is off with a screen reader. Do not load it.
        if ((Get-Module PSReadLine) -and $ExecutionContext.SessionState.LanguageMode -eq 'FullLanguage') {
            try {
                Set-PSReadLineKeyHandler -Chord F22 -ScriptBlock { __nexoBackspace } -ErrorAction Stop
                Set-PSReadLineKeyHandler -Chord F23 -ScriptBlock { __nexoQuote ([char]39) } -ErrorAction Stop
                Set-PSReadLineKeyHandler -Chord F24 -ScriptBlock { __nexoQuote ([char]34) } -ErrorAction Stop
                [Console]::Write("$e]633;NEXO-QUOTES$([char]7)")
            } catch { }
        }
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
