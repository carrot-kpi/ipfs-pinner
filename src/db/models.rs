use diesel::prelude::*;

use super::schema::checkpoints;

#[derive(Queryable, Selectable, Insertable, Debug, PartialEq)]
#[diesel(table_name = checkpoints)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Checkpoint {
    pub chain_id: i32,
    pub block_number: i64,
}

impl Checkpoint {
    pub fn update(
        connection: &mut PgConnection,
        chain_id: u64,
        block_number: i64,
    ) -> anyhow::Result<()> {
        let chain_id: i32 = i32::try_from(chain_id).unwrap(); // this should never panic

        let snapshot = Checkpoint {
            chain_id,
            block_number,
        };

        diesel::insert_into(checkpoints::dsl::checkpoints)
            .values(&snapshot)
            .on_conflict(checkpoints::dsl::chain_id)
            .do_update()
            .set(checkpoints::dsl::block_number.eq(block_number))
            .execute(connection)?;

        Ok(())
    }

    pub fn get_for_chain_id(
        connection: &mut PgConnection,
        chain_id: u64,
    ) -> anyhow::Result<Option<Checkpoint>> {
        let chain_id = i32::try_from(chain_id).unwrap(); // this should never panic
        match checkpoints::dsl::checkpoints
            .find(chain_id)
            .first(connection)
        {
            Ok(checkpoint) => Ok(Some(checkpoint)),
            Err(error) => {
                if error == diesel::NotFound {
                    Ok(None)
                } else {
                    Err(anyhow::anyhow!(error))
                }
            }
        }
    }
}
