# Build ban Android (release), ky bang khoa rieng roi cai len dien thoai dang cam USB. Dung: .\android.ps1
$ErrorActionPreference = 'Stop'
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
$env:NDK_HOME = (Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory | Sort-Object { [version]$_.Name } | Select-Object -Last 1).FullName
$env:JAVA_HOME = (Get-ChildItem "$env:ProgramFiles\Microsoft\jdk-21*" -Directory | Select-Object -Last 1).FullName
$tools = (Get-ChildItem "$env:ANDROID_HOME\build-tools" -Directory | Sort-Object { [version]$_.Name } | Select-Object -Last 1).FullName
Set-Location $PSScriptRoot

# Khoa ky nam ngoai du an. Mat khau duoc Windows ma hoa, chi tai khoan nay tren may nay mo duoc.
$keys = "$env:USERPROFILE\.netnavi"
$store = "$keys\release.p12"; $secret = "$keys\release.pass"; $lineage = "$keys\lineage.bin"
$debugStore = "$env:USERPROFILE\.android\debug.keystore"
if (-not (Test-Path $store)) {
    New-Item -ItemType Directory -Force $keys | Out-Null
    $bytes = New-Object byte[] 32
    [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
    $env:NAVI_PASS = ($bytes | ForEach-Object { $_.ToString('x2') }) -join ''
    ConvertTo-SecureString $env:NAVI_PASS -AsPlainText -Force | ConvertFrom-SecureString | Set-Content -Encoding ascii $secret
    & "$env:JAVA_HOME\bin\keytool.exe" -genkeypair -keystore $store -storetype PKCS12 -alias netnavi -keyalg EC -groupname secp256r1 -validity 10950 -dname 'CN=NetNavi' -storepass:env NAVI_PASS
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
$env:NAVI_PASS = [Net.NetworkCredential]::new('', (Get-Content $secret | ConvertTo-SecureString)).Password

# Socket noi bo cua Java hong khi nam trong thu muc Temp mac dinh, lam Gradle khong ket noi duoc voi daemon.
$sock = New-Item -ItemType Directory -Force "$PSScriptRoot\src-tauri\target\sock"
$env:JAVA_TOOL_OPTIONS = "-Djdk.net.unixdomain.tmpdir=$($sock.FullName)"
try {
    # Ban dau tien ky bang khoa debug. Chung nhan doi khoa cho phep cap nhat de len ma khong mat du lieu.
    if (-not (Test-Path $lineage)) {
        & "$tools\apksigner.bat" rotate --out $lineage --old-signer --ks $debugStore --ks-pass pass:android --new-signer --ks $store --ks-pass env:NAVI_PASS
        if ($LASTEXITCODE) { exit $LASTEXITCODE }
    }
    npx tauri android build --apk --target aarch64
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $raw = Get-Item 'src-tauri\gen\android\app\build\outputs\apk\universal\release\app-universal-release-unsigned.apk'
    $apk = "$PSScriptRoot\src-tauri\target\NetNavi.apk"
    & "$tools\zipalign.exe" -f -P 16 4 $raw.FullName $apk
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    & "$tools\apksigner.bat" sign --min-sdk-version 31 --rotation-min-sdk-version 28 --v2-signing-enabled false --lineage $lineage --ks $debugStore --ks-pass pass:android --next-signer --ks $store --ks-pass env:NAVI_PASS $apk
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally { $env:NAVI_PASS = $null }
Write-Host "APK: $apk ($([math]::Round((Get-Item $apk).Length / 1MB, 1)) MB)"
$adb = "$env:ANDROID_HOME\platform-tools\adb.exe"
& $adb install -r $apk
if ($LASTEXITCODE) { exit $LASTEXITCODE }
& $adb shell am start -n vn.personal.netnavi/.MainActivity
