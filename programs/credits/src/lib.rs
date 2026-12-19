use anchor_lang::prelude::*;

declare_id!("Ex6Mq1iAujeEiDkCBZpXyU2FVhJnNwWC9FhYoRTfbT1X"); // anchor keys sync pone tu ID aquí

// La wallet de tu servidor (vendedor): la única que puede recargar créditos
pub const ADMIN: Pubkey = pubkey!("CWac5yovGHb7nVtZeE18KK2UoVFapfTTSE6vbjToh95V");

#[program]
pub mod credits {
    use super::*;

    // El servidor recarga créditos después de cobrar por x402
    pub fn top_up(ctx: Context<TopUp>, amount: u64) -> Result<()> {
        let c = &mut ctx.accounts.credits;
        c.owner = ctx.accounts.user.key();
        c.bump = ctx.bumps.credits;
        c.balance = c.balance.checked_add(amount).ok_or(CreditsError::Overflow)?;
        Ok(())
    }

    // El usuario gasta un crédito por cálculo
    pub fn spend(ctx: Context<Spend>) -> Result<()> {
        let c = &mut ctx.accounts.credits;
        require!(c.balance > 0, CreditsError::NoCredits);
        c.balance -= 1;
        Ok(())
    }
}

// Lo que guarda la caja de cada usuario
#[account]
#[derive(InitSpace)]
pub struct Credits {
    pub owner: Pubkey, // de quién son los créditos
    pub balance: u64,  // créditos que le quedan
    pub bump: u8,      // dato técnico de la PDA
}

// Las reglas de seguridad para recargar
#[derive(Accounts)]
pub struct TopUp<'info> {
    #[account(init_if_needed, payer = admin, space = 8 + Credits::INIT_SPACE,
        seeds = [b"credits", user.key().as_ref()], bump)]
    pub credits: Account<'info, Credits>,
    pub user: SystemAccount<'info>,
    #[account(mut, address = ADMIN)]
    pub admin: Signer<'info>,
    pub system_program: Program<'info, System>,
}

// Las reglas de seguridad para gastar
#[derive(Accounts)]
pub struct Spend<'info> {
    #[account(mut, seeds = [b"credits", owner.key().as_ref()],
        bump = credits.bump, has_one = owner)]
    pub credits: Account<'info, Credits>,
    pub owner: Signer<'info>,
}

#[error_code]
pub enum CreditsError {
    #[msg("No credits left")]
    NoCredits,
    #[msg("Overflow")]
    Overflow,
}
