# RX 580 settings on top of Simo's fork (@Nharzallah). Do not run as administrator:
# an elevated session has its own driver shader cache.
#
#   .\rx580\run_rx580.ps1 -GameDir D:\path\to\game
#   .\rx580\run_rx580.ps1 -GameDir D:\path\to\game -Output 1280x720 -Vram4GB
#   .\rx580\run_rx580.ps1 -GameDir D:\path\to\game -Vram4GB -Mode Shaders
#   .\rx580\run_rx580.ps1 -GameDir D:\path\to\game -Vram4GB -Mode WarmUsed
#   .\rx580\run_rx580.ps1 -GameDir D:\path\to\game -DryRun     (checks the patches, does not start the game)
#
# D3D12Core.dll (Agility SDK) has to be in a D3D12 folder next to victory.exe.
param(
    [Parameter(Mandatory)][string]$GameDir,
    [string]$Exe = "$PSScriptRoot\..\target\release\victory.exe",
    [string]$Output = '1920x1080',
    [switch]$Vram4GB,        # opt-in lower texture/memory settings, not automatic GPU selection
    [ValidateSet('Run', 'Shaders', 'WarmUsed')][string]$Mode = 'Run',
    [ValidateRange(1, 64)][int]$PrepareJobs = 2, # shader threads or pipeline worker processes
    [string]$FidelityFxDir = '',
    [switch]$Sound,          # audio decoding is off by default
    [switch]$SunShadow,      # sun shadows are off by default
    [switch]$KeepQuality,    # no LOD / shadow / effect cuts
    [int]$Fg = 0,            # 2 or 3: frame generation on a second GPU (Intel iGPU); the menu's Frame generation item switches it while running
    [switch]$NoMenu,         # do not start the mod menu (Numpad 0 shows and hides it)
    [double]$MaxGB = 27,     # the game is closed above this much private memory
    [double]$MinFreeGB = 1.5,
    [switch]$NoWatchdog,    # disable the memory watchdog (risk of system-wide memory exhaustion)
    [switch]$D3D12Debug,    # diagnostics build + Windows Graphics Tools; slower
    [switch]$DryRun,
    [string]$BenchmarkDir = '', # existing new directory outside the source tree
    [string]$BenchmarkRoute = "$PSScriptRoot\benchmark-route.txt"
)
if ($Mode -ne 'Run' -and ($DryRun -or $BenchmarkDir)) { throw '-Mode Shaders/WarmUsed cannot be combined with -DryRun or -BenchmarkDir.' }
if ($BenchmarkDir) {
    if ($DryRun -or $Fg -ge 2) { throw 'Benchmark cannot be used with -DryRun or frame generation.' }
    if (-not $PSBoundParameters.ContainsKey('Exe')) { $Exe = "$PSScriptRoot\..\target\diag\victory.exe" }
    if (-not (Test-Path -LiteralPath $BenchmarkDir -PathType Container)) { throw 'Create a new benchmark directory outside the repository first.' }
    if (-not (Test-Path -LiteralPath $BenchmarkRoute -PathType Leaf)) { throw 'Benchmark route file not found.' }
    $BenchmarkDir = (Resolve-Path -LiteralPath $BenchmarkDir).Path
    $BenchmarkRoute = (Resolve-Path -LiteralPath $BenchmarkRoute).Path
    if (Get-ChildItem -Force -LiteralPath $BenchmarkDir | Select-Object -First 1) { throw 'Benchmark directory must be empty; choose a new directory for each run.' }
    if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) { throw 'Build the diagnostics executable first: cargo build --profile diag -p victory --features diagnostics' }
    & $Exe replay --help 2>$null | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Benchmark requires a diagnostics build (victory replay is unavailable).' }
    $NoMenu = $true
}
$game = Join-Path $GameDir 'game_scarlett_master.exe'
if (-not (Test-Path $game)) { throw "no game_scarlett_master.exe in $GameDir" }
if (-not (Test-Path $Exe)) { throw "no $Exe, build it first: cargo build --release" }
if (-not $DryRun -and (Get-Process victory -ErrorAction SilentlyContinue)) { throw 'already running' }

