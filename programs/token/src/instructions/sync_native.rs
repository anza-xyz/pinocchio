use {
    crate::{
        instructions::{
            account_borrow_failed_error, invalid_argument_error, CpiWriter, UNINIT_BYTE,
            UNINIT_CPI_ACCOUNT, UNINIT_INSTRUCTION_ACCOUNT,
        },
        TokenInterface,
    },
    core::{marker::PhantomData, mem::MaybeUninit, slice::from_raw_parts},
    solana_account_view::AccountView,
    solana_address::Address,
    solana_instruction_view::{
        cpi::{invoke_unchecked, CpiAccount},
        InstructionAccount, InstructionView,
    },
    solana_program_error::{ProgramError, ProgramResult},
};

/// The instruction discriminator.
const DISCRIMINATOR: u8 = 17;

/// Maximum number of accounts expected by this instruction.
///
/// The required number of accounts will depend whether the instruction uses
/// the runtime Rent sysvar or the Rent sysvar account.
const MAX_ACCOUNTS_LEN: usize = 2;

/// Instruction data length:
///   - discriminator (1 byte)
const DATA_LEN: usize = 1;

/// Given a wrapped / native token account (a token account containing SOL)
/// updates its amount field based on the account's underlying `lamports`.
/// This is useful if a non-wrapped SOL account uses
/// `system_instruction::transfer` to move lamports to a wrapped token
/// account, and needs to have its token `amount` field updated.
///
/// Accounts expected by this instruction:
///
///   * Using runtime Rent sysvar
///   0. `[writable]` The native token account to sync with its underlying
///      lamports.
///
///   * Using Rent sysvar account
///   0. `[writable]` The native token account to sync with its underlying
///      lamports.
///   1. `[]` Rent sysvar.
pub struct SyncNative<'account, Program: TokenInterface> {
    /// Native Token Account
    pub native_token: &'account AccountView,

    pub rent_sysvar: Option<&'account AccountView>,

    /// Phantom data for the program.
    _program: PhantomData<Program>,
}

impl<'account, Program: TokenInterface> SyncNative<'account, Program> {
    /// The instruction discriminator.
    pub const DISCRIMINATOR: u8 = DISCRIMINATOR;

    /// Maximum number of accounts expected by this instruction.
    pub const MAX_ACCOUNTS_LEN: usize = MAX_ACCOUNTS_LEN;

    /// Instruction data length.
    pub const DATA_LEN: usize = DATA_LEN;

    #[inline(always)]
    pub fn new(
        native_token: &'account AccountView,
        rent_sysvar: Option<&'account AccountView>,
    ) -> Self {
        Self {
            native_token,
            rent_sysvar,
            _program: PhantomData,
        }
    }

    /// Invokes the instruction with `Program::ID`.
    #[inline(always)]
    pub fn invoke(&self) -> ProgramResult {
        self.invoke_with_unverified_program(&Program::ID)
    }

    /// Invokes the instruction after verifying the `program` address.
    #[inline(always)]
    pub fn invoke_with_program(&self, program: &Address) -> ProgramResult {
        Program::verify(program)?;
        self.invoke_with_unverified_program(program)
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
        let mut instruction_accounts = [UNINIT_INSTRUCTION_ACCOUNT; MAX_ACCOUNTS_LEN];
        let written_instruction_accounts =
            self.write_instruction_accounts(&mut instruction_accounts)?;

        let mut accounts = [UNINIT_CPI_ACCOUNT; MAX_ACCOUNTS_LEN];
        let written_accounts = self.write_accounts(&mut accounts)?;

        let mut instruction_data = [UNINIT_BYTE; DATA_LEN];
        let written_instruction_data = self.write_instruction_data(&mut instruction_data)?;

        unsafe {
            invoke_unchecked(
                &InstructionView {
                    program_id: program,
                    accounts: from_raw_parts(
                        instruction_accounts.as_ptr() as _,
                        written_instruction_accounts,
                    ),
                    data: from_raw_parts(instruction_data.as_ptr() as _, written_instruction_data),
                },
                from_raw_parts(accounts.as_ptr() as _, written_accounts),
            );
        }

        Ok(())
    }
}

impl<Program: TokenInterface> CpiWriter for SyncNative<'_, Program> {
    #[inline(always)]
    fn write_accounts<'cpi>(
        &self,
        accounts: &mut [MaybeUninit<CpiAccount<'cpi>>],
    ) -> Result<usize, ProgramError>
    where
        Self: 'cpi,
    {
        write_accounts(self.native_token, self.rent_sysvar, accounts)
    }

    #[inline(always)]
    fn write_instruction_accounts<'cpi>(
        &self,
        accounts: &mut [MaybeUninit<InstructionAccount<'cpi>>],
    ) -> Result<usize, ProgramError>
    where
        Self: 'cpi,
    {
        write_instruction_accounts(self.native_token, self.rent_sysvar, accounts)
    }

    #[inline(always)]
    fn write_instruction_data(&self, data: &mut [MaybeUninit<u8>]) -> Result<usize, ProgramError> {
        write_instruction_data(data)
    }
}

