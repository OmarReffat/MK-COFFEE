use super::*;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum MonthlyRequest {
    Users,
    Eligible,
    Enable {
        user_id: String,
        enabled: bool,
        can_charge: bool,
    },
    Statement {
        user_id: Option<String>,
        month: String,
    },
    Settle {
        id: String,
        user_id: String,
        amount: i64,
        method: crate::pos::Method,
    },
}
pub(crate) fn owner(tx: &Transaction<'_>, actor: &str) -> Result<bool> {
    Ok(tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM user_roles ur JOIN roles r ON r.id=ur.role_id
        WHERE ur.user_id=?1 AND r.code='owner')",
        [actor],
        |r| r.get(0),
    )?)
}
pub(crate) fn can_checkout(tx: &Transaction<'_>, actor: &str) -> Result<bool> {
    Ok(owner(tx, actor)?
        || tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM monthly_cashier_grants WHERE user_id=?1)",
            [actor],
            |r| r.get::<_, bool>(0),
        )?)
}

fn statement(tx: &Transaction<'_>, user: &str, month: &str) -> Reply {
    let start = format!("{month}-01");
    if month.len() != 7
        || !tx.query_row("SELECT date(?1) IS ?1", [&start], |r| r.get::<_, bool>(0))?
    {
        return Ok(Err(AuthError::InvalidFilter));
    }
    let Some(name) = tx
        .query_row("SELECT display_name FROM users WHERE id=?1", [user], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
    else {
        return Ok(Err(AuthError::UnknownAccount));
    };
    let (opening,charges,payments):(i64,i64,i64)=tx.query_row("SELECT
        (SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE monthly_user_id=?1 AND status='paid' AND business_date<?2) -
        (SELECT COALESCE(SUM(amount_minor),0) FROM monthly_settlements WHERE user_id=?1 AND business_date<?2),
        (SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE monthly_user_id=?1 AND status='paid' AND business_date>=?2 AND business_date<date(?2,'+1 month')),
        (SELECT COALESCE(SUM(amount_minor),0) FROM monthly_settlements WHERE user_id=?1 AND business_date>=?2 AND business_date<date(?2,'+1 month'))",
        params![user,start],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let lines=read_rows(tx,"SELECT i.number,i.issued_at,i.status,l.name_snapshot,l.translated_snapshot,l.quantity_microunits/1000000,l.sale_measure,l.unit_price_minor,l.total_minor
        FROM invoices i JOIN invoice_items l ON l.invoice_id=i.id WHERE i.monthly_user_id=?1 AND business_date>=?2 AND business_date<date(?2,'+1 month')
        ORDER BY i.number,l.rowid",params![user,start],|r|Ok(json!({
        "number":r.get::<_,i64>(0)?,"date":r.get::<_,String>(1)?,"status":r.get::<_,String>(2)?,
        "name":r.get::<_,String>(3)?,"translated":r.get::<_,Option<String>>(4)?,"quantity":r.get::<_,i64>(5)?,
        "measure":r.get::<_,String>(6)?,"unitCost":r.get::<_,i64>(7)?,"cost":r.get::<_,i64>(8)?
    })))?;
    let settlements=read_rows(tx,"SELECT id,recorded_at,amount_minor,method FROM monthly_settlements WHERE user_id=?1 AND business_date>=?2 AND business_date<date(?2,'+1 month')
        ORDER BY recorded_at,id",params![user,start],|r|Ok(json!({"id":r.get::<_,String>(0)?,"date":r.get::<_,String>(1)?,
        "amount":r.get::<_,i64>(2)?,"method":r.get::<_,String>(3)?})))?;
    Ok(Ok(
        json!({"name":name,"month":month,"opening":opening,"consumption":charges,"payments":payments,
        "outstanding":opening+charges-payments,"lines":lines,"settlements":settlements}),
    ))
}

pub(super) fn execute(tx: &Transaction<'_>, actor: &str, request: MonthlyRequest) -> Reply {
    match request {
        MonthlyRequest::Statement { user_id, month } => {
            let user = user_id.as_deref().unwrap_or(actor);
            if user != actor && !owner(tx, actor)? {
                return Ok(Err(AuthError::Forbidden));
            }
            statement(tx, user, &month)
        }
        MonthlyRequest::Eligible => {
            if !can_checkout(tx, actor)? {
                return Ok(Err(AuthError::Forbidden));
            }
            Ok(Ok(json!(read_rows(
                tx,
                "SELECT u.id,u.display_name FROM monthly_accounts a JOIN users u ON a.user_id=u.id
                WHERE a.enabled=1 AND u.active=1 ORDER BY u.display_name",
                [],
                |r| Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?}))
            )?)))
        }
        request => {
            if !owner(tx, actor)? {
                return Ok(Err(AuthError::Forbidden));
            }
            match request {
                MonthlyRequest::Users=>Ok(Ok(json!(read_rows(tx,"SELECT u.id,u.display_name,COALESCE(a.enabled,0),g.user_id IS NOT NULL
                    FROM users u LEFT JOIN monthly_accounts a ON a.user_id=u.id LEFT JOIN monthly_cashier_grants g ON g.user_id=u.id
                    ORDER BY u.display_name",[],|r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,
                    "enabled":r.get::<_,bool>(2)?,"canCharge":r.get::<_,bool>(3)?})))?))),
                MonthlyRequest::Enable{user_id,enabled,can_charge}=>{
                    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM users WHERE id=?1)",[&user_id],|r|r.get::<_,bool>(0))? {
                        return Ok(Err(AuthError::UnknownAccount));
                    }
                    tx.execute("INSERT INTO monthly_accounts(user_id,enabled) VALUES(?1,?2) ON CONFLICT(user_id) DO UPDATE SET enabled=excluded.enabled",params![user_id,enabled])?;
                    if can_charge {
                        tx.execute("INSERT OR IGNORE INTO monthly_cashier_grants VALUES(?1)",[&user_id])?;
                    } else {
                        tx.execute("DELETE FROM monthly_cashier_grants WHERE user_id=?1",[&user_id])?;
                    }
                    audit_entity(tx,actor,"monthly.settings",&user_id)?;
                    Ok(Ok(json!(user_id)))
                }
                MonthlyRequest::Settle{id,user_id,amount,method}=>{
                    if Uuid::parse_str(&id).is_err() || !(1..=MAX_AMOUNT).contains(&amount) {return Ok(Err(AuthError::InvalidPayment));}
                    let prior:Option<(String,i64,String)>=tx.query_row("SELECT user_id,amount_minor,method FROM monthly_settlements WHERE id=?1",[&id],
                        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
                    if let Some(prior)=prior {
                        return Ok(if prior==(user_id,amount,method.code().to_owned()) {Ok(json!(id))} else {Err(AuthError::InvalidPayment)});
                    }
                    let owing:i64=tx.query_row("SELECT
                        (SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE monthly_user_id=?1 AND status='paid') -
                        (SELECT COALESCE(SUM(amount_minor),0) FROM monthly_settlements WHERE user_id=?1)",[&user_id],|r|r.get(0))?;
                    if amount>owing {return Ok(Err(AuthError::InvalidPayment));}
                    tx.execute("INSERT INTO monthly_settlements(id,user_id,amount_minor,method,actor_id) VALUES(?1,?2,?3,?4,?5)",
                        params![id,user_id,amount,method.code(),actor])?;
                    audit_entity(tx,actor,"monthly.settled",&id)?;
                    Ok(Ok(json!(id)))
                }
                _=>unreachable!(),
            }
        }
    }
}
