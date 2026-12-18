use {
    crate::{
        instructions::{
            account_borrow_failed_error, initialize_multisig::MAX_MULTISIG_SIGNERS,
            invalid_argument_error, write_bytes, CpiWriter, UNINIT_BYTE, UNINIT_CPI_ACCOUNT,
            UNINIT_INSTRUCTION_ACCOUNT,
        },
        TokenInterface,
    },
    core::{marker::PhantomData, mem::MaybeUninit, slice::from_raw_parts},
    solana_account_view::AccountView,
    solana_address::Address,
    solana_instruction_view::{
        cpi::{invoke_signed_unchecked, CpiAccount, Signer},
        InstructionAccount, InstructionView,
    },
    solana_program_error::{ProgramError, ProgramResult},
};

/// The instruction discriminator.
const DISCRIMINATOR: u8 = 6;

/// Maximum number of accounts expected by this instruction.
///
/// The required number of accounts will depend whether the
/// source account has a single owner or a multisignature
/// owner.
const MAX_ACCOUNTS_LEN: usize = 2 + MAX_MULTISIG_SIGNERS;

/// Instruction data length:
///   - discriminator (1 byte)
///   - authority type (1 byte)
///   - new authority (33 bytes, optional)
const DATA_LEN: usize = 35;

#[repr(u8)]
#[derive(Clone, Copy)]
pub enum AuthorityType {
    /// Authority to mint new tokens
    MintTokens = 0,
    /// Authority to freeze any account associated with the Mint
    FreezeAccount = 1,
    /// Owner of a given token account
    AccountOwner = 2,
    /// Authority to close a token account
    CloseAccount = 3,
    /// Authority to set the transfer fee
    TransferFeeConfig = 4,
    /// Authority to withdraw withheld tokens from a mint
    WithheldWithdraw = 5,
    /// Authority to close a mint account
    CloseMint = 6,
    /// Authority to set the interest rate
    InterestRate = 7,
    /// Authority to transfer or burn any tokens for a mint
    PermanentDelegate = 8,
    /// Authority to update confidential transfer mint and approve accounts
    /// for confidential transfers
    ConfidentialTransferMint = 9,
    /// Authority to set the transfer hook program id
    TransferHookProgramId = 10,
    /// Authority to set the withdraw withheld authority encryption key
    ConfidentialTransferFeeConfig = 11,
    /// Authority to set the metadata address
    MetadataPointer = 12,
    /// Authority to set the group address
    GroupPointer = 13,
    /// Authority to set the group member address
    GroupMemberPointer = 14,
    /// Authority to set the UI amount scale
    ScaledUiAmount = 15,
    /// Authority to pause or resume minting / transferring / burning
    Pause = 16,
    /// Authority to perform a permissioned token burn
    PermissionedBurn = 17,
}

/// Sets a new authority of a mint or account.
///
/// Accounts expected by this instruction:
///
///   * Single authority
///   0. `[writable]` The mint or account to change the authority of.
///   1. `[signer]` The current authority of the mint or account.
///
///   * Multisignature authority
///   0. `[writable]` The mint or account to change the authority of.
///   1. `[]` The mint's or account's current multisignature authority.
///   2. `..+M` `[signer]` M signer accounts.
pub struct SetAuthority<
    'account,
    'address,
    'multisig,
    MultisigSigner: AsRef<AccountView>,
    Program: TokenInterface,
> {
    /// The mint or account to change the authority of.
    pub account: &'account AccountView,

    ///  The current authority of the mint or account.
    pub authority: &'account AccountView,

    /// Multisignature signers.
    pub multisig_signers: &'multisig [MultisigSigner],

    /// The type of authority to update.
    pub authority_type: AuthorityType,

    /// The new authority.
    pub new_authority: Option<&'address Address>,

    /// Phantom data for the program.
    _program: PhantomData<Program>,
}

impl<'account, 'address, Program: TokenInterface>
    SetAuthority<'account, 'address, '_, &'account AccountView, Program>
{
    /// The instruction discriminator.
    pub const DISCRIMINATOR: u8 = DISCRIMINATOR;

    /// Maximum number of accounts expected by this instruction.
    pub const MAX_ACCOUNTS_LEN: usize = MAX_ACCOUNTS_LEN;

    /// Instruction data length.
    pub const DATA_LEN: usize = DATA_LEN;

    /// Creates a new `SetAuthority` instruction with a single authority.
    #[inline(always)]
    pub fn new(
        account: &'account AccountView,
        authority: &'account AccountView,
        authority_type: AuthorityType,
        new_authority: Option<&'address Address>,
    ) -> Self {
        Self::with_multisig_signers(account, authority, authority_type, new_authority, &[])
    }
}

