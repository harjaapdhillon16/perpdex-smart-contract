use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::error::PerpdexError;
use crate::state::{Market, Vault};

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct InitializeMarketParams {
    pub max_leverage_bps: u32,
    pub maintenance_margin_bps: u16,
    pub max_oi_per_side: u64,
    pub trading_enabled: bool,
}

#[derive(Accounts)]
#[instruction(params: InitializeMarketParams)]
pub struct InitializeMarket<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    /// CHECK: validated by Pyth loader
    pub oracle: AccountInfo<'info>,
    pub collateral_mint: Account<'info, Mint>,
    #[account(
        init,
        payer = admin,
        seeds = [b"market", oracle.key().as_ref()],
        bump,
        space = Market::LEN,
    )]
    pub market: Account<'info, Market>,
    #[account(
        init,
        payer = admin,
        seeds = [b"vault", market.key().as_ref()],
        bump,
        space = Vault::LEN,
    )]
    pub vault: Account<'info, Vault>,
    #[account(
        init,
        payer = admin,
        seeds = [b"vault_collateral", market.key().as_ref()],
        bump,
        token::mint = collateral_mint,
        token::authority = vault,
    )]
    pub collateral_vault: Account<'info, TokenAccount>,
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub rent: Sysvar<'info, Rent>,
}

pub fn initialize_market(
    ctx: Context<InitializeMarket>,
    params: InitializeMarketParams,
) -> Result<()> {
    if params.max_leverage_bps == 0 || params.maintenance_margin_bps == 0 {
        return err!(PerpdexError::InvalidAmount);
    }

    let market = &mut ctx.accounts.market;
    market.oracle = ctx.accounts.oracle.key();
    market.max_leverage_bps = params.max_leverage_bps;
    market.maintenance_margin_bps = params.maintenance_margin_bps;
    market.padding = 0;
    market.funding_accumulator = 0;
    market.funding_last_updated = Clock::get()?.unix_timestamp;
    market.total_long_oi = 0;
    market.total_short_oi = 0;
    market.max_oi_per_side = params.max_oi_per_side;
    market.trading_enabled = params.trading_enabled;
    market.bump = ctx.bumps.market;

    let vault = &mut ctx.accounts.vault;
    vault.market = market.key();
    vault.collateral_mint = ctx.accounts.collateral_mint.key();
    vault.collateral_vault = ctx.accounts.collateral_vault.key();
    vault.total_collateral = 0;
    vault.insurance_balance = 0;
    vault.liquidation_fees = 0;
    vault.bump = ctx.bumps.vault;

    Ok(())
}
