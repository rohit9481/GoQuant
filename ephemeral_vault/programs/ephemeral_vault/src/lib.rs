use anchor_lang::prelude::*;

declare_id!("F8LA9LrNArYT9oEBDrg5SmsFEJEQbzkFoV9xWgdkxVH7");

#[program]
pub mod ephemeral_vault {
    use super::*;

    pub fn create_ephemeral_vault(
        ctx: Context<CreateEphemeralVault>,
        approved_amount: u64,
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        let clock = Clock::get()?;

        vault.user_wallet = ctx.accounts.user.key();
        vault.vault_pda = vault.key();
        vault.created_at = clock.unix_timestamp;
        vault.last_activity = clock.unix_timestamp;
        vault.approved_amount = approved_amount;
        vault.total_deposited = 0;
        vault.total_spent = 0;
        vault.is_active = true;
        vault.bump = ctx.bumps.vault;

        emit!(VaultCreated {
            user: ctx.accounts.user.key(),
            vault_pda: vault.key(),
            approved_amount,
            timestamp: clock.unix_timestamp,
        });

        Ok(())
    }

    pub fn approve_delegate(ctx: Context<ApproveDelegate>) -> Result<()> {
        let delegation = &mut ctx.accounts.delegation;
        let vault = &ctx.accounts.vault;
        let clock = Clock::get()?;

        require!(
            ctx.accounts.user.key() == vault.user_wallet,
            ErrorCode::InvalidParentWallet
        );

        delegation.vault = vault.key();
        delegation.delegate = ctx.accounts.delegate.key();
        delegation.approved_at = clock.unix_timestamp;
        delegation.revoked_at = None;
        delegation.bump = ctx.bumps.delegation;

        emit!(DelegateApproved {
            vault: vault.key(),
            delegate: ctx.accounts.delegate.key(),
            approved_at: clock.unix_timestamp,
        });

        Ok(())
    }

    pub fn auto_deposit_for_trade(
        ctx: Context<AutoDeposit>,
        trade_fee_estimate: u64,
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        let user = &ctx.accounts.user;

        require!(vault.is_active, ErrorCode::VaultInactive);
        require!(
            vault.total_deposited + trade_fee_estimate <= vault.approved_amount,
            ErrorCode::OverDepositLimit
        );

        let transfer_ix = anchor_lang::solana_program::system_instruction::transfer(
            &user.key(),
            &vault.vault_pda,
            trade_fee_estimate,
        );

        anchor_lang::solana_program::program::invoke(
            &transfer_ix,
            &[
                user.to_account_info(),
                vault.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
            ],
        )?;

        vault.total_deposited += trade_fee_estimate;
        vault.last_activity = Clock::get()?.unix_timestamp;

        emit!(AutoDepositMade {
            vault: vault.key(),
            amount: trade_fee_estimate,
            total: vault.total_deposited,
        });

        Ok(())
    }

    pub fn execute_trade(ctx: Context<ExecuteTrade>, trade_cost: u64) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        let delegation = &ctx.accounts.delegation;

        require!(vault.is_active, ErrorCode::VaultInactive);
        require!(
            ctx.accounts.delegate.key() == delegation.delegate,
            ErrorCode::InvalidDelegate
        );

        require!(
            vault.total_deposited >= trade_cost,
            ErrorCode::InsufficientVaultBalance
        );

        vault.total_spent += trade_cost;
        vault.total_deposited -= trade_cost;
        vault.last_activity = Clock::get()?.unix_timestamp;

        emit!(TradeExecuted {
            vault: vault.key(),
            trade_cost,
            remaining_balance: vault.total_deposited,
        });

        Ok(())
    }

    pub fn deactivate_vault(ctx: Context<DeactivateVault>) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        require!(
            ctx.accounts.user.key() == vault.user_wallet,
            ErrorCode::InvalidParentWallet
        );

        vault.is_active = false;
        vault.last_activity = Clock::get()?.unix_timestamp;

        emit!(VaultDeactivated { vault: vault.key() });
        Ok(())
    }

    pub fn auto_withdraw_unused_funds(ctx: Context<WithdrawFunds>) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        let user = &ctx.accounts.user;

    // ✅ Allow withdrawal even if vault is inactive
        require!(user.key() == vault.user_wallet, ErrorCode::InvalidParentWallet);

        let vault_balance = **vault.to_account_info().lamports.borrow();
        require!(vault_balance > 0, ErrorCode::NoFundsAvailable);

        **vault.to_account_info().try_borrow_mut_lamports()? -= vault_balance;
        **user.to_account_info().try_borrow_mut_lamports()? += vault_balance;

        vault.total_deposited = 0;
        vault.last_activity = Clock::get()?.unix_timestamp;

        emit!(FundsWithdrawn {
            vault: vault.key(),
            amount: vault_balance,
        });
        Ok(())
    }
}