impl<
        'account,
        'address,
        'multisig,
        MultisigSigner: AsRef<AccountView>,
        Program: TokenInterface,
    > SetAuthority<'account, 'address, 'multisig, MultisigSigner, Program>
{
    /// Creates a new `SetAuthority` instruction with a
    /// multisignature authority and signer accounts.
    #[inline(always)]
    pub fn with_multisig_signers(
        account: &'account AccountView,
        authority: &'account AccountView,
        authority_type: AuthorityType,
        new_authority: Option<&'address Address>,
        multisig_signers: &'multisig [MultisigSigner],
    ) -> Self {
        Self {
            account,
            authority,
            multisig_signers,
            authority_type,
            new_authority,
            _program: PhantomData,
        }
    }

    /// Invokes the instruction with `Program::ID`.
    #[inline(always)]
    pub fn invoke(&self) -> ProgramResult {
        self.invoke_with_unverified_program(&Program::ID)
    }

    /// Invokes the instruction with `Program::ID` and signer seeds.
    #[inline(always)]
    pub fn invoke_signed(&self, signers: &[Signer]) -> ProgramResult {
        self.invoke_signed_with_unverified_program(signers, &Program::ID)
    }

    /// Invokes the instruction after verifying the `program` address.
    #[inline(always)]
    pub fn invoke_with_program(&self, program: &Address) -> ProgramResult {
        self.invoke_signed_with_program(&[], program)
    }

    /// Invokes the instruction with signer seeds after verifying the `program`
    /// address.
    #[inline(always)]
    pub fn invoke_signed_with_program(
        &self,
        signers: &[Signer],
        program: &Address,
    ) -> ProgramResult {
        Program::verify(program)?;
        self.invoke_signed_with_unverified_program(signers, program)
    }

    /// Invokes the instruction with `program` without verifying it.
    ///
    /// Use this when `program` has already been verified. Otherwise, prefer
    /// `invoke_with_program`.
    ///
    /// # Important
    ///
    /// This method does not verify that `program` satisfies
    /// [`TokenInterface::verify`]. The caller must ensure the program address
    /// has already been checked and corresponds to the expected
    /// token program.
    #[inline(always)]
    pub fn invoke_with_unverified_program(&self, program: &Address) -> ProgramResult {
        self.invoke_signed_with_unverified_program(&[], program)
    }

    /// Invokes the instruction with signer seeds and `program` without
    /// verifying the program address.
    ///
    /// Use this when `program` has already been verified. Otherwise, prefer
    /// `invoke_signed_with_program`.
    ///
    /// # Important
    ///
    /// This method does not verify that `program` satisfies
    /// [`TokenInterface::verify`]. The caller must ensure the program address
    /// has already been checked and corresponds to the expected
    /// token program.
    #[inline(always)]
    pub fn invoke_signed_with_unverified_program(
        &self,
        signers: &[Signer],
        program: &Address,
    ) -> ProgramResult {
        if self.multisig_signers.len() > MAX_MULTISIG_SIGNERS {
            return Err(invalid_argument_error());
        }

        let mut instruction_accounts = [UNINIT_INSTRUCTION_ACCOUNT; MAX_ACCOUNTS_LEN];
        let written_instruction_accounts =
            self.write_instruction_accounts(&mut instruction_accounts)?;

        let mut accounts = [UNINIT_CPI_ACCOUNT; MAX_ACCOUNTS_LEN];
        let written_accounts = self.write_accounts(&mut accounts)?;

        let mut instruction_data = [UNINIT_BYTE; DATA_LEN];
        let written_instruction_data = self.write_instruction_data(&mut instruction_data)?;

        unsafe {
            invoke_signed_unchecked(
                &InstructionView {
                    program_id: program,
                    accounts: from_raw_parts(
                        instruction_accounts.as_ptr() as _,
                        written_instruction_accounts,
                    ),
                    data: from_raw_parts(instruction_data.as_ptr() as _, written_instruction_data),
                },
                from_raw_parts(accounts.as_ptr() as _, written_accounts),
                signers,
            );
        }

        Ok(())
    }
}

impl<MultisigSigner: AsRef<AccountView>, Program: TokenInterface> CpiWriter
    for SetAuthority<'_, '_, '_, MultisigSigner, Program>
{
    #[inline(always)]
    fn write_accounts<'cpi>(
        &self,
        accounts: &mut [MaybeUninit<CpiAccount<'cpi>>],
    ) -> Result<usize, ProgramError>
    where
        Self: 'cpi,
    {
        write_accounts(
            self.account,
            self.authority,
            self.multisig_signers,
            accounts,
        )
    }

    #[inline(always)]
    fn write_instruction_accounts<'cpi>(
        &self,
        accounts: &mut [MaybeUninit<InstructionAccount<'cpi>>],
    ) -> Result<usize, ProgramError>
    where
        Self: 'cpi,
    {
        write_instruction_accounts(
            self.account,
            self.authority,
            self.multisig_signers,
            accounts,
        )
    }

    #[inline(always)]
    fn write_instruction_data(&self, data: &mut [MaybeUninit<u8>]) -> Result<usize, ProgramError> {
        write_instruction_data(self.authority_type, self.new_authority, data)
    }
}

