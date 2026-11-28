# Iwosan Contracts

Soroban smart contracts for Iwosan.

**Iwosan** (Yoruba: *healing*) is a healthcare marketplace on the Stellar network. It lets hospitals, clinics, pharmacies, traditional medicine practitioners and patients:

- **Buy, sell and rent medical equipment**: wheelchairs, oxygen concentrators, hospital beds, diagnostic devices.
- **Buy orthodox and native drugs**: pharmaceutical drugs and traditional/herbal medicine, each listed with its regulatory number (e.g. NAFDAC).
- **Hire medical personnel**: nurses, doctors, lab scientists and caregivers, by the day or shift, with licences verified.
- **Train personnel**: short courses with a quiz and a certificate in selling medical equipment, selling orthodox and native drugs safely, and first aid for common diseases and emergencies.

Payments are held in a Soroban escrow contract and released to the seller only when the buyer confirms delivery or service. Disputes are resolved by the Iwosan verification desk.

### Gaps Iwosan addresses

| Problem | How Iwosan handles it |
|---|---|
| Counterfeit and unregistered drugs | Drug listings must be verified (regulatory number checked) before they can be ordered |
| Traditional medicine has no trusted channel | Native drugs are a first-class category, with the same verification as orthodox drugs |
| Expensive equipment sits idle or is out of reach | Equipment can be rented by the day as well as sold |
| Hard to find vetted medical staff quickly | Personnel listings are hire-only and need a verified practising licence |
| Paying strangers upfront is risky | Stellar escrow: funds release only on confirmation, refund otherwise |
| Slow, costly cross-border payment | Settlement in USDC/XLM on Stellar in seconds, at low fees |
| Sellers and staff without training put patients at risk | Training courses and expiring certificates in equipment sales, drug sales and first aid, recorded on Stellar |

The existing clinical modules (records, appointments, pharmacy, lab, telemedicine) remain and support the marketplace.

### Training of personnel

Iwosan trains sellers and medical personnel through short courses. Each course ends with a quiz; passing earns a certificate that expires and is renewed with a refresher course. Certificates are recorded on Stellar, so buyers, employers and the marketplace can check them.

| Track | What it covers |
|---|---|
| **Selling medical equipment** | Registered devices only; honesty about used and refurbished items; recording serial numbers; oxygen and electrical safety; showing buyers safe use; cleaning, inspecting and repairing rental equipment |
| **Selling orthodox and native drugs** | NAFDAC numbers, expiry dates and signs of fake packs; correct storage (including 2–8 °C for insulin); prescription-only medicines such as antibiotics; dose advice; honest claims for native medicine; reporting side effects to NAFDAC |
| **First aid for common diseases and emergencies** | Scene safety and calling 112; severe bleeding; burns; choking; dehydration from diarrhoea and cholera (oral rehydration solution); malaria fever and its danger signs; seizures; snakebite; asthma attacks |

On-chain: `contracts/training-certification` lets accredited trainers publish courses and issue certificates, and `has_valid_certificate(person, track)` lets anyone (including other contracts) check them.

