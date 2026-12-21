#!/bin/bash
# winrun.sh SSH_HOST USER -- start C:\grim-test\game\Grimoire.exe in the user's interactive (RDP) session through an
# /IT scheduled task, from its own folder; prints the game's PID. Stop it with: ssh HOST Stop-Process -Id PID.
H=${1:?usage: winrun.sh SSH_HOST USER}; U=${2:?}
ssh "$H" "Set-Content -Encoding ascii C:\grim-test\run.cmd \"@echo off\`r\`ncd /d C:\grim-test\game\`r\`nstart \`\"\`\" Grimoire.exe\`r\`n\"; schtasks /Create /F /TN grimtest /TR C:\grim-test\run.cmd /SC ONCE /ST 23:59 /IT /RU $U | Out-Null; schtasks /Run /TN grimtest | Out-Null; Start-Sleep 6; schtasks /Delete /F /TN grimtest | Out-Null; (Get-Process Grimoire).Id"