Get-ChildItem Env:VICTORY_* | ForEach-Object { Remove-Item "Env:$($_.Name)" }
$settings = @{
    OUTPUT = $Output; UPSCALER = '6'; PANEL = '1'; AMBIENT = '1'; AMBIENT_FLOOR = '0.15'; SKIP_CLEAR = '1'; SKIP_MOVIES = '1'; PROCESS_PRIORITY = 'normal'
    # 8 GB card
    RESIDENCY = '1'; RESIDENCY_LIMITED = '1'; LEVELS_ON_DEMAND = '0'; TEXTURE_POOL = '1'; POOL_BLOCK_MB = '16'
    POOL_SPARE_BLOCKS = '4'; POOL_STAGING_BLOCKS = '2'; RIPE_BLOCKS = '2'; TEXTURE_KEEP = '2'; TEXTURE_OVERFLOW_L0 = '1'
    L0_MAX_MB = '4096'; CARD_ROOM_FOR_TARGETS_MB = '384'; CARD_ROOM_FOR_BUFFERS = '0'; CARD_BUFFERS_MIN_MB = '1'
    BAKE_TEXTURES_MS = '8000'; TEXTURE_NO_WAIT = '1'
    # submission
    RELAY = '1'; CARD_STEPS = '2'; FILL_TITLE = '1'; WIDE_BACK = '1'; CARD_REHASH_RUNS = '1'; JOIN_COPIES = '1'
    INDIRECT_WINDOW = '1'; RELAY_COPY = '1'; PLACED_ORDER = '1'; INDIRECT_BATCH = '2'; MESH_BATCH = '8'; MESH_SLOT_MB = '32'; JOIN_PARTS = '16'
    CARD_AWAKE = '0'
    # 6 core CPU
    MAP_THREADS = '1'; TITLE_HIGHEST = '-1'; THIN = '1'; THIN_THREADS = '4'; LAND_THREADS = '2'; PIPELINE_BOOK = '1'
}
if ($Vram4GB) {
    # Explicit opt-in; these are 4 GB-oriented defaults from the launcher
    # reference, not an automatic adapter/VRAM detection or a hard VRAM cap.
    $settings.POOL_BLOCK_MB = '8'; $settings.POOL_SPARE_BLOCKS = '2'; $settings.POOL_STAGING_BLOCKS = '1'
    $settings.L0_MAX_MB = '2048'; $settings.CARD_ROOM_FOR_TARGETS_MB = '256'; $settings.CARD_BUFFERS_MB = '256'
    $settings.TEXTURE_MAX = '512'; $settings.RENDER_SCALE = '0.5'
}
Write-Host $(if ($Vram4GB) { 'Settings: 4 GB-oriented profile (explicit opt-in)' } else { 'Settings: default 8 GB-oriented profile' })
foreach ($k in $settings.Keys) { Set-Item "Env:VICTORY_$k" $settings[$k] }
if ($D3D12Debug) { $env:VICTORY_D3D12_DEBUG = '1' }
if (-not $Sound) { $env:VICTORY_AUDIO = 'off' }
if ($Fg -ge 2) { $env:VICTORY_IGPU_FG = "$Fg" }
if ($FidelityFxDir) { $env:VICTORY_FIDELITYFX_DIR = $FidelityFxDir }
if ($BenchmarkDir) {
    # Benchmark starts only after a successful present sees the trigger file.
    # Do not inject physical pad/mouse input during the measured route.
    $env:VICTORY_BENCH_DIR = $BenchmarkDir
    $env:VICTORY_BENCH_ROUTE = $BenchmarkRoute
    # Hashes make a changed executable visible in settings.txt without copying it.
    $env:VICTORY_BENCH_BUILD_SHA256 = (Get-FileHash -LiteralPath $Exe -Algorithm SHA256 -ErrorAction Stop).Hash
    $env:VICTORY_BENCH_TITLE_SHA256 = (Get-FileHash -LiteralPath $game -Algorithm SHA256 -ErrorAction Stop).Hash
    $env:VICTORY_CONTROLS = 'keyboard'
    $env:VICTORY_NATIVE_MOUSE = '0'
    Write-Host "Benchmark: prepare your save and scene, then create this file from another PowerShell window:"
    Write-Host ("New-Item -ItemType File -Path '{0}'" -f (Join-Path $BenchmarkDir 'go').Replace("'", "''"))
    Write-Host 'Wait for the benchmark-ready log before creating it. Do not use the keyboard or mouse during the route.'
}