Course content must be reviewed by a doctor, a pharmacist and a first-aid instructor before it is published ([Iwosan_api#51](https://github.com/Iwosan/Iwosan_api/issues/51)).

#### Rewards, competitions and tuition on Stellar

Training payments run on Stellar from start to finish:

| What | How it works on Stellar |
|---|---|
| **Rewards for the best trainees** | At the end of each training cohort, the overall best performers (highest quiz scores) are rewarded in **USDC, XLM or another Stellar token**, paid straight to their wallet in seconds for a fraction of a cent. |
| **Competitions** | Regular competitions, such as first-aid quizzes and safe-dispensing challenges, with the prize pool held in a Soroban contract. Winners are paid from the pool automatically once results are final. |
| **Tuition fees** | Trainees pay tuition in USDC, XLM or a naira stablecoin (path payments convert it to the asset the trainer accepts), or cash in through a local anchor (SEP-24). Fees can be held in escrow and released to the trainer when the course has been delivered. |
| **Scholarships and sponsors** | NGOs, employers and diaspora sponsors can pay a trainee's tuition directly, or fund scholarships through the existing `scholarship-fund` contract. |
| **Verifiable results** | Certificates, competition results and reward payouts are recorded on Stellar, so anyone can check who won and that they were paid. |

Courses, quizzes and certificates are available now; rewards, competitions and tuition payments are planned next.

### Stellar roadmap

Planned contracts (full plan in [docs/STELLAR_ROADMAP.md](docs/STELLAR_ROADMAP.md)):

| Contract / change | Purpose | Issue |
|---|---|---|
| `drug-batch-registry` | Counterfeit-proof drug batch custody chain | [#2](https://github.com/Iwosan/Iwosan_contract/issues/2) |
| Batch recall | Recalled batches can't change hands | [#3](https://github.com/Iwosan/Iwosan_contract/issues/3) |
| `credential-issuer-registry` | Licences issued on-chain by regulators and professional bodies | [#4](https://github.com/Iwosan/Iwosan_contract/issues/4) |
| `iwosan-marketplace` credential checks | Replace the admin verify flag with issuer credentials | [#5](https://github.com/Iwosan/Iwosan_contract/issues/5) |
| `iwosan-marketplace` rental deposits | Refundable deposit held in escrow | [#11](https://github.com/Iwosan/Iwosan_contract/issues/11) |
| `iwosan-marketplace` rent-to-own | Rental payments count toward ownership | [#6](https://github.com/Iwosan/Iwosan_contract/issues/6) |
| `health-savings-pool` | Ajo/esusu community health savings | [#7](https://github.com/Iwosan/Iwosan_contract/issues/7) |
| `micro-insurance-pool` | Small premiums; claims paid to verified providers | [#8](https://github.com/Iwosan/Iwosan_contract/issues/8) |
| `treatment-crowdfund` | Donations paid only to the hospital | [#9](https://github.com/Iwosan/Iwosan_contract/issues/9) |
| `medical-voucher` | Funds spendable only at verified sellers | [#10](https://github.com/Iwosan/Iwosan_contract/issues/10) |
| `training-certification` | Accredited trainers, courses and expiring certificates in equipment sales, drug sales and first aid | [#48](https://github.com/Iwosan/Iwosan_contract/issues/48) |
| `iwosan-marketplace` training checks | Drug and equipment sellers need a sales certificate; hires can require first aid | [#49](https://github.com/Iwosan/Iwosan_contract/issues/49), [#50](https://github.com/Iwosan/Iwosan_contract/issues/50) |
| Trainer accreditation and renewals | Governance-approved trainers; refresher courses renew certificates | [#51](https://github.com/Iwosan/Iwosan_contract/issues/51), [#52](https://github.com/Iwosan/Iwosan_contract/issues/52) |

## Architecture

### Smart Contracts

The system is organised as a Cargo workspace. Each contract lives in its own crate under `contracts/`:

| Crate | Description |
|---|---|
| `contracts/iwosan-marketplace` | Escrow marketplace: equipment sale/rental, orthodox and native drugs, medical personnel hire |
| `contracts/patient-registry` | Patient identity and profile management |
| `contracts/provider-registry` | Healthcare provider credentials and verification |
| `contracts/health-records` | Electronic health record storage and access control |
| `contracts/doctor-registry` | Doctor registration and credential management |
| `contracts/hospital-registry` | Hospital registration and configuration |
| `contracts/insurer-registry` | Insurance provider registry |
| `contracts/prescription-management` | Digital prescription issuance and pharmacy verification |
| `contracts/medical-claims` | Automated claims processing and settlement |
| `contracts/access-control` | Patient consent and data-sharing permissions |
| `contracts/allergy-management` | Allergy record management |
| `contracts/allergy-tracking` | Real-time allergy tracking and alerting |
| `contracts/care-plan` | Patient care-plan management |
| `contracts/clinical-guideline` | Clinical guideline publication |
| `contracts/clinical-trial` | Clinical trial enrollment and tracking |
| `contracts/dental-records` | Dental record storage |
| `contracts/emergency-medical-info` | Emergency medical information registry |
| `contracts/financial-records` | Patient financial and billing records |
| `contracts/hai-tracking` | Hospital-acquired infection tracking |
| `contracts/healthcare-analytics` | On-chain analytics aggregation |
| `contracts/healthcare-credentialing` | Provider credentialing workflows |
| `contracts/hospital-discharge-management` | Discharge planning and management |
| `contracts/imaging-radiology` | Medical imaging and radiology record management |
| `contracts/immunization-registry` | Immunization records |
| `contracts/lab-management` | Lab test ordering and result management |
| `contracts/medical-device-tracking` | Medical device inventory and tracking |
| `contracts/mental-health` | Mental health record management |
| `contracts/multisig-governance` | Multi-signature governance for admin actions |
| `contracts/nutrition-care-management` | Nutrition and dietary care management |
| `contracts/pacs-integration` | PACS system integration |
| `contracts/patient-vitals` | Patient vital-signs tracking |
| `contracts/prenatal-pediatric` | Prenatal and pediatric care records |
| `contracts/prior-authorization` | Insurance prior-authorization workflows |
| `contracts/referral` | Patient referral management |
| `contracts/rehabilitation-services` | Rehabilitation program tracking |
| `contracts/telemedicine` | Telemedicine session management |
| `contracts/upgrade-governance` | Contract upgrade governance |
| `contracts/zk-eligibility-verifier` | Zero-knowledge eligibility verification |

## Architecture Decision Records

Design rationale for key architectural and security decisions is documented in `docs/adr/`.

- `docs/adr/ADR-001.md` — Why Soroban/Stellar vs other blockchain platforms
- `docs/adr/ADR-002.md` — Storage TTL retention class design (Critical/Operational/Ephemeral)
- `docs/adr/ADR-003.md` — Hash-based privacy for sensitive fields
- `docs/adr/ADR-004.md` — Multi-sig governance threshold design
- `docs/adr/ADR-005.md` — Actor verification caching strategy in shared module
- `docs/adr/ADR-006.md` — Why no-std with WASM target

### Technology Stack

- **Blockchain**: Stellar Network
- **Smart Contracts**: Soroban (Rust-based)
- **Development Framework**: Soroban SDK
- **Testing**: Soroban Test Framework
- **Deployment**: Stellar CLI

## Prerequisites

Before you begin, ensure you have the following installed:

- Rust (1.74.0 or later)
- Soroban CLI
- Stellar CLI
- Node.js (18.x or later) - for frontend integration
- Docker (optional, for local Stellar network)

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install Soroban CLI
cargo install --locked soroban-cli

# Install Stellar CLI
cargo install --locked stellar-cli
```

## Installation

1. Clone the repository:
```bash
git clone https://github.com/Iwosan/contracts.git
cd contracts
```

Or via SSH:
```bash
git clone git@github.com:Iwosan/contracts.git
cd contracts
```

2. Build and install the Rust dependencies with Cargo. This repository has no npm package:
```bash
cargo build --locked
```

Keep `Cargo.lock` committed so builds use the same dependency versions.

3. Configure your environment:
```bash
cp .env.example .env
# Edit .env with your configuration
```

## Configuration

Create a `.env` file in the root directory:

```env
STELLAR_NETWORK=testnet
SOROBAN_RPC_URL=https://soroban-testnet.stellar.org
ADMIN_SECRET_KEY=your_secret_key_here
CONTRACT_WASM_HASH=your_contract_hash
```

## Deployment

### Local Development Network

1. Start a local Stellar network:
```bash
stellar network start local
```

2. Build the smart contracts:
```bash
soroban contract build
```

3. Deploy to local network:
```bash
soroban contract deploy \
  --wasm target/wasm32-unknown-unknown/release/patient_registry.wasm \
  --source admin \
  --network local
```

### Testnet Deployment

#### Automated Full Deployment (Recommended)

Deploy all contracts in dependency order with a single command:

```bash
./scripts/deploy_all.sh \
  --network testnet \
  --identity my-testnet-identity \
  --admin-address <ADMIN_ADDRESS>
```

This script will:
- Build all contracts in the workspace
- Optimize WASM artifacts for size/gas efficiency
- Deploy in dependency order (registries → feature contracts)
- Record contract IDs to `deployments/testnet.json`
- Skip re-deployment of existing contracts (idempotent)

**Options:**
```
--network <name>           Network name (default: testnet)
--identity <name>          Stellar CLI identity (default: from env)
--admin-address <address>  Admin address for contract initialization
--dry-run                  Show deployment plan without executing
--skip-build               Use existing WASM artifacts
--skip-optimize            Skip WASM optimization
--skip-init                Don't initialize contracts after deployment
--cli-bin <binary>         Stellar CLI binary (default: stellar)
```

#### Manual Single Contract Deployment

1. Build optimized contracts:
```bash
stellar contract build --target wasm32-unknown-unknown --release
stellar contract optimize --wasm target/wasm32-unknown-unknown/release/patient_registry.wasm
```

2. Deploy to Stellar Testnet:
```bash
stellar contract deploy \
  --wasm target/wasm32-unknown-unknown/release/patient_registry.optimized.wasm \
  --source admin \
  --network testnet
```

3. Initialize contracts:
```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source admin \
  --network testnet \
  -- initialize \
  --admin <ADMIN_ADDRESS>
```

#### Testnet Deployment Status

Current testnet contract IDs are recorded in `deployments/testnet.json`:

```json
{
  "_network": "testnet",
  "_status": "COMPLETE",
  "provider-registry": "CXXXXXX...",
  "patient-registry": "CXXXXXX...",
  "referral": "CXXXXXX...",
  "lab-management": "CXXXXXX..."
}
```

### Mainnet Deployment & TTL Management

#### TTL Extension for Mainnet Contracts

Soroban contracts on Stellar Mainnet require periodic TTL (Time-To-Live) extension to prevent expiration and data loss. The system automatically extends TTLs every 90 days via a scheduled GitHub Actions workflow.

**Manual TTL Extension:**

```bash
./scripts/extend-ttls.sh \
  --network mainnet \
  --identity my-mainnet-identity \
  --ledgers-to-extend 535680
```

This extends the instance storage TTL for all deployed contracts by ~1 year. TTL parameters:
- `535680` ledgers = ~1 year at 5 seconds per ledger
- Recommended to extend every 90 days (leaves 9 months buffer)
- Critical threshold: 86400 ledgers (~1 day) remaining

**Options:**
```
--network <name>              Network name (mainnet, testnet)
--identity <name>             Stellar CLI identity (required)
--ledgers-to-extend <count>   Ledgers to extend (default: 535680)
--critical-threshold <ledgers> Alert if below threshold (default: 86400)
--dry-run                     Preview extensions without executing
--cli-bin <binary>            Stellar CLI binary (default: stellar)
```

**Automated TTL Extension (GitHub Actions):**

A scheduled workflow (`.github/workflows/extend-ttls.yml`) runs every 90 days to automatically extend TTLs for mainnet contracts. This ensures production contracts never expire.

To trigger manually:
```bash
gh workflow run extend-ttls.yml -f network=mainnet
```

**Important:** Failing to extend TTLs will cause contracts to expire, making them inaccessible and data permanently lost. Monitor TTL status in CI/CD logs.

## Upgrade Guide

A step-by-step upgrade workflow is available in `docs/upgrade-guide.md`, including schema migration, multi-sig governance submission, rollback procedures, and testnet dry run examples.

## Usage

### Patient Registration

```bash
soroban contract invoke \
  --id <PATIENT_REGISTRY_CONTRACT> \
  --source patient \
  --network testnet \
  -- register_patient \
  --patient_id "P12345" \
  --name "John Doe" \
  --dob "1990-01-01" \
  --encrypted_data <ENCRYPTED_HEALTH_DATA>
```

### Provider Verification

```bash
soroban contract invoke \
  --id <PROVIDER_REGISTRY_CONTRACT> \
  --source provider \
  --network testnet \
  -- register_provider \
  --provider_id "DR001" \
  --name "Dr. Jane Smith" \
  --specialty "Cardiology" \
  --credentials <CREDENTIAL_HASH>
```

### Hospital Configuration

```bash
soroban contract invoke \
  --id <HOSPITAL_REGISTRY_CONTRACT> \
  --source hospital \
  --network testnet \
  -- register_hospital \
  --wallet <HOSPITAL_WALLET> \
  --name "Regional Medical Center" \
  --location "789 Pine Rd" \
  --metadata "Accredited, trauma level II"
```

```bash
soroban contract invoke \
  --id <HOSPITAL_REGISTRY_CONTRACT> \
  --source hospital \
  --network testnet \
  -- set_hospital_config \
  --wallet <HOSPITAL_WALLET> \
  --config <CONFIG_XDR>
```

### Grant Data Access

```bash
soroban contract invoke \
  --id <CONSENT_MANAGER_CONTRACT> \
  --source patient \
  --network testnet \
  -- grant_access \
  --patient_id "P12345" \
  --provider_id "DR001" \
  --duration_days 30 \
  --access_level "read"
```

## Testing

Soroban writes generated snapshots under `test_snapshots/` during tests. These are local debugging artifacts, not golden files: keep them ignored and do not commit them. The `target/` and `target-pacs-test/` build directories are also ignored.

Run the complete test suite:

```bash
cargo test
```

Run specific test modules:

```bash
cargo test patient_registry
cargo test health_records
```

Run integration tests:

```bash
cargo test --test integration_tests
```

## Iwosan notes

<!-- iwosan-issue-850 -->
- #850: [allergy-tracking] Documented patient-deregistration deletion does not exist

<!-- iwosan-issue-878 -->
- #878: [medical-device-tracking] Unchecked u64 multiply/add when computing maintenance schedule

<!-- iwosan-issue-890 -->
- #890: [patient-registry] register_institution has no admin gate, undermining doctor verification

<!-- iwosan-issue-860 -->
- #860: [hai-tracking] record_patient_days lets any caller modify any case's denominator data

<!-- iwosan-issue-939 -->
- #939: [medical-claims] Still fails to compile on main — register_reviewer use-after-move (#868) is back

<!-- iwosan-issue-940 -->
- #940: [health-records] Test suite does not compile — 97 errors since nonce parameters were added (#776)

<!-- iwosan-issue-941 -->
- #941: [patient-registry] Test suite does not compile — 95 errors from nonce parameters added in #776

<!-- iwosan-issue-988 -->
- #988: [healthcare-credentialing] verify_credential counts repeated verifications of one credential type — a single verifier can push a case to committee review
