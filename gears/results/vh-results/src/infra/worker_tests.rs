use std::time::Duration;

use tokio::time::timeout;
use uuid::Uuid;

use super::Switch;

const SOON: Duration = Duration::from_secs(5);

#[tokio::test]
async fn the_file_switches_the_engine_off_and_on() {
    let file = std::env::temp_dir().join(format!("vh-results-{}", Uuid::new_v4()));
    let switch = Switch(Some(file.clone()));
    timeout(SOON, switch.turned(false)).await.unwrap();

    tokio::fs::write(&file, "").await.unwrap();
    timeout(SOON, switch.turned(true)).await.unwrap();

    tokio::fs::remove_file(&file).await.unwrap();
    timeout(SOON, switch.turned(false)).await.unwrap();
}

#[tokio::test]
async fn without_a_file_the_engine_is_always_on() {
    let switch = Switch(None);
    timeout(SOON, switch.turned(false)).await.unwrap();
    let off = timeout(Duration::from_millis(600), switch.turned(true)).await;
    assert!(off.is_err());
}
