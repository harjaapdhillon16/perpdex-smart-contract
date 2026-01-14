use anchor_lang::prelude::*;

use crate::constants::FUNDING_RATE_SCALE;
use crate::error::PerpdexError;
use crate::oracle::{read_oracle_price, validate_oracle};
use crate::state::Market;

#[derive(Accounts)]
pub struct UpdateFunding<'info> {
    /// CHECK: validated by oracle loader
    pub oracle: AccountInfo<'info>,
    #[account(
        mut,
        seeds = [b"market", oracle.key().as_ref()],
        bump = market.bump,
    )]
    pub market: Account<'info, Market>,
}

pub fn update_funding(ctx: Context<UpdateFunding>) -> Result<()> {
    let market = &mut ctx.accounts.market;

    let oracle_price = read_oracle_price(&ctx.accounts.oracle)?;
    validate_oracle(&oracle_price)?;

    let now = Clock::get()?.unix_timestamp;
    let time_delta = now
        .checked_sub(market.funding_last_updated)
        .ok_or(PerpdexError::MathOverflow)?;

    if time_delta <= 0 {
        return Ok(());
    }

    let total_oi = market
        .total_long_oi
        .checked_add(market.total_short_oi)
        .ok_or(PerpdexError::MathOverflow)?;

    if total_oi == 0 {
        market.funding_last_updated = now;
        return Ok(());
    }

    let imbalance = market.total_long_oi as i128 - market.total_short_oi as i128;
    let rate_per_second = imbalance
        .checked_mul(FUNDING_RATE_SCALE)
        .ok_or(PerpdexError::MathOverflow)?
        .checked_div(total_oi as i128)
        .ok_or(PerpdexError::MathOverflow)?;

    let funding_delta = rate_per_second
        .checked_mul(time_delta as i128)
        .ok_or(PerpdexError::MathOverflow)?;

    market.funding_accumulator = market
        .funding_accumulator
        .checked_add(funding_delta)
        .ok_or(PerpdexError::MathOverflow)?;
    market.funding_last_updated = now;

    Ok(())
}
