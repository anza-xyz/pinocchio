use {
    solana_account_view::AccountView,
    solana_instruction_view::{
        cpi::{invoke_signed, Signer},
        InstructionAccount, InstructionView,
    },
    solana_program_error::ProgramResult,
};

/// Specifies how [`CreateWithArgs`] treats an existing associated token
/// account.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CreateMode {
    /// Fail if the account exists, like [`Create`](super::Create).
    Always = 0,
    /// Succeed if the account already exists for the wallet and mint, like
    /// [`CreateIdempotent`](super::CreateIdempotent).
    Idempotent = 1,
}

/// Creates an associated token account for the given wallet address and token
/// mint, with configurable creation mode and optional compute-saving hints.
///
/// ### Accounts:
///   0. `[WRITE, SIGNER]` Funding account (must be a system account)
///   1. `[WRITE]` Associated token account address to be created
///   2. `[]` Wallet address for the new associated token account
///   3. `[]` The token mint for the new associated token account
///   4. `[]` System program
///   5. `[]` SPL Token program
///   6. `[]` (optional) Rent sysvar
pub struct CreateWithArgs<'a> {
    /// Funding account (must be a system account)
    pub funding_account: &'a AccountView,
    /// Associated token account address to be created
    pub account: &'a AccountView,
    /// Wallet address for the new associated token account
    pub wallet: &'a AccountView,
    /// The token mint for the new associated token account
    pub mint: &'a AccountView,
    /// System program
    pub system_program: &'a AccountView,
    /// SPL Token program
    pub token_program: &'a AccountView,
    /// Optional rent sysvar account so the program reads rent from the account
    /// instead of querying the rent sysvar directly
    pub rent_sysvar: Option<&'a AccountView>,
    /// Whether to behave like [`Create`](super::Create) or
    /// [`CreateIdempotent`](super::CreateIdempotent)
    pub mode: CreateMode,
    /// Optional bump seed hint for the associated token account address.
    /// `None` and `Some(0)` are treated as no hint. Any other value must be
    /// the canonical bump, or the instruction fails.
    pub bump: Option<u8>,
    /// Optional Token-2022 account data length hint (including
    /// `ImmutableOwner`, 170 bytes without mint extensions). `None` and
    /// `Some(0)` compute the size on-chain, and SPL Token ignores this value.
    /// Sizes smaller than required, equal to 355 bytes (multisig size), or
    /// above the account size limit fail, and other larger sizes cost extra
    /// rent.
    pub account_len: Option<u32>,
}

impl CreateWithArgs<'_> {
    /// The instruction discriminator.
    pub const DISCRIMINATOR: u8 = 3;

    #[inline(always)]
    pub fn invoke(&self) -> ProgramResult {
        self.invoke_signed(&[])
    }

    #[inline(always)]
    pub fn invoke_signed(&self, signers: &[Signer]) -> ProgramResult {
        // Instruction data:
        // - [0]: Instruction discriminator (1 byte, u8) (3 for CreateWithArgs)
        // - [1]: Creation mode (1 byte, u8) (0 for Always, 1 for Idempotent)
        // - [2]: Bump seed hint (1 byte, u8) (0 for no hint)
        // - [3..7]: Account data length hint (4 bytes, u32 LE) (0 for no hint)
        let [len0, len1, len2, len3] = self.account_len.unwrap_or(0).to_le_bytes();
        let instruction_data = [
            Self::DISCRIMINATOR,
            self.mode as u8,
            self.bump.unwrap_or(0),
            len0,
            len1,
            len2,
            len3,
        ];

        if let Some(rent_sysvar) = self.rent_sysvar {
            let instruction_accounts: [InstructionAccount; 7] = [
                InstructionAccount::writable_signer(self.funding_account.address()),
                InstructionAccount::writable(self.account.address()),
                InstructionAccount::readonly(self.wallet.address()),
                InstructionAccount::readonly(self.mint.address()),
                InstructionAccount::readonly(self.system_program.address()),
                InstructionAccount::readonly(self.token_program.address()),
                InstructionAccount::readonly(rent_sysvar.address()),
            ];

            let instruction = InstructionView {
                program_id: &crate::ID,
                accounts: &instruction_accounts,
                data: &instruction_data,
            };

            invoke_signed(
                &instruction,
                &[
                    self.funding_account,
                    self.account,
                    self.wallet,
                    self.mint,
                    self.system_program,
                    self.token_program,
                    rent_sysvar,
                ],
                signers,
            )
        } else {
            let instruction_accounts: [InstructionAccount; 6] = [
                InstructionAccount::writable_signer(self.funding_account.address()),
                InstructionAccount::writable(self.account.address()),
                InstructionAccount::readonly(self.wallet.address()),
                InstructionAccount::readonly(self.mint.address()),
                InstructionAccount::readonly(self.system_program.address()),
                InstructionAccount::readonly(self.token_program.address()),
            ];

            let instruction = InstructionView {
                program_id: &crate::ID,
                accounts: &instruction_accounts,
                data: &instruction_data,
            };

            invoke_signed(
                &instruction,
                &[
                    self.funding_account,
                    self.account,
                    self.wallet,
                    self.mint,
                    self.system_program,
                    self.token_program,
                ],
                signers,
            )
        }
    }
}
