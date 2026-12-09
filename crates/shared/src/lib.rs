#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StockStatus {
    Out,
    Expired,
    Low,
    Expiring,
    Overstock,
    Ok,
}

/// Quantities use thousandths of the item's base unit.
pub fn stock_status(
    available: i64,
    reorder_level: i64,
    par_level: i64,
    days_to_expiry: Option<i32>,
    expiry_window: i32,
) -> StockStatus {
    if available <= 0 {
        StockStatus::Out
    } else if days_to_expiry.is_some_and(|days| days < 0) {
        StockStatus::Expired
    } else if available <= reorder_level {
        StockStatus::Low
    } else if days_to_expiry.is_some_and(|days| days <= expiry_window) {
        StockStatus::Expiring
    } else if i128::from(available) > 2 * i128::from(par_level) {
        StockStatus::Overstock
    } else {
        StockStatus::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prioritizes_empty_stock_and_expired_batches() {
        assert_eq!(stock_status(0, 10, 20, Some(-1), 7), StockStatus::Out);
        assert_eq!(stock_status(10, 10, 20, Some(-1), 7), StockStatus::Expired);
        assert_eq!(stock_status(10, 10, 20, Some(7), 7), StockStatus::Low);
        assert_eq!(stock_status(11, 10, 20, Some(7), 7), StockStatus::Expiring);
        assert_eq!(stock_status(40, 10, 20, None, 7), StockStatus::Ok);
        assert_eq!(stock_status(41, 10, 20, None, 7), StockStatus::Overstock);
    }
}
