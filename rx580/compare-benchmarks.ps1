# Compare two completed benchmark reports. This cannot prove the game scene
# or every external condition was identical; inspect the warnings and metadata.
param(
    [Parameter(Mandatory, Position=0)][string]$Before,
    [Parameter(Mandatory, Position=1)][string]$After
)
$ErrorActionPreference = 'Stop'
function Read-Report([string]$Dir) {
    $file = Join-Path $Dir 'result.txt'
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "No completed report: $file" }
    $values = @{}
    foreach ($line in Get-Content -LiteralPath $file) {
        if ($line -match '^([a-z0-9_]+)=(.*)$') { $values[$Matches[1]] = $Matches[2] }
    }
    if ($values.status -ne 'complete' -or -not $values.fps_mean -or -not $values.fps_1_percent_low) {
        throw "Report has no valid frame metrics: $file"
    }
    return $values
}
function Same-File([string]$Name) {
    $a = Join-Path $Before $Name; $b = Join-Path $After $Name
    if (-not (Test-Path -LiteralPath $a -PathType Leaf) -or -not (Test-Path -LiteralPath $b -PathType Leaf)) { return $false }
    return (Get-FileHash -Algorithm SHA256 -LiteralPath $a).Hash -eq (Get-FileHash -Algorithm SHA256 -LiteralPath $b).Hash
}
$a = Read-Report $Before
$b = Read-Report $After
if (-not (Same-File 'route.txt')) { Write-Warning 'Route files differ: the results are not directly comparable.' }
if (-not (Same-File 'settings.txt')) { Write-Warning 'Captured settings differ: inspect settings.txt before comparing.' }
if ($a.duration_seconds -ne $b.duration_seconds -or $a.warmup_seconds -ne $b.warmup_seconds) { Write-Warning 'Durations differ.' }
Write-Host 'Check game/save, scene, weather, hardware, driver, bindings and cache state manually.'
$culture = [System.Globalization.CultureInfo]::InvariantCulture
foreach ($item in @(@('fps_mean', 'Mean FPS'), @('fps_1_percent_low', '1% low FPS'), @('frame_max_ms', 'Longest frame (ms)'))) {
    $old = [double]::Parse($a[$item[0]], $culture)
    $new = [double]::Parse($b[$item[0]], $culture)
    $delta = if ($old -ne 0) { 100.0 * ($new - $old) / $old } else { 0.0 }
    '{0}: {1:N2} -> {2:N2} ({3:+0.0;-0.0;0.0}%)' -f $item[1], $old, $new, $delta
}
