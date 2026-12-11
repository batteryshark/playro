//! bw (d57n): the bank (rAthena's banking, `feature.banking`; the vault is the account variable `#BANKVAULT`, so
//! every character of the account shares it). The Rockridge Bank Clerk's `openbank` sends ZC_UI_OPEN type 0; the
//! client asks to open (CZ_REQ_OPEN_BANKING 0x09b6), the server sets its banking state and answers 0x09b7, the client
//! asks the balance (0x09ab -> ZC_BANKING_CHECK 0x09a6); deposits (0x09a7 -> 0x09a8) and withdrawals (0x09a9 ->
//! 0x09aa) answer with a reason, the vault and the zeny on hand; the close (0x09b8 -> 0x09b9) clears the state.
//!
//! rAthena's rules (pc_bank_deposit / pc_bank_withdraw): the vault holds at most [`MAX_BANK_ZENY`]; a character
//! carries at most [`MAX_ZENY`]; at least 1 zeny a request.

/// rAthena's MAX_BANK_ZENY (SINT32_MAX)
pub const MAX_BANK_ZENY: i64 = i32::MAX as i64;
/// rAthena's MAX_ZENY (the character's purse)
pub const MAX_ZENY: i64 = i32::MAX as i64;

/// What the network tells the client
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BankNews {
    /// ZC_ACK_OPEN_BANKING 0x09b7: the server's banking state is on
    Opened,
    /// ZC_ACK_CLOSE_BANKING 0x09b9
    Closed,
    /// ZC_BANKING_CHECK 0x09a6: the vault
    Balance { money: i64 },
    /// ZC_ACK_BANKING_DEPOSIT 0x09a8: rAthena's e_BANKING_DEPOSIT_ACK, the vault, the zeny on hand
    Deposited { reason: u16, money: i64, zeny: i32 },
    /// ZC_ACK_BANKING_WITHDRAW 0x09aa: rAthena's e_BANKING_WITHDRAW_ACK, the vault, the zeny on hand
    Withdrawn { reason: u16, money: i64, zeny: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Deposit,
    Withdraw,
}

impl Move {
    pub fn verb(self) -> &'static str {
        match self {
            Self::Deposit => "Deposit",
            Self::Withdraw => "Withdraw",
        }
    }

    /// The most this move takes: a deposit what is on hand and fits the vault, a withdrawal what is in the vault and
    /// fits the purse
    pub fn most(self, balance: i64, zeny: i64) -> i64 {
        let (from, room) = match self {
            Self::Deposit => (zeny, MAX_BANK_ZENY - balance),
            Self::Withdraw => (balance, MAX_ZENY - zeny),
        };
        from.min(room).clamp(0, i64::from(i32::MAX))
    }
}

/// An answer's words: None for success, else why (rAthena's BDA_* / BWA_*)
pub fn refusal(mv: Move, reason: u16) -> Option<&'static str> {
    match (mv, reason) {
        (_, 0) => None,
        (Move::Deposit, 2) => Some("Not enough zeny on hand"),
        (Move::Deposit, 3) => Some("The bank can't hold that much"),
        (Move::Withdraw, 1) => Some("Not that much in the bank"),
        (Move::Withdraw, 2) => Some("You can't carry that much"),
        _ => Some("The bank refused"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_fits_the_vault_and_the_purse() {
        assert_eq!(Move::Deposit.most(0, 12_345), 12_345);
        assert_eq!(Move::Withdraw.most(500, 12_345), 500);
        assert_eq!(Move::Deposit.most(MAX_BANK_ZENY - 10, 1000), 10);
        assert_eq!(Move::Withdraw.most(1_000_000, MAX_ZENY - 7), 7);
        assert_eq!(Move::Deposit.most(0, 0), 0);
        assert_eq!(Move::Withdraw.most(-5, 0), 0);
    }

    #[test]
    fn answers_are_worded() {
        assert_eq!(refusal(Move::Deposit, 0), None);
        assert_eq!(refusal(Move::Deposit, 2), Some("Not enough zeny on hand"));
        assert_eq!(refusal(Move::Withdraw, 1), Some("Not that much in the bank"));
        assert_eq!(refusal(Move::Deposit, 1), Some("The bank refused"));
    }
}
