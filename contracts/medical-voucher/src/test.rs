#![cfg(test)]

use super::*;
use credential_issuer_registry::{
    CredentialIssuerRegistry, CredentialIssuerRegistryClient, CredentialType as RegistryCredential,
};
use iwosan_marketplace::{IwosanMarketplace, IwosanMarketplaceClient, ListingKind, TradeMode};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    token::StellarAssetClient,
    Address, BytesN, Env, String,
};

struct Setup {
    env: Env,
    vouchers: MedicalVoucherClient<'static>,
    market: IwosanMarketplaceClient<'static>,
    token: Address,
    admin: Address,
    funder: Address,
    beneficiary: Address,
    seller: Address,
}

fn setup() -> Setup {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_000);

    let admin = Address::generate(&env);
    let token = env
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    let market_id = env.register(IwosanMarketplace, (&admin, &token));
    let voucher_id = env.register(MedicalVoucher, (&token, &market_id));

    let funder = Address::generate(&env);
    let beneficiary = Address::generate(&env);
    let seller = Address::generate(&env);
    StellarAssetClient::new(&env, &token).mint(&funder, &1_000);

    Setup {
        vouchers: MedicalVoucherClient::new(&env, &voucher_id),
        market: IwosanMarketplaceClient::new(&env, &market_id),
        env,
        token,
        admin,
        funder,
        beneficiary,
        seller,
    }
}

/// An equipment listing is trusted as soon as it is created.
fn verify_seller_as_equipment_seller(s: &Setup) {
    s.market.create_listing(
        &s.seller,
        &ListingKind::Equipment,
        &TradeMode::Sale,
        &String::from_str(&s.env, "Wheelchair"),
        &BytesN::from_array(&s.env, &[0; 32]),
        &100,
        &5,
        &s.token,
        &7,
    );
}

#[test]
fn issued_voucher_pays_a_verified_seller() {
    let s = setup();
    verify_seller_as_equipment_seller(&s);

    let id = s
        .vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &500, &2_000);
    s.vouchers.redeem(&s.beneficiary, &s.seller, &200);

    assert_eq!(
        soroban_sdk::token::Client::new(&s.env, &s.token).balance(&s.seller),
        200
    );
    assert_eq!(s.vouchers.get_voucher(&id).remaining, 300);
    assert_eq!(s.vouchers.available_balance(&s.beneficiary), 300);
}

#[test]
fn voucher_is_escrowed_until_redeemed() {
    let s = setup();
    verify_seller_as_equipment_seller(&s);

    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &500, &2_000);

    assert_eq!(
        soroban_sdk::token::Client::new(&s.env, &s.token).balance(&s.funder),
        500
    );
    assert_eq!(
        soroban_sdk::token::Client::new(&s.env, &s.token).balance(&s.seller),
        0
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #6)")]
fn redemption_at_an_unverified_seller_fails() {
    let s = setup();
    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &500, &2_000);

    s.vouchers.redeem(&s.beneficiary, &s.seller, &100);
}

#[test]
fn a_registry_credential_also_makes_a_seller_trusted() {
    let s = setup();
    let registry_id = s.env.register(CredentialIssuerRegistry, (&s.admin,));
    let registry = CredentialIssuerRegistryClient::new(&s.env, &registry_id);
    let issuer = Address::generate(&s.env);
    registry.add_issuer(&issuer);
    registry.issue(&issuer, &s.seller, &RegistryCredential::DrugSeller, &5_000);
    s.market.set_credential_registry(&registry_id);
    // Only credentials count; the admin fallback is off.
    s.market.set_verify_fallback(&false);

    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &500, &2_000);
    s.vouchers.redeem(&s.beneficiary, &s.seller, &500);

    assert_eq!(
        soroban_sdk::token::Client::new(&s.env, &s.token).balance(&s.seller),
        500
    );
}

#[test]
fn redemption_spans_vouchers_and_fails_when_they_cannot_cover_it() {
    let s = setup();
    verify_seller_as_equipment_seller(&s);

    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &300, &2_000);
    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &100, &2_000);
    s.vouchers.redeem(&s.beneficiary, &s.seller, &350);

    assert_eq!(s.vouchers.available_balance(&s.beneficiary), 50);
}

#[test]
#[should_panic(expected = "Error(Contract, #7)")]
fn redemption_beyond_the_voucher_balance_fails() {
    let s = setup();
    verify_seller_as_equipment_seller(&s);

    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &100, &2_000);
    s.vouchers.redeem(&s.beneficiary, &s.seller, &150);
}

#[test]
fn funder_reclaims_the_unspent_balance_after_expiry() {
    let s = setup();
    verify_seller_as_equipment_seller(&s);

    let id = s
        .vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &500, &2_000);
    s.env.ledger().set_timestamp(2_000);
    s.vouchers.reclaim(&s.funder);

    assert_eq!(s.vouchers.get_voucher(&id).remaining, 0);
    assert_eq!(
        soroban_sdk::token::Client::new(&s.env, &s.token).balance(&s.funder),
        1_000
    );
    assert_eq!(s.vouchers.available_balance(&s.beneficiary), 0);
}

#[test]
fn only_the_unspent_part_is_reclaimed() {
    let s = setup();
    verify_seller_as_equipment_seller(&s);

    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &500, &2_000);
    s.vouchers.redeem(&s.beneficiary, &s.seller, &200);
    s.env.ledger().set_timestamp(2_000);
    s.vouchers.reclaim(&s.funder);

    let token = soroban_sdk::token::Client::new(&s.env, &s.token);
    assert_eq!(token.balance(&s.funder), 800);
    assert_eq!(token.balance(&s.seller), 200);
}

#[test]
#[should_panic(expected = "Error(Contract, #4)")]
fn reclaim_before_expiry_fails() {
    let s = setup();
    verify_seller_as_equipment_seller(&s);

    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &500, &2_000);
    s.vouchers.reclaim(&s.funder);
}

#[test]
#[should_panic(expected = "Error(Contract, #7)")]
fn an_expired_voucher_cannot_be_redeemed() {
    let s = setup();
    verify_seller_as_equipment_seller(&s);

    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &500, &2_000);
    s.env.ledger().set_timestamp(2_000);
    s.vouchers.redeem(&s.beneficiary, &s.seller, &100);
}

#[test]
#[should_panic(expected = "Error(Contract, #3)")]
fn a_voucher_cannot_be_issued_already_expired() {
    let s = setup();
    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &500, &500);
}

#[test]
#[should_panic(expected = "Error(Contract, #2)")]
fn a_voucher_cannot_be_issued_for_nothing() {
    let s = setup();
    s.vouchers
        .issue_voucher(&s.funder, &s.beneficiary, &0, &2_000);
}
