@echo off
setlocal
set "PSModulePath=%SystemRoot%\System32\WindowsPowerShell\v1.0\Modules"
cd /d "%~dp0" || exit /b 1
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; if (Get-Process rustary -ErrorAction SilentlyContinue) {throw 'Close Rustary using Alt+F4 and try again.'}; function FileDigest($path) { $sha=[Security.Cryptography.SHA256]::Create(); try { [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($path))).Replace('-','') } finally { $sha.Dispose() } }; $hash=FileDigest (Join-Path $PWD rustary.exe); if (!(Select-String -Quiet -Path ./SHA256SUMS.txt -Pattern ('^'+$hash+'  rustary\.exe$'))) {throw 'Checksum mismatch'}; $dir=Join-Path $env:LOCALAPPDATA ('Programs\Rustary\'+$hash.Substring(0,12)); $null=New-Item -ItemType Directory -Force -Path $dir; $exe=Join-Path $dir rustary.exe; Copy-Item ./rustary.exe $exe -Force; if ((FileDigest $exe) -ne $hash) {throw 'Copy failed'}; $link=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Rustary.lnk')); $link.TargetPath=$exe; $link.WorkingDirectory=$dir; $link.Save(); Start-Process -FilePath $exe"
if errorlevel 1 (
    pause
    exit /b 1
)
