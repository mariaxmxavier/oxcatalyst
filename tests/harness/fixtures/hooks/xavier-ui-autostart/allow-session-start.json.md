---
type: Source File
title: "allow-session-start.json"
description: "xavier-ui-autostart hook fixture: expects no output when the session starts with autostart disabled by the test runner."
resource: /tests/ai/fixtures/hooks/xavier-ui-autostart/allow-session-start.json
timestamp: 2026-11-30T00:00:00Z
---

# allow-session-start.json

xavier-ui-autostart hook fixture: expects no output because the conformance runner sets
`XAVIER_UI_AUTOSTART=0`, so no Xavier UI window is launched during tests.
