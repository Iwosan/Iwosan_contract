#![no_std]
#![allow(clippy::too_many_arguments)]

//! # Iwosan Marketplace Contract
//!
//! Escrow-backed marketplace for healthcare goods and services on Stellar:
//! - sale and rental of medical equipment,
//! - orthodox (pharmaceutical) and native (traditional/herbal) drugs,
//! - hiring of medical personnel.
//!
//! Buyers pay into escrow; funds are released to the seller only when the buyer
//! confirms delivery, or refunded by the seller. The admin (e.g. a regulator or
//! the Iwosan verification desk) can resolve disputes. Drug and personnel
//! listings must be trusted before they can be ordered, so unverified
//! medicines and unlicensed practitioners cannot be traded. A seller is trusted
//! when they hold a valid licence in the `credential-issuer-registry` contract
//! (issued by NAFDAC, a nursing council, etc.), or, while the admin keeps the
//! fallback switched on, when the admin has verified the listing directly.

use soroban_sdk::{
    contract, contractclient, contracterror, contractevent, contractimpl, contracttype,
    panic_with_error, token, Address, BytesN, Env, String, Vec,
};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    ListingNotFound = 1,
    OrderNotFound = 2,
    InvalidAmount = 3,
    ListingInactive = 4,
    NotVerified = 5,
    InsufficientStock = 6,
    InvalidMode = 7,
    OrderClosed = 8,
    /// The order is not a rental with a security deposit.
    NoDeposit = 9,
    /// The deposit has already been returned or claimed.
    DepositSettled = 10,
    /// The caller is not the seller on this order.
    NotSeller = 11,
    /// The listing's payment token is not on the admin allow-list.
    TokenNotAllowed = 12,
    /// The delivery deadline has not passed yet.
    DeliveryNotOverdue = 13,
    /// The caller is not the buyer on this order.
    NotBuyer = 14,
}

/// What is being offered.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListingKind {
    Equipment,
    OrthodoxDrug,
    NativeDrug,
    Personnel,
}

/// How it is offered. `units` on an order means items for `Sale`, days for
/// `Rental` and `RentToOwn`, and days/shifts for `Hire`. Rentals may require a
/// refundable security deposit, which is escrowed with the rent.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TradeMode {
    Sale,
    Rental,
    Hire,
    /// Equipment rental where released payments count toward ownership.
    /// Created with `create_rent_to_own_listing`.
    RentToOwn,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrderStatus {
    Escrowed,
    Released,
    Refunded,
}

#[contracttype]
#[derive(Clone, Debug)]
pub struct Listing {
    pub id: u64,
    pub seller: Address,
    pub kind: ListingKind,
    pub mode: TradeMode,
    pub title: String,
    /// Hash of off-chain details (photos, NAFDAC number, licence, etc.).
    pub details_hash: BytesN<32>,
    /// Payment token (a SAC address) the seller prices this listing in. Must
    /// be on the admin-managed allow-list.
    pub token: Address,
    /// Days the seller has to deliver after an order is placed. Once the
    /// deadline passes with the order still escrowed, the buyer may reclaim.
    pub delivery_days: u32,
    /// Price per unit (item, day or shift) in the payment token.
    pub unit_price: i128,
    /// Refundable security deposit for a `Rental`; `0` means no deposit.
    pub deposit: i128,
    /// Items in stock for `Sale`; ignored for `Rental` and `Hire`.
    pub stock: u32,
    pub verified: bool,
    pub active: bool,
}

#[contracttype]
#[derive(Clone, Debug)]
pub struct Order {
    pub id: u64,
    pub listing_id: u64,
    pub buyer: Address,
    pub seller: Address,
    pub units: u32,
    /// Total escrowed: rent/price plus the rental deposit.
    pub amount: i128,
    /// Rental security deposit included in `amount`; `0` when there is none.
    pub deposit: i128,
    /// Token the escrow holds for this order, copied from the listing.
    pub token: Address,
    /// Ledger timestamp by which the seller must deliver; the buyer can
    /// reclaim the escrow after it.
    pub deadline: u64,
    /// Set once the deposit has been refunded or paid out as a damage claim.
    pub deposit_settled: bool,
    pub status: OrderStatus,
}

