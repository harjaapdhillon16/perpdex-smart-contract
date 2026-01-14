use anchor_lang::prelude::*;

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Long,
    Short,
}

impl Side {
    pub fn is_long(&self) -> bool {
        matches!(self, Side::Long)
    }
}

#[account]
pub struct Market {
    pub oracle: Pubkey,
    pub max_leverage_bps: u32,
    pub maintenance_margin_bps: u16,
    pub padding: u16,
    pub funding_accumulator: i128,
    pub funding_last_updated: i64,
    pub total_long_oi: u64,
    pub total_short_oi: u64,
    pub max_oi_per_side: u64,
    pub trading_enabled: bool,
    pub bump: u8,
}

impl Market {
    pub const LEN: usize = 8 + 32 + 4 + 2 + 2 + 16 + 8 + 8 + 8 + 8 + 1 + 1;
}

#[account]
pub struct Vault {
    pub market: Pubkey,
    pub collateral_mint: Pubkey,
    pub collateral_vault: Pubkey,
    pub total_collateral: u64,
    pub insurance_balance: u64,
    pub liquidation_fees: u64,
    pub bump: u8,
}

impl Vault {
    pub const LEN: usize = 8 + 32 + 32 + 32 + 8 + 8 + 8 + 1;
}

#[account]
pub struct Position {
    pub owner: Pubkey,
    pub market: Pubkey,
    pub side: Side,
    pub notional: u64,
    pub entry_price: i128,
    pub margin: u64,
    pub funding_snapshot: i128,
    pub last_update_slot: u64,
    pub bump: u8,
}

impl Position {
    pub const LEN: usize = 8 + 32 + 32 + 1 + 8 + 16 + 8 + 16 + 8 + 1;
}
