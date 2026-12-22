//! The seam: synchronous SQLite, lent by a host. The crate never opens a
//! database.

use std::fmt;
use std::sync::Arc;

use serde::de::DeserializeOwned;

/// One bound parameter.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
}

impl Param {
    /// Bound as sqlite-wasm binds a JavaScript `number`, integral as `INTEGER`, so
    /// the stored bytes are the same whichever host wrote the row.
    pub fn number(x: f64) -> Param {
        if x.is_finite() && x.fract() == 0.0 && x.abs() < 9.0e18 {
            Param::Integer(x as i64)
        } else {
            Param::Real(x)
        }
    }

    pub fn text(s: impl Into<String>) -> Param {
        Param::Text(s.into())
    }

    pub fn opt_text(s: Option<&str>) -> Param {
        s.map_or(Param::Null, Param::text)
    }

    pub fn opt_number(x: Option<f64>) -> Param {
        x.map_or(Param::Null, Param::number)
    }

    pub fn flag(b: bool) -> Param {
        Param::Integer(i64::from(b))
    }

    /// A value stored as JSON text.
    pub fn json(value: &(impl serde::Serialize + ?Sized)) -> Result<Param> {
        Ok(Param::Text(serde_json::to_string(value)?))
    }

    pub fn opt_json(value: Option<&(impl serde::Serialize + ?Sized)>) -> Result<Param> {
        value.map_or(Ok(Param::Null), Param::json)
    }
}

/// One cell, as SQLite typed it.
#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
}

/// One result row. A statement's rows share one list of names, in an `Arc` so a
/// `Row` stays `Send`.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    names: Arc<[String]>,
    values: Vec<SqlValue>,
}

impl Row {
    pub fn new(columns: Vec<(String, SqlValue)>) -> Row {
        let (names, values): (Vec<String>, Vec<SqlValue>) = columns.into_iter().unzip();
        Row {
            names: names.into(),
            values,
        }
    }

    pub fn with_names(names: Arc<[String]>, values: Vec<SqlValue>) -> Row {
        Row { names, values }
    }

    pub fn get(&self, name: &str) -> Result<&SqlValue> {
        let index = self.names.iter().position(|column| column == name);
        index
            .and_then(|index| self.values.get(index))
            .ok_or_else(|| Error(format!("no column `{name}` in row")))
    }

    /// Every column with its value, in `SELECT` order.
    pub fn columns(&self) -> impl Iterator<Item = (&str, &SqlValue)> {
        self.names.iter().map(String::as_str).zip(&self.values)
    }

    pub fn f64(&self, name: &str) -> Result<f64> {
        self.opt_f64(name)?
            .ok_or_else(|| Error(format!("column `{name}` is NULL")))
    }

    pub fn opt_f64(&self, name: &str) -> Result<Option<f64>> {
        match self.get(name)? {
            SqlValue::Null => Ok(None),
            SqlValue::Integer(i) => Ok(Some(*i as f64)),
            SqlValue::Real(f) => Ok(Some(*f)),
            SqlValue::Text(_) => Err(Error(format!("column `{name}` is TEXT, not a number"))),
        }
    }

    pub fn text(&self, name: &str) -> Result<&str> {
        self.opt_text(name)?
            .ok_or_else(|| Error(format!("column `{name}` is NULL")))
    }

    pub fn opt_text(&self, name: &str) -> Result<Option<&str>> {
        match self.get(name)? {
            SqlValue::Null => Ok(None),
            SqlValue::Text(s) => Ok(Some(s.as_str())),
            other => Err(Error(format!("column `{name}` is {other:?}, not TEXT"))),
        }
    }

    /// A column stored by name, read with the enum's `from_name`.
    pub fn named<T>(&self, name: &str, from_name: fn(&str) -> Option<T>) -> Result<T> {
        self.opt_named(name, from_name)?
            .ok_or_else(|| Error(format!("column `{name}` is NULL")))
    }

    pub fn opt_named<T>(&self, name: &str, from_name: fn(&str) -> Option<T>) -> Result<Option<T>> {
        let Some(text) = self.opt_text(name)? else {
            return Ok(None);
        };
        from_name(text)
            .map(Some)
            .ok_or_else(|| Error(format!("column `{name}` holds an unknown `{text}`")))
    }

    /// A column of JSON text, parsed.
    pub fn json<T: DeserializeOwned>(&self, name: &str) -> Result<T> {
        Ok(serde_json::from_str(self.text(name)?)?)
    }

    pub fn opt_json<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>> {
        Ok(self.opt_text(name)?.map(serde_json::from_str).transpose()?)
    }
}

/// Anything that stops a method, as its message.
#[derive(Debug, Clone, PartialEq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// One column of text, off every row.
pub fn texts<C: FromIterator<String>>(rows: &[Row], column: &str) -> Result<C> {
    rows.iter()
        .map(|row| Ok(row.text(column)?.to_owned()))
        .collect()
}

/// `?, ?, ...` for an `IN` list.
pub fn placeholders(count: usize) -> String {
    vec!["?"; count].join(", ")
}

pub trait Sql {
    /// Runs one statement or, with no parameters, a whole script such as the DDL.
    fn exec(&self, sql: &str, params: &[Param]) -> Result<()>;

    fn query(&self, sql: &str, params: &[Param]) -> Result<Vec<Row>>;
}

impl dyn Sql + '_ {
    /// The first row, if any.
    pub fn row(&self, sql: &str, params: &[Param]) -> Result<Option<Row>> {
        Ok(self.query(sql, params)?.into_iter().next())
    }

    pub fn exists(&self, sql: &str, params: &[Param]) -> Result<bool> {
        Ok(!self.query(sql, params)?.is_empty())
    }

    /// Runs `body` in one transaction; an error rolls the whole thing back.
    pub fn transaction<T>(&self, body: impl FnOnce() -> Result<T>) -> Result<T> {
        self.exec("BEGIN", &[])?;
        let outcome = body();
        let end = if outcome.is_ok() {
            "COMMIT"
        } else {
            "ROLLBACK"
        };
        self.exec(end, &[])?;
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sapling_domain::types::Verdict;

    #[test]
    fn integral_numbers_bind_as_integers() {
        assert_eq!(
            Param::number(1710061260000.0),
            Param::Integer(1710061260000)
        );
        assert_eq!(Param::number(0.0), Param::Integer(0));
        assert_eq!(Param::number(-3.0), Param::Integer(-3));
        assert_eq!(Param::number(2.5), Param::Real(2.5));
    }

    #[test]
    fn rows_sharing_a_header_read_like_rows_that_own_one() {
        let names: Arc<[String]> = vec!["id".to_owned(), "at".to_owned()].into();
        let shared = Row::with_names(
            Arc::clone(&names),
            vec![SqlValue::Text("a".into()), SqlValue::Integer(7)],
        );
        let owned = Row::new(vec![
            ("id".to_owned(), SqlValue::Text("a".into())),
            ("at".to_owned(), SqlValue::Integer(7)),
        ]);
        assert_eq!(shared, owned);
        assert_eq!(shared.text("id").unwrap(), "a");
        assert_eq!(shared.f64("at").unwrap(), 7.0);
        assert!(shared.get("device").is_err());
    }

    #[test]
    fn a_name_column_takes_a_stored_name_and_refuses_anything_else() {
        let verdict = |text: &str| {
            Row::new(vec![("verdict".to_owned(), SqlValue::Text(text.into()))])
                .named("verdict", Verdict::from_name)
        };
        assert_eq!(verdict("almost").unwrap(), Verdict::Almost);
        assert!(verdict("Almost").is_err());
        assert!(verdict("").is_err());
    }
}
