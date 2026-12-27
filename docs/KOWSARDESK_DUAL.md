# KowsarDesk dual registration pilot

Applies to native clients only. Leave GitHub Actions variable KD_SECONDARY_IPV4 empty for standard single-server builds. Use a distinct fixed IPv4 without port for the second host. The address is compiled into both clients. Rebuild to change it. Deployment requires both sides to use the pilot for full redundancy.

Both OSS sites need matching server signing identity, consistent device ID ownership and their own advertised hbbr addresses. Verify key fingerprints out of band. Never put private signing material in CI. Start with an isolated pilot, reconcile ID conflicts before rollout and arrange ongoing ownership reconciliation. Independent SQLite registries do not replicate. Do not mount one writable SQLite database across sites.

The controller races TCP establishment for ordinary ID connections. An existing account token or explicitly selected third-party server stays pinned to its original site. A second route is attempted for offline, unknown ID and selected transport errors. Key failures do not trigger this retry. A live relay session may disconnect and require reconnect. If the two parties cannot reach a common site, this cannot bridge a partition.

Acceptance before distribution:
1. Confirm identity on both sites matches the same test endpoint, including after a restart.
2. With both sites reachable verify authenticated direct and forced relay sessions.
3. Isolate each site in turn on test devices and reconnect. Verify the remaining site and recovered registration.
4. Verify a duplicate registration cannot rotate the ID or route to an unintended peer. Test an old primary-only peer and a rejected account token.
5. Check Windows installer, portable, Android foreground and background separately. Web and dashboard aggregation require separate integration.
