//! Business rules. Services use repositories, never DynamoDB directly.
pub mod answers;
pub mod auth;
pub mod bill_render;
pub mod bills;
pub mod calc;
pub mod catalogue;
pub mod learning;
pub mod ledger;
pub mod payments;
pub mod profile;
pub mod rates;
pub mod reminders;
pub mod reports;
pub mod stock;
pub mod udhaar;

use crate::repositories::Repos;

/// All services, wired once. Cheap to clone (everything inside is a handle).
#[derive(Clone)]
pub struct Services {
    pub bills: bills::BillsService,
    pub stock: stock::StockService,
    pub udhaar: udhaar::UdhaarService,
    pub reports: reports::ReportsService,
    pub ledger: ledger::LedgerService,
    pub reminders: reminders::RemindersService,
    pub payments: payments::PaymentsService,
    pub answers: answers::AnswersService,
    pub rates: rates::RatesService,
    pub learning: learning::LearningService,
    pub catalogue: catalogue::CatalogueService,
    pub profile: profile::ProfileService,
}

impl Services {
    pub fn new(repos: Repos, shop_name: impl Into<String>) -> Self {
        let stock = stock::StockService::new(repos.clone());
        let udhaar = udhaar::UdhaarService::new(repos.clone());
        let reports = reports::ReportsService::new(repos.clone(), udhaar.clone());
        let shop_name = shop_name.into();
        Self {
            bills: bills::BillsService::new(repos.clone(), shop_name.clone()),
            ledger: ledger::LedgerService::new(repos.clone(), stock.clone(), udhaar.clone()),
            reminders: reminders::RemindersService::new(repos.clone(), udhaar.clone(), shop_name),
            rates: rates::RatesService::new(repos.clone()),
            learning: learning::LearningService::new(repos.clone()),
            catalogue: catalogue::CatalogueService::new(repos.clone()),
            profile: profile::ProfileService::new(repos.clone()),
            payments: payments::PaymentsService::new(repos),
            answers: answers::AnswersService::new(reports.clone(), udhaar.clone(), stock.clone()),
            stock,
            udhaar,
            reports,
        }
    }
}