// ----------------------------------------------------------------
// ACCOUNT STRUCTS
// ----------------------------------------------------------------

#[derive(Accounts)]
pub struct CreateEphemeralVault<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(
        init,
        payer = user,
        space = 8 + std::mem::size_of::<EphemeralVault>(),
        seeds = [b"vault", user.key().as_ref()],
        bump
    )]
    pub vault: Account<'info, EphemeralVault>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ApproveDelegate<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    /// CHECK: delegate only
    pub delegate: UncheckedAccount<'info>,
    #[account(mut, seeds = [b"vault", user.key().as_ref()], bump = vault.bump)]
    pub vault: Account<'info, EphemeralVault>,
    #[account(
        init,
        payer = user,
        space = 8 + std::mem::size_of::<VaultDelegation>(),
        seeds = [b"delegation", vault.key().as_ref()],
        bump
    )]
    pub delegation: Account<'info, VaultDelegation>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct AutoDeposit<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(mut, seeds = [b"vault", user.key().as_ref()], bump = vault.bump)]
    pub vault: Account<'info, EphemeralVault>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ExecuteTrade<'info> {
    #[account(mut)]
    pub delegate: Signer<'info>,
    #[account(mut, seeds = [b"vault", vault.user_wallet.as_ref()], bump = vault.bump)]
    pub vault: Account<'info, EphemeralVault>,
    #[account(mut, seeds = [b"delegation", vault.key().as_ref()], bump = delegation.bump)]
    pub delegation: Account<'info, VaultDelegation>,
}

#[derive(Accounts)]
pub struct DeactivateVault<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(mut, seeds = [b"vault", user.key().as_ref()], bump = vault.bump)]
    pub vault: Account<'info, EphemeralVault>,
}

#[derive(Accounts)]
pub struct WithdrawFunds<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(mut, seeds = [b"vault", user.key().as_ref()], bump = vault.bump)]
    pub vault: Account<'info, EphemeralVault>,
}

#[account]
pub struct EphemeralVault {
    pub user_wallet: Pubkey,
    pub vault_pda: Pubkey,
    pub created_at: i64,
    pub last_activity: i64,
    pub approved_amount: u64,
    pub total_deposited: u64,
    pub total_spent: u64,
    pub is_active: bool,
    pub bump: u8,
}

#[account]
pub struct VaultDelegation {
    pub vault: Pubkey,
    pub delegate: Pubkey,
    pub approved_at: i64,
    pub revoked_at: Option<i64>,
    pub bump: u8,
}

// ----------------------------------------------------------------
// EVENTS
// ----------------------------------------------------------------

#[event]
pub struct VaultCreated {
    pub user: Pubkey,
    pub vault_pda: Pubkey,
    pub approved_amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct DelegateApproved {
    pub vault: Pubkey,
    pub delegate: Pubkey,
    pub approved_at: i64,
}

#[event]
pub struct AutoDepositMade {
    pub vault: Pubkey,
    pub amount: u64,
    pub total: u64,
}

#[event]
pub struct TradeExecuted {
    pub vault: Pubkey,
    pub trade_cost: u64,
    pub remaining_balance: u64,
}

#[event]
pub struct FundsWithdrawn {
    pub vault: Pubkey,
    pub amount: u64,
}

#[event]
pub struct VaultDeactivated {
    pub vault: Pubkey,
}

// ----------------------------------------------------------------
// ERRORS
// ----------------------------------------------------------------

#[error_code]
pub enum ErrorCode {
    #[msg("Only the parent wallet can perform this action.")]
    InvalidParentWallet,
    #[msg("Deposit exceeds approved amount.")]
    OverDepositLimit,
    #[msg("Vault is inactive.")]
    VaultInactive,
    #[msg("Insufficient funds in vault.")]
    InsufficientVaultBalance,
    #[msg("No funds available to withdraw.")]
    NoFundsAvailable,
    #[msg("Invalid delegate attempting to execute trade.")]
    InvalidDelegate,
}
