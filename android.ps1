# Build ban Android va cai len dien thoai dang cam USB. Dung: .\android.ps1
$ErrorActionPreference = 'Stop'
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
$env:NDK_HOME = (Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory | Sort-Object { [version]$_.Name } | Select-Object -Last 1).FullName
$env:JAVA_HOME = (Get-ChildItem "$env:ProgramFiles\Microsoft\jdk-21*" -Directory | Select-Object -Last 1).FullName
Set-Location $PSScriptRoot
# Socket noi bo cua Java hong khi nam trong thu muc Temp mac dinh, lam Gradle khong ket noi duoc voi daemon.
$sock = New-Item -ItemType Directory -Force "$PSScriptRoot\src-tauri\target\sock"
$env:JAVA_TOOL_OPTIONS = "-Djdk.net.unixdomain.tmpdir=$($sock.FullName)"
npx tauri android build --debug --apk --target aarch64
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$adb = "$env:ANDROID_HOME\platform-tools\adb.exe"
$apk = Get-ChildItem 'src-tauri\gen\android\app\build\outputs\apk' -Recurse -Filter '*.apk' | Sort-Object LastWriteTime | Select-Object -Last 1
Write-Host "APK: $($apk.FullName) ($([math]::Round($apk.Length / 1MB)) MB)"
& $adb install -r $apk.FullName
if ($LASTEXITCODE) { exit $LASTEXITCODE }
& $adb shell am start -n vn.personal.netnavi/.MainActivity