#[contracttype]
enum DataKey {
    Admin,
    /// The token the marketplace was deployed with; also the default listing token.
    Token,
    /// Payment tokens the admin allows listings to be priced in.
    AllowedToken(Address),
    /// The same allow-list, in the order tokens were added.
    TokenList,
    NextListingId,
    NextOrderId,
    Listing(u64),
    Order(u64),
    CredentialRegistry,
    VerifyFallback,
    /// Ownership price of a `RentToOwn` listing.
    TargetPrice(u64),
    /// Released rent a buyer has paid toward a `RentToOwn` listing.
    RentPaid(u64, Address),
    /// Who ended up owning a `RentToOwn` listing.
    Owner(u64),
    /// A seller with at least one verified listing. Other contracts (e.g. the
    /// medical vouchers) use this to spend only with trusted sellers.
    VerifiedSeller(Address),
}

/// Mirrors `CredentialType` in `contracts/credential-issuer-registry`. Enum
/// variants are encoded by name, so the two definitions must stay in sync.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialType {
    DrugSeller,
    NativeMedicinePractitioner,
    Nurse,
    Doctor,
    LabScientist,
}

/// The part of the credential registry this contract calls.
#[contractclient(name = "CredentialRegistryClient")]
pub trait CredentialRegistry {
    fn has_valid_credential(env: Env, subject: Address, credential_type: CredentialType) -> bool;
}

// Events keep the same topics and data as the original `publish` calls, so
// indexers (e.g. the Iwosan API) read them unchanged.

#[contractevent(topics = ["listed"], data_format = "single-value")]
pub struct Listed {
    #[topic]
    pub id: u64,
    pub seller: Address,
}

#[contractevent(topics = ["verified"], data_format = "single-value")]
pub struct Verified {
    #[topic]
    pub id: u64,
}

#[contractevent(topics = ["ordered"], data_format = "single-value")]
pub struct Ordered {
    #[topic]
    pub id: u64,
    pub amount: i128,
}

#[contractevent(topics = ["settled"], data_format = "single-value")]
pub struct Settled {
    #[topic]
    pub id: u64,
    pub release: bool,
}

/// The seller missed the delivery deadline and the buyer took the escrow back.
#[contractevent(topics = ["reclaimed"])]
pub struct Reclaimed {
    #[topic]
    pub id: u64,
    pub buyer: Address,
    pub amount: i128,
}

/// A rent-to-own buyer has paid the full target price and now owns the item.
#[contractevent(topics = ["owned"], data_format = "single-value")]
pub struct Owned {
    #[topic]
    pub listing_id: u64,
    pub owner: Address,
}

#[contract]
pub struct IwosanMarketplace;

