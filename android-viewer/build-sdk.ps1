param(
    [Parameter(Mandatory)] [string] $Sdk,
    [Parameter(Mandatory)] [string] $Jdk
)

$ErrorActionPreference = 'Stop'
$sdkPath = (Resolve-Path -LiteralPath $Sdk).Path
$jdkPath = (Resolve-Path -LiteralPath $Jdk).Path
$buildTools = Join-Path $sdkPath 'build-tools/34.0.0'
$androidJar = Join-Path $sdkPath 'platforms/android-34/android.jar'
$buildRoot = (New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot 'build/sdk') -Force).FullName
$dependencies = (New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot 'build/dependencies') -Force).FullName
$qrDecoder = Join-Path $dependencies 'zxing-core-3.5.4.jar'
$qrChecksum = '71DE5D89341B5FCF5DD89DA7F44E84D825D0E084CDF3EC77C9ABE26B0F0CEB13'
$qrUrl = 'https://repo.maven.apache.org/maven2/com/google/zxing/core/3.5.4/core-3.5.4.jar'
$stage = (New-Item -ItemType Directory -Path (Join-Path $buildRoot ([Guid]::NewGuid().ToString()))).FullName
$classes = (New-Item -ItemType Directory -Path (Join-Path $stage 'classes')).FullName
$dex = (New-Item -ItemType Directory -Path (Join-Path $stage 'dex')).FullName
$previousJava = $env:JAVA_HOME
$env:JAVA_HOME = $jdkPath

function Invoke-BuildTool([string] $Path, [Parameter(ValueFromRemainingArguments)] [string[]] $ToolArguments) {
    & $Path @ToolArguments
    if ($LASTEXITCODE -ne 0) { throw "$Path failed with exit code $LASTEXITCODE" }
}

try {
    if (!(Test-Path -LiteralPath $qrDecoder)) {
        $download = Join-Path $stage 'zxing-core.jar'
        Invoke-WebRequest -Uri $qrUrl -OutFile $download
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $download).Hash -ne $qrChecksum) {
            throw 'ZXing checksum verification failed'
        }
        Copy-Item -LiteralPath $download -Destination $qrDecoder
    } elseif ((Get-FileHash -Algorithm SHA256 -LiteralPath $qrDecoder).Hash -ne $qrChecksum) {
        throw 'Cached ZXing checksum verification failed'
    }
    $manifest = Join-Path $stage 'AndroidManifest.xml'
    $assets = Join-Path $PSScriptRoot 'app/src/main/assets'
    $resources = Join-Path $PSScriptRoot 'app/src/main/res'
    $compiledResources = Join-Path $stage 'resources.zip'
    [xml] $xml = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'app/src/main/AndroidManifest.xml')
    $xml.DocumentElement.SetAttribute('package', 'io.universaldevicedashboard.viewer')
    $xml.Save($manifest)
    $sourceDir = Join-Path $PSScriptRoot 'app/src/main/java/io/universaldevicedashboard/viewer'
    $sources = @(Get-ChildItem -LiteralPath $sourceDir -Filter '*.java' | ForEach-Object FullName)

    $jar = Join-Path $stage 'viewer.jar'
    $dexViewer = Join-Path $stage 'viewer-dex-input.jar'
    $dexQrDecoder = Join-Path $stage 'zxing-dex-input.jar'
    $raw = Join-Path $stage 'viewer-unaligned.apk'
    $aligned = Join-Path $stage 'viewer-aligned.apk'
    $signed = Join-Path $stage 'viewer-signed.apk'
    Invoke-BuildTool (Join-Path $jdkPath 'bin/javac.exe') '--release' '11' '-encoding' 'UTF-8' '-classpath' "$androidJar;$qrDecoder" '-d' $classes @sources
    Invoke-BuildTool (Join-Path $jdkPath 'bin/jar.exe') '--create' '--file' $jar '-C' $classes '.'
    $prepareDex = Join-Path $PSScriptRoot 'PrepareDexInput.java'
    Invoke-BuildTool (Join-Path $jdkPath 'bin/java.exe') $prepareDex $jar $dexViewer
    Invoke-BuildTool (Join-Path $jdkPath 'bin/java.exe') $prepareDex $qrDecoder $dexQrDecoder
    Invoke-BuildTool (Join-Path $buildTools 'd8.bat') '--lib' $androidJar '--min-api' '29' '--output' $dex $dexViewer $dexQrDecoder
    $aapt2 = Join-Path $buildTools 'aapt2.exe'
    Invoke-BuildTool $aapt2 'compile' '--dir' $resources '-o' $compiledResources
    Invoke-BuildTool $aapt2 'link' '-I' $androidJar '--manifest' $manifest '-A' $assets '--min-sdk-version' '29' '--target-sdk-version' '34' '--version-code' '9' '--version-name' '0.4.0-preview.3' '--debug-mode' '-o' $raw $compiledResources
    Invoke-BuildTool (Join-Path $jdkPath 'bin/jar.exe') '--update' '--file' $raw '-C' $dex 'classes.dex'
    Invoke-BuildTool (Join-Path $buildTools 'zipalign.exe') '-f' '4' $raw $aligned

    $signingKey = Join-Path $buildRoot 'debug.keystore'
    if (!(Test-Path -LiteralPath $signingKey)) {
        Invoke-BuildTool (Join-Path $jdkPath 'bin/keytool.exe') '-genkeypair' '-keystore' $signingKey '-storepass' 'android' '-keypass' 'android' '-alias' 'androiddebugkey' '-dname' 'CN=UDD Viewer Debug' '-keyalg' 'RSA' '-keysize' '2048' '-validity' '365'
    }
    Invoke-BuildTool (Join-Path $buildTools 'apksigner.bat') 'sign' '--ks' $signingKey '--ks-pass' 'pass:android' '--key-pass' 'pass:android' '--out' $signed $aligned
    Invoke-BuildTool (Join-Path $buildTools 'apksigner.bat') 'verify' '--verbose' $signed
    $artifact = Join-Path $buildRoot 'udd-viewer-debug.apk'
    Copy-Item -LiteralPath $signed -Destination $artifact -Force
    Write-Output $artifact
} finally {
    $env:JAVA_HOME = $previousJava
    $stagePath = (Resolve-Path -LiteralPath $stage).Path
    $verifiedRoot = (Resolve-Path -LiteralPath $buildRoot).Path + [IO.Path]::DirectorySeparatorChar
    if ($stagePath.StartsWith($verifiedRoot, [StringComparison]::OrdinalIgnoreCase)) {
        Remove-Item -LiteralPath $stagePath -Recurse -Force
    }
}
