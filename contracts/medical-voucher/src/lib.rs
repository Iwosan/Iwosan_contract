#![no_std]

//! # Medical Voucher Contract
//!
//! NGOs, employers and diaspora relatives fund vouchers that a beneficiary can
//! spend only with sellers the Iwosan marketplace trusts. Funds are escrowed
//! here when a voucher is issued and released to the seller on redemption. The
//! funder takes back whatever is unspent once the voucher expires.
//!
//! A seller is trusted when the marketplace admin has verified one of their
//! listings or when they hold a valid licence in the credential registry. The
//! check is a cross-contract call to `iwosan-marketplace`, so vouchers cannot
//! pay counterfeit drug sellers or unlicensed practitioners.

use core::cmp::min;
use soroban_sdk::{
    contract, contractclient, contracterror, contractevent, contractimpl, contracttype,
    panic_with_error, token, Address, Env, Vec,
};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    VoucherNotFound = 1,
    InvalidAmount = 2,
    InvalidExpiry = 3,
    NotYetExpired = 4,
    VoucherExpired = 5,
    SellerNotVerified = 6,
    InsufficientBalance = 7,
    NothingToReclaim = 8,
}

/// Money set aside by one funder for one beneficiary.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Voucher {
    pub id: u64,
    pub funder: Address,
    pub beneficiary: Address,
    /// Amount still available, held in escrow by this contract.
    pub remaining: i128,
    pub expires_at: u64,
}

#[contracttype]
enum DataKey {
    Token,
    Marketplace,
    NextVoucherId,
    Voucher(u64),
    /// Voucher ids a beneficiary can spend, in issue order.
    BeneficiaryVouchers(Address),
    /// Voucher ids a funder can reclaim after expiry.
    FunderVouchers(Address),
}

/// The part of the marketplace contract this contract calls.
#[contractclient(name = "MarketplaceClient")]
pub trait Marketplace {
    fn is_trusted_seller(env: Env, seller: Address) -> bool;
}

#[contractevent(topics = ["voucher_issued"])]
pub struct VoucherIssued {
    #[topic]
    pub id: u64,
    pub funder: Address,
    pub beneficiary: Address,
    pub amount: i128,
    pub expires_at: u64,
}

#[contractevent(topics = ["voucher_redeemed"])]
pub struct VoucherRedeemed {
    #[topic]
    pub id: u64,
    pub beneficiary: Address,
    pub seller: Address,
    pub amount: i128,
}

#[contractevent(topics = ["voucher_reclaimed"])]
pub struct VoucherReclaimed {
    #[topic]
    pub id: u64,
    pub funder: Address,
    pub amount: i128,
}

#[contract]
pub struct MedicalVoucher;

#[contractimpl]
impl MedicalVoucher {
    /// Sets the escrow token (e.g. a USDC SAC address) and the marketplace
    /// used to check that a seller is trusted.
    pub fn __constructor(env: Env, token: Address, marketplace: Address) {
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage()
            .instance()
            .set(&DataKey::Marketplace, &marketplace);
    }

    /// A funder escrows `amount` for `beneficiary`. The voucher can be spent
    /// only before `expires_at` (a ledger timestamp).
    pub fn issue_voucher(
        env: Env,
        funder: Address,
        beneficiary: Address,
        amount: i128,
        expires_at: u64,
    ) -> u64 {
        funder.require_auth();
        if amount <= 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        if expires_at <= env.ledger().timestamp() {
            panic_with_error!(&env, Error::InvalidExpiry);
        }

        let id: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextVoucherId)
            .unwrap_or(1);
        env.storage()
            .instance()
            .set(&DataKey::NextVoucherId, &(id + 1));

        let voucher = Voucher {
            id,
            funder: funder.clone(),
            beneficiary: beneficiary.clone(),
            remaining: amount,
            expires_at,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Voucher(id), &voucher);
        Self::push_id(&env, DataKey::BeneficiaryVouchers(beneficiary.clone()), id);
        Self::push_id(&env, DataKey::FunderVouchers(funder.clone()), id);

