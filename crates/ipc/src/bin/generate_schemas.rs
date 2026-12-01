//! Generate JSON schemas and TypeScript declarations from the IPC contract.
//! Run from workspace root: cargo run -p localscribe-ipc --bin generate-schemas

fn main() -> anyhow::Result<()> {
    localscribe_ipc::generate_schemas("./schemas")?;
    localscribe_ipc::generate_typescript("./schemas", "./types")?;
    Ok(())
}
