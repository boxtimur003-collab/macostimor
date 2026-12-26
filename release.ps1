# Run under PowerShell 7 on Windows. The private key never goes into a distribution.
param([switch]$Init,[string]$InputFile="target\release\Timor.exe",[string]$OutputFile="target\Timor.exe",[string]$KeyFile="$PSScriptRoot\..\Timor-local-key.dpapi")
$ErrorActionPreference="Stop"
$pub="$PSScriptRoot\assets\release-key.bin"
$rsa=[Security.Cryptography.RSA]::Create(2048)
$scope=[Security.Cryptography.DataProtectionScope]::CurrentUser
try{
if($Init){
 if((Test-Path -LiteralPath $KeyFile) -or (Test-Path -LiteralPath $pub)){throw 'Key already present'}
 $wrapped=[Security.Cryptography.ProtectedData]::Protect($rsa.ExportPkcs8PrivateKey(),$null,$scope)
 [IO.File]::WriteAllBytes($KeyFile,$wrapped)
 $params=$rsa.ExportParameters($false)
 [byte[]]$blob=([byte[]](82,83,65,49,0,8,0,0,3,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0))+$params.Exponent+$params.Modulus
 [IO.File]::WriteAllBytes($pub,$blob)
 return
}
$priv=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($KeyFile),$null,$scope)
$read=0
$rsa.ImportPkcs8PrivateKey($priv,[ref]$read)
if([Convert]::ToBase64String($rsa.ExportParameters($false).Modulus) -ne [Convert]::ToBase64String([byte[]]([IO.File]::ReadAllBytes($pub)[27..282]))){throw 'Wrong release key'}
$item=Get-Item -LiteralPath $InputFile
if($item.VersionInfo.ProductName -ne 'Timor'){throw 'Not a Timor release'}
$version=$item.VersionInfo.ProductVersion
if($version -notmatch '^\d+\.\d+\.\d+$' -or $version.Length -gt 15){throw 'Bad version'}
[byte[]]$bytes=[IO.File]::ReadAllBytes($item.FullName)
[byte[]]$tail=[Text.Encoding]::ASCII.GetBytes('TIMORV01'+$version.PadRight(16))
[Array]::Resize([ref]$bytes,$bytes.Length+24)
$tail.CopyTo($bytes,$bytes.Length-24)
$sig=$rsa.SignData($bytes,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
$out=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputFile)
if($out -eq $item.FullName){throw 'Select a separate output file'}
$stream=[IO.File]::Open($out,[IO.FileMode]::Create)
try{$stream.Write($bytes,0,$bytes.Length);$stream.Write($sig,0,$sig.Length)}finally{$stream.Dispose()}
}finally{$rsa.Dispose()}
