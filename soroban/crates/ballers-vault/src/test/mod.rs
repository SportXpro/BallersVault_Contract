extern crate std;

mod disputes;
mod funds;
mod milestones;
mod passport;
mod requests;
mod roles;

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env,
};

use crate::{BallersVault, BallersVaultClient, Category, Role};

pub const USDC: i128 = 10_000_000; // 7 decimals
pub const WINDOW: u64 = 86_400;
pub const EQUIPMENT: u32 = 1 << 0;
pub const TRAINING: u32 = 1 << 1;
pub const TRAVEL_TRIAL: u32 = (1 << 2) | (1 << 3);

pub struct World<'a> {
    pub env: Env,
    pub vault: BallersVaultClient<'a>,
    pub usdc: TokenClient<'a>,
    pub admin: Address,
    pub academy: Address,
    pub other_academy: Address,
    pub supplier: Address,
    pub coach_supplier: Address,
    pub v1: Address,
    pub v2: Address,
    pub sponsor_a: Address,
    pub sponsor_b: Address,
}

pub fn h(env: &Env, n: u8) -> BytesN<32> {
    BytesN::from_array(env, &[n; 32])
}

/// Two-verifier threshold, one-day dispute window, all roles registered, sponsors funded.
pub fn world<'a>() -> World<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_000_000);

    let admin = Address::generate(&env);
    let issuer = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let token = sac.address();
    let id = env.register(BallersVault, (admin.clone(), token.clone(), 2u32, WINDOW));
    let vault = BallersVaultClient::new(&env, &id);

    let academy = Address::generate(&env);
    let other_academy = Address::generate(&env);
    let supplier = Address::generate(&env);
    let coach_supplier = Address::generate(&env);
    let v1 = Address::generate(&env);
    let v2 = Address::generate(&env);
    vault.set_role(&academy, &Role::Academy, &0, &h(&env, 1));
    vault.set_role(&other_academy, &Role::Academy, &0, &h(&env, 2));
    vault.set_role(&supplier, &Role::Supplier, &EQUIPMENT, &h(&env, 3));
    vault.set_role(
        &coach_supplier,
        &Role::Supplier,
        &(TRAINING | TRAVEL_TRIAL),
        &h(&env, 4),
    );
    vault.set_role(&v1, &Role::Verifier, &0, &h(&env, 5));
    vault.set_role(&v2, &Role::Verifier, &0, &h(&env, 6));

    let sponsor_a = Address::generate(&env);
    let sponsor_b = Address::generate(&env);
    let minter = StellarAssetClient::new(&env, &token);
    minter.mint(&sponsor_a, &(1_000 * USDC));
    minter.mint(&sponsor_b, &(1_000 * USDC));

    World {
        usdc: TokenClient::new(&env, &token),
        env,
        vault,
        admin,
        academy,
        other_academy,
        supplier,
        coach_supplier,
        v1,
        v2,
        sponsor_a,
        sponsor_b,
    }
}

impl World<'_> {
    /// A verified adult player of `academy`.
    pub fn verified_player(&self) -> u64 {
        let id = self
            .vault
            .register_player(&self.academy, &h(&self.env, 10), &false);
        self.vault.verify_player(&self.v1, &id, &None);
        id
    }

    pub fn fund(&self, category: Category, target: i128) -> u64 {
        let player = self.verified_player();
        self.vault.create_fund(
            &self.academy,
            &player,
            &category,
            &target,
            &h(&self.env, 11),
        )
    }

    /// Equipment fund with 100 USDC raised from sponsor A.
    pub fn funded_equipment(&self) -> u64 {
        let fund = self.fund(Category::Equipment, 100 * USDC);
        self.vault.contribute(&self.sponsor_a, &fund, &(100 * USDC));
        fund
    }

    /// Request with invoice attached, awaiting approvals.
    pub fn invoiced_request(&self, fund: u64, amount: i128) -> u64 {
        let req = self.vault.submit_request(
            &self.academy,
            &fund,
            &self.supplier,
            &amount,
            &1,
            &h(&self.env, 20),
        );
        self.vault
            .attach_invoice(&self.supplier, &req, &h(&self.env, 21));
        req
    }

    pub fn approved_request(&self, fund: u64, amount: i128) -> u64 {
        let req = self.invoiced_request(fund, amount);
        self.vault.approve_request(&self.v1, &req);
        self.vault.approve_request(&self.v2, &req);
        req
    }

    pub fn advance(&self, secs: u64) {
        let now = self.env.ledger().timestamp();
        self.env.ledger().set_timestamp(now + secs);
    }

    pub fn balance(&self, who: &Address) -> i128 {
        self.usdc.balance(who)
    }
}
