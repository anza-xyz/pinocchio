use {
    solana_account_view::AccountView,
    solana_instruction_view::{
        cpi::{invoke_signed_with_bounds, Signer},
        InstructionAccount, InstructionView,
    },
    solana_program_error::{ProgramError, ProgramResult},
};

/// Maximum number of multisignature signers.
pub const MAX_MULTISIG_SIGNERS: usize = 11;

/// Maximum number of accounts expected by this instruction.
const MAX_ACCOUNTS_LEN: usize = 8 + MAX_MULTISIG_SIGNERS;

/// Transfers from and closes a nested associated token account: an
/// associated token account owned by an associated token account.
///
/// The tokens are moved from the nested associated token account to the
/// wallet's associated token account, and the nested account lamports are
/// moved to the wallet.
///
/// Note: Nested token accounts are an anti-pattern, and almost always
/// created unintentionally, so this instruction should only be used to
/// recover from errors.
///
/// ### Accounts:
///
///   * Single owner
///   0. `[WRITE]` Nested associated token account, must be owned by `3`
///   1. `[]` Token mint for the nested associated token account
///   2. `[WRITE]` Wallet's associated token account
///   3. `[]` Owner associated token account address, must be owned by `5`
///   4. `[]` Token mint for the owner associated token account
///   5. `[WRITE, SIGNER]` Wallet address for the owner associated token account
///   6. `[]` Token program for the owner mint
///   7. `[]` (optional) Token program for the nested mint, if different from
///      `6`
///
///   * Multisignature owner
///   0. `[WRITE]` Nested associated token account, must be owned by `3`
///   1. `[]` Token mint for the nested associated token account
///   2. `[WRITE]` Wallet's associated token account
///   3. `[]` Owner associated token account address, must be owned by `5`
///   4. `[]` Token mint for the owner associated token account
///   5. `[WRITE]` Multisignature wallet address for the owner associated token
///      account
///   6. `[]` Token program for the owner mint
///   7. `[]` Token program for the nested mint
///   8. `..+M` `[SIGNER]` M multisig signer accounts that authorize the wallet
pub struct RecoverNested<'a, 'm, MultisigSigner: AsRef<AccountView>> {
    /// Nested associated token account, must be owned by `owner_account`
    pub account: &'a AccountView,
    /// Token mint for the nested associated token account
    pub mint: &'a AccountView,
    /// Wallet's associated token account
    pub destination_account: &'a AccountView,
    /// Owner associated token account address, must be owned by `wallet`
    pub owner_account: &'a AccountView,
    /// Token mint for the owner associated token account
    pub owner_mint: &'a AccountView,
    /// Wallet address for the owner associated token account
    pub wallet: &'a AccountView,
    /// Token program for the owner mint (also used for the nested mint when
    /// `nested_token_program` is `None`)
    pub token_program: &'a AccountView,
    /// Optional token program for the nested mint. Omitted when equal to
    /// `token_program` with no multisig signers, and defaults to
    /// `token_program` at index 7 when multisig signers are present.
    pub nested_token_program: Option<&'a AccountView>,
    /// Multisignature signers authorizing `wallet`. When empty, `wallet` must
    /// sign directly.
    pub multisig_signers: &'m [MultisigSigner],
}

impl<'a> RecoverNested<'a, '_, &'a AccountView> {
    /// The instruction discriminator.
    pub const DISCRIMINATOR: u8 = 2;

    /// Creates a new `RecoverNested` instruction with a single owner wallet.
    #[inline(always)]
    pub fn new(
        account: &'a AccountView,
        mint: &'a AccountView,
        destination_account: &'a AccountView,
        owner_account: &'a AccountView,
        owner_mint: &'a AccountView,
        wallet: &'a AccountView,
        token_program: &'a AccountView,
    ) -> Self {
        Self::with_multisig_signers(
            account,
            mint,
            destination_account,
            owner_account,
            owner_mint,
            wallet,
            token_program,
            &[],
        )
    }
}