# In-memory byte patches (address=new:expected); the file on disk is not touched, and a patch is
# only applied where the expected bytes are found.
$patch = @('0x28d0d60=31c0c3:ffc9f7c1f7ffffff0f94c0c3')
if (-not $KeepQuality) {
    # quality settings (the idea and most addresses are from ToLIManl/VIctory-Hydra's engine.rs, GPL-3.0-or-later):
    # volumetrics 128, LOD scale 0.05, small object cull 3.5, vehicle LOD bias 1.5
    $patch += @(
        '0x1c9bea0=31c085c9b980000000c605c48b8b0601909090c4e279f7c9890582578b0683c007890d61578b0689055f578b06c3:31c085c9b980000000c605c48b8b06010f9fc0c4e279f7c9890582578b0683c007890d61578b0689055f578b06c3',
        '0x224360a=b8cdcc4c3d8905ebabf107c5f96ec090:c5fa1086d4000000c5fa1105e6abf107',
        '0x2243651=c705f161600400006040909090909090:c5fa10860c010000c5fa1105eb616004',
        '0x2243720=c70526d1d9060000c03f909090:c5fa108684010000e813bcca03',
        '0x1df504d=c5f81105af913608:c5f81105ab913608'
    )
    # trees, water, reflections, terrain detail
    $patch += @(
        '0x22436ff=31c990909090:8b8e78010000',
        '0x2243715=31c990909090:8b8e78010000',
        '0x22436e9=31c990909090:8a8e7c010000',
        '0x224370a=31c990909090:8b8e80010000',
        '0x2243738=31c931d29090909090909090:8b8e800000008b96b8000000',
        '0x224375c=31c990909090:8b8e6c010000',
        '0x2243751=31c990909090:8b8ea8000000',
        '0x22436c7=31c990909090:8b8e94010000',
        '0x22436d5=31c990909090:8b8e90010000',
        '0x2243602=31c990:8b4e74',
        '0x5702764=39c09090:83797400',
        '0x5b830cf=b80001000090894604b89000000090894608:8b87a00100008946048b87a4010000894608',
        '0x5b83101=31c990909090:8b8fbc010000',
        '0x2243767=31c931d29090909090:8b4e608b96d0000000',
        '0x224361f=31c931d29090909090:8b4e708b9628010000',
        '0x2243639=31c090909090:8b86b0000000',
        '0x1a66060=41b90100000090:448b8f8c010000',
        '0x45f48b=9090909090909090:c5fa5f05457ab605'
    )
    if (-not $SunShadow) {
        $patch += @(
            '0x5705b63=c705cb72dd0200000000:c705cb72dd0204000000',
            '0x97dc50=b90000000083f800:b90400000083f804',
            '0xcc146b=c70000004842:c7003d8d3043',
            '0x1ce8bb7=be0002000083fa03eb0d:be0004000083fa03770d',
            '0x5ad0b19=31c090909090:8b805c010000',
            '0x22436f4=31c990909090:8b8e54010000',
            '0x5ad0a73=31c990909090:8a8e50010000',
            '0x5ad0a87=31c090909090:8a8659010000',
            '0x5ad0a66=c5f857c090909090:c5fa1086bc000000',
            '0x5ad09fd=c5f857c090909090:c5fa1086c4010000',
            '0xcc1a8c=31c990:8b4868',
            '0x2243775=31c99090909090:837e68030f9dc1'
        )
    }
}
$env:VICTORY_PATCH = $patch -join ','

# What the menu switches while the game runs (rx580/skip/skip_*.txt): passes that are left out, or run every 2nd or
# 4th frame. The set below is what was tested; the menu keeps your own in %LOCALAPPDATA%\victory-rx580.
$state = Join-Path $env:LOCALAPPDATA 'victory-rx580'
New-Item -ItemType Directory -Force $state | Out-Null
$skipFile = Join-Path $state 'skip.txt'
if (-not (Test-Path (Join-Path $state 'modmenu.json'))) {
    $first = foreach ($k in 'bvhskin', 'sptrace', 'sprays', 'spfilter', 'spinject', 'killfx') { '%0'; Get-Content (Join-Path $PSScriptRoot "skip\skip_$k.txt") }
    Set-Content $skipFile $first
}
$env:VICTORY_SKIP_FILE = $skipFile

# Both preparation modes inherit the same settings and cache configuration as
# this launcher. They do not start the game, mod menu or memory watchdog.
if ($Mode -ne 'Run') {
    if ($Mode -eq 'Shaders') {
        & $Exe shaders $GameDir --jobs $PrepareJobs
    } else {
        & $Exe warm --used --jobs $PrepareJobs
    }
    $code = $LASTEXITCODE
    Write-Host "preparation exit code $code"
    exit $code
}

if (-not $DryRun -and -not $NoMenu) {
    $menu = Join-Path $PSScriptRoot 'modmenu\bin\Release\net8.0-windows\modmenu.exe'
    if (Test-Path $menu) { Start-Process $menu } else { "no mod menu: dotnet build rx580\modmenu -c Release (.NET 8 SDK)" }
}
if (-not $DryRun -and -not $NoWatchdog) {
    # memory watchdog: a run can take 20 GB and more
    $watch = Start-Job -ArgumentList $MaxGB, $MinFreeGB -ScriptBlock {
        param($maxGB, $minFreeGB)
        Start-Sleep 5
        while ($p = Get-Process victory -ErrorAction SilentlyContinue | Select-Object -First 1) {
            $free = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB
            if ($p.PrivateMemorySize64 / 1GB -gt $maxGB -or $free -lt $minFreeGB) { Stop-Process -Id $p.Id -Force; return 'closed by the memory watchdog' }
            Start-Sleep 2
        }
    }
}
$runArgs = @('run') + $(if (-not $DryRun) { '--execute' }) + @('--console', 'series-s', $game)
& $Exe @runArgs
$code = $LASTEXITCODE
if (-not $DryRun -and -not $NoWatchdog) { Receive-Job $watch -Wait -AutoRemoveJob }
"exit code $code"