unsafe impl<MultisigSigner: AsRef<AccountView>, Program: TokenInterface>
    super::batch::IntoBatch<Program> for SetAuthority<'_, '_, '_, MultisigSigner, Program>
{
    #[inline(always)]
    fn into_batch<'account, 'state>(
        self,
        batch: &mut super::batch::Batch<'account, 'state, Program>,
    ) -> ProgramResult
    where
        Self: 'account + 'state,
    {
        if self.multisig_signers.len() > MAX_MULTISIG_SIGNERS {
            return Err(invalid_argument_error());
        }

        // SAFETY:
        // - `write_accounts`, `write_instruction_accounts` and `write_instruction_data`
        //   check that the slice they receive is large enough, and initialize exactly
        //   the number of elements they return.
        // - `write_accounts` and `write_instruction_accounts` both write `2 +
        //   multisig_signers.len()` accounts, in the same order.
        // - At most `2 + MAX_MULTISIG_SIGNERS` accounts (checked above) and `DATA_LEN`
        //   bytes of data are written.
        // - `write_accounts` checks that the writable `account` account is not
        //   borrowed.
        unsafe {
            batch.push(
                |accounts| {
                    write_accounts(
                        self.account,
                        self.authority,
                        self.multisig_signers,
                        accounts,
                    )
                },
                |accounts| {
                    write_instruction_accounts(
                        self.account,
                        self.authority,
                        self.multisig_signers,
                        accounts,
                    )
                },
                |data| write_instruction_data(self.authority_type, self.new_authority, data),
            )
        }
    }
}

#[inline(always)]
fn write_accounts<'account, 'multisig, 'out, MultisigSigner: AsRef<AccountView>>(
    account: &'account AccountView,
    authority: &'account AccountView,
    multisig_signers: &'multisig [MultisigSigner],
    accounts: &mut [MaybeUninit<CpiAccount<'out>>],
) -> Result<usize, ProgramError>
where
    'account: 'out,
    'multisig: 'out,
{
    let expected_accounts = 2 + multisig_signers.len();

    if expected_accounts > accounts.len() {
        return Err(invalid_argument_error());
    }

    if account.is_borrowed() {
        return Err(account_borrow_failed_error());
    }

    CpiAccount::init_from_account_view(account, &mut accounts[0]);

    CpiAccount::init_from_account_view(authority, &mut accounts[1]);

    for (account, signer) in accounts[2..expected_accounts]
        .iter_mut()
        .zip(multisig_signers.iter())
    {
        CpiAccount::init_from_account_view(signer.as_ref(), account);
    }

    Ok(expected_accounts)
}

#[inline(always)]
fn write_instruction_accounts<'account, 'multisig, 'out, MultisigSigner: AsRef<AccountView>>(
    account: &'account AccountView,
    authority: &'account AccountView,
    multisig_signers: &'multisig [MultisigSigner],
    accounts: &mut [MaybeUninit<InstructionAccount<'out>>],
) -> Result<usize, ProgramError>
where
    'account: 'out,
    'multisig: 'out,
{
    let expected_accounts = 2 + multisig_signers.len();

    if expected_accounts > accounts.len() {
        return Err(invalid_argument_error());
    }

    accounts[0].write(InstructionAccount::writable(account.address()));

    accounts[1].write(InstructionAccount::new(
        authority.address(),
        false,
        multisig_signers.is_empty(),
    ));

    for (account, signer) in accounts[2..expected_accounts]
        .iter_mut()
        .zip(multisig_signers.iter())
    {
        account.write(InstructionAccount::readonly_signer(
            signer.as_ref().address(),
        ));
    }

    Ok(expected_accounts)
}

#[inline(always)]
fn write_instruction_data(
    authority_type: AuthorityType,
    new_authority: Option<&Address>,
    data: &mut [MaybeUninit<u8>],
) -> Result<usize, ProgramError> {
    if data.len() < 3 {
        return Err(invalid_argument_error());
    }

    data[0].write(DISCRIMINATOR);

    data[1].write(authority_type as u8);

    if let Some(new_authority) = new_authority {
        if data.len() < DATA_LEN {
            return Err(invalid_argument_error());
        }

        data[2].write(1);

        write_bytes(&mut data[3..DATA_LEN], new_authority.as_array());

        Ok(DATA_LEN)
    } else {
        data[2].write(0);

        Ok(3)
    }
}
