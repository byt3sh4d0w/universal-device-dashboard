param(
    [Parameter(Mandatory)]
    [System.Net.IPAddress] $PcAddress,

    [string] $OpenSsl = 'openssl.exe'
)

$ErrorActionPreference = 'Stop'
if ($PcAddress.AddressFamily -ne [System.Net.Sockets.AddressFamily]::InterNetwork) {
    throw 'Choose a private IPv4 address for the PC.'
}
$addressBytes = $PcAddress.GetAddressBytes()
if ($addressBytes[0] -ne 10 -and $addressBytes[0] -ne 127 -and
    -not ($addressBytes[0] -eq 172 -and $addressBytes[1] -ge 16 -and $addressBytes[1] -le 31) -and
    -not ($addressBytes[0] -eq 192 -and $addressBytes[1] -eq 168)) {
    throw 'Choose a private IPv4 address for the PC.'
}
$opensslPath = (Get-Command $OpenSsl -CommandType Application).Source
$directory = Join-Path $env:LOCALAPPDATA ('UDD-Android-Pairing-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $directory | Out-Null

function Invoke-PairingOpenSsl {
    & $opensslPath @args
    if ($LASTEXITCODE -ne 0) { throw 'OpenSSL could not create the certificate material.' }
}

Push-Location -LiteralPath $directory
try {
    Invoke-PairingOpenSsl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes `
        -keyout temporary-ca-key.pem -out pc-ca.pem -days 1 -subj '/CN=UDD Android pilot CA' `
        -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign'
    @('basicConstraints=critical,CA:FALSE', 'keyUsage=critical,digitalSignature',
        'extendedKeyUsage=serverAuth', "subjectAltName=IP:$PcAddress") | Set-Content -LiteralPath server.ext -Encoding Ascii
    @('basicConstraints=critical,CA:FALSE', 'keyUsage=critical,digitalSignature',
        'extendedKeyUsage=clientAuth') | Set-Content -LiteralPath viewer.ext -Encoding Ascii
    Invoke-PairingOpenSsl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes `
        -keyout pc-key.pem -out pc.csr -subj '/CN=UDD PC'
    Invoke-PairingOpenSsl x509 -req -in pc.csr -CA pc-ca.pem -CAkey temporary-ca-key.pem `
        -CAcreateserial -extfile server.ext -out pc-cert.pem -days 1
    Invoke-PairingOpenSsl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes `
        -keyout temporary-viewer-key.pem -out viewer.csr -subj '/CN=UDD Android Viewer'
    Invoke-PairingOpenSsl x509 -req -in viewer.csr -CA pc-ca.pem -CAkey temporary-ca-key.pem `
        -CAcreateserial -extfile viewer.ext -out viewer-cert.pem -days 1
    Invoke-PairingOpenSsl pkcs12 -export -inkey temporary-viewer-key.pem -in viewer-cert.pem `
        -certfile pc-ca.pem -name 'UDD Android Viewer' -out viewer.p12
    Invoke-PairingOpenSsl x509 -in pc-ca.pem -noout -fingerprint -sha256
    Write-Output "Pairing files: $directory"
} catch {
    foreach ($file in @('pc-key.pem', 'pc-ca.pem', 'pc-cert.pem', 'viewer-cert.pem', 'viewer.p12')) {
        if (Test-Path -LiteralPath $file -PathType Leaf) { Remove-Item -LiteralPath $file }
    }
    throw
} finally {
    foreach ($file in @('temporary-ca-key.pem', 'temporary-viewer-key.pem', 'pc.csr', 'viewer.csr', 'pc-ca.srl', 'server.ext', 'viewer.ext')) {
        if (Test-Path -LiteralPath $file -PathType Leaf) { Remove-Item -LiteralPath $file }
    }
    Pop-Location
}
