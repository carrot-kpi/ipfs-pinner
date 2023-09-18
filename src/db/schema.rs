// @generated automatically by Diesel CLI.

diesel::table! {
    checkpoints (chain_id) {
        chain_id -> Int4,
        block_number -> Int8,
    }
}
