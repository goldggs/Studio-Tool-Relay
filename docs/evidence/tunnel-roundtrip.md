# User-hosted synthetic tunnel: round trip and teardown passed

The user explicitly shared the guided v2 package's disposable synthetic connection
file while its console remained open. The file, URL, bearer token and nonce are
private local inputs and are not reproduced or committed here. Studio access was
false; these checks only accessed the synthetic GET /probe endpoint.

Initial attempts received no HTTP response (URLError). The sandbox resolver and
Cloudflare DNS-over-HTTPS initially reported NXDOMAIN. On a subsequent check,
both Google and Cloudflare DNS-over-HTTPS resolved the hostname successfully,
with about 770 seconds left on the connection. This is consistent with startup
DNS propagation; it does not prove a universal cause for previous DNS failures.
No TLS/certificate checks were bypassed, no custom IP routing was used, and no
credentials were sent to DNS providers. DNS queries contained only the hostname.

The normal Arena-side checker was rerun without modifications:

```sh
python tools/check_tunnel.py /home/user/uploads/arena-connection.json --output /home/user/tunnel-roundtrip.json
```

Observed independent HTTPS results from Arena:

| Request | HTTP | Expected run-specific marker | Verdict |
| --- | --- | --- | --- |
| No Authorization | 401 | Not returned | Pass |
| Incorrect same-length bearer token | 401 | Not returned | Pass |
| Correct bearer token | 200 | Exact expected synthetic JSON/nonce matched | Pass |

All three checks passed. Redirects were refused, bodies bounded, and TLS
certificate validation remained enabled. The privacy-minimized checker report
contains no URL/token/nonce. Local successful auth alone was not counted as this
remote proof. A printed hostname alone was not counted as readiness.

## Controlled stop and independent post-stop check

The user returned verification-report-2.json and verification-errors.txt after
being asked to press Enter. Observed local report:

```yaml
studio_access: false
local_auth_statuses: [401, 401, 200]
hostname_created: true
stop_reason: user_stopped
accepted_requests_including_local_check: 2
rejected_requests_including_local_checks: 4
```

The error file is empty. The counts align with one local and one external correct-
auth request, and two local plus two external rejected requests. That consistency
supports the reports; it is not a substitute for the independent HTTP evidence.
The Studio field is null because this was menu 2, a tunnel-only run; the prior
Studio content test is recorded separately.

Arena then ran the stopped checker with the already-shared private connection
file. The old valid credential received **HTTP 530**, not 200/401/404, and the
per-run marker was absent. The checker passed. This is an actual HTTP response,
not a DNS failure being misrepresented as proof of deliberate teardown.

## Gate decision and limits

The Phase 0 authenticated HTTPS feasibility and controlled-stop endpoint check
are **passed**. Together with live Windows content evidence, this closes Phase 0.
Phase 1's supported mock-backed functional criteria were already met.

Remote HTTP 530 proves that the old endpoint no longer served the synthetic
origin during the check, not independently that every Windows process was reaped.
The local user_stopped report, empty error output, harness kill-on-close ownership
and automated Windows Job Object test are separate supporting evidence. No process
listing, forced console-close behavior or production launcher was inspected on the
user's PC. Those remain later integration/distribution hardening, not invented
Phase 0 results. No Studio commands were reachable through the synthetic origin.

All data committed here is privacy-minimized metadata. Do not add the connection
file, token, URL, nonce, raw user reports or screenshots to this repository.
Future production tunnel readiness should account for bounded DNS propagation;
never equate printing a hostname with readiness or retry uncertain writes to work
around a connectivity delay.
