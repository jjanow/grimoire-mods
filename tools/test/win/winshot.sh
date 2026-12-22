#!/bin/bash
# winshot.sh SSH_HOST USER OUT.png -- picture of the Windows session (see winshot.ps1), copied to OUT.png.
H=${1:?usage: winshot.sh SSH_HOST USER OUT.png}; U=${2:?}; OUT=${3:?}; HERE=$(cd "$(dirname "$0")" && pwd)
scp -q "$HERE/winshot.ps1" "$H":C:/grim-test/winshot.ps1
ssh "$H" "schtasks /Create /F /TN grimshot /TR 'conhost.exe --headless powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\grim-test\winshot.ps1' /SC ONCE /ST 23:59 /IT /RU $U | Out-Null; schtasks /Run /TN grimshot | Out-Null; Start-Sleep 5; schtasks /Delete /F /TN grimshot | Out-Null"
scp -q "$H":C:/grim-test/shot.png "$OUT"
