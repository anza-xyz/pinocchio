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
    const ID: Address = crate::ID;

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

#[cfg(test)]
mod tests {
    extern crate alloc;
    use {
        super::{
            state::Account, state::Mint, state::Multisig, TokenInterface, TokenProgram,
            ACCOUNT_TYPE_ACCOUNT, ACCOUNT_TYPE_MINT,
        },
        alloc::{vec, vec::Vec},
        solana_program_error::ProgramError,
    };

    /// Account data of the given length, with the byte at `at` set to `value`.
    fn data(len: usize, at: usize, value: u8) -> Vec<u8> {
        let mut bytes = vec![0u8; len];
        bytes[at] = value;
        bytes
    }

    /// One TLV entry: `type` as a u16, `len` as a u16, then `len` zero bytes.
    fn tlv(kind: u16, len: u16) -> Vec<u8> {
        let mut bytes = vec![0u8; 4 + usize::from(len)];
        bytes[..2].copy_from_slice(&kind.to_le_bytes());
        bytes[2..4].copy_from_slice(&len.to_le_bytes());
        bytes
    }

    #[test]
    fn plain_account_is_valid() {
        assert!(TokenProgram::validate_account_data(&vec![0; Account::LEN]).is_ok());
    }

    #[test]
    fn plain_mint_is_valid() {
        assert!(TokenProgram::validate_mint_data(&vec![0; Mint::LEN]).is_ok());
    }

    #[test]
    fn extended_account_is_valid() {
        // Base, then the account type byte, then a TLV entry.
        let mut bytes = data(Account::LEN + 1, Account::LEN, ACCOUNT_TYPE_ACCOUNT);
        bytes.append(&mut tlv(1, 4));
        assert!(TokenProgram::validate_account_data(&bytes).is_ok());
    }

    #[test]
    fn extended_mint_is_valid() {
        // A mint base padded to the account boundary, the mint type byte, then
        // a TLV entry.
        let mut bytes = data(Account::LEN + 1, Account::LEN, ACCOUNT_TYPE_MINT);
        bytes.append(&mut tlv(2, 8));
        assert!(TokenProgram::validate_mint_data(&bytes).is_ok());
    }

    #[test]
    fn account_with_mint_type_is_invalid() {
        let mut bytes = data(Account::LEN + 1, Account::LEN, ACCOUNT_TYPE_MINT);
        bytes.append(&mut tlv(1, 4));
        assert!(matches!(
            TokenProgram::validate_account_data(&bytes),
            Err(ProgramError::InvalidAccountData)
        ));
    }

    #[test]
    fn mint_with_account_type_is_invalid() {
        let mut bytes = data(Account::LEN + 1, Account::LEN, ACCOUNT_TYPE_ACCOUNT);
        bytes.append(&mut tlv(1, 4));
        assert!(matches!(
            TokenProgram::validate_mint_data(&bytes),
            Err(ProgramError::InvalidAccountData)
        ));
    }

    #[test]
    fn multisig_length_is_invalid_for_account_and_mint() {
        // The type byte alone would pass, but a multisig must never be read as
        // an account or a mint.
        let bytes = data(Multisig::LEN, Account::LEN, ACCOUNT_TYPE_ACCOUNT);
        assert!(matches!(
            TokenProgram::validate_account_data(&bytes),
            Err(ProgramError::InvalidAccountData)
        ));
        let bytes = data(Multisig::LEN, Account::LEN, ACCOUNT_TYPE_MINT);
        assert!(matches!(
            TokenProgram::validate_mint_data(&bytes),
            Err(ProgramError::InvalidAccountData)
        ));
    }

    #[test]
    fn short_data_is_invalid() {
        assert!(matches!(
            TokenProgram::validate_account_data(&vec![0; Account::LEN - 1]),
            Err(ProgramError::InvalidAccountData)
        ));
        assert!(matches!(
            TokenProgram::validate_mint_data(&vec![0; Mint::LEN - 1]),
            Err(ProgramError::InvalidAccountData)
        ));
    }

    #[test]
    fn junk_data_is_invalid() {
        assert!(matches!(
            TokenProgram::validate_account_data(&vec![7; Account::LEN + 4]),
            Err(ProgramError::InvalidAccountData)
        ));
        assert!(matches!(
            TokenProgram::validate_mint_data(&vec![7; Account::LEN + 4]),
            Err(ProgramError::InvalidAccountData)
        ));
    }

    /// Known limitation: an extended account or mint whose total length is
    /// exactly `Multisig::LEN` is refused, because the length check above
    /// cannot tell it from multisig data. Documented here so a change to this
    /// behavior has to update this test.
    #[test]
    fn extended_state_at_multisig_length_is_refused() {
        assert_eq!(Account::LEN + 1 + tlv(1, 185).len(), Multisig::LEN);
        let mut bytes = data(Account::LEN + 1, Account::LEN, ACCOUNT_TYPE_ACCOUNT);
        bytes.append(&mut tlv(1, 185));
        assert!(matches!(
            TokenProgram::validate_account_data(&bytes),
            Err(ProgramError::InvalidAccountData)
        ));
        let mut bytes = data(Account::LEN + 1, Account::LEN, ACCOUNT_TYPE_MINT);
        bytes.append(&mut tlv(1, 185));
        assert!(matches!(
            TokenProgram::validate_mint_data(&bytes),
            Err(ProgramError::InvalidAccountData)
        ));
    }

    /// Known limitation: only the type byte is checked, not the TLV entries
    /// that follow it. A state with a type byte and a truncated or absent TLV
    /// is still accepted here; `StateWithExtensions` rejects it later, when it
    /// walks the entries.
    #[test]
    fn type_byte_without_tlv_is_accepted() {
        assert!(TokenProgram::validate_account_data(&data(
            Account::LEN + 1,
            Account::LEN,
            ACCOUNT_TYPE_ACCOUNT
        ))
        .is_ok());
        assert!(TokenProgram::validate_mint_data(&data(
            Account::LEN + 1,
            Account::LEN,
            ACCOUNT_TYPE_MINT
        ))
        .is_ok());
    }
}
