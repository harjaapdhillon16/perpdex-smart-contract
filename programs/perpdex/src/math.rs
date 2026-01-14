use anchor_lang::prelude::*;

use crate::constants::{BPS_DENOMINATOR, FUNDING_RATE_SCALE, PRICE_SCALE};
use crate::error::PerpdexError;
use crate::state::Side;

pub fn leverage_bps(notional: u64, margin: u64) -> Result<u32> {
    if margin == 0 {
        return err!(PerpdexError::InvalidAmount);
    }
    let leverage = (notional as u128)
        .checked_mul(BPS_DENOMINATOR as u128)
        .ok_or(PerpdexError::MathOverflow)?
        .checked_div(margin as u128)
        .ok_or(PerpdexError::MathOverflow)?;
    Ok(leverage as u32)
}

pub fn maintenance_margin_required(notional: u64, maintenance_bps: u16) -> Result<u64> {
    let required = (notional as u128)
        .checked_mul(maintenance_bps as u128)
        .ok_or(PerpdexError::MathOverflow)?
        .checked_div(BPS_DENOMINATOR as u128)
        .ok_or(PerpdexError::MathOverflow)?;
    Ok(required as u64)
}

pub fn funding_payment(notional: u64, funding_accumulator: i128, funding_snapshot: i128) -> Result<i128> {
    let delta = funding_accumulator
        .checked_sub(funding_snapshot)
        .ok_or(PerpdexError::MathOverflow)?;
    let payment = (notional as i128)
        .checked_mul(delta)
        .ok_or(PerpdexError::MathOverflow)?
        .checked_div(FUNDING_RATE_SCALE)
        .ok_or(PerpdexError::MathOverflow)?;
    Ok(payment)
}

pub fn pnl(notional: u64, entry_price: i128, exit_price: i128, side: Side) -> Result<i128> {
    if entry_price == 0 || exit_price == 0 {
        return err!(PerpdexError::OraclePriceInvalid);
    }

    let notional_i128 = notional as i128;
    let base_size = notional_i128
        .checked_mul(PRICE_SCALE)
        .ok_or(PerpdexError::MathOverflow)?
        .checked_div(entry_price)
        .ok_or(PerpdexError::MathOverflow)?;

    let price_delta = match side {
        Side::Long => exit_price.checked_sub(entry_price),
        Side::Short => entry_price.checked_sub(exit_price),
    }
    .ok_or(PerpdexError::MathOverflow)?;

    let pnl = price_delta
        .checked_mul(base_size)
        .ok_or(PerpdexError::MathOverflow)?
        .checked_div(PRICE_SCALE)
        .ok_or(PerpdexError::MathOverflow)?;
    Ok(pnl)
}
