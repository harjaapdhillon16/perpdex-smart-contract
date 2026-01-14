use anchor_lang::prelude::*;
use anchor_spl::token::{transfer, Token, TokenAccount, Transfer};

use crate::error::PerpdexError;
use crate::math::leverage_bps;
use crate::oracle::{effective_price, read_oracle_price, validate_oracle};
use crate::state::{Market, Position, Side, Vault};

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct OpenPositionParams {
    pub side: Side,
    pub notional: u64,
    pub margin: u64,
}

#[derive(Accounts)]
pub struct OpenPosition<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    /// CHECK: validated by oracle loader
    pub oracle: AccountInfo<'info>,
    #[account(
        mut,
        seeds = [b"market", oracle.key().as_ref()],
        bump = market.bump,
    )]
    pub market: Account<'info, Market>,
    #[account(
        mut,
        seeds = [b"vault", market.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, Vault>,
    #[account(
        mut,
        seeds = [b"vault_collateral", market.key().as_ref()],
        bump,
        constraint = collateral_vault.key() == vault.collateral_vault,
    )]
    pub collateral_vault: Account<'info, TokenAccount>,
    #[account(mut, constraint = user_collateral.owner == user.key())]
    pub user_collateral: Account<'info, TokenAccount>,
    #[account(
        init_if_needed,
        payer = user,
        seeds = [b"position", market.key().as_ref(), user.key().as_ref()],
        bump,
        space = Position::LEN,
    )]
    pub position: Account<'info, Position>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

pub fn open_position(ctx: Context<OpenPosition>, params: OpenPositionParams) -> Result<()> {
    let market = &mut ctx.accounts.market;
    let vault = &mut ctx.accounts.vault;

    if !market.trading_enabled {
        return err!(PerpdexError::TradingDisabled);
    }

    if params.notional == 0 || params.margin == 0 {
        return err!(PerpdexError::InvalidAmount);
    }

    if ctx.accounts.user_collateral.mint != vault.collateral_mint {
        return err!(PerpdexError::InvalidCollateralMint);
    }

    let oracle_price = read_oracle_price(&ctx.accounts.oracle)?;
    validate_oracle(&oracle_price)?;
    let entry_price = effective_price(params.side, &oracle_price)?;

    let leverage = leverage_bps(params.notional, params.margin)?;
    if leverage > market.max_leverage_bps {
        return err!(PerpdexError::LeverageTooHigh);
    }

    let projected_oi = match params.side {
        Side::Long => market
            .total_long_oi
            .checked_add(params.notional)
            .ok_or(PerpdexError::MathOverflow)?,
        Side::Short => market
            .total_short_oi
            .checked_add(params.notional)
            .ok_or(PerpdexError::MathOverflow)?,
    };

    if projected_oi > market.max_oi_per_side {
        return err!(PerpdexError::MaxOiExceeded);
    }

    let cpi_accounts = Transfer {
        from: ctx.accounts.user_collateral.to_account_info(),
        to: ctx.accounts.collateral_vault.to_account_info(),
        authority: ctx.accounts.user.to_account_info(),
    };
    let cpi_ctx = CpiContext::new(ctx.accounts.token_program.to_account_info(), cpi_accounts);
    transfer(cpi_ctx, params.margin)?;

    vault.total_collateral = vault
        .total_collateral
        .checked_add(params.margin)
        .ok_or(PerpdexError::MathOverflow)?;

    let position = &mut ctx.accounts.position;
    let is_new = position.notional == 0;

    if is_new {
        position.owner = ctx.accounts.user.key();
        position.market = market.key();
        position.side = params.side;
        position.notional = params.notional;
        position.entry_price = entry_price;
        position.margin = params.margin;
        position.funding_snapshot = market.funding_accumulator;
        position.last_update_slot = Clock::get()?.slot;
        position.bump = ctx.bumps.position;
    } else {
        if position.side != params.side {
            return err!(PerpdexError::SideMismatch);
        }

        let new_notional = position
            .notional
            .checked_add(params.notional)
            .ok_or(PerpdexError::MathOverflow)?;
        let weighted_entry = position
            .entry_price
            .checked_mul(position.notional as i128)
            .ok_or(PerpdexError::MathOverflow)?
            .checked_add(
                entry_price
                    .checked_mul(params.notional as i128)
                    .ok_or(PerpdexError::MathOverflow)?,
            )
            .ok_or(PerpdexError::MathOverflow)?
            .checked_div(new_notional as i128)
            .ok_or(PerpdexError::MathOverflow)?;

        position.notional = new_notional;
        position.entry_price = weighted_entry;
        position.margin = position
            .margin
            .checked_add(params.margin)
            .ok_or(PerpdexError::MathOverflow)?;
        position.last_update_slot = Clock::get()?.slot;
    }

    match params.side {
        Side::Long => market.total_long_oi = projected_oi,
        Side::Short => market.total_short_oi = projected_oi,
    }

    Ok(())
}
