import { test, expect } from 'bun:test';
import { isPolling } from '../../ai/shared/hooks/checks/no-poll-loops.mjs';

test('detects PowerShell polling loops and ignores standalone or quoted sleep', () => {
  for (const command of ['while ($true) { Start-Sleep 1 }', 'do { sleep 1 } while ($true)', 'for ($i=0; $i -lt 3; $i++) { Start-Sleep 1 }', 'foreach ($x in $items) { sleep 1 }']) expect(isPolling(command)).toBe(true);
  for (const command of ['while ($true) { Write-Output sleep }', 'Start-Sleep 1', 'Write-Output "while ($true) { Start-Sleep 1 }"', 'while ($true) { Write-Output hi }; Start-Sleep 1']) expect(isPolling(command)).toBe(false);
});

