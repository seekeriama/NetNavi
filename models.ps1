# Tai model nghe "OK Navi", nhan dang va giong doc tieng Viet cho ban Windows (khoang 145 MB). Dung: .\models.ps1
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$base = 'https://github.com/k2-fsa/sherpa-onnx/releases/download'
$out = "$env:APPDATA\vn.personal.netnavi\models"
$kws = 'sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01'
$asr = 'sherpa-onnx-zipformer-vi-int8-2025-04-20'
$tts = 'vits-piper-vi_VN-vais1000-medium'
$temp = Join-Path ([IO.Path]::GetTempPath()) "netnavi-$([guid]::NewGuid())"
New-Item -ItemType Directory -Force "$temp\x", "$out\wake", "$out\vi", "$out\speech" | Out-Null

# Ma SHA-256 ghi san: file tai ve khac ban da kiem thi dung ngay, chua giai nen.
function Get-Checked($url, $name, $sha) {
    Write-Host "Tai $name"
    Invoke-WebRequest -UseBasicParsing $url -OutFile "$temp\$name"
    if ((Get-FileHash "$temp\$name" -Algorithm SHA256).Hash -ne $sha) { throw "$name khong dung ma SHA-256, khong cai." }
}
try {
    Get-Checked "$base/kws-models/$kws.tar.bz2" 'kws.tar.bz2' 'f170013b4716e41b62b9bfd809687c207cef798ef9bc6534d524e17af9b6561a'
    Get-Checked "$base/asr-models/$asr.tar.bz2" 'asr.tar.bz2' '48d0fdc9b3515eb9b00c4dfec2883207ee5ebe5c95b1959e7afce87fc3391938'
    Get-Checked "$base/asr-models/silero_vad.onnx" 'vad.onnx' '9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6'
    Get-Checked "$base/tts-models/$tts.tar.bz2" 'tts.tar.bz2' 'fa1367710767d36ed5cf13b4a449e20c35ffd12791c2e47c2e64142bfa55551a'
    foreach ($a in 'kws', 'asr', 'tts') {
        & "$env:SystemRoot\System32\tar.exe" -xf "$temp\$a.tar.bz2" -C "$temp\x"
        if ($LASTEXITCODE) { throw "Khong giai nen duoc $a" }
    }
    foreach ($p in 'encoder', 'decoder', 'joiner') { Copy-Item "$temp\x\$kws\$p-epoch-12-avg-2-chunk-16-left-64.int8.onnx" "$out\wake\$p.onnx" -Force }
    Copy-Item "$temp\x\$kws\tokens.txt" "$out\wake\" -Force
    Copy-Item "$temp\x\$asr\encoder-epoch-12-avg-8.int8.onnx" "$out\vi\encoder.onnx" -Force
    Copy-Item "$temp\x\$asr\decoder-epoch-12-avg-8.onnx" "$out\vi\decoder.onnx" -Force
    Copy-Item "$temp\x\$asr\joiner-epoch-12-avg-8.int8.onnx" "$out\vi\joiner.onnx" -Force
    Copy-Item "$temp\x\$asr\tokens.txt" "$out\vi\" -Force
    Copy-Item "$temp\x\$tts\vi_VN-vais1000-medium.onnx" "$out\speech\voice.onnx" -Force
    Copy-Item "$temp\x\$tts\tokens.txt", "$temp\x\$tts\espeak-ng-data" "$out\speech\" -Recurse -Force
    Copy-Item "$temp\vad.onnx" "$out\" -Force
    Write-Host "Xong. Model nam trong $out"
} finally { Remove-Item -Recurse -Force $temp }