unsafe impl<Program: TokenInterface> super::batch::IntoBatch<Program> for SyncNative<'_, Program> {
    #[inline(always)]
    fn into_batch<'account, 'state>(
        self,
        batch: &mut super::batch::Batch<'account, 'state, Program>,
    ) -> ProgramResult
    where
        Self: 'account + 'state,
    {
        // SAFETY:
        // - `write_accounts`, `write_instruction_accounts` and `write_instruction_data`
        //   check that the slice they receive is large enough, and initialize exactly
        //   the number of elements they return.
        // - `write_accounts` and `write_instruction_accounts` both write the same
        //   number of accounts (1 or 2, depending on `rent_sysvar`), in the same order.
        // - At most `MAX_ACCOUNTS_LEN` accounts and `DATA_LEN` bytes of data are
        //   written.
        // - `write_accounts` checks that the writable `native_token` account is not
        //   borrowed.
        unsafe {
            batch.push(
                |accounts| write_accounts(self.native_token, self.rent_sysvar, accounts),
                |accounts| {
                    write_instruction_accounts(self.native_token, self.rent_sysvar, accounts)
                },
                write_instruction_data,
            )
        }
    }
}

#[inline(always)]
fn write_accounts<'account, 'out>(
    native_token: &'account AccountView,
    rent_sysvar: Option<&'account AccountView>,
    accounts: &mut [MaybeUninit<CpiAccount<'out>>],
) -> Result<usize, ProgramError>
where
    'account: 'out,
{
    let expected_accounts = if rent_sysvar.is_some() {
        MAX_ACCOUNTS_LEN
    } else {
        1
    };

    if accounts.len() < expected_accounts {
        return Err(invalid_argument_error());
    }

    if native_token.is_borrowed() {
        return Err(account_borrow_failed_error());
    }

    CpiAccount::init_from_account_view(native_token, &mut accounts[0]);

    if let Some(rent_sysvar) = rent_sysvar {
        CpiAccount::init_from_account_view(rent_sysvar, &mut accounts[1]);
    }

    Ok(expected_accounts)
}

#[inline(always)]
fn write_instruction_accounts<'account, 'out>(
    native_token: &'account AccountView,
    rent_sysvar: Option<&'account AccountView>,
    accounts: &mut [MaybeUninit<InstructionAccount<'out>>],
) -> Result<usize, ProgramError>
where
    'account: 'out,
{
    let expected_accounts = if rent_sysvar.is_some() {
        MAX_ACCOUNTS_LEN
    } else {
        1
    };

    if accounts.len() < expected_accounts {
        return Err(invalid_argument_error());
    }

    accounts[0].write(InstructionAccount::writable(native_token.address()));

    if let Some(rent_sysvar) = rent_sysvar {
        accounts[1].write(InstructionAccount::readonly(rent_sysvar.address()));
    }

    Ok(expected_accounts)
}

#[inline(always)]
fn write_instruction_data(data: &mut [MaybeUninit<u8>]) -> Result<usize, ProgramError> {
    if data.len() < DATA_LEN {
        return Err(invalid_argument_error());
    }

    data[0].write(DISCRIMINATOR);

    Ok(DATA_LEN)
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        core::mem::{size_of, size_of_val},
        solana_account_view::{RuntimeAccount, NOT_BORROWED},
    };

    fn account_view(backing: &mut [u64], address: [u8; 32]) -> AccountView {
        assert!(size_of::<RuntimeAccount>() <= size_of_val(backing));
        let raw = backing.as_mut_ptr() as *mut RuntimeAccount;

        unsafe {
            (*raw).borrow_state = NOT_BORROWED;
            (*raw).address = Address::new_from_array(address);
            AccountView::new_unchecked(raw)
        }
    }

    #[test]
    fn account_buffer_size() {
        let mut native_backing = [0u64; 16];
        let mut rent_backing = [0u64; 16];
        let native_token = account_view(&mut native_backing, [1; 32]);
        let rent_sysvar = account_view(&mut rent_backing, [2; 32]);

        for (rent_sysvar, len) in [(None, 1), (Some(&rent_sysvar), MAX_ACCOUNTS_LEN)] {
            let sync_native = SyncNative::<crate::TokenProgram>::new(&native_token, rent_sysvar);

            let mut instruction_accounts = [UNINIT_INSTRUCTION_ACCOUNT; MAX_ACCOUNTS_LEN];
            assert_eq!(
                sync_native.write_instruction_accounts(&mut instruction_accounts[..len]),
                Ok(len)
            );
            assert_eq!(
                sync_native.write_instruction_accounts(&mut instruction_accounts[..len - 1]),
                Err(ProgramError::InvalidArgument)
            );

            let mut accounts = [UNINIT_CPI_ACCOUNT; MAX_ACCOUNTS_LEN];
            assert_eq!(sync_native.write_accounts(&mut accounts[..len]), Ok(len));
            assert_eq!(
                sync_native.write_accounts(&mut accounts[..len - 1]),
                Err(ProgramError::InvalidArgument)
            );
        }
    }
}
