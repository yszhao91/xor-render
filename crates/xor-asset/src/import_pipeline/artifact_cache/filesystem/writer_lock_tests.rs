//! 写锁是实际OS句柄合同；未知旧PID仍保守拒绝，不改作者缓存目录。
use super::{WriterLock, WRITER_LOCK_MARKER};
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};

#[test]
fn os_writer_lock_first_open_race_has_one_writer() {
    let root = tempfile::tempdir().unwrap();
    let start = std::sync::Arc::new(std::sync::Barrier::new(2));
    let workers = (0..2)
        .map(|_| {
            let path = root.path().to_owned();
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                WriterLock::acquire(&path)
            })
        })
        .collect::<Vec<_>>();
    // Join返回的真实锁句柄一直保活，第二线程不能等第一个释放后再成功。
    let results = workers
        .into_iter()
        .map(|w| w.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    drop(results);
    assert_eq!(
        std::fs::read(root.path().join("writer.lock")).unwrap(),
        WRITER_LOCK_MARKER
    );
    assert!(std::fs::read_dir(root.path()).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".writer-lock-")
    }));
    assert!(WriterLock::acquire(root.path()).is_ok());
}

#[test]
fn os_writer_lock_excludes_second_handle_and_reopens_after_drop() {
    let root = tempfile::tempdir().unwrap();
    let first = WriterLock::acquire(root.path()).unwrap();
    assert!(WriterLock::acquire(root.path()).is_err());
    // 非缓存内容读写者仍不能通过旧create_new协议取得另一个写锁。
    assert!(std::fs::File::create_new(root.path().join("writer.lock")).is_err());
    drop(first);
    assert_eq!(
        std::fs::read(root.path().join("writer.lock")).unwrap(),
        WRITER_LOCK_MARKER
    );
    let second = WriterLock::acquire(root.path()).unwrap();
    assert!(WriterLock::acquire(root.path()).is_err());
    drop(second);
    assert!(WriterLock::acquire(root.path()).is_ok());
}

#[test]
fn os_writer_lock_refuses_legacy_pid_unknown_and_incomplete_markers() {
    for bytes in [
        b"23820".as_slice(),
        b"",
        b"unknown",
        b"xor-cook-cache-os-lock/",
    ] {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("writer.lock");
        std::fs::write(&path, bytes).unwrap();
        assert!(WriterLock::acquire(root.path()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn os_writer_lock_reopens_valid_marker_without_truncating_it() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("writer.lock");
    std::fs::write(&path, WRITER_LOCK_MARKER).unwrap();
    let lock = WriterLock::acquire(root.path()).unwrap();
    drop(lock);
    assert_eq!(std::fs::read(&path).unwrap(), WRITER_LOCK_MARKER);
}

#[test]
fn os_writer_lock_is_released_when_process_is_killed() {
    let root = tempfile::tempdir().unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "import_pipeline::artifact_cache::filesystem::writer_lock_tests::os_writer_lock_child",
            "--nocapture",
        ])
        .env("XOR_TEST_COOK_LOCK_CHILD", root.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let output = child.stdout.take().unwrap();
    let ready = std::io::BufReader::new(output)
        .lines()
        .any(|line| line.is_ok_and(|line| line.contains("XOR_WRITER_LOCK_READY")));
    let excluded = ready && WriterLock::acquire(root.path()).is_err();
    // 真正终止子进程，不跑其Rust Drop；无ready的失败路径也回收子进程。
    let _ = child.kill();
    let _ = child.wait();
    assert!(ready, "子进程必须实际持锁后发出就绪消息");
    assert!(excluded, "子进程活着时父进程不得成为第二writer");
    let recovered = WriterLock::acquire(root.path()).unwrap();
    drop(recovered);
    assert_eq!(
        std::fs::read(root.path().join("writer.lock")).unwrap(),
        WRITER_LOCK_MARKER
    );
}

#[test]
fn os_writer_lock_child() {
    let Some(root) = std::env::var_os("XOR_TEST_COOK_LOCK_CHILD") else {
        return;
    };
    let _lock = WriterLock::acquire(std::path::Path::new(&root)).unwrap();
    println!("XOR_WRITER_LOCK_READY");
    std::io::stdout().flush().unwrap();
    // 仅测试子进程保留句柄，正常路径由父进程kill；异常路径30秒后有界退出。
    std::thread::sleep(std::time::Duration::from_secs(30));
}
