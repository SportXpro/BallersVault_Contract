# BallersVault Contract

*Fund the journey. Verify the progress. Never own the player.*

The Soroban smart contract behind **BallersVault**, a proof-of-impact sponsorship protocol for young footballers on Stellar. It holds sponsors' USDC in purpose-locked funds. Money is released only to approved suppliers, against invoices, after independent verification. The contract also records verified development milestones and keeps each sponsor's non-transferable Impact Passport.

It is **not** an investment contract. Sponsors get no stake in any player and no share of future earnings.

Related repositories: `BallersVault_Backend` (API and indexer), `BallersVault_Frontend` (web app), `BallersVault_Mobile` (Expo app).

## How it works

```
Sponsor ──contribute──▶ Fund (player + purpose, USDC in escrow)
                          │
Academy ──submit_request(supplier, amount)──▶ amount reserved
Supplier ──attach_invoice(sha256)
Verifier(s) ──approve_request ×threshold──▶ Approved, dispute window starts
Sponsor / verifier / admin ──open_dispute──▶ frozen until admin resolves
anyone ──release (after window)──▶ USDC → supplier, receipt event
Sponsor ──sync_passport──▶ Impact Passport counters
```

| Safeguard | How it's enforced |
| --- | --- |
| **Purpose lock** | A fund has one `Category`. Money can only leave to a registered supplier approved for that category (via a fully approved request), or as a pro-rata refund to sponsors after cancellation. No function pays the player, the academy or the admin. |
| **Independent verification** | Approval needs the academy's request, the supplier's invoice and `verifier_threshold` approvals from registered verifiers. **One address holds one role**, and a verifier can never approve a request where it is the academy or the supplier. |
| **Dispute window** | An approved request waits `dispute_window_secs` before release. During that window, the fund's sponsors, any verifier or the admin can freeze it. The admin then upholds the dispute (request rejected, money back in the fund) or dismisses it (release allowed immediately; it can't be re-disputed). |
| **Minors** | Players are an id plus `profile_hash`, a sha256 commitment to a private, salted off-chain record. Players under 18 can't be funded until an independent verifier records a guardian-consent commitment. No names, birth dates, addresses, schools or documents are stored on-chain. |
| **Impact Passport** | Per-sponsor counters: players supported, funds supported, equipment purchases verified, training sessions funded, trial journeys funded. A sponsor is credited only for payments released *after* their first contribution to that fund. The passport has no transfer function. |
| **Pause** | The admin can pause contributions, requests, approvals and releases. Disputes and refunds keep working while paused. |

## Interface

Initialisation is atomic at deploy time: `__constructor(admin, token, verifier_threshold, dispute_window_secs)`. The threshold must be 1–10 and the window at most 30 days.

| Area | Functions |
| --- | --- |
| Admin | `set_config`, `set_paused`, `propose_admin` / `accept_admin` (two-step), `upgrade`, `set_role(account, role, categories, metadata_hash)`, `deactivate_role` |
| Players | `register_player(academy, profile_hash, is_minor)`, `update_player_profile` (voids verification), `verify_player(verifier, id, consent_hash?)` |
| Funds | `create_fund(academy, player_id, category, target, metadata_hash)`, `contribute(sponsor, fund_id, amount)`, `close_fund`, `cancel_fund`, `claim_refund` |
| Requests | `submit_request(academy, fund_id, supplier, amount, units, details_hash)`, `attach_invoice`, `approve_request`, `reject_request`, `cancel_request`, `release` |
| Disputes | `open_dispute(caller, request_id, reason_hash)`, `resolve_dispute(dispute_id, upheld, resolution_hash)` |
| Progress | `propose_milestone(academy, player_id, kind, evidence_hash)`, `decide_milestone(verifier, id, approve, reason_hash?)` |
| Passport | `sync_passport(sponsor, fund_id)`, `passport(sponsor)` |
| Views | `admin`, `token`, `config`, `paused`, `role`, `player`, `fund`, `contribution`, `fund_releases`, `request`, `dispute`, `milestone` |

Enums travel as `u32`:

- `Role`: Academy=1, Supplier=2, Verifier=3
- `Category`: Equipment=0, Training=1, Travel=2, Trial=3, Medical=4, Education=5. A supplier's `categories` is a bitmask of `1 << Category`.
- `MilestoneKind`: TrainingBlock=0, Tournament=1, ProfessionalTrial=2, ScoutingAssessment=3

Errors are numbered in [`errors.rs`](soroban/crates/ballers-vault/src/errors.rs) and must never be renumbered. Every state change emits an event with a `bv` topic first ([`events.rs`](soroban/crates/ballers-vault/src/events.rs)); the backend indexer reads these. Per-fund requests are capped at 64, so passport syncs stay within resource limits.

## Repository layout

```
soroban/
  Cargo.toml                 workspace + release profile (opt-level z, LTO, overflow checks)
  crates/ballers-vault/src/  lib.rs (entry points), types.rs, storage.rs, events.rs, errors.rs, test/
  vendor/                    patched soroban-env-host / soroban-sdk for the native test host (see below)
scripts/deploy-testnet.sh    manual, confirmed testnet deployment
```

## Build and test

Requires Rust 1.87+ and the [Stellar CLI](https://developers.stellar.org/docs/tools/cli) (`stellar`).

```bash
cd soroban
cargo test                                   # 41 tests: flows, safeguards, refunds, passport, auth
cargo clippy --all-targets -- -D warnings
stellar contract build --package ballers-vault   # target/wasm32v1-none/release/ballers_vault.wasm (~83 KB)
```

On Windows without the MSVC build tools, use the GNU toolchain: `cargo +stable-x86_64-pc-windows-gnu test`.

## Deploy (testnet)

Deployments are manual and never run from CI.

```bash
stellar keys generate deployer --network testnet --fund
./scripts/deploy-testnet.sh deployer <ADMIN_ADDRESS> 2 86400
```

The script resolves the testnet USDC Stellar Asset Contract, asks you to confirm, deploys, and prints the contract id. Check the USDC issuer in the script against Circle's current testnet documentation before you deploy. Then set `CONTRACT_ID` in the backend and `NEXT_PUBLIC_CONTRACT_ID` in the web app. The admin should be a multisig account and must not hold any participant role.

## Security notes

- The contract has not been audited. Treat testnet deployments as experimental.
- The admin is a trusted arbiter for disputes and the registrar of roles. Use a multisig account and publish your registration criteria.
- `soroban/vendor` contains upstream `soroban-env-host` / `soroban-sdk` 29.0.1 with a RustCrypto compatibility patch for RUSTSEC-2026-0387. It only affects native test builds, never the deployed WASM. Upstream licences (Apache-2.0) and provenance are kept in that directory.

## License

MIT, see [LICENSE](LICENSE). Vendored crates keep their own licences.
