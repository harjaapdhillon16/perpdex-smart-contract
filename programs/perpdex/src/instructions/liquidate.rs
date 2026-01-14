use anchor_lang::prelude::*;
use anchor_spl::token::{transfer, Token, TokenAccount, Transfer};

use crate::constants::{BPS_DENOMINATOR, LIQUIDATION_PENALTY_BPS};
use crate::error::PerpdexError;
use crate::math::{funding_payment, maintenance_margin_required, pnl};
use crate::oracle::{liquidation_price, read_oracle_price, validate_oracle};
use crate::state::{Market, Position, Side, Vault};

#[derive(Accounts)]
pub struct Liquidate<'info> {
    #[account(mut)]
    pub liquidator: Signer<'info>,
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
    #[account(mut, constraint = liquidator_collateral.owner == liquidator.key())]
    pub liquidator_collateral: Account<'info, TokenAccount>,
    #[account(mut, constraint = user_collateral.owner == user.key())]
    pub user_collateral: Account<'info, TokenAccount>,
    #[account(mut)]
    pub user: SystemAccount<'info>,
    #[account(
        mut,
        close = user,
        seeds = [b"position", market.key().as_ref(), user.key().as_ref()],
        bump = position.bump,
    )]
    pub position: Account<'info, Position>,
    pub token_program: Program<'info, Token>,
}

pub fn liquidate(ctx: Context<Liquidate>) -> Result<()> {
    let market = &mut ctx.accounts.market;
    let vault = &mut ctx.accounts.vault;
    let position = &ctx.accounts.position;

    if position.owner != ctx.accounts.user.key() {
        return err!(PerpdexError::PositionNotFound);
    }

    if ctx.accounts.liquidator_collateral.mint != vault.collateral_mint {
        return err!(PerpdexError::InvalidCollateralMint);
    }
    if ctx.accounts.user_collateral.mint != vault.collateral_mint {
        return err!(PerpdexError::InvalidCollateralMint);
    }

    let oracle_price = read_oracle_price(&ctx.accounts.oracle)?;
    validate_oracle(&oracle_price)?;
    let worst_price = liquidation_price(position.side, &oracle_price)?;

    let pnl_amount = pnl(position.notional, position.entry_price, worst_price, position.side)?;
    let funding = funding_payment(
        position.notional,
        market.funding_accumulator,
        position.funding_snapshot,
    )?;

    let mut equity = (position.margin as i128)
        .checked_add(pnl_amount)
        .ok_or(PerpdexError::MathOverflow)?
        .checked_sub(funding)
        .ok_or(PerpdexError::MathOverflow)?;

    let maintenance_required = maintenance_margin_required(
        position.notional,
        market.maintenance_margin_bps,
    )? as i128;

    if equity >= maintenance_required {
        return err!(PerpdexError::MaintenanceMarginNotBreached);
    }

    if equity < 0 {
        equity = 0;
    }

    let penalty = (position.notional as u128)
        .checked_mul(LIQUIDATION_PENALTY_BPS as u128)
        .ok_or(PerpdexError::MathOverflow)?
        .checked_div(BPS_DENOMINATOR as u128)
        .ok_or(PerpdexError::MathOverflow)? as u64;

    let reward = std::cmp::min(penalty, equity as u64);
    let settlement = (equity as u64).saturating_sub(reward);

    let total_out = reward
        .checked_add(settlement)
        .ok_or(PerpdexError::MathOverflow)?;

    if total_out > 0 {
        if vault.total_collateral < total_out {
            return err!(PerpdexError::VaultInsufficient);
        }

        let market_key = market.key();
        let vault_bump = vault.bump;
        let seeds = &[b"vault", market_key.as_ref(), &[vault_bump]];
        let signer = &[&seeds[..]];

        if reward > 0 {
            let cpi_accounts = Transfer {
                from: ctx.accounts.collateral_vault.to_account_info(),
                to: ctx.accounts.liquidator_collateral.to_account_info(),
                authority: vault.to_account_info(),
            };
            let cpi_ctx = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                cpi_accounts,
                signer,
            );
            transfer(cpi_ctx, reward)?;
            vault.liquidation_fees = vault
                .liquidation_fees
                .checked_add(reward)
                .ok_or(PerpdexError::MathOverflow)?;
        }

        if settlement > 0 {
            let cpi_accounts = Transfer {
                from: ctx.accounts.collateral_vault.to_account_info(),
                to: ctx.accounts.user_collateral.to_account_info(),
                authority: vault.to_account_info(),
            };
            let cpi_ctx = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                cpi_accounts,
                signer,
            );
            transfer(cpi_ctx, settlement)?;
        }

        vault.total_collateral = vault
            .total_collateral
            .checked_sub(total_out)
            .ok_or(PerpdexError::MathOverflow)?;
    }

    match position.side {
        Side::Long => {
            market.total_long_oi = market
                .total_long_oi
                .checked_sub(position.notional)
                .ok_or(PerpdexError::MathOverflow)?;
        }
        Side::Short => {
            market.total_short_oi = market
                .total_short_oi
                .checked_sub(position.notional)
                .ok_or(PerpdexError::MathOverflow)?;
        }
    }

    Ok(())
}
