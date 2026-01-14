use anchor_lang::prelude::*;

pub mod constants;
pub mod error;
pub mod math;
pub mod oracle;
pub mod state;
pub mod instructions;

use instructions::*;

declare_id!("HGqW2bHqovHnVqMDsz59TdcXGZi5eEbVWVDuvScDUrEQ");

#[cfg(target_os = "solana")]
mod getrandom_custom {
    use core::num::NonZeroU32;
    use getrandom::Error;

    const ERROR_CODE: u32 = Error::CUSTOM_START + 1;

    pub fn always_fail(_: &mut [u8]) -> Result<(), Error> {
        let code = NonZeroU32::new(ERROR_CODE).unwrap();
        Err(Error::from(code))
    }
}

#[cfg(target_os = "solana")]
getrandom::register_custom_getrandom!(getrandom_custom::always_fail);

#[program]
pub mod perpdex {
    use super::*;

    pub fn initialize_market(
        ctx: Context<InitializeMarket>,
        params: InitializeMarketParams,
    ) -> Result<()> {
        instructions::initialize_market(ctx, params)
    }

    pub fn open_position(ctx: Context<OpenPosition>, params: OpenPositionParams) -> Result<()> {
        instructions::open_position(ctx, params)
    }

    pub fn close_position(ctx: Context<ClosePosition>) -> Result<()> {
        instructions::close_position(ctx)
    }

    pub fn liquidate(ctx: Context<Liquidate>) -> Result<()> {
        instructions::liquidate(ctx)
    }

    pub fn update_funding(ctx: Context<UpdateFunding>) -> Result<()> {
        instructions::update_funding(ctx)
    }
}