        Self::token(&env).transfer(&funder, env.current_contract_address(), &amount);
        VoucherIssued {
            id,
            funder,
            beneficiary,
            amount,
            expires_at,
        }
        .publish(&env);
        id
    }

    /// The beneficiary pays `seller` from their unexpired vouchers, oldest
    /// first. The seller must be trusted by the marketplace. Reverts when the
    /// vouchers cannot cover `amount`.
    pub fn redeem(env: Env, beneficiary: Address, seller: Address, amount: i128) {
        beneficiary.require_auth();
        if amount <= 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        let marketplace: Address = env
            .storage()
            .instance()
            .get(&DataKey::Marketplace)
            .expect("marketplace not set");
        if !MarketplaceClient::new(&env, &marketplace).is_trusted_seller(&seller) {
            panic_with_error!(&env, Error::SellerNotVerified);
        }

        let now = env.ledger().timestamp();
        let ids: Vec<u64> = env
            .storage()
            .persistent()
            .get(&DataKey::BeneficiaryVouchers(beneficiary.clone()))
            .unwrap_or(Vec::new(&env));
        let mut needed = amount;
        for id in ids.iter() {
            if needed == 0 {
                break;
            }
            let Some(mut voucher) = env
                .storage()
                .persistent()
                .get::<DataKey, Voucher>(&DataKey::Voucher(id))
            else {
                continue;
            };
            if voucher.expires_at <= now || voucher.remaining <= 0 {
                continue;
            }
            let used = min(voucher.remaining, needed);
            voucher.remaining -= used;
            needed -= used;
            env.storage()
                .persistent()
                .set(&DataKey::Voucher(id), &voucher);
            VoucherRedeemed {
                id,
                beneficiary: beneficiary.clone(),
                seller: seller.clone(),
                amount: used,
            }
            .publish(&env);
        }
        if needed > 0 {
            // Reverts the voucher updates and the events above.
            panic_with_error!(&env, Error::InsufficientBalance);
        }

        Self::token(&env).transfer(&env.current_contract_address(), &seller, &amount);
    }

    /// After a voucher expires, its funder takes back whatever is unspent.
    /// Reclaims every expired voucher the funder still has.
    pub fn reclaim(env: Env, funder: Address) {
        funder.require_auth();
        let now = env.ledger().timestamp();
        let ids: Vec<u64> = env
            .storage()
            .persistent()
            .get(&DataKey::FunderVouchers(funder.clone()))
            .unwrap_or(Vec::new(&env));
        let mut total = 0;
        let mut has_unexpired = false;
        for id in ids.iter() {
            let Some(mut voucher) = env
                .storage()
                .persistent()
                .get::<DataKey, Voucher>(&DataKey::Voucher(id))
            else {
                continue;
            };
            if voucher.remaining <= 0 {
                continue;
            }
            if voucher.expires_at > now {
                has_unexpired = true;
                continue;
            }
            let amount = voucher.remaining;
            voucher.remaining = 0;
            env.storage()
                .persistent()
                .set(&DataKey::Voucher(id), &voucher);
            total += amount;
            VoucherReclaimed {
                id,
                funder: funder.clone(),
                amount,
            }
            .publish(&env);
        }
        if total == 0 {
            if has_unexpired {
                panic_with_error!(&env, Error::NotYetExpired);
            }
            panic_with_error!(&env, Error::NothingToReclaim);
        }

        Self::token(&env).transfer(&env.current_contract_address(), &funder, &total);
    }

    pub fn get_voucher(env: Env, voucher_id: u64) -> Voucher {
        env.storage()
            .persistent()
            .get(&DataKey::Voucher(voucher_id))
            .unwrap_or_else(|| panic_with_error!(&env, Error::VoucherNotFound))
    }

    /// Unspent, unexpired balance available to `beneficiary` right now.
    pub fn available_balance(env: Env, beneficiary: Address) -> i128 {
        let now = env.ledger().timestamp();
        let ids: Vec<u64> = env
            .storage()
            .persistent()
            .get(&DataKey::BeneficiaryVouchers(beneficiary))
            .unwrap_or(Vec::new(&env));
        let mut total = 0;
        for id in ids.iter() {
            if let Some(voucher) = env
                .storage()
                .persistent()
                .get::<DataKey, Voucher>(&DataKey::Voucher(id))
            {
                if voucher.expires_at > now {
                    total += voucher.remaining;
                }
            }
        }
        total
    }

    fn push_id(env: &Env, key: DataKey, id: u64) {
        let mut ids: Vec<u64> = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or(Vec::new(env));
        ids.push_back(id);
        env.storage().persistent().set(&key, &ids);
    }

    fn token(env: &Env) -> token::Client<'_> {
        token::Client::new(
            env,
            &env.storage()
                .instance()
                .get::<DataKey, Address>(&DataKey::Token)
                .expect("token not set"),
        )
    }
}

#[cfg(test)]
mod test;
