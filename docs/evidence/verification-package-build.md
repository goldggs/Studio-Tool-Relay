# Guided verification package build evidence

Implementation commit: 36d38f5.
Workflow: https://github.com/goldggs/Studio-Tool-Relay/actions/runs/49766429287

Observed completed success on both Windows and Ubuntu, including formatting,
Clippy, Rust mock/core/harness tests and three Python helper tests. Rust integration
count is 67 on Linux and 68 on Windows (additional Job Object termination test).
The Windows PowerShell downloader parsed and successfully fetched the pinned
Cloudflare release with its expected SHA-256. The downloaded dependency was removed
from CI packaging: the user still explicitly consents to that separate download.

The final Windows artifact contains exactly:

- studio-verification.exe
- run-verification.cmd
- download-cloudflared.ps1
- README.txt
- BUILD.txt
- SHA256SUMS.txt

The artifact was downloaded through the authenticated official API, redirect auth
was removed on the archive download hop, BUILD.txt matched the source commit,
every included file hash matched its manifest, and the executable had a PE/MZ
header. The package itself is unsigned; checksums are not publisher signatures.

Executable SHA-256:
`389d5373ff3feb39a71234aa3ad145c9143143bb64cc77aa7527c8b7b0c52212`

Delivered ZIP SHA-256:
`5d203671d18ea195ab00e052d404e69c4e2d07d975ff96ff0bd2a33bb4880ec1`

The initial CI attempt caught unsafe native-child unwrapping in Windows-only code.
That API was removed, not exempted from the repository's unsafe-code prohibition.
The supervisor now observes an atomically published completion marker and uses
only safe wrapper APIs. The final implementation passed Windows CI afterwards.

These are build/automated results only. No live Studio text/image or remote tunnel
success is claimed. The user must run the guided package, share its explicitly
consented synthetic connection file while it stays live, then stop it and return
the privacy-minimized report. See ../verification.md for evidence collection.
Documentation-only ledger updates after this commit do not alter the tested code.
