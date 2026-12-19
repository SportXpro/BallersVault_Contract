#!/usr/bin/env bash
# Deploys ballers-vault to Stellar Testnet. Run it by hand; CI never deploys.
#
#   ./scripts/deploy-testnet.sh <stellar-cli identity> <admin G...> [verifier_threshold] [dispute_window_secs]
#
# The identity must already exist (`stellar keys generate <name> --network testnet --fund`).
# No secret is read from the environment or printed. The admin should be a multisig account
# you control, never the same address as any academy, supplier or verifier.
set -euo pipefail

IDENTITY="${1:?usage: deploy-testnet.sh <identity> <admin> [threshold] [window_secs]}"
ADMIN="${2:?admin address required}"
THRESHOLD="${3:-2}"
WINDOW="${4:-86400}"
NETWORK=testnet

cd "$(dirname "$0")/../soroban"
stellar contract build --package ballers-vault
WASM=target/wasm32v1-none/release/ballers_vault.wasm

# Testnet USDC Stellar Asset Contract (Circle's testnet issuer).
USDC_ISSUER="GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5"
USDC=$(stellar contract id asset --asset "USDC:${USDC_ISSUER}" --network "$NETWORK")

echo "Deploying with admin=${ADMIN} token=${USDC} threshold=${THRESHOLD} window=${WINDOW}s"
read -r -p "Type 'deploy' to continue: " CONFIRM
[ "$CONFIRM" = "deploy" ] || { echo "Aborted."; exit 1; }

CONTRACT_ID=$(stellar contract deploy \
  --wasm "$WASM" \
  --source "$IDENTITY" \
  --network "$NETWORK" \
  -- \
  --admin "$ADMIN" \
  --token "$USDC" \
  --verifier_threshold "$THRESHOLD" \
  --dispute_window_secs "$WINDOW")

echo "ballers-vault deployed: ${CONTRACT_ID}"
echo "Set CONTRACT_ID (backend) and NEXT_PUBLIC_CONTRACT_ID (web) to this value."
echo "Set INDEXER_START_LEDGER to the deployment ledger shown on stellar.expert."
