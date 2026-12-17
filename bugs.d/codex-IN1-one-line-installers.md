- [ ] 2026-12-17 (Windows): **Updating can interrupt downloads even if the checksum fails** (found in testing).
  `windows/install-windows.ps1` force-stops installed copies before checking the installer. Check first, let the app
  save its list through Quit, and reopen it only if it was running.
  - [ ] Windows
