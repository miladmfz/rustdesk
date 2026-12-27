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
## Local checks on Windows

Run these commands from the repository root with the pinned hbb_common submodule populated.

    cargo test --manifest-path tests/kd-dual/Cargo.toml --locked
    cargo build --manifest-path tests/kd-dual/Cargo.toml --locked --example loopback
    python -m unittest discover -s .github/scripts -p "test_kowsardesk_*.py"

The first suite includes TCP selection, the generated protobuf registration, dropped UDP replies on either site, UUID conflict responses, and a bounded retry delay. The loopback driver takes only local ports. Its register and conflict modes write a synthetic identity to a disposable registry. Never point it at a live server. The relay mode writes a binary request using the lab public key. It is not a GUI client.

For the local native library check on x64, prepare Visual Studio 2022 C++ tools, Rust, and a sibling kd-vcpkg checkout matching the baseline in vcpkg.json. Bootstrap it with bootstrap-vcpkg.bat. Restore the two generated src/bridge_generated*.rs files from the same commit's bridge-artifact in the Windows/Android workflow. Do not mix bridge versions. Run:

    pwsh -File .github/scripts/check-kowsardesk-native.ps1 -InstallDependencies
    pwsh -File .github/scripts/check-kowsardesk-native.ps1 -Test
    pwsh -File .github/scripts/check-kowsardesk-native.ps1 -Build

The helper scopes VCPKG_ROOT, LIBCLANG_PATH and the MSVC header search path to this process. If using another install, specify -VcpkgRoot and -ClangDir. Hardware codecs and the packaged Flutter applications are built by the release workflow. The test address 192.0.2.45 may be used for a local compilation check only. Never set this address for distribution.

For the two-site protocol exercise use two disposable loopback-only server pairs (the stock binaries may listen on all interfaces). Use separate working directories and the same lab signing identity. Register the synthetic device against each hbbs and check rejection of a different UUID for the same ID. Stop one pair, race TCP to the two hbbs ports, register on the survivor and send a binary echo both ways through its hbbr WebSocket. Restart the first pair and confirm that the original ID is still accepted and another UUID is denied. Repeat with the sites reversed. Remove lab keys and databases afterwards. This validates transport and registry behavior independently of desktop capture and the consent flow.
