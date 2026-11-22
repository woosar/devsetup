# UTF-8 in/out so Nerd Font glyphs and git output render correctly
[Console]::InputEncoding = [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding

# Prompt: Oh My Posh with the powerlevel10k lean theme (mirrors WSL zsh + p10k)
oh-my-posh init pwsh --config "$HOME\.config\ohmyposh\powerlevel10k_lean.omp.json" | Invoke-Expression

# File icons in Get-ChildItem / ls output
Import-Module Terminal-Icons

# zsh-like line editing: inline autosuggestions from history, menu completion,
# and up/down arrow searching history by the typed prefix
try {
    Set-PSReadLineOption -PredictionSource History -HistorySearchCursorMovesToEnd -ErrorAction Stop
    # Osaka Jade: ANSI slots 0-15, so the colours follow the terminal's palette
    $e = [char]27
    Set-PSReadLineOption -Colors @{
        Command          = "$e[92m"
        Parameter        = "$e[36m"
        String           = "$e[93m"
        Number           = "$e[95m"
        Variable         = "$e[96m"
        Operator         = "$e[37m"
        Keyword          = "$e[94m"
        Type             = "$e[34m"
        Member           = "$e[37m"
        Comment          = "$e[90m"
        Error            = "$e[91m"
        Selection        = "$e[30;46m"
        InlinePrediction = "$e[90m"
    }
} catch {} # prediction needs an interactive terminal; skip when output is redirected
# Colour theme: devsetup writes ~/.config/devsetup/theme.ps1, which recolours the terminal.
# `theme` lists the themes, `theme <name>` switches (via devsetup) and applies it right away.
$DevsetupThemes = @(__DEVSETUP_THEMES__)
function Invoke-DevsetupTheme {
    $file = "$HOME\.config\devsetup\theme.ps1"
    if (Test-Path $file) { . $file }
}
Invoke-DevsetupTheme
function theme {
    param([string]$Name)
    $dir = "$HOME\.config\devsetup"
    if (-not $Name) {
        $current = Get-Content "$dir\theme" -ErrorAction SilentlyContinue | Select-Object -First 1
        $DevsetupThemes | ForEach-Object { if ($_ -eq $current) { "* $_" } else { "  $_" } }
        "usage: theme <name>"
        return
    }
    $bin = Get-Command devsetup -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
    if (-not $bin) { $bin = Get-Content "$dir\exe" -ErrorAction SilentlyContinue | Select-Object -First 1 }
    if (-not $bin -or -not (Test-Path $bin)) { Write-Error "theme: devsetup not found (not on PATH, no $dir\exe)"; return }
    & $bin --only theme --theme $Name --skip-updates --no-log
    if ($LASTEXITCODE -eq 0) { Invoke-DevsetupTheme }
}
Register-ArgumentCompleter -CommandName theme -ParameterName Name -ScriptBlock {
    param($command, $parameter, $word)
    $DevsetupThemes | Where-Object { $_ -like "$word*" }
}

Set-PSReadLineKeyHandler -Key Tab -Function MenuComplete
Set-PSReadLineKeyHandler -Key UpArrow -Function HistorySearchBackward
Set-PSReadLineKeyHandler -Key DownArrow -Function HistorySearchForward

# oh-my-zsh git-plugin style aliases; drop the conflicting PowerShell defaults
# (gc=Get-Content, gp=Get-ItemProperty, gl=Get-Location)
Remove-Item Alias:gc, Alias:gp, Alias:gl -Force -ErrorAction SilentlyContinue
function gst { git status @args }
function ga { git add @args }
function gaa { git add --all @args }
function gc { git commit -v @args }
function gco { git checkout @args }
function gcb { git checkout -b @args }
function gd { git diff @args }
function gp { git push @args }
function gl { git pull @args }
function glog { git log --oneline --decorate --graph @args }
