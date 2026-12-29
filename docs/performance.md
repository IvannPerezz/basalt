# Performance

Measured on 29 December 2026 with the release build of phase 9, on one computer with Windows 11, with one instance
and no account.

| Objective | Result |
|---|---|
| Installer under 20 MB, without WebView2 or Java | 9.2 MB |
| Usable in less than 2 seconds | 0.53 to 0.57 s, and 0.85 s the first time |
| No CPU at rest | 0.16 % of one core during 20 seconds |

At rest it uses 222 MB of private memory, almost all of WebView2. The window can be closed while playing, which
frees it: Settings → Game.

The start goes from the creation of the process until the home page has a title or a button. It was not measured after
restarting the computer, nor on Linux or macOS.