#[contractimpl]
impl IwosanMarketplace {
    /// Sets the admin and the default payment token (e.g. a USDC or XLM SAC
    /// address). The default token is added to the allow-list; admins add the
    /// rest with `add_token`.
    pub fn __constructor(env: Env, admin: Address, token: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Token, &token);
        Self::allow_token(&env, &token);
    }

    /// Admin adds a payment token (a SAC address) sellers may price in.
    pub fn add_token(env: Env, token: Address) {
        Self::admin(&env).require_auth();
        Self::allow_token(&env, &token);
    }

    /// Admin stops sellers pricing new listings in `token`. Escrowed orders in
    /// that token can still be settled.
    pub fn remove_token(env: Env, token: Address) {
        Self::admin(&env).require_auth();
        env.storage()
            .persistent()
            .remove(&DataKey::AllowedToken(token.clone()));
        let mut tokens: Vec<Address> = env
            .storage()
            .instance()
            .get(&DataKey::TokenList)
            .unwrap_or(Vec::new(&env));
        if let Some(index) = tokens.first_index_of(&token) {
            tokens.remove(index);
            env.storage().instance().set(&DataKey::TokenList, &tokens);
        }
    }

    /// Whether listings may be priced in `token`.
    pub fn is_allowed_token(env: Env, token: Address) -> bool {
        env.storage()
            .persistent()
            .get(&DataKey::AllowedToken(token))
            .unwrap_or(false)
    }

    /// Payment tokens currently allowed for listings.
    pub fn allowed_tokens(env: Env) -> Vec<Address> {
        env.storage()
            .instance()
            .get(&DataKey::TokenList)
            .unwrap_or(Vec::new(&env))
    }

    pub fn create_listing(
        env: Env,
        seller: Address,
        kind: ListingKind,
        mode: TradeMode,
        title: String,
        details_hash: BytesN<32>,
        unit_price: i128,
        stock: u32,
        token: Address,
        delivery_days: u32,
    ) -> u64 {
        seller.require_auth();
        if !Self::is_allowed_token(env.clone(), token.clone()) {
            panic_with_error!(&env, Error::TokenNotAllowed);
        }
        if unit_price <= 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        // Personnel are hired, never sold or rented; goods are never "hired".
        // Rent-to-own needs a target price, so it has its own entry point.
        let valid_mode = match kind {
            ListingKind::Personnel => mode == TradeMode::Hire,
            ListingKind::Equipment => mode == TradeMode::Sale || mode == TradeMode::Rental,
            ListingKind::OrthodoxDrug | ListingKind::NativeDrug => mode == TradeMode::Sale,
        };
        if !valid_mode {
            panic_with_error!(&env, Error::InvalidMode);
        }
        Self::store_listing(
            &env,
            seller,
            kind,
            mode,
            title,
            details_hash,
            unit_price,
            stock,
            delivery_days,
            0,
            token,
        )
    }

    /// Lists equipment for rent with a refundable security deposit (`0` for
    /// none). The deposit is escrowed with each order's rent.
    pub fn create_rental_listing(
        env: Env,
        seller: Address,
        title: String,
        details_hash: BytesN<32>,
        unit_price: i128,
        deposit: i128,
        token: Address,
        delivery_days: u32,
    ) -> u64 {
        seller.require_auth();
        if !Self::is_allowed_token(env.clone(), token.clone()) {
            panic_with_error!(&env, Error::TokenNotAllowed);
        }
        if unit_price <= 0 || deposit < 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        Self::store_listing(
            &env,
            seller,
            ListingKind::Equipment,
            TradeMode::Rental,
            title,
            details_hash,
            unit_price,
            0,
            delivery_days,
            deposit,
            token,
        )
    }

    /// Lists equipment for rent where each released rental payment counts
    /// toward ownership. Once a buyer's released payments reach
    /// `target_price`, they own the item and the listing closes.
    pub fn create_rent_to_own_listing(
        env: Env,
        seller: Address,
        title: String,
        details_hash: BytesN<32>,
        unit_price: i128,
        target_price: i128,
        token: Address,
        delivery_days: u32,
    ) -> u64 {
        seller.require_auth();
        if !Self::is_allowed_token(env.clone(), token.clone()) {
            panic_with_error!(&env, Error::TokenNotAllowed);
        }
        if unit_price <= 0 || target_price < unit_price {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        let id = Self::store_listing(
            &env,
            seller,
            ListingKind::Equipment,
            TradeMode::RentToOwn,
            title,
            details_hash,
            unit_price,
            0,
            delivery_days,
            0,
            token,
        );
        env.storage()
            .persistent()
            .set(&DataKey::TargetPrice(id), &target_price);
        id
    }

    /// Released rent `buyer` has paid toward a rent-to-own listing, and the
    /// listing's target price, as `(paid, target)`.
    pub fn rent_to_own_progress(env: Env, listing_id: u64, buyer: Address) -> (i128, i128) {
        let target: i128 = env
            .storage()
            .persistent()
            .get(&DataKey::TargetPrice(listing_id))
            .unwrap_or_else(|| panic_with_error!(&env, Error::InvalidMode));
        let paid: i128 = env
            .storage()
            .persistent()
            .get(&DataKey::RentPaid(listing_id, buyer))
            .unwrap_or(0);
        (paid, target)
    }

    /// The buyer who completed a rent-to-own listing, if any.
    pub fn owner_of(env: Env, listing_id: u64) -> Option<Address> {
        env.storage().persistent().get(&DataKey::Owner(listing_id))
    }

    fn store_listing(
        env: &Env,
        seller: Address,
        kind: ListingKind,
        mode: TradeMode,
        title: String,
        details_hash: BytesN<32>,
        unit_price: i128,
        stock: u32,
        delivery_days: u32,
        deposit: i128,
        token: Address,
    ) -> u64 {
        let id = Self::next_id(env, DataKey::NextListingId);
        let listing = Listing {
            id,
            seller,
            kind,
            mode,
            title,
            details_hash,
            token,
            delivery_days,
            unit_price,
            deposit,
            stock,
            // Equipment can trade immediately; drugs and personnel need review.
            verified: kind == ListingKind::Equipment,
            active: true,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Listing(id), &listing);
        if listing.verified {
            env.storage()
                .persistent()
                .set(&DataKey::VerifiedSeller(listing.seller.clone()), &true);
        }
        Listed {
            id,
            seller: listing.seller,
        }
        .publish(env);
        id
    }

    /// Admin marks a drug or personnel listing as verified (e.g. NAFDAC number
    /// or practising licence checked).
    pub fn verify_listing(env: Env, listing_id: u64) {
        Self::admin(&env).require_auth();
        let mut listing = Self::get_listing(env.clone(), listing_id);
        listing.verified = true;
        env.storage()
            .persistent()
            .set(&DataKey::VerifiedSeller(listing.seller.clone()), &true);
        env.storage()
            .persistent()
            .set(&DataKey::Listing(listing_id), &listing);
        Verified { id: listing_id }.publish(&env);
    }

    /// Whether `seller` may be paid from a medical voucher: the admin has
    /// verified at least one of their listings, or they hold a valid registry
    /// credential. A voucher contract calls this before releasing funds.
    pub fn is_trusted_seller(env: Env, seller: Address) -> bool {
        let verified = env
            .storage()
            .persistent()
            .get::<DataKey, bool>(&DataKey::VerifiedSeller(seller.clone()))
            .unwrap_or(false);
        if verified {
            return true;
        }

        let Some(registry) = Self::credential_registry(env.clone()) else {
            return false;
        };
        let registry = CredentialRegistryClient::new(&env, &registry);
        [
            CredentialType::DrugSeller,
            CredentialType::NativeMedicinePractitioner,
            CredentialType::Nurse,
            CredentialType::Doctor,
            CredentialType::LabScientist,
        ]
        .iter()
        .any(|credential| registry.has_valid_credential(&seller, credential))
    }

    /// Admin points the marketplace at a deployed `credential-issuer-registry`.
    pub fn set_credential_registry(env: Env, registry: Address) {
        Self::admin(&env).require_auth();
        env.storage()
            .instance()
            .set(&DataKey::CredentialRegistry, &registry);
    }

    pub fn credential_registry(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::CredentialRegistry)
    }

    /// Admin switches the `verify_listing` fallback on or off. While it is on
    /// (the default), an admin-verified drug or personnel listing can be
    /// ordered even without a registry credential. Switch it off once issuers
    /// are onboarded so only credentialed sellers can trade.
    pub fn set_verify_fallback(env: Env, enabled: bool) {
        Self::admin(&env).require_auth();
        env.storage()
            .instance()
            .set(&DataKey::VerifyFallback, &enabled);
    }

    pub fn verify_fallback(env: Env) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::VerifyFallback)
            .unwrap_or(true)
    }

    pub fn deactivate_listing(env: Env, listing_id: u64) {
        let mut listing = Self::get_listing(env.clone(), listing_id);
        listing.seller.require_auth();
        listing.active = false;
        env.storage()
            .persistent()
            .set(&DataKey::Listing(listing_id), &listing);
    }

    /// Buyer pays `unit_price * units` plus any rental deposit into escrow.
    pub fn place_order(env: Env, buyer: Address, listing_id: u64, units: u32) -> u64 {
        buyer.require_auth();
        if units == 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        let mut listing = Self::get_listing(env.clone(), listing_id);
        if !listing.active {
            panic_with_error!(&env, Error::ListingInactive);
        }
        if !Self::seller_is_trusted(&env, &listing) {
            panic_with_error!(&env, Error::NotVerified);
        }
        if listing.mode == TradeMode::Sale {
            if listing.stock < units {
                panic_with_error!(&env, Error::InsufficientStock);
            }
            listing.stock -= units;
            env.storage()
                .persistent()
                .set(&DataKey::Listing(listing_id), &listing);
        }

        let rent = listing
            .unit_price
            .checked_mul(units as i128)
            .unwrap_or_else(|| panic_with_error!(&env, Error::InvalidAmount));
        // The deposit is escrowed alongside the rent and returned separately.
        let amount = rent
            .checked_add(listing.deposit)
            .unwrap_or_else(|| panic_with_error!(&env, Error::InvalidAmount));
        let id = Self::next_id(&env, DataKey::NextOrderId);
        let order = Order {
            id,
            listing_id,
            buyer: buyer.clone(),
            seller: listing.seller,
            units,
            amount,
            deposit: listing.deposit,
            token: listing.token.clone(),
            deadline: env.ledger().timestamp() + (listing.delivery_days as u64) * 86_400,
            deposit_settled: false,
            status: OrderStatus::Escrowed,
        };
        // Persist the order before moving funds.
        env.storage().persistent().set(&DataKey::Order(id), &order);
        token::Client::new(&env, &order.token).transfer(
            &buyer,
            env.current_contract_address(),
            &amount,
        );
        Ordered { id, amount }.publish(&env);
        id
    }

    /// Buyer confirms delivery / service; escrow is paid to the seller.
    pub fn confirm_order(env: Env, order_id: u64) {
        let order = Self::get_order(env.clone(), order_id);
        order.buyer.require_auth();
        Self::settle(&env, order, true);
    }

    /// Buyer takes the escrow back once the seller has missed the delivery
    /// deadline. Only the order's buyer can reclaim, and only while the order
    /// is still escrowed.
    pub fn reclaim_expired(env: Env, buyer: Address, order_id: u64) {
        let order = Self::get_order(env.clone(), order_id);
        if order.buyer != buyer {
            panic_with_error!(&env, Error::NotBuyer);
        }
        buyer.require_auth();
        if order.status != OrderStatus::Escrowed {
            panic_with_error!(&env, Error::OrderClosed);
        }
        if env.ledger().timestamp() <= order.deadline {
            panic_with_error!(&env, Error::DeliveryNotOverdue);
        }
        let amount = order.amount;
        Self::settle(&env, order, false);
        Reclaimed {
            id: order_id,
            buyer,
            amount,
        }
        .publish(&env);
    }

    /// Seller cancels the order; escrow goes back to the buyer.
    pub fn refund_order(env: Env, order_id: u64) {
        let order = Self::get_order(env.clone(), order_id);
        order.seller.require_auth();
        Self::settle(&env, order, false);
    }

    /// Seller confirms a rented item was returned undamaged; the buyer gets the
    /// security deposit back. The rent must already have been released.
    pub fn confirm_return(env: Env, seller: Address, order_id: u64) {
        let mut order = Self::get_order(env.clone(), order_id);
        if order.seller != seller {
            panic_with_error!(&env, Error::NotSeller);
        }
        seller.require_auth();
        Self::require_deposit_held(&env, &order);
        order.deposit_settled = true;
        env.storage()
            .persistent()
            .set(&DataKey::Order(order_id), &order);
        token::Client::new(&env, &order.token).transfer(
            &env.current_contract_address(),
            &order.buyer,
            &order.deposit,
        );
    }

    /// Seller claims part of the deposit for damage. The admin must approve the
    /// claim, which pays `amount` to the seller and refunds the rest to the
    /// buyer. The rent must already have been released.
    pub fn claim_damage(env: Env, seller: Address, order_id: u64, amount: i128) {
        let mut order = Self::get_order(env.clone(), order_id);
        if order.seller != seller {
            panic_with_error!(&env, Error::NotSeller);
        }
        seller.require_auth();
        Self::admin(&env).require_auth();
        Self::require_deposit_held(&env, &order);
        if amount <= 0 || amount > order.deposit {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        order.deposit_settled = true;
        env.storage()
            .persistent()
            .set(&DataKey::Order(order_id), &order);

        let token = token::Client::new(&env, &order.token);
        let escrow = env.current_contract_address();
        token.transfer(&escrow, &seller, &amount);
        let remainder = order.deposit - amount;
        if remainder > 0 {
            token.transfer(&escrow, &order.buyer, &remainder);
        }
    }

    /// A deposit can only be settled once, and only after the rent is released.
    fn require_deposit_held(env: &Env, order: &Order) {
        if order.status != OrderStatus::Released {
            panic_with_error!(env, Error::OrderClosed);
        }
        if order.deposit <= 0 {
            panic_with_error!(env, Error::NoDeposit);
        }
        if order.deposit_settled {
            panic_with_error!(env, Error::DepositSettled);
        }
    }

    /// Admin resolves a dispute in favour of the seller (`release = true`) or
    /// the buyer (`release = false`).
    pub fn resolve_dispute(env: Env, order_id: u64, release: bool) {
        Self::admin(&env).require_auth();
        let order = Self::get_order(env.clone(), order_id);
        Self::settle(&env, order, release);
    }

    pub fn get_listing(env: Env, listing_id: u64) -> Listing {
        env.storage()
            .persistent()
            .get(&DataKey::Listing(listing_id))
            .unwrap_or_else(|| panic_with_error!(&env, Error::ListingNotFound))
    }

    pub fn get_order(env: Env, order_id: u64) -> Order {
        env.storage()
            .persistent()
            .get(&DataKey::Order(order_id))
            .unwrap_or_else(|| panic_with_error!(&env, Error::OrderNotFound))
    }

    fn settle(env: &Env, mut order: Order, release: bool) {
        if order.status != OrderStatus::Escrowed {
            panic_with_error!(env, Error::OrderClosed);
        }
        let to = if release {
            order.status = OrderStatus::Released;
            order.seller.clone()
        } else {
            order.status = OrderStatus::Refunded;
            order.buyer.clone()
        };
        // A full refund returns the deposit too; on release it stays escrowed
        // until the seller confirms the return or claims damage.
        if !release {
            order.deposit_settled = true;
        }
        let payout = if release {
            order.amount - order.deposit
        } else {
            order.amount
        };
        // Close the order before the transfer so it cannot be settled twice.
        env.storage()
            .persistent()
            .set(&DataKey::Order(order.id), &order);
        token::Client::new(env, &order.token).transfer(
            &env.current_contract_address(),
            &to,
            &payout,
        );
        Settled {
            id: order.id,
            release,
        }
        .publish(env);

        if release {
            Self::count_toward_ownership(env, &order);
        }
    }

    /// For rent-to-own listings, add released rent to the buyer's total and
    /// hand over ownership (exactly once) when the target price is reached.
    fn count_toward_ownership(env: &Env, order: &Order) {
        let Some(target) = env
            .storage()
            .persistent()
            .get::<DataKey, i128>(&DataKey::TargetPrice(order.listing_id))
        else {
            return;
        };
        let owner_key = DataKey::Owner(order.listing_id);
        if env.storage().persistent().has(&owner_key) {
            return;
        }

        let paid_key = DataKey::RentPaid(order.listing_id, order.buyer.clone());
        let paid = env
            .storage()
            .persistent()
            .get::<DataKey, i128>(&paid_key)
            .unwrap_or(0)
            + order.amount;
        env.storage().persistent().set(&paid_key, &paid);

        if paid >= target {
            env.storage().persistent().set(&owner_key, &order.buyer);
            let mut listing = Self::get_listing(env.clone(), order.listing_id);
            listing.active = false;
            env.storage()
                .persistent()
                .set(&DataKey::Listing(order.listing_id), &listing);
            Owned {
                listing_id: order.listing_id,
                owner: order.buyer.clone(),
            }
            .publish(env);
        }
    }

    /// Equipment trades once listed. Drugs and personnel need the seller to
    /// hold a matching registry credential, or an admin-verified listing while
    /// the fallback is on.
    fn seller_is_trusted(env: &Env, listing: &Listing) -> bool {
        let accepted: &[CredentialType] = match listing.kind {
            ListingKind::Equipment => return listing.verified,
            ListingKind::OrthodoxDrug => &[CredentialType::DrugSeller],
            ListingKind::NativeDrug => &[CredentialType::NativeMedicinePractitioner],
            ListingKind::Personnel => &[
                CredentialType::Nurse,
                CredentialType::Doctor,
                CredentialType::LabScientist,
            ],
        };

        if let Some(registry) = Self::credential_registry(env.clone()) {
            let registry = CredentialRegistryClient::new(env, &registry);
            if accepted
                .iter()
                .any(|credential| registry.has_valid_credential(&listing.seller, credential))
            {
                return true;
            }
        }

        listing.verified && Self::verify_fallback(env.clone())
    }

    fn next_id(env: &Env, key: DataKey) -> u64 {
        let id: u64 = env.storage().instance().get(&key).unwrap_or(1);
        env.storage().instance().set(&key, &(id + 1));
        id
    }

    fn admin(env: &Env) -> Address {
        env.storage().instance().get(&DataKey::Admin).unwrap()
    }

    fn allow_token(env: &Env, token: &Address) {
        if env
            .storage()
            .persistent()
            .get(&DataKey::AllowedToken(token.clone()))
            .unwrap_or(false)
        {
            return;
        }
        env.storage()
            .persistent()
            .set(&DataKey::AllowedToken(token.clone()), &true);
        let mut tokens: Vec<Address> = env
            .storage()
            .instance()
            .get(&DataKey::TokenList)
            .unwrap_or(Vec::new(env));
        tokens.push_back(token.clone());
        env.storage().instance().set(&DataKey::TokenList, &tokens);
    }
}

#[cfg(test)]
mod test;
