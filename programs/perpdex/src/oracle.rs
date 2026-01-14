use anchor_lang::prelude::*;
use pyth_sdk_solana::state::{load_price_account, PriceStatus};

use crate::constants::{BPS_DENOMINATOR, MAX_ABS_PRICE, MAX_CONFIDENCE_RATIO_BPS, MAX_STALENESS_SECONDS, PRICE_DECIMALS};
use crate::error::PerpdexError;
use crate::state::Side;

pub struct OraclePrice {
    pub price: i128,
    pub conf: i128,
    pub publish_time: i64,
    pub expo: i32,
    pub is_trading: bool,
}

pub fn read_oracle_price(oracle: &AccountInfo) -> Result<OraclePrice> {
    let data = oracle
        .try_borrow_data()
        .map_err(|_| error!(PerpdexError::InvalidOracleAccount))?;
    let price_account =
        load_price_account::<32, ()>(&data).map_err(|_| error!(PerpdexError::InvalidOracleAccount))?;
    let status = price_account.agg.status;

    let conf_i64 = i64::try_from(price_account.agg.conf)
        .map_err(|_| error!(PerpdexError::OraclePriceOverflow))?;
    let price_fixed = scale_to_fixed(price_account.agg.price, price_account.expo)?;
    let conf_fixed = scale_to_fixed(conf_i64, price_account.expo)?;

    Ok(OraclePrice {
        price: price_fixed,
        conf: conf_fixed,
        publish_time: price_account.get_publish_time(),
        expo: price_account.expo,
        is_trading: status == PriceStatus::Trading,
    })
}

pub fn validate_oracle(oracle_price: &OraclePrice) -> Result<()> {
    if !oracle_price.is_trading {
        return err!(PerpdexError::OracleNotTrading);
    }

    if oracle_price.price <= 0 || oracle_price.price.abs() > MAX_ABS_PRICE {
        return err!(PerpdexError::OraclePriceInvalid);
    }

    let now = Clock::get()?.unix_timestamp;
    let staleness = now
        .checked_sub(oracle_price.publish_time)
        .ok_or(PerpdexError::OracleStale)?;
    if staleness > MAX_STALENESS_SECONDS {
        return err!(PerpdexError::OracleStale);
    }

    let conf_ratio_bps = (oracle_price.conf.abs() as u128)
        .checked_mul(BPS_DENOMINATOR as u128)
        .ok_or(PerpdexError::MathOverflow)?
        .checked_div(oracle_price.price.abs() as u128)
        .ok_or(PerpdexError::MathOverflow)?;
    if conf_ratio_bps > MAX_CONFIDENCE_RATIO_BPS as u128 {
        return err!(PerpdexError::OracleConfidenceTooWide);
    }

    Ok(())
}

pub fn effective_price(side: Side, oracle_price: &OraclePrice) -> Result<i128> {
    let effective = match side {
        Side::Long => oracle_price
            .price
            .checked_add(oracle_price.conf)
            .ok_or(PerpdexError::OraclePriceOverflow)?,
        Side::Short => oracle_price
            .price
            .checked_sub(oracle_price.conf)
            .ok_or(PerpdexError::OraclePriceOverflow)?,
    };

    if effective <= 0 {
        return err!(PerpdexError::OraclePriceInvalid);
    }
    Ok(effective)
}

pub fn liquidation_price(side: Side, oracle_price: &OraclePrice) -> Result<i128> {
    let price = match side {
        Side::Long => oracle_price
            .price
            .checked_sub(oracle_price.conf)
            .ok_or(PerpdexError::OraclePriceOverflow)?,
        Side::Short => oracle_price
            .price
            .checked_add(oracle_price.conf)
            .ok_or(PerpdexError::OraclePriceOverflow)?,
    };

    if price <= 0 {
        return err!(PerpdexError::OraclePriceInvalid);
    }
    Ok(price)
}

fn scale_to_fixed(price: i64, expo: i32) -> Result<i128> {
    let price_i128 = price as i128;
    let target_expo = -(PRICE_DECIMALS as i32);
    let scale = expo
        .checked_sub(target_expo)
        .ok_or(PerpdexError::MathOverflow)?;

    if scale >= 0 {
        let factor = 10_i128
            .checked_pow(scale as u32)
            .ok_or(PerpdexError::MathOverflow)?;
        price_i128
            .checked_mul(factor)
            .ok_or_else(|| error!(PerpdexError::OraclePriceOverflow))
    } else {
        let factor = 10_i128
            .checked_pow((-scale) as u32)
            .ok_or(PerpdexError::MathOverflow)?;
        price_i128
            .checked_div(factor)
            .ok_or_else(|| error!(PerpdexError::OraclePriceOverflow))
    }
}
