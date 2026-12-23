#![no_std]

#[cfg(feature = "alloc")]
extern crate alloc;
use {
    crate::state::{Account, Mint, Multisig},
    solana_account_view::AccountView,
    solana_address::Address,
    solana_program_error::{ProgramError, ProgramResult},
};

pub mod instructions;
pub mod state;

solana_address::declare_id!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");

/// The address of the SPL Token-2022 program.
const TOKEN_2022: Address = Address::from_str_const("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");

/// The account type for a mint account.
const ACCOUNT_TYPE_MINT: u8 = 1;

/// The account type for a token account.
const ACCOUNT_TYPE_ACCOUNT: u8 = 2;

/// A trait for token programs that can be used in a CPI with a statically known
/// program address.
pub trait TokenInterface {
    const ID: Address;

    /// Returns `true` if the program is a valid owner of the given account.
    ///
    /// This method is used to validate the owner of an account before
    /// attempting to deserialize it into a `Mint`, `Account`, or `Multisig`
    /// structure.
    ///
    /// Note that `TokenInterface` implementations may accept multiple programs.
    #[inline(always)]
    fn is_valid_owner(account: &AccountView) -> bool {
        account.owned_by(&Self::ID)
    }

    /// Validates the data of a token account.
    ///
    /// This method is usually called after `is_valid_owner` to ensure the
    /// account is owned by this program.
    #[inline(always)]
    fn validate_account_data(account_data: &[u8]) -> Result<(), ProgramError> {
        let len = account_data.len();

        if len == Account::LEN
            || (account_data.get(Account::LEN) == Some(&ACCOUNT_TYPE_ACCOUNT)
                && len != Multisig::LEN)
        {
            Ok(())
        } else {
            Err(ProgramError::InvalidAccountData)
        }
    }

    /// Validates the data of a mint account.
    ///
    /// This method is usually called after `is_valid_owner` to ensure the
    /// account is owned by this program.
    #[inline(always)]
    fn validate_mint_data(account_data: &[u8]) -> Result<(), ProgramError> {
        let len = account_data.len();

        if len == Mint::LEN
            || (account_data.get(Account::LEN) == Some(&ACCOUNT_TYPE_MINT) && len != Multisig::LEN)
        {
            Ok(())
        } else {
            Err(ProgramError::InvalidAccountData)
        }
    }

    /// Returns `Ok(())` when `address` is accepted for cross-program
    /// invocations.
    ///
    /// Instructions may accept addresses other than `Self::ID` when a
    /// compatible program can process the same instruction layout.
    #[inline(always)]
    fn verify(address: &Address) -> ProgramResult {
        if address != &Self::ID {
            return Err(incorrect_program_id());
        }

        Ok(())
    }
}

/// Struct to represent the SPL Token program.
///
/// This struct implements the `TokenProgram` trait, which statically provides
/// the SPL Token address for instruction building.
pub struct TokenProgram;

impl TokenInterface for TokenProgram {
    #[cfg(not(target_arch = "bpf"))]
    const ID: Address = crate::ID;
    #[cfg(target_arch = "bpf")]
    const ID: Address = Address::new_from_array(crate::ID.to_bytes());

    /// Returns `Ok(())` when `address` is accepted for cross-program
    /// invocations.
    ///
    /// This implementation accepts both SPL Token and the SPL Token-2022
    /// programs.
    #[inline(always)]
    fn verify(address: &Address) -> ProgramResult {
        if address != &Self::ID && address != &TOKEN_2022 {
            return Err(incorrect_program_id());
        }

        Ok(())
    }

    /// Returns `true` if the program is a valid owner of the given account.
    ///
    /// This implementation accepts both SPL Token and the SPL Token-2022
    /// programs.
    #[inline(always)]
    fn is_valid_owner(account: &AccountView) -> bool {
        account.owned_by(&Self::ID) || account.owned_by(&TOKEN_2022)
    }
}

/// Cold helper for constructing `ProgramError::IncorrectProgramId` outside the
/// hot path.
#[doc(hidden)]
#[cold]
fn incorrect_program_id() -> ProgramError {
    ProgramError::IncorrectProgramId
}