impl<'a, 'm, MultisigSigner: AsRef<AccountView>> RecoverNested<'a, 'm, MultisigSigner> {
    /// Creates a new `RecoverNested` instruction with a multisignature wallet
    /// and signer accounts (or a single owner wallet when `multisig_signers`
    /// is empty).
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn with_multisig_signers(
        account: &'a AccountView,
        mint: &'a AccountView,
        destination_account: &'a AccountView,
        owner_account: &'a AccountView,
        owner_mint: &'a AccountView,
        wallet: &'a AccountView,
        token_program: &'a AccountView,
        multisig_signers: &'m [MultisigSigner],
    ) -> Self {
        Self {
            account,
            mint,
            destination_account,
            owner_account,
            owner_mint,
            wallet,
            token_program,
            nested_token_program: None,
            multisig_signers,
        }
    }

    /// Sets the token program for the nested mint (omitted automatically when
    /// equal to `token_program` with no multisig signers).
    #[must_use]
    #[inline(always)]
    pub fn with_nested_token_program(mut self, nested_token_program: &'a AccountView) -> Self {
        self.nested_token_program = Some(nested_token_program);
        self
    }

    #[inline(always)]
    pub fn invoke(&self) -> ProgramResult {
        self.invoke_signed(&[])
    }

    #[inline(always)]
    pub fn invoke_signed(&self, signers: &[Signer]) -> ProgramResult {
        if self.multisig_signers.len() > MAX_MULTISIG_SIGNERS {
            return Err(ProgramError::InvalidArgument);
        }

        let mut instruction_accounts =
            [const { InstructionAccount::readonly(&crate::ID) }; MAX_ACCOUNTS_LEN];
        let mut accounts = [self.token_program; MAX_ACCOUNTS_LEN];

        instruction_accounts[0] = InstructionAccount::writable(self.account.address());
        instruction_accounts[1] = InstructionAccount::readonly(self.mint.address());
        instruction_accounts[2] = InstructionAccount::writable(self.destination_account.address());
        instruction_accounts[3] = InstructionAccount::readonly(self.owner_account.address());
        instruction_accounts[4] = InstructionAccount::readonly(self.owner_mint.address());
        instruction_accounts[5] = InstructionAccount::new(
            self.wallet.address(),
            true,
            self.multisig_signers.is_empty(),
        );
        instruction_accounts[6] = InstructionAccount::readonly(self.token_program.address());

        accounts[0] = self.account;
        accounts[1] = self.mint;
        accounts[2] = self.destination_account;
        accounts[3] = self.owner_account;
        accounts[4] = self.owner_mint;
        accounts[5] = self.wallet;
        accounts[6] = self.token_program;

        let expected_accounts = if !self.multisig_signers.is_empty() {
            let nested_token_program = self.nested_token_program.unwrap_or(self.token_program);
            instruction_accounts[7] = InstructionAccount::readonly(nested_token_program.address());
            accounts[7] = nested_token_program;

            for ((instruction_account, account), signer) in instruction_accounts[8..]
                .iter_mut()
                .zip(accounts[8..].iter_mut())
                .zip(self.multisig_signers.iter())
            {
                let signer = signer.as_ref();
                *instruction_account = InstructionAccount::readonly_signer(signer.address());
                *account = signer;
            }

            8 + self.multisig_signers.len()
        } else if let Some(nested_token_program) = self
            .nested_token_program
            .filter(|program| program.address() != self.token_program.address())
        {
            instruction_accounts[7] = InstructionAccount::readonly(nested_token_program.address());
            accounts[7] = nested_token_program;
            8
        } else {
            7
        };

        // Instruction data:
        // - [0]: Instruction discriminator (1 byte, u8) (2 for RecoverNested)
        let instruction_data = [RecoverNested::DISCRIMINATOR];

        let instruction = InstructionView {
            program_id: &crate::ID,
            accounts: &instruction_accounts[..expected_accounts],
            data: &instruction_data,
        };

        invoke_signed_with_bounds::<MAX_ACCOUNTS_LEN, _>(
            &instruction,
            &accounts[..expected_accounts],
            signers,
        )
    }
}
