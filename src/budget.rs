use crate::{Error, FixtureCaller, Ledger};
use rusqlite::{Connection, OptionalExtension, params};

#[derive(Debug, Clone)]
pub struct ExecutionBudget {
    pub id: String,
    /// Maximum total spend and reservations in this budget period.
    pub limit: i64,
    pub accountant: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostReport {
    pub id: String,
    pub execution_id: String,
    pub units: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostReceipt {
    pub report: CostReport,
    pub recorded_at: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CostAttempt {
    Settled(CostReceipt),
    Replay(CostReceipt),
    Disputed,
}

impl Ledger {
    pub fn create_execution_budget(
        &self,
        owner: &FixtureCaller,
        budget: &ExecutionBudget,
    ) -> Result<(), Error> {
        self.connection.execute(
            "INSERT INTO execution_budgets (id, owner, accountant, unit_limit)
             VALUES (?1, ?2, ?3, ?4)",
            params![budget.id, owner.0, budget.accountant, budget.limit],
        )?;
        Ok(())
    }

    /// Records an authenticated cost report. An accepted receipt is immutable.
    pub fn settle_execution_cost(
        &mut self,
        accountant: &FixtureCaller,
        report: &CostReport,
        now: i64,
    ) -> Result<CostAttempt, Error> {
        if report.id.is_empty() || report.units < 0 {
            return Err(Error::InvalidCostReport);
        }
        let tx = self.write_transaction()?;
        let (max_units, started_at): (i64, Option<i64>) = tx
            .query_row(
                "SELECT p.max_units, e.started_at
                 FROM execution_outbox e JOIN execution_plans p ON p.approval_id = e.approval_id
                 JOIN execution_budgets b ON b.id = p.budget_id
                 WHERE e.id = ?1 AND b.accountant = ?2",
                params![report.execution_id, accountant.0],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(Error::AccountantDenied)?;
        if started_at.is_none_or(|started_at| now < started_at) {
            return Err(Error::InvalidTransition);
        }

        let accepted = cost_receipt(&tx, &report.execution_id)?;
        if let Some(receipt) = &accepted
            && receipt.report == *report
        {
            return Ok(CostAttempt::Replay(receipt.clone()));
        }

        let conflict: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM cost_receipts WHERE receipt_id = ?1)
                 OR EXISTS (
                     SELECT 1 FROM cost_disputes WHERE receipt_id = ?1 OR execution_id = ?2
                 )",
            params![report.id, report.execution_id],
            |row| row.get(0),
        )?;
        if accepted.is_some() || report.units > max_units || conflict {
            tx.execute(
                "INSERT INTO cost_disputes (execution_id, receipt_id, units, recorded_at)
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
                params![report.execution_id, report.id, report.units, now],
            )?;
            tx.commit()?;
            return Ok(CostAttempt::Disputed);
        }

        tx.execute(
            "INSERT INTO cost_receipts (execution_id, receipt_id, units, recorded_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![report.execution_id, report.id, report.units, now],
        )?;
        tx.commit()?;
        Ok(CostAttempt::Settled(CostReceipt {
            report: report.clone(),
            recorded_at: now,
        }))
    }
}

pub(crate) fn check_budget_disputes(connection: &Connection, budget_id: &str) -> Result<(), Error> {
    let disputed: bool = connection.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM cost_disputes d
            JOIN execution_outbox e ON e.id = d.execution_id
            JOIN execution_plans p ON p.approval_id = e.approval_id
            WHERE p.budget_id = ?1
         )",
        [budget_id],
        |row| row.get(0),
    )?;
    if disputed {
        return Err(Error::BudgetDisputed);
    }
    Ok(())
}

pub(crate) fn check_budget_capacity(
    connection: &Connection,
    budget_id: &str,
    requested: i64,
) -> Result<(), Error> {
    let available = remaining_units(connection, budget_id)?;
    if requested > available {
        return Err(Error::BudgetExceeded);
    }
    Ok(())
}

pub(crate) fn remaining_units(connection: &Connection, budget_id: &str) -> Result<i64, Error> {
    check_budget_disputes(connection, budget_id)?;
    let (limit, committed): (i64, i64) = connection.query_row(
        "SELECT b.unit_limit, COALESCE((
            SELECT SUM(COALESCE(c.units, p.max_units))
            FROM execution_plans p JOIN execution_outbox e ON e.approval_id = p.approval_id
            LEFT JOIN cost_receipts c ON c.execution_id = e.id
            WHERE p.budget_id = b.id AND e.cancelled_at IS NULL
         ), 0)
         FROM execution_budgets b WHERE b.id = ?1",
        [budget_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(limit - committed)
}

pub(crate) fn cost_receipt(
    connection: &Connection,
    execution_id: &str,
) -> rusqlite::Result<Option<CostReceipt>> {
    connection
        .query_row(
            "SELECT receipt_id, units, recorded_at FROM cost_receipts WHERE execution_id = ?1",
            [execution_id],
            |row| {
                Ok(CostReceipt {
                    report: CostReport {
                        id: row.get(0)?,
                        execution_id: execution_id.into(),
                        units: row.get(1)?,
                    },
                    recorded_at: row.get(2)?,
                })
            },
        )
        .optional()
}
