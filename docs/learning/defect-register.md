# Reported defects

## Windows opened a terminal alongside Photo

The Windows release of 0.3.11 requested a console at startup. In 0.3.12, the release uses the graphical subsystem and debug builds keep their console. The [Windows launch test](gate-proofs.md#windows-launch) checks the built executable.
