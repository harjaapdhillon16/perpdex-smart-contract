use anchor_lang::prelude::*;

#[error_code]
pub enum PerpdexError {
    #[msg("Trading is disabled for this market")]
    TradingDisabled,
    #[msg("Invalid oracle account")]
    InvalidOracleAccount,
    #[msg("Oracle is not in trading state")]
    OracleNotTrading,
    #[msg("Oracle price is stale")]
    OracleStale,
    #[msg("Oracle confidence interval is too wide")]
    OracleConfidenceTooWide,
    #[msg("Oracle price is invalid")]
    OraclePriceInvalid,
    #[msg("Oracle price overflow")]
    OraclePriceOverflow,
    #[msg("Leverage exceeds max")]
    LeverageTooHigh,
    #[msg("Open interest limit exceeded")]
    MaxOiExceeded,
    #[msg("Position side mismatch")]
    SideMismatch,
    #[msg("Position not found")]
    PositionNotFound,
    #[msg("Insufficient margin")]
    InsufficientMargin,
    #[msg("Maintenance margin not breached")]
    MaintenanceMarginNotBreached,
    #[msg("Vault does not have enough collateral")]
    VaultInsufficient,
    #[msg("Math overflow")]
    MathOverflow,
    #[msg("Invalid amount")]
    InvalidAmount,
    #[msg("Invalid collateral mint")]
    InvalidCollateralMint,
}
